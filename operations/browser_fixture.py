"""Synthetic loopback browser fixture. Never executes SSH or sends webhooks."""
from pathlib import Path
import tempfile
import os
from http.server import HTTPServer

from engine import Store
from runner import handler


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="itgla-ops-browser-") as directory:
        store = Store(directory)
        profile = store.save_profile({"name": "Fixture server", "host": "192.0.2.10", "user": "fixture", "business": "Settings"})
        store.save_task({"name": "Fixture deploy", "profile": profile, "command": "printf 'synthetic browser fixture'"})
        port = int(os.environ.get("ITGLA_OPS_FIXTURE_PORT", "4178"))
        server = HTTPServer(("127.0.0.1", port), handler(store, "browser-fixture-token-only", [port]))
        try:
            server.serve_forever()
        finally:
            server.server_close()
