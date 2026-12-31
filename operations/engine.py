"""Single-operator, durable OpenSSH operations. Python 3.10+, standard library only."""
from __future__ import annotations

import contextlib
import datetime as dt
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import signal
import sqlite3
import subprocess
import threading
import time
import uuid
import authorization

MAX_OUTPUT = 256 * 1024
MAX_COMMAND = 32 * 1024
MAX_ACTIVE = 500
TERMINAL = {"succeeded", "failed", "cancelled", "timed_out", "interrupted", "blocked"}


def now():
    return int(time.time())


def uid():
    return uuid.uuid4().hex


def bounded(value, name, maximum=200, required=True):
    if not isinstance(value, str) or len(value) > maximum or "\x00" in value or (required and not value.strip()):
        raise ValueError(f"Invalid {name}")
    return value.strip()


def profile(data):
    result = {key: bounded(data.get(key, ""), key, required=key in {"name", "host", "user"})
              for key in ("name", "host", "user", "business", "identity")}
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9.:%_-]{0,252}", result["host"]):
        raise ValueError("Use a hostname or IP address without options or URLs")
    if not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.-]{0,63}", result["user"]):
        raise ValueError("Invalid SSH user")
    result["port"] = int(data.get("port", 22))
    if not 1 <= result["port"] <= 65535:
        raise ValueError("Invalid SSH port")
    if result["identity"] and (not Path(result["identity"]).is_absolute() or not Path(result["identity"]).is_file()):
        raise ValueError("The private key must be an existing absolute local path")
    result["runtime"] = data.get("runtime", "docker")
    if result["runtime"] not in {"docker", "podman"}:
        raise ValueError("Choose Docker or Podman")
    return result


def ssh_args(item, interactive=False):
    item = profile(item)
    args = ["ssh", "-p", str(item["port"]), "-o", "ConnectTimeout=12",
            "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3",
            "-o", "ForwardAgent=no", "-o", "ClearAllForwardings=yes",
            "-o", "StrictHostKeyChecking=" + ("ask" if interactive else "yes")]
    if not interactive:
        args += ["-o", "BatchMode=yes"]
    if item["identity"]:
        args += ["-i", item["identity"]]
    args += ["-l", item["user"], "--", item["host"]]
    return args


def container_id(value):
    if not isinstance(value, str) or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]{0,127}", value):
        raise ValueError("Invalid container identifier")
    return value


def container_command(item, action, container=""):
    runtime = profile(item)["runtime"]
    if action == "list":
        return f"{runtime} ps -a --no-trunc --format '{{{{json .}}}}'"
    target = shlex.quote(container_id(container))
    if action == "logs":
        return f"{runtime} logs --timestamps --tail 200 -- {target}"
    if action == "shell":
        return f"{runtime} exec -it -- {target} /bin/sh"
    raise ValueError("Unsupported container action")


def open_terminal(item, container=""):
    args = ssh_args(item, interactive=True)
    if container:
        args.insert(1, "-t")
        args.append(container_command(item, "shell", container))
    if os.name == "nt":
        return subprocess.Popen(args, creationflags=subprocess.CREATE_NEW_CONSOLE)
    if sys_platform() == "darwin":
        command = shlex.join(args)
        # AppleScript strings require independent escaping from the shell command.
        script = "tell application \"Terminal\" to do script " + json.dumps(command)
        return subprocess.Popen(["osascript", "-e", script], start_new_session=True)
    for executable, separator in (("x-terminal-emulator", ("-e",)), ("gnome-terminal", ("--wait", "--")), ("konsole", ("--nofork", "-e")), ("xterm", ("-e",))):
        if shutil.which(executable):
            return subprocess.Popen([executable, *separator, *args], start_new_session=True)
    raise ValueError("Install a terminal emulator and OpenSSH client")


def sys_platform():
    import sys
    return sys.platform


