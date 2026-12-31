"""Start/reuse a detached local worker, verify readiness, then open its console."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import webbrowser


def ready(path):
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        port, token = data["port"], data["token"]
        if not isinstance(port, int) or not 1 <= port <= 65535 or not isinstance(token, str) or len(token) < 32:
            return None
        request = urllib.request.Request(f"http://127.0.0.1:{port}/api/health", headers={"Authorization": "Bearer " + token})
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request, timeout=1) as response:
            if json.load(response).get("schema") == 1:
                return data
    except (ValueError, KeyError, OSError):
        return None


def launch(directory, language="en", host="", port=22, open_browser=True):
    directory = Path(directory).resolve()
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    descriptor = directory / "console.json"
    data = ready(descriptor)
    if not data:
        kwargs = {"creationflags": subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.CREATE_NO_WINDOW} if os.name == "nt" else {"start_new_session": True}
        subprocess.Popen([sys.executable, str(Path(__file__).with_name("runner.py")), "--directory", str(directory)],
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, close_fds=True, **kwargs)
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            data = ready(descriptor)
            if data:
                break
            time.sleep(0.1)
    if not data:
        raise RuntimeError("Operations worker did not become ready")
    query = urllib.parse.urlencode({"lang": language if language in {"en", "de", "fr"} else "en", "host": host, "port": port})
    url = f"http://127.0.0.1:{data['port']}/?{query}#token={data['token']}"
    if open_browser:
        webbrowser.open(url)
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--directory", required=True)
    parser.add_argument("--language", default="en")
    parser.add_argument("--host", default="")
    parser.add_argument("--port", type=int, default=22)
    args = parser.parse_args()
    launch(args.directory, args.language, args.host, args.port)
