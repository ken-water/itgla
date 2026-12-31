"""Isolated acceptance: no real SSH, production state, payment or notification."""
import concurrent.futures
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

from engine import MAX_OUTPUT, Store, Terminals, Worker, container_command, profile, run_process, ssh_args


class OperationsTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="itgla-ops-test-")
        self.store = Store(self.tmp.name)
        self.profile = self.store.save_profile({"name": "Fixture", "host": "192.0.2.10", "user": "operator"})

    def tearDown(self):
        self.tmp.cleanup()

    def task(self, **values):
        return self.store.save_task({"name": "Deploy", "profile": self.profile, "command": "printf test", **values})

    def worker(self, state="succeeded", output="fixture output"):
        return Worker(self.store, runner=lambda *args: (state, 0 if state == "succeeded" else 1, output))

    def automatic(self):
        self.store.save_settings({"policy": "automatic"})

    def test_confirmation_is_default_and_no_command_runs_without_approval(self):
        self.store.enqueue(self.task())
        self.assertFalse(self.worker().tick())
        job = self.store.jobs()[0]
        self.assertEqual(job["status"], "awaiting_approval")
        self.assertEqual(job["command"], "printf test")
        self.store.action(job["id"], "approve")
        self.assertTrue(self.worker().tick())
        self.assertEqual(self.store.jobs()[0]["status"], "succeeded")

    def test_dependency_order_and_diamond_runs_shared_dependency_once(self):
        self.automatic()
        a = self.task(name="db")
        b = self.task(name="api", depends_on=[a])
        c = self.task(name="frontend", depends_on=[a])
        self.store.enqueue(self.task(name="verify", depends_on=[b, c]))
        self.assertEqual(len(self.store.jobs()), 4)
        worker = self.worker()
        for _ in range(4):
            self.assertTrue(worker.tick())
        self.assertEqual({j["status"] for j in self.store.jobs()}, {"succeeded"})

    def test_failed_dependency_blocks_followups_and_creates_notifications(self):
        self.automatic()
        a = self.task(name="db")
        self.store.enqueue(self.task(depends_on=[a]))
        self.worker("failed").tick()
        self.worker().tick()
        self.assertEqual({j["status"] for j in self.store.jobs()}, {"failed", "blocked"})
        with self.store.db() as db:
            self.assertEqual(db.execute("SELECT count(*) FROM notifications").fetchone()[0], 2)

    def test_approval_does_not_bypass_dependencies(self):
        a = self.task()
        self.store.enqueue(self.task(depends_on=[a], policy="automatic"))
        self.assertFalse(self.worker().tick())

    def test_cancel_pending_job_cannot_be_approved_or_restarted(self):
        self.store.enqueue(self.task())
        job = self.store.jobs()[0]
        self.store.action(job["id"], "cancel")
        with self.assertRaises(ValueError):
            self.store.action(job["id"], "approve")
        self.assertFalse(self.worker().tick())

    def test_cancellation_reaches_running_process(self):
        self.automatic()
        self.store.enqueue(self.task())
        started = threading.Event()

        def runner(_args, _script, _timeout, cancel):
            started.set()
            self.assertTrue(cancel.wait(3))
            return "cancelled", -1, "remote state unknown"

        worker = Worker(self.store, runner=runner)
        thread = threading.Thread(target=worker.tick)
        thread.start()
        self.assertTrue(started.wait(3))
        self.store.action(self.store.jobs()[0]["id"], "cancel")
        thread.join(5)
        self.assertFalse(thread.is_alive())
        self.assertEqual(self.store.jobs()[0]["status"], "cancelled")

    def test_interrupted_execution_is_never_replayed(self):
        self.automatic()
        self.store.enqueue(self.task())
        self.assertIsNotNone(self.store.claim())
        reopened = Store(self.tmp.name)
        reopened.recover()
        self.assertIsNone(reopened.claim())
        self.assertEqual(reopened.jobs()[0]["status"], "interrupted")

    def test_concurrent_claims_execute_once(self):
        self.automatic()
        self.store.enqueue(self.task())
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            results = list(pool.map(lambda _: self.store.claim(), range(4)))
        self.assertEqual(sum(r is not None for r in results), 1)

    def test_schedule_persists_across_reopen_and_advances_without_catchup_storm(self):
        self.automatic()
        key = self.task(next_run=int(time.time()) - 3600, interval=3600)
        reopened = Store(self.tmp.name)
        Worker(reopened, runner=lambda *args: ("succeeded", 0, "done")).tick()
        self.assertEqual(len(reopened.jobs()), 1)
        task = next(t for t in reopened.tasks() if t["id"] == key)
        self.assertGreater(task["next_run"], time.time() + 3500)

    def test_pause_removes_schedule_without_cancelling_existing_jobs(self):
        key = self.task(next_run=int(time.time()) + 300)
        self.store.enqueue(key)
        self.store.pause_task(key)
        self.assertEqual(self.store.tasks()[0]["next_run"], 0)
        self.assertEqual(len(self.store.jobs()), 1)

    def test_job_snapshot_does_not_change_after_default_policy_change(self):
        self.store.enqueue(self.task())
        self.automatic()
        self.assertFalse(self.worker().tick())

    def test_failed_transaction_leaves_no_partial_jobs(self):
        key = self.task()
        with self.store.db() as db:
            db.execute("CREATE TRIGGER fail_job BEFORE INSERT ON jobs BEGIN SELECT RAISE(ABORT,'fixture'); END")
        with self.assertRaises(Exception):
            self.store.enqueue(key)
        self.assertEqual(self.store.jobs(), [])

    def test_excessive_dependency_depth_is_rejected_before_any_job_is_created(self):
        previous = self.task()
        for _ in range(100):
            previous = self.task(depends_on=[previous])
        with self.assertRaisesRegex(ValueError, "100 dependency levels"):
            self.store.enqueue(previous)
        self.assertEqual(self.store.jobs(), [])

    def test_container_runtime_commands_are_bounded_and_identifiers_cannot_inject(self):
        item = self.store.get_profile(self.profile)
        self.assertIn("ps -a", container_command(item, "list"))
        self.assertIn("--tail 200", container_command(item, "logs", "abc123"))
        self.assertIn("exec -it", container_command(item, "shell", "web-1"))
        for value in ["--privileged", "web; id", "$(id)", "x/y", "", "web\nshutdown"]:
            with self.assertRaises(ValueError):
                container_command(item, "shell", value)

    def test_profiles_reject_options_and_private_key_material(self):
        for host in ["-oProxyCommand=id", "host;id", "user@host", "https://host"]:
            with self.assertRaises(ValueError):
                profile({"name": "test", "host": host, "user": "ops"})
        with self.assertRaises(ValueError):
            profile({"name": "test", "host": "host", "user": "ops", "identity": "PRIVATE KEY TEXT"})

    def test_batch_ssh_keeps_host_verification_and_disables_agent_forwarding(self):
        args = ssh_args(self.store.get_profile(self.profile))
        self.assertIn("StrictHostKeyChecking=yes", args)
        self.assertIn("BatchMode=yes", args)
        self.assertIn("ForwardAgent=no", args)
        self.assertNotIn("StrictHostKeyChecking=no", args)

    def test_association_persists_without_changing_business_label(self):
        self.store.associate({"profile": self.profile, "container": "abc123", "business": "Settings"})
        self.assertEqual(Store(self.tmp.name).state()["associations"][0]["business"], "Settings")

    def test_bad_retention_policy_and_webhook_are_rejected(self):
        for data in [{"retention_days": 0}, {"policy": "anything"}, {"webhook": "http://example.com"}, {"webhook": "https://user:pass@example.com"}]:
            with self.assertRaises(ValueError):
                self.store.save_settings(data)

    def test_retention_keeps_dependency_of_active_job(self):
        self.automatic()
        a = self.task()
        self.store.enqueue(self.task(depends_on=[a]))
        self.worker().tick()
        with self.store.db() as db:
            db.execute("UPDATE jobs SET finished=1 WHERE status='succeeded'")
        self.store.prune()
        self.assertEqual(len(self.store.jobs()), 2)
        self.worker().tick()
        with self.store.db() as db:
            db.execute("UPDATE jobs SET finished=1")
        self.store.prune()
        self.assertEqual(self.store.jobs(), [])

    def test_real_process_output_is_bounded(self):
        result = run_process([sys.executable, "-c", "import sys;sys.stdout.write('x'*400000)"], "", 10, threading.Event())
        self.assertEqual(result[0], "succeeded")
        self.assertLess(len(result[2]), MAX_OUTPUT + 100)
        self.assertIn("truncated", result[2])

    def test_real_process_timeout_and_cancellation(self):
        args = [sys.executable, "-c", "import time;time.sleep(30)"]
        for cancel, timeout, expected in [(threading.Event(), .2, "timed_out"), (threading.Event(), 30, "cancelled")]:
            if expected == "cancelled":
                cancel.set()
            result = run_process(args, "", timeout, cancel)
            self.assertEqual(result[0], expected)
            self.assertIn("Remote completion is unknown", result[2])

    def test_command_is_sent_on_stdin_and_not_in_process_arguments(self):
        self.automatic()
        key = self.task(command="echo synthetic-secret-marker")
        self.store.enqueue(key)
        calls = []
        worker = Worker(self.store, runner=lambda *args: (calls.append(args) or ("succeeded", 0, "")))
        worker.tick()
        args, script, _timeout, _cancel = calls[0]
        self.assertNotIn("synthetic-secret-marker", " ".join(args))
        self.assertIn("synthetic-secret-marker", script)

    def test_worker_loop_executes_queued_jobs_and_stays_alive_without_webhook(self):
        self.automatic()
        self.store.enqueue(self.task())
        worker = self.worker()
        thread = threading.Thread(target=worker.run)
        thread.start()
        try:
            deadline = time.monotonic() + 4
            while self.store.jobs()[0]["status"] != "succeeded" and time.monotonic() < deadline:
                time.sleep(.05)
            self.assertEqual(self.store.jobs()[0]["status"], "succeeded")
            self.assertTrue(thread.is_alive())
        finally:
            worker.stop.set()
            thread.join(3)

    def test_notifications_retry_only_five_times_and_never_send_command_output(self):
        self.automatic()
        self.store.save_settings({"policy": "automatic", "webhook": "https://notifications.invalid/fixture"})
        self.store.enqueue(self.task())
        worker = self.worker("failed", "sensitive-output-fixture")
        worker.tick()
        requests = []
        class Offline:
            def open(_self, request, timeout):
                requests.append(request.data)
                raise OSError("synthetic offline endpoint")
        with patch("urllib.request.build_opener", return_value=Offline()):
            for _ in range(7):
                with self.store.db() as db:
                    db.execute("UPDATE notifications SET due=0")
                worker.deliver_notifications()
        self.assertEqual(len(requests), 5)
        self.assertNotIn("sensitive-output-fixture", str(requests))
        self.assertEqual(set(json.loads(requests[0])), {"source", "job", "status"})

    def test_terminal_session_is_recorded_and_only_live_owned_process_can_close(self):
        kwargs = {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.CREATE_NO_WINDOW} if os.name == "nt" else {"start_new_session": True}
        child = subprocess.Popen([sys.executable, "-c", "import time;time.sleep(30)"], **kwargs)
        terminals = Terminals(self.store)
        try:
            with patch("engine.open_terminal", return_value=child):
                session = terminals.open(self.profile)
            self.assertEqual(self.store.sessions()[0]["status"], "running")
            terminals.close(session)
            deadline = time.monotonic() + 5
            while self.store.sessions()[0]["status"] == "running" and time.monotonic() < deadline:
                time.sleep(.05)
            self.assertEqual(self.store.sessions()[0]["status"], "closed")
            self.assertFalse(child.poll() is None)
            with self.assertRaises(ValueError):
                terminals.close(session)
        finally:
            if child.poll() is None:
                child.kill()
            child.wait(timeout=3)

    def test_recovery_marks_terminal_unknown_without_signalling_old_pid(self):
        session = self.store.start_session(self.profile, 12345)
        self.store.recover()
        self.assertEqual(self.store.sessions()[0]["status"], "interrupted")
        with self.assertRaises(ValueError):
            Terminals(self.store).close(session)


if __name__ == "__main__":
    unittest.main()
