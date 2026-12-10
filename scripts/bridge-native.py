"""Exercise the native bridge with real Servo documents in a Wayland session."""
import argparse
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import hashlib
import json
import os
from pathlib import Path
from queue import Empty, Queue
import secrets
import subprocess
import sys
import tempfile
from threading import Thread
from urllib.parse import urlsplit
from time import monotonic


COMMON = """
const report = values => fetch('/result', {method:'POST', body:JSON.stringify(values)});
const send = (action, request) =>
    window.weberHostCall(JSON.stringify({action, capability, request}));
const native = request => JSON.parse(send('native', request));
const backend = request => JSON.parse(send('backend', request));
const info = {op:'system.info'};
"""

TRUSTED = """
(async () => {
    const blocked = new Map();
    const receive = new Promise(resolve => addEventListener('message', event => {
        for (const [frame, server] of frames) {
            if (event.source === frame.contentWindow && event.origin === server) {
                blocked.set(frame.id, event.data);
            }
        }
        if (blocked.size === 2) resolve(Object.fromEntries(blocked));
    }));
    const frames = [['same', location.origin], ['other', other]].map(([id, host]) => {
        const frame = document.createElement('iframe');
        frame.id = id;
        frame.src = host + '/frame';
        document.body.append(frame);
        return [frame, host];
    });
    const allowed = native(info)?.ok === true;
    const childResults = await receive;
    const firstEvent = new Promise(resolve =>
        addEventListener('weber:backend-events', event => resolve(event.detail[0]), {once:true}));
    const watch = backend({op:'subscribe', method:'watch'});
    const event = watch?.ok && await firstEvent;
    const held = backend({op:'call', method:'hold'});
    const pending = native({op:'storage.start', action:'paths'});
    await report({stage:'trusted', allowed, childResults,
        backendEvent:event?.id === watch?.id && event?.value === 'ready',
        pending:pending?.ok === true && held?.ok === true});
    if (pending?.ok && held?.ok) location.href = '/next?' +
        new URLSearchParams({id:pending.result.id, backend:held.id});
})().catch(error => report({stage:'error', error:String(error)}));
"""

REPLACED = """
(async () => {
    const params = new URL(location.href).searchParams;
    let lateEvents = 0;
    addEventListener('weber:backend-events', () => lateEvents++);
    const stale = native({op:'storage.poll', requestId:Number(params.get('id'))});
    const staleBackend = backend({op:'poll', id:Number(params.get('backend'))});
    const pending = native({op:'storage.start', action:'paths'});
    const echo = backend({op:'call', method:'echo'});
    history.replaceState({}, '', '#same-document');
    let fresh, echoed;
    for (let attempt = 0; pending?.ok && echo?.ok && attempt < 100; attempt++) {
        if (!fresh || fresh.result?.pending) fresh = native({op:'storage.poll', requestId:pending.result.id});
        if (!echoed || echoed.pending) echoed = backend({op:'poll', id:echo.id});
        if (fresh?.result?.pending === false && echoed?.result === 'echo') break;
        await new Promise(resolve => setTimeout(resolve, 10));
    }
    await report({stage:'replacement', stale:stale?.ok === false &&
        stale.error.message === 'Unknown storage request',
        staleBackend:staleBackend?.ok === false && staleBackend.error.message === 'Unknown backend request',
        lateEvents, sameDocument:fresh?.ok === true && fresh.result.pending === false &&
        echoed?.result === 'echo'});
    location.href = other + '/remote';
})().catch(error => report({stage:'error', error:String(error)}));
"""

FRAME = """
const direct = send('native', info) === null && send('backend', {op:'info'}) === null;
let parentBlocked;
try {
    parentBlocked = typeof parent.weberHostCall !== 'function' ||
        parent.weberHostCall(JSON.stringify({action:'native', capability, request:info})) === null;
} catch (error) {
    parentBlocked = error.name === 'SecurityError';
}
parent.postMessage(direct && parentBlocked, '*');
"""

REMOTE = """
report({stage:'remote', blocked:send('native', info) === null &&
    send('backend', {op:'info'}) === null});
"""


