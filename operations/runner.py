"""Authenticated loopback console plus durable worker. No third-party packages."""
from __future__ import annotations

import argparse
import contextlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import secrets
import signal
import sqlite3
import threading
import time
import authorization
import licensing
from urllib.parse import urlsplit

from engine import Store, Terminals, Worker, container_command, run_process, ssh_args

ROOT = Path(__file__).resolve().parent
MAX_BODY = 65536


class BoundedHTTPServer(ThreadingHTTPServer):
    """Bound connections so idle browser sockets cannot block or exhaust the console."""
    daemon_threads = True
    block_on_close = False

    def __init__(self, *args, **kwargs):
        self.slots = threading.BoundedSemaphore(16)
        super().__init__(*args, **kwargs)

    def get_request(self):
        request, address = super().get_request()
        request.settimeout(5)
        return request, address

    def process_request(self, request, address):
        if not self.slots.acquire(blocking=False):
            self.shutdown_request(request)
            return
        try:
            super().process_request(request, address)
        except BaseException:
            self.slots.release()
            raise

    def process_request_thread(self, request, address):
        try:
            super().process_request_thread(request, address)
        finally:
            self.slots.release()


class Lock:
    def __init__(self, directory):
        self.file = open(Path(directory) / "worker.lock", "a+b")
        self.file.seek(0)
        try:
            if os.name == "nt":
                import msvcrt
                if self.file.read(1) == b"":
                    self.file.write(b"0")
                    self.file.flush()
                self.file.seek(0)
                msvcrt.locking(self.file.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(self.file.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            self.file.close()
            raise

    def close(self):
        self.file.close()


def handler(store, token, port_ref, terminals=None, healthy=None):
    class Handler(BaseHTTPRequestHandler):
        server_version = "ITGLA-Ops/1"
        protocol_version = "HTTP/1.0"

        def log_message(self, *_args):
            pass  # Never log tokens, scripts or user-entered values.

        def reply(self, status, value, content_type="application/json"):
            body = json.dumps(value, ensure_ascii=False).encode() if content_type == "application/json" else value
            self.send_response(status)
            for key, val in {
                "Content-Type": content_type, "Content-Length": str(len(body)), "Cache-Control": "no-store",
                "X-Content-Type-Options": "nosniff", "Referrer-Policy": "no-referrer",
                "Content-Security-Policy": "default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
            }.items():
                self.send_header(key, val)
            self.end_headers()
            self.wfile.write(body)

        def authorized(self):
            expected_host = f"127.0.0.1:{port_ref[0]}"
            if self.headers.get("Host") != expected_host:
                return False
            origin = self.headers.get("Origin")
            if origin and origin != "http://" + expected_host:
                return False
            self.actor = authorization.authenticate(store, self.headers.get("Authorization", ""), token)
            return self.actor is not None

        def do_GET(self):
            if self.headers.get("Host") != f"127.0.0.1:{port_ref[0]}":
                self.reply(403, {"error": "Invalid host"})
                return
            path = urlsplit(self.path).path
            static = {"/": ("index.html", "text/html; charset=utf-8"),
                      "/app.js": ("app.js", "application/javascript; charset=utf-8"),
                      "/style.css": ("style.css", "text/css; charset=utf-8")}
            if path in static:
                name, mime = static[path]
                self.reply(200, (ROOT / name).read_bytes(), mime)
                return
            if not self.authorized():
                self.reply(403, {"error": "Open the console from ITGLA to authenticate"})
                return
            if path == "/api/state":
                data = store.state()
                data["actor"] = self.actor
                data["sessions"] = store.sessions()
                try:
                    data["commercial"] = licensing.configuration(store.directory)
                except (ValueError, OSError):
                    data["commercial"] = {"enabled": False, "offers": [], "configuration_error": True}
                data["members"] = authorization.members(store) if self.actor["role"] == "admin" else []
                if self.actor["role"] != "admin":
                    data["settings"]["webhook"] = ""
                if self.actor["role"] == "viewer":
                    for item in data["profiles"]:
                        item["identity"] = ""
                    for item in data["jobs"]:
                        item["command"] = ""
                        item["output"] = ""
                    for item in data["tasks"]:
                        item["command"] = ""
                self.reply(200, data)
            elif path == "/api/health":
                available = healthy is None or healthy()
                self.reply(200 if available else 503, {"status": "ready" if available else "worker_unavailable", "schema": 1})
            else:
                self.reply(404, {"error": "Not found"})

        def do_POST(self):
            if not self.authorized():
                self.reply(403, {"error": "Unauthorized or foreign origin"})
                return
            if self.headers.get("Content-Type", "").split(";")[0] != "application/json":
                self.reply(415, {"error": "JSON required"})
                return
            try:
                self.connection.settimeout(5)
                size = int(self.headers.get("Content-Length", "0"))
                if not 0 < size <= MAX_BODY:
                    raise ValueError("Invalid request size")
                data = json.loads(self.rfile.read(size))
                if not isinstance(data, dict):
                    raise ValueError("JSON object required")
                path = urlsplit(self.path).path
                if not authorization.can_post(self.actor["role"], path, data):
                    self.reply(403, {"error": "Your role does not permit this operation"})
                    return
                authorization.ACTOR.set(self.actor["id"])
                result = {}
                if path == "/api/profiles":
                    result = {"id": store.save_profile(data)}
                elif path == "/api/tasks":
                    if self.actor["role"] == "operator":
                        data["policy"] = "confirm"
                    result = {"id": store.save_task(data)}
                elif path == "/api/members":
                    result = authorization.issue(store, data.get("name"), data.get("role"))
                elif path == "/api/members/revoke":
                    authorization.revoke(store, data.get("id"))
                elif path == "/api/sessions/close":
                    if terminals is None:
                        raise ValueError("Terminal control is unavailable")
                    with store.db() as db:
                        store.event(db, "terminal_close_requested", data.get("session", ""))
                    terminals.close(data.get("session"))
                elif path == "/api/license":
                    result = licensing.verify(data.get("product_id"), data.get("license_key"), licensing.configuration(store.directory))
                    with store.db() as db:
                        db.execute("INSERT OR REPLACE INTO settings VALUES('license',?)", (json.dumps(result),))
                        store.event(db, "license_verified", result["tier"])
                elif path == "/api/tasks/pause":
                    store.pause_task(data.get("task"))
                elif path == "/api/run":
                    result = {"workflow": store.enqueue(data.get("task"))}
                elif path == "/api/jobs/action":
                    store.action(data.get("job"), data.get("action"))
                elif path == "/api/settings":
                    store.save_settings(data)
                elif path == "/api/associations":
                    store.associate(data)
                elif path in {"/api/connect", "/api/containers", "/api/logs"}:
                    item = store.get_profile(data.get("profile"))
                    if path == "/api/connect":
                        if terminals is None:
                            raise ValueError("Terminal control is unavailable")
                        result = {"session": terminals.open(item["id"], data.get("container", ""))}
                    else:
                        command = container_command(item, "list" if path == "/api/containers" else "logs", data.get("container", ""))
                        state, code, output = run_process(ssh_args(item) + ["sh -s"], command + "\n", 30, threading.Event())
                        if state != "succeeded":
                            raise ValueError("SSH operation failed; check key/agent, known hosts and container runtime permissions")
                        if path == "/api/containers":
                            result = {"containers": [json.loads(line) for line in output.splitlines() if line.strip()]}
                        else:
                            result = {"output": output}
                        with store.db() as db:
                            store.event(db, "containers_read" if path == "/api/containers" else "container_logs_read", item["id"])
                else:
                    self.reply(404, {"error": "Not found"})
                    return
                self.reply(200, result)
            except (ValueError, TypeError, KeyError, OSError, sqlite3.Error):
                self.reply(400, {"error": "Operation rejected. Verify input, SSH access and runtime permissions. No automatic retry was performed."})
            finally:
                authorization.ACTOR.set("local-executor")
    return Handler


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--directory", required=True, type=Path)
    args = parser.parse_args()
    if os.name != "nt":
        os.umask(0o077)
    store = Store(args.directory)
    try:
        lock = Lock(store.directory)
    except OSError:
        return 0  # Existing worker owns this operations workspace.
    store.recover()
    descriptor = store.directory / "console.json"
    worker = Worker(store)
    terminals = Terminals(store)
    port_ref = [0]
    token = secrets.token_urlsafe(32)
    worker_ref = [None]
    server = BoundedHTTPServer(("127.0.0.1", 0), handler(store, token, port_ref, terminals, lambda: worker_ref[0] is not None and worker_ref[0].is_alive()))
    port_ref[0] = server.server_port
    server.timeout = 0.5
    temp = descriptor.with_suffix(".tmp")
    temp.write_text(json.dumps({"port": port_ref[0], "token": token, "pid": os.getpid()}), encoding="utf-8")
    if os.name != "nt":
        os.chmod(temp, 0o600)
    temp.replace(descriptor)
    thread = threading.Thread(target=worker.run, daemon=True)
    worker_ref[0] = thread
    thread.start()
    def stop(*_args):
        worker.stop.set()
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    try:
        while not worker.stop.is_set():
            server.handle_request()
    finally:
        worker.stop.set()
        thread.join(timeout=15)
        server.server_close()
        with contextlib.suppress(OSError):
            descriptor.unlink()
        lock.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
