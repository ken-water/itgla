"""Real loopback HTTP authorization and detached lifecycle acceptance."""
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
import urllib.error
import urllib.request

from engine import Store, Terminals
from launcher import launch, ready
from runner import BoundedHTTPServer, Lock, handler


class ServiceTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="itgla-ops-api-")
        self.store = Store(self.tmp.name)
        port = [0]
        self.terminals = Terminals(self.store)
        self.server = BoundedHTTPServer(("127.0.0.1", 0), handler(self.store, "fixture-token", port, self.terminals))
        port[0] = self.server.server_port
        self.url = f"http://127.0.0.1:{port[0]}"
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    def tearDown(self):
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(2)
        self.tmp.cleanup()

    def request(self, path="/api/state", data=None, headers=None):
        h = {"Authorization": "Bearer fixture-token", "Content-Type": "application/json", **(headers or {})}
        request = urllib.request.Request(self.url + path, None if data is None else json.dumps(data).encode(), h)
        try:
            with urllib.request.urlopen(request, timeout=3) as response:
                return response.status, response.read(), response.headers
        except urllib.error.HTTPError as error:
            return error.code, error.read(), error.headers

    def test_auth_origin_host_and_content_type(self):
        self.assertEqual(self.request()[0], 200)
        for headers in [{"Authorization": ""}, {"Origin": "https://evil.example"}, {"Host": "evil.example"}]:
            self.assertEqual(self.request(headers=headers)[0], 403)
        self.assertEqual(self.request("/api/settings", {}, {"Content-Type": "text/plain"})[0], 415)

    def test_static_security_headers_and_no_token_in_html(self):
        code, body, headers = self.request("/", headers={"Authorization": ""})
        self.assertEqual(code, 200)
        self.assertNotIn(b"fixture-token", body)
        self.assertIn("frame-ancestors 'none'", headers["Content-Security-Policy"])
        self.assertEqual(headers["Cache-Control"], "no-store")

    def test_api_create_profile_task_and_approve(self):
        code, body, _ = self.request("/api/profiles", {"name": "Fixture", "host": "192.0.2.10", "user": "ops"})
        self.assertEqual(code, 200)
        profile = json.loads(body)["id"]
        code, body, _ = self.request("/api/tasks", {"name": "Fixture", "profile": profile, "command": "true"})
        self.assertEqual(code, 200)
        self.assertEqual(self.request("/api/run", {"task": json.loads(body)["id"]})[0], 200)
        job = self.store.jobs()[0]
        self.assertEqual(job["status"], "awaiting_approval")
        self.assertEqual(self.request("/api/jobs/action", {"job": job["id"], "action": "approve"})[0], 200)

    def test_worker_lock_prevents_multiple_executors(self):
        lock = Lock(self.tmp.name)
        try:
            with self.assertRaises(OSError):
                Lock(self.tmp.name)
        finally:
            lock.close()

    def test_operator_cannot_create_unattended_commands_or_approve(self):
        import authorization
        profile = self.store.save_profile({"name": "Fixture", "host": "192.0.2.10", "user": "ops"})
        issued = authorization.issue(self.store, "Fixture operator", "operator")
        headers = {"Authorization": "Bearer " + issued["token"]}
        code, body, _ = self.request("/api/tasks", {"name": "Fixture", "profile": profile, "command": "true", "policy": "automatic"}, headers)
        self.assertEqual(code, 200)
        self.assertEqual(self.store.tasks()[0]["policy"], "confirm")
        self.store.enqueue(json.loads(body)["id"])
        job = self.store.jobs()[0]
        self.assertEqual(self.request("/api/jobs/action", {"job": job["id"], "action": "approve"}, headers)[0], 403)
        self.assertEqual(self.request("/api/settings", {"policy": "automatic"}, headers)[0], 403)

    def test_revoked_viewer_loses_access_and_foreign_workspace_token_is_rejected(self):
        import authorization
        issued = authorization.issue(self.store, "Fixture viewer", "viewer")
        headers = {"Authorization": "Bearer " + issued["token"]}
        profile = self.store.save_profile({"name": "Fixture", "host": "192.0.2.10", "user": "ops", "identity": ""})
        task = self.store.save_task({"name": "Sensitive command fixture", "profile": profile, "command": "printf secret-marker"})
        self.store.enqueue(task)
        self.assertEqual(self.request(headers=headers)[0], 200)
        state = json.loads(self.request(headers=headers)[1])
        self.assertEqual(state["jobs"][0]["command"], "")
        self.assertEqual(state["tasks"][0]["command"], "")
        self.assertEqual(state["members"], [])
        self.assertEqual(self.request("/api/profiles", {}, headers)[0], 403)
        authorization.revoke(self.store, issued["id"])
        self.assertEqual(self.request(headers=headers)[0], 403)
        separate = Store(str(Path(self.tmp.name) / "another-workspace"))
        foreign = authorization.issue(separate, "Separate workspace", "viewer")
        self.assertEqual(self.request(headers={"Authorization": "Bearer " + foreign["token"]})[0], 403)

    def test_session_listing_and_close_require_an_operator(self):
        import authorization
        issued = authorization.issue(self.store, "Fixture operator", "operator")
        headers = {"Authorization": "Bearer " + issued["token"]}
        profile = self.store.save_profile({"name": "Fixture", "host": "192.0.2.10", "user": "ops"})
        session = self.store.start_session(profile, 12345)
        self.assertEqual(self.request(headers=headers)[0], 200)
        with patch.object(self.terminals, "close") as close:
            self.assertEqual(self.request("/api/sessions/close", {"session": session}, headers)[0], 200)
            close.assert_called_once_with(session)
        viewer = authorization.issue(self.store, "Fixture viewer", "viewer")
        self.assertEqual(self.request("/api/sessions/close", {"session": session}, {"Authorization": "Bearer " + viewer["token"]})[0], 403)

    def test_detached_worker_survives_launcher_exit_and_is_reused(self):
        directory = Path(self.tmp.name) / "detached"
        source = "import sys;sys.path.insert(0,sys.argv[1]);from launcher import launch;launch(sys.argv[2],open_browser=False)"
        result = subprocess.run([sys.executable, "-c", source, str(Path(__file__).parent), str(directory)], capture_output=True, timeout=25)
        self.assertEqual(result.returncode, 0, result.stderr)
        descriptor = directory / "console.json"
        first = ready(descriptor)
        self.assertIsNotNone(first)
        try:
            second = launch(directory, open_browser=False)
            self.assertEqual(first["pid"], second["pid"])
            self.assertEqual(first["port"], second["port"])
        finally:
            if os.name == "nt":
                subprocess.run(["taskkill", "/PID", str(first["pid"]), "/T", "/F"], capture_output=True, timeout=5)
            else:
                import signal
                os.kill(first["pid"], signal.SIGTERM)
            deadline = time.monotonic() + 5
            while ready(descriptor) and time.monotonic() < deadline:
                time.sleep(.1)


if __name__ == "__main__":
    unittest.main()