def page(script, capability, other):
    config = f"const capability = {json.dumps(capability)}, other = {json.dumps(other)};"
    return f"<!doctype html><body><script>{config}{COMMON}{script}</script>".encode()


def prepare_backend(work):
    source = work / "backend.py"
    source.write_text("""
import json
import sys

def send(value):
    print(json.dumps(value), flush=True)

send({"protocol": 1, "ready": True, "runtime": "bridge-test"})
watch = None
for line in sys.stdin:
    request = json.loads(line)
    identifier = request["id"]
    if request.get("method") == "watch":
        watch = identifier
        send({"id": identifier, "kind": "event", "value": "ready"})
    elif request.get("method") == "echo":
        send({"id": identifier, "ok": True, "result": "echo"})
    elif request["op"] == "cancel":
        if identifier == watch:
            send({"id": identifier, "kind": "event", "value": "late"})
        else:
            send({"id": identifier, "ok": True, "result": "late"})
""")
    binary = work / "backend"
    launcher = f"""#include <unistd.h>
int main(void) {{
    execl({json.dumps(sys.executable)}, "python3", "backend.py", (char*)0);
    return 1;
}}
"""
    subprocess.run(["cc", "-x", "c", "-", "-o", binary], input=launcher, text=True, check=True)
    return binary


def run(host, work):
    results = Queue()
    capability = secrets.token_hex(32)
    pages = {"/": TRUSTED, "/frame": FRAME, "/next": REPLACED, "/remote": REMOTE}

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            script = pages.get(urlsplit(self.path).path)
            if script is None:
                self.send_error(404)
                return
            body = page(script, capability, alternate_url)
            self.send_response(200)
            self.send_header("Content-Type", "text/html;charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):
            results.put(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
            self.send_response(204)
            self.end_headers()

        def log_message(self, *_):
            pass

    with ExitStack() as stack:
        primary, alternate = [
            stack.enter_context(ThreadingHTTPServer(("127.0.0.1", 0), Handler)) for _ in range(2)
        ]
        alternate_url = f"http://127.0.0.1:{alternate.server_port}"
        for server in (primary, alternate):
            worker = Thread(target=server.serve_forever, daemon=True)
            worker.start()
            stack.callback(worker.join)
            stack.callback(server.shutdown)
        env = {key: value for key, value in os.environ.items() if not key.startswith("WEBER_")}
        binary = prepare_backend(work)
        env.update(
            WEBER_NATIVE_CAPABILITY=capability,
            WEBER_APP_ID="dev.weber.bridge-test",
            WEBER_BACKEND_EXECUTABLE=str(binary),
            WEBER_BACKEND_SHA256=hashlib.sha256(binary.read_bytes()).hexdigest(),
            WEBER_BACKEND_CAPABILITY=capability,
        )
        for kind in ("CONFIG", "CACHE", "DATA"):
            env[f"XDG_{kind}_HOME"] = str(work / kind.lower())
        with (work / "wayland.log").open("w") as log, subprocess.Popen(
            [str(host), f"http://127.0.0.1:{primary.server_port}/"], env=env, cwd=work, stdout=log, stderr=log
        ) as app:
            try:
                expected = [
                    {"stage": "trusted", "allowed": True, "childResults": {"same": True, "other": True},
                     "pending": True, "backendEvent": True},
                    {"stage": "replacement", "stale": True, "staleBackend": True,
                     "lateEvents": 0, "sameDocument": True},
                    {"stage": "remote", "blocked": True},
                ]
                deadline = monotonic() + 30
                for want in expected:
                    try:
                        actual = results.get(timeout=max(0, deadline - monotonic()))
                    except Empty:
                        raise AssertionError(f"Missing {want['stage']}; see {work / 'wayland.log'}") from None
                    assert actual == want, (actual, want)
                    print(json.dumps(actual), flush=True)
            finally:
                app.terminate()
                try:
                    app.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    app.kill()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="weber-bridge-") as path:
        work = Path(path)
        try:
            run(args.host.resolve(strict=True), work)
        except Exception:
            try:
                print((work / "wayland.log").read_text()[-5000:], flush=True)
            except OSError:
                pass
            raise