def run_process(args, script, timeout, cancel):
    """Drain continuously with a fixed memory cap. Never pass commands in argv."""
    kwargs = {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.CREATE_NO_WINDOW} if os.name == "nt" else {"start_new_session": True}
    output = bytearray()
    truncated = False
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **kwargs) as process:
        def drain():
            nonlocal truncated
            while True:
                chunk = process.stdout.read(4096)
                if not chunk:
                    break
                capacity = MAX_OUTPUT - len(output)
                output.extend(chunk[:max(0, capacity)])
                truncated |= len(chunk) > capacity

        reader = threading.Thread(target=drain, daemon=True)
        reader.start()
        def feed():
            try:
                process.stdin.write(script.encode("utf-8"))
                process.stdin.close()
            except (BrokenPipeError, OSError):
                pass
        writer = threading.Thread(target=feed, daemon=True)
        writer.start()
        deadline = time.monotonic() + timeout
        state = None
        while process.poll() is None:
            if cancel.is_set() or time.monotonic() >= deadline:
                state = "cancelled" if cancel.is_set() else "timed_out"
                if os.name == "nt":
                    subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], capture_output=True, timeout=10)
                else:
                    with contextlib.suppress(ProcessLookupError):
                        os.killpg(process.pid, signal.SIGKILL)
                break
            cancel.wait(0.05)
        process.wait(timeout=10)
        writer.join(timeout=2)
        reader.join(timeout=10)
        if reader.is_alive():
            raise RuntimeError("Output stream did not close")
        state = state or ("succeeded" if process.returncode == 0 else "failed")
        text = output.decode("utf-8", errors="replace")
        if truncated:
            text += "\n[Output truncated at 256 KiB]"
        if state in {"cancelled", "timed_out"} or process.returncode == 255:
            text += "\n[Remote completion is unknown. Inspect the server before retrying.]"
        return state, process.returncode, text


