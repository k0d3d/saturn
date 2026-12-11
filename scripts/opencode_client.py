"""Owned, journalled, tool-denied OpenCode sessions; no untracked runs."""
import json
import os
import signal
import subprocess
import tempfile
import time
import uuid


class Cancelled(RuntimeError):
    pass


def command(args, timeout=30, cancel=None, cwd=None):
    # Files avoid pipe deadlocks and keep the prompt off the process command line.
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        process = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=out, stderr=err,
                                   start_new_session=True, cwd=cwd)
        deadline = time.monotonic() + timeout
        try:
            while process.poll() is None:
                if cancel and cancel():
                    raise Cancelled("Paused")
                if time.monotonic() >= deadline:
                    raise TimeoutError("Operation timed out")
                time.sleep(0.1)
            out.seek(0)
            err.seek(0)
            text = out.read(16_000_001)
            if len(text) > 16_000_000:
                raise ValueError("Response exceeds size limit")
            if process.returncode:
                raise RuntimeError(err.read(2000).decode(errors="replace") or text.decode(errors="replace")[:1000])
            return text.decode()
        finally:
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGTERM)
                try:
                    process.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGKILL)
                    process.wait()


def api(method, path, data=None, timeout=30, cancel=None):
    args = ["opencode", "api", method, path]
    if data is not None:
        args += ["--data", json.dumps(data)]
    raw = command(args, timeout, cancel)
    value = json.loads(raw) if raw.strip() else {}
    if isinstance(value, dict) and ("error" in value or value.get("_tag", "").endswith("Error")):
        raise RuntimeError(str(value)[:1000])
    return value


class Client:
    def __init__(self, store, transport=api):
        self.store = store
        self.transport = transport

    def cleanup(self, sid):
        try:
            self.transport("post", "/api/session/" + sid + "/interrupt", timeout=15)
            self.transport("delete", "/api/session/" + sid, timeout=15)
        except Exception as exc:
            # A create may never have reached the server, or deletion may have
            # succeeded before the response was lost. 404 is already clean.
            if "SessionNotFound" not in str(exc):
                return False
        self.store.forget_session(sid)
        return True

    def recover(self):
        for sid in self.store.sessions():
            self.cleanup(sid)
        if self.store.sessions():
            raise RuntimeError("OpenCode cleanup pending. Restore its connection and resume; no new session was started.")

    def generate(self, prompt, model, cancel=None, timeout=180):
        self.recover()
        sid = "ses_saturncoach" + uuid.uuid4().hex
        self.store.track_session(sid)  # committed BEFORE the remote create
        provider, name = model.split("/", 1)
        name, _, variant = name.partition("#")
        ref = {"providerID": provider, "id": name}
        if variant:
            ref["variant"] = variant
        location = self.store.directory / "coach" / "runtime"
        location.mkdir(parents=True, exist_ok=True, mode=0o700)
        try:
            self.transport("post", "/api/session", {
                "id": sid, "title": "Saturn Coach · temporary", "model": ref,
                "location": {"directory": str(location.resolve())},
                "permissions": [{"action": "*", "resource": "*", "effect": "deny"}],
                "metadata": {"owner": "saturn-coach"}}, cancel=cancel)
            self.transport("patch", "/api/session/" + sid, {"archived": True}, cancel=cancel)
            self.transport("post", "/api/session/" + sid + "/prompt", {"text": prompt}, cancel=cancel)
            self.transport("post", "/api/experimental/session/" + sid + "/wait",
                           timeout=timeout, cancel=cancel)
            reply = self.transport("get", "/api/session/" + sid + "/message?type=assistant&order=desc&limit=20",
                                   cancel=cancel)
            messages = reply.get("data", [])
            if not messages or messages[0].get("error"):
                raise RuntimeError(str(messages[0].get("error")) if messages else "Model returned no answer")
            text = "".join(c.get("text", "") for c in messages[0].get("content", []) if c.get("type") == "text")
            text = text.strip()
            if text.startswith("```"):
                text = text.split("\n", 1)[1].rsplit("```", 1)[0]
            return json.loads(text)
        finally:
            # Failure is durable and visible; recovery blocks further sessions.
            self.cleanup(sid)