class Store:
    def __init__(self, directory):
        self.directory = Path(directory).resolve()
        self.directory.mkdir(parents=True, exist_ok=True, mode=0o700)
        self.path = self.directory / "operations.db"
        with self.db() as db:
            version = db.execute("PRAGMA user_version").fetchone()[0]
            if version not in {0, 1}:
                raise ValueError("Unsupported operations database version")
            db.executescript("""
                CREATE TABLE IF NOT EXISTS profiles(id TEXT PRIMARY KEY, data TEXT NOT NULL);
                CREATE TABLE IF NOT EXISTS tasks(id TEXT PRIMARY KEY, data TEXT NOT NULL);
                CREATE TABLE IF NOT EXISTS jobs(id TEXT PRIMARY KEY, workflow TEXT NOT NULL, task TEXT NOT NULL,
                    snapshot TEXT NOT NULL, dependencies TEXT NOT NULL, status TEXT NOT NULL, created INTEGER NOT NULL,
                    due INTEGER NOT NULL, started INTEGER, finished INTEGER, exit_code INTEGER, output TEXT NOT NULL DEFAULT '',
                    cancel_requested INTEGER NOT NULL DEFAULT 0);
                CREATE INDEX IF NOT EXISTS jobs_status_due ON jobs(status,due);
                CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
                CREATE TABLE IF NOT EXISTS events(id INTEGER PRIMARY KEY, at INTEGER NOT NULL, action TEXT NOT NULL, subject TEXT NOT NULL);
                CREATE TABLE IF NOT EXISTS associations(profile TEXT NOT NULL, container TEXT NOT NULL, business TEXT NOT NULL,
                    PRIMARY KEY(profile,container));
                CREATE TABLE IF NOT EXISTS terminal_sessions(id TEXT PRIMARY KEY, profile TEXT NOT NULL, pid INTEGER NOT NULL,
                    container TEXT NOT NULL, status TEXT NOT NULL, created INTEGER NOT NULL, finished INTEGER);
                CREATE TABLE IF NOT EXISTS notifications(id TEXT PRIMARY KEY, job TEXT NOT NULL, state TEXT NOT NULL,
                    attempts INTEGER NOT NULL DEFAULT 0, due INTEGER NOT NULL);
                PRAGMA user_version=1;
            """)
            authorization.initialize(db)
        if os.name != "nt":
            os.chmod(self.path, 0o600)

    def db(self):
        db = sqlite3.connect(self.path, timeout=5)
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA journal_mode=WAL")
        db.execute("PRAGMA busy_timeout=5000")
        return Connection(db)

    def settings(self):
        with self.db() as db:
            values = {r["key"]: json.loads(r["value"]) for r in db.execute("SELECT * FROM settings")}
        return {"policy": "confirm", "retention_days": 15, "webhook": "", **values}

    def save_settings(self, data):
        policy = data.get("policy", "confirm")
        retention = int(data.get("retention_days", 15))
        webhook = bounded(data.get("webhook", ""), "webhook", 2048, required=False)
        from urllib.parse import urlsplit
        parsed = urlsplit(webhook)
        if policy not in {"confirm", "automatic"} or not 1 <= retention <= 3650:
            raise ValueError("Invalid policy or retention")
        if webhook and (parsed.scheme != "https" or not parsed.hostname or parsed.username or parsed.password or parsed.fragment):
            raise ValueError("Use an HTTPS webhook without URL credentials or a fragment")
        with self.db() as db:
            for key, value in {"policy": policy, "retention_days": retention, "webhook": webhook}.items():
                db.execute("INSERT OR REPLACE INTO settings VALUES(?,?)", (key, json.dumps(value)))
            self.event(db, "settings_saved", "operator")

    def event(self, db, action, subject):
        db.execute("INSERT INTO events(at,action,subject) VALUES(?,?,?)", (now(), action, subject))
        db.execute("INSERT INTO audit(at,actor,action,subject) VALUES(?,?,?,?)", (now(), authorization.ACTOR.get(), action, subject))

    def profiles(self):
        with self.db() as db:
            return [{"id": r["id"], **json.loads(r["data"])} for r in db.execute("SELECT * FROM profiles ORDER BY rowid")]

    def get_profile(self, key):
        for item in self.profiles():
            if item["id"] == key:
                return item
        raise ValueError("Unknown SSH profile")

    def save_profile(self, data):
        item = profile(data)
        key = uid()
        with self.db() as db:
            if db.execute("SELECT count(*) FROM profiles").fetchone()[0] >= 1000:
                raise ValueError("Profile limit reached")
            db.execute("INSERT INTO profiles VALUES(?,?)", (key, json.dumps(item)))
            self.event(db, "profile_created", key)
        return key

    def tasks(self):
        with self.db() as db:
            return [{"id": r["id"], **json.loads(r["data"])} for r in db.execute("SELECT * FROM tasks ORDER BY rowid")]

    def save_task(self, data):
        item = {"name": bounded(data.get("name"), "task name"), "profile": self.get_profile(data.get("profile"))["id"],
                "command": bounded(data.get("command"), "command", MAX_COMMAND),
                "timeout": int(data.get("timeout", 600)), "policy": data.get("policy", "default"),
                "depends_on": data.get("depends_on", []), "interval": int(data.get("interval", 0)),
                "next_run": int(data.get("next_run", 0))}
        if not 1 <= item["timeout"] <= 86400 or item["policy"] not in {"default", "confirm", "automatic"}:
            raise ValueError("Invalid timeout or policy")
        if item["interval"] and not 60 <= item["interval"] <= 366 * 86400:
            raise ValueError("Recurring interval must be at least 60 seconds")
        if item["next_run"] < 0 or item["next_run"] > 4102444800:
            raise ValueError("Invalid UTC schedule")
        if item["interval"] and not item["next_run"]:
            item["next_run"] = now() + item["interval"]
        if not isinstance(item["depends_on"], list) or len(item["depends_on"]) > 20:
            raise ValueError("Invalid dependencies")
        known = {t["id"] for t in self.tasks()}
        if any(not isinstance(key, str) or key not in known for key in item["depends_on"]):
            raise ValueError("Unknown dependency")
        key = uid()
        with self.db() as db:
            if db.execute("SELECT count(*) FROM tasks").fetchone()[0] >= 1000:
                raise ValueError("Task limit reached")
            db.execute("INSERT INTO tasks VALUES(?,?)", (key, json.dumps(item)))
            self.event(db, "task_created", key)
        return key

    def enqueue(self, task_id, scheduled=False):
        tasks = {t["id"]: t for t in self.tasks()}
        ordered, seen, visiting = [], set(), set()

        def visit(key):
            if key in visiting or key not in tasks:
                raise ValueError("Invalid task dependency graph")
            if key in seen:
                return
            if len(visiting) >= 100:
                raise ValueError("Workflow exceeds 100 dependency levels")
            visiting.add(key)
            for dependency in tasks[key]["depends_on"]:
                visit(dependency)
            visiting.remove(key)
            seen.add(key)
            ordered.append(tasks[key])
            if len(ordered) > 100:
                raise ValueError("Workflow exceeds 100 steps")
        visit(task_id)
        workflow, ids = uid(), {task["id"]: uid() for task in ordered}
        policy = self.settings()["policy"]
        with self.db() as db:
            db.execute("BEGIN IMMEDIATE")
            active = db.execute("SELECT count(*) FROM jobs WHERE status NOT IN ('succeeded','failed','cancelled','timed_out','interrupted','blocked')").fetchone()[0]
            if active + len(ordered) > MAX_ACTIVE:
                raise ValueError("The operation queue is full")
            for task in ordered:
                item = self.get_profile(task["profile"])
                chosen = policy if task["policy"] == "default" else task["policy"]
                status = "awaiting_approval" if chosen == "confirm" else "queued"
                snapshot = {"task": task, "profile": item}
                db.execute("INSERT INTO jobs(id,workflow,task,snapshot,dependencies,status,created,due) VALUES(?,?,?,?,?,?,?,?)",
                           (ids[task["id"]], workflow, task["id"], json.dumps(snapshot), json.dumps([ids[k] for k in task["depends_on"]]), status, now(), now()))
            if scheduled:
                task = tasks[task_id]
                task["next_run"] = now() + task["interval"] if task["interval"] else 0
                task.pop("id", None)
                db.execute("UPDATE tasks SET data=? WHERE id=?", (json.dumps(task), task_id))
            self.event(db, "workflow_queued", workflow)
        return workflow

    def jobs(self):
        with self.db() as db:
            rows = db.execute("SELECT * FROM jobs ORDER BY created DESC,rowid DESC LIMIT 200").fetchall()
        result = []
        for row in rows:
            item = dict(row)
            snapshot = json.loads(item.pop("snapshot"))
            item["name"] = snapshot["task"]["name"]
            item["command"] = snapshot["task"]["command"]
            item["host"] = snapshot["profile"]["host"]
            result.append(item)
        return result

    def pause_task(self, key):
        with self.db() as db:
            db.execute("BEGIN IMMEDIATE")
            row = db.execute("SELECT data FROM tasks WHERE id=?", (key,)).fetchone()
            if not row:
                raise ValueError("Unknown task")
            data = json.loads(row[0])
            data["next_run"] = 0
            db.execute("UPDATE tasks SET data=? WHERE id=?", (json.dumps(data), key))
            self.event(db, "schedule_paused", key)

    def action(self, job, action):
        with self.db() as db:
            db.execute("BEGIN IMMEDIATE")
            row = db.execute("SELECT status FROM jobs WHERE id=?", (job,)).fetchone()
            if not row:
                raise ValueError("Unknown job")
            if action == "approve" and row[0] == "awaiting_approval":
                db.execute("UPDATE jobs SET status='queued' WHERE id=?", (job,))
            elif action == "cancel" and row[0] not in TERMINAL:
                if row[0] == "running":
                    db.execute("UPDATE jobs SET cancel_requested=1 WHERE id=?", (job,))
                else:
                    db.execute("UPDATE jobs SET status='cancelled',finished=? WHERE id=?", (now(), job))
                    self.notify(db, job, "cancelled")
            else:
                raise ValueError("This job cannot perform that transition")
            self.event(db, action, job)

    def notify(self, db, job, state):
        if state != "succeeded":
            db.execute("INSERT INTO notifications VALUES(?,?,?,0,?)", (uid(), job, state, now()))

    def finish(self, job, state, code, output):
        if state not in TERMINAL:
            raise ValueError("Invalid terminal state")
        with self.db() as db:
            result = db.execute("UPDATE jobs SET status=?,finished=?,exit_code=?,output=? WHERE id=? AND status='running'", (state, now(), code, output, job))
            if result.rowcount:
                self.event(db, state, job)
                self.notify(db, job, state)

    def recover(self):
        with self.db() as db:
            for row in db.execute("SELECT id FROM jobs WHERE status='running'").fetchall():
                db.execute("UPDATE jobs SET status='interrupted',finished=?,output=? WHERE id=?", (now(), "Executor stopped. Remote completion unknown; inspect before retrying.", row[0]))
                self.event(db, "interrupted", row[0])
                self.notify(db, row[0], "interrupted")
            for row in db.execute("SELECT id FROM terminal_sessions WHERE status='running'").fetchall():
                db.execute("UPDATE terminal_sessions SET status='interrupted',finished=? WHERE id=?", (now(), row[0]))
                self.event(db, "terminal_interrupted", row[0])

    def claim(self):
        with self.db() as db:
            db.execute("BEGIN IMMEDIATE")
            for row in db.execute("SELECT * FROM jobs WHERE status IN ('queued','awaiting_approval') ORDER BY created,rowid LIMIT 500").fetchall():
                dependencies = json.loads(row["dependencies"])
                states = [db.execute("SELECT status FROM jobs WHERE id=?", (key,)).fetchone() for key in dependencies]
                if any(not state or state[0] in TERMINAL - {"succeeded"} for state in states):
                    db.execute("UPDATE jobs SET status='blocked',finished=? WHERE id=?", (now(), row["id"]))
                    self.event(db, "blocked", row["id"])
                    self.notify(db, row["id"], "blocked")
                elif row["status"] == "queued" and row["due"] <= now() and all(state[0] == "succeeded" for state in states):
                    db.execute("UPDATE jobs SET status='running',started=? WHERE id=?", (now(), row["id"]))
                    self.event(db, "started", row["id"])
                    return dict(row)
        return None

    def associate(self, data):
        key = self.get_profile(data.get("profile"))["id"]
        container = container_id(data.get("container"))
        business = bounded(data.get("business", ""), "business", required=False)
        with self.db() as db:
            db.execute("INSERT OR REPLACE INTO associations VALUES(?,?,?)", (key, container, business))
            self.event(db, "container_associated", key + ":" + container)

    def start_session(self, key, pid, container=""):
        if not isinstance(pid, int) or not 1 <= pid <= 2**31 - 1:
            raise ValueError("Invalid terminal process ID")
        container = container_id(container) if container else ""
        session = uid()
        with self.db() as db:
            db.execute("INSERT INTO terminal_sessions VALUES(?,?,?,?,?, ?,NULL)", (session, self.get_profile(key)["id"], pid, container, "running", now()))
            self.event(db, "terminal_started", session)
        return session

    def finish_session(self, session, status):
        if status not in {"closed", "detached", "interrupted"}:
            raise ValueError("Invalid session state")
        with self.db() as db:
            changed = db.execute("UPDATE terminal_sessions SET status=?,finished=? WHERE id=? AND status='running'", (status, now(), session)).rowcount
            if changed:
                self.event(db, "terminal_" + status, session)

    def sessions(self):
        with self.db() as db:
            return [dict(row) for row in db.execute("SELECT * FROM terminal_sessions ORDER BY created DESC LIMIT 100")]

    def state(self):
        with self.db() as db:
            events = [dict(row) for row in db.execute("SELECT * FROM audit ORDER BY id DESC LIMIT 200")]
            associations = [dict(row) for row in db.execute("SELECT * FROM associations")]
        settings = self.settings()
        return {"profiles": self.profiles(), "tasks": self.tasks(), "jobs": self.jobs(), "sessions": self.sessions(), "settings": settings,
                "events": events, "associations": associations}

    def prune(self):
        cutoff = now() - self.settings()["retention_days"] * 86400
        with self.db() as db:
            # Keep ancestors referenced by active jobs, including already successful ancestors.
            protected = set()
            pending = [r[0] for r in db.execute("SELECT dependencies FROM jobs WHERE status NOT IN ('succeeded','failed','cancelled','timed_out','interrupted','blocked')")]
            while pending:
                for key in json.loads(pending.pop()):
                    if key not in protected:
                        protected.add(key)
                        row = db.execute("SELECT dependencies FROM jobs WHERE id=?", (key,)).fetchone()
                        if row:
                            pending.append(row[0])
            for row in db.execute("SELECT id FROM jobs WHERE finished<?", (cutoff,)).fetchall():
                if row[0] not in protected:
                    db.execute("DELETE FROM notifications WHERE job=?", (row[0],))
                    db.execute("DELETE FROM jobs WHERE id=?", (row[0],))
            db.execute("DELETE FROM events WHERE at<?", (cutoff,))
            db.execute("DELETE FROM audit WHERE at<?", (cutoff,))
            db.execute("DELETE FROM terminal_sessions WHERE finished<?", (cutoff,))


class Connection:
    """Always commit/rollback before closing, including methods returning early."""
    def __init__(self, connection):
        self.connection = connection

    def __getattr__(self, key):
        return getattr(self.connection, key)

    def __enter__(self):
        return self

    def __exit__(self, error_type, _error, _traceback):
        try:
            if error_type is not None:
                self.connection.rollback()
            else:
                self.connection.commit()
        finally:
            self.connection.close()


class Worker:
    def __init__(self, store, runner=run_process):
        self.store, self.runner = store, runner
        self.stop = threading.Event()

    def tick(self):
        for task in self.store.tasks():
            if task["next_run"] and task["next_run"] <= now():
                try:
                    self.store.enqueue(task["id"], scheduled=True)
                except ValueError:
                    # A full queue must not prevent previously approved jobs from draining.
                    continue
        row = self.store.claim()
        if not row:
            return False
        snapshot = json.loads(row["snapshot"])
        cancel = threading.Event()
        done = threading.Event()

        def monitor():
            while not done.wait(0.1):
                with self.store.db() as db:
                    value = db.execute("SELECT cancel_requested FROM jobs WHERE id=?", (row["id"],)).fetchone()
                if self.stop.is_set() or (value and value[0]):
                    cancel.set()
                    return
        watcher = threading.Thread(target=monitor, daemon=True)
        watcher.start()
        try:
            task = snapshot["task"]
            args = ssh_args(snapshot["profile"]) + ["sh -s"]
            result = self.runner(args, "set -e\n" + task["command"] + "\n", task["timeout"], cancel)
        except Exception:
            result = ("failed", None, "Executor error. Verify OpenSSH, key access and known-host trust; inspect remote state before retrying.")
        finally:
            done.set()
            watcher.join(timeout=2)
        self.store.finish(row["id"], *result)
        return True

    def run(self):
        next_cleanup = 0
        while not self.stop.is_set():
            try:
                worked = self.tick()
                if time.monotonic() >= next_cleanup:
                    self.store.prune()
                    next_cleanup = time.monotonic() + 3600
                self.deliver_notifications()
            except (sqlite3.Error, ValueError, OSError):
                worked = False
            if not worked:
                self.stop.wait(1)

    def deliver_notifications(self):
        from urllib.request import Request, build_opener, ProxyHandler, HTTPRedirectHandler

        class NoRedirect(HTTPRedirectHandler):
            def redirect_request(self, *_args, **_kwargs):
                return None

        endpoint = self.store.settings()["webhook"]
        if not endpoint:
            return
        with self.store.db() as db:
            rows = db.execute("SELECT * FROM notifications WHERE attempts<5 AND due<=? LIMIT 5", (now(),)).fetchall()
        opener = build_opener(ProxyHandler({}), NoRedirect())
        for row in rows:
            payload = json.dumps({"source": "itgla", "job": row["job"], "status": row["state"]}).encode()
            request = Request(endpoint, payload, {"Content-Type": "application/json"}, method="POST")
            try:
                with opener.open(request, timeout=8) as response:
                    if not 200 <= response.status < 300:
                        raise OSError("Webhook rejected")
                with self.store.db() as db:
                    db.execute("DELETE FROM notifications WHERE id=?", (row["id"],))
            except Exception:
                with self.store.db() as db:
                    db.execute("UPDATE notifications SET attempts=attempts+1,due=? WHERE id=?", (now() + min(3600, 30 * 2 ** row["attempts"]), row["id"]))
                    self.store.event(db, "notification_failed", row["job"])


class Terminals:
    def __init__(self, store):
        self.store = store
        self._active = {}
        self._lock = threading.Lock()

    def open(self, profile_id, container=""):
        with self._lock:
            if len(self._active) >= 16:
                raise ValueError("Close a terminal before opening another session")
        item = self.store.get_profile(profile_id)
        process = open_terminal(item, container)
        session = self.store.start_session(profile_id, process.pid, container)
        with self._lock:
            self._active[session] = process

        def monitor():
            try:
                process.wait()
                self.store.finish_session(session, "detached" if sys_platform() == "darwin" else "closed")
            except Exception:
                self.store.finish_session(session, "interrupted")
            finally:
                with self._lock:
                    self._active.pop(session, None)

        threading.Thread(target=monitor, daemon=True).start()
        return session

    def close(self, session):
        with self._lock:
            process = self._active.get(session)
        if process is None or process.poll() is not None:
            raise ValueError("Terminal is no longer attached to this operations process")
        if os.name == "nt":
            subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], capture_output=True, timeout=10)
        else:
            with contextlib.suppress(ProcessLookupError):
                os.killpg(process.pid, signal.SIGTERM)
