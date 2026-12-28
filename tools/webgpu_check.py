"""Lets the WebGPU of a browser read WGSL, like the page of a user does.

    python3 tools/webgpu_check.py <file.wgsl> ...

naga lacks parts of WGSL that browsers have, such as pointers to buffers as parameters of functions.
The browser is Chromium or Chrome: the one that the variable `CHROMIUM` names, one on the path, one that Playwright has put here, or the installed one.
It runs without a window and with an empty profile of its own, and gets its page from a server that only this machine reaches.
The exit code is 1 when the browser refuses a file, and 3 when nothing here can judge one.
"""

import http.server
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading

NAMES = ("chromium", "chromium-browser", "google-chrome", "google-chrome-stable")
FOLDERS = (
    ("~/Library/Caches/ms-playwright", "chromium_headless_shell-*/*/chrome-headless-shell"),
    ("~/.cache/ms-playwright", "chromium_headless_shell-*/*/chrome-headless-shell"),
    ("/Applications", "Google Chrome.app/Contents/MacOS/Google Chrome"),
)
# The first run of a browser takes longest.
SECONDS = 60
# A device has only what the page asks for, so this asks for everything.
PAGE = """<!DOCTYPE html><script>
(async () => {
  const answer = {files: []};
  try {
    const adapter = await navigator.gpu.requestAdapter();
    const device = await adapter.requestDevice({requiredFeatures: [...adapter.features]});
    for (const code of await (await fetch('/files')).json()) {
      const info = await device.createShaderModule({code}).getCompilationInfo();
      answer.files.push(info.messages.map(m => [m.type, m.lineNum, m.linePos, m.message]));
    }
  } catch (e) { answer.failed = String(e); }
  await fetch('/answer', {method: 'POST', body: JSON.stringify(answer)});
})();
</script>"""


def browser():
    """The browser to ask, or nothing."""
    if named := os.environ.get("CHROMIUM"):
        return named
    if found := next(filter(None, map(shutil.which, NAMES)), None):
        return found
    for folder, pattern in FOLDERS:
        if found := sorted(pathlib.Path(folder).expanduser().glob(pattern)):
            return str(found[-1])
    return None


def messages(texts):
    """What the browser says about each of the texts, as lists of kind, line, column and message. Raises `RuntimeError` when it says nothing."""
    answer, ready = {}, threading.Event()

    class Handler(http.server.BaseHTTPRequestHandler):
        def give(self, body, kind):
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            if self.path == "/files":
                self.give(json.dumps(texts).encode(), "application/json")
            else:
                self.give(PAGE.encode(), "text/html")

        def do_POST(self):
            answer.update(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
            self.give(b"", "text/plain")
            ready.set()

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    profile = tempfile.mkdtemp(prefix="slag-webgpu-")
    command = [
        browser(),
        "--headless",
        "--no-first-run",
        "--disable-background-networking",
        "--disable-sync",
        "--use-mock-keychain",
        # Without this, a browser without a window computes everything on the processor and lacks numbers with 16 bits.
        "--enable-gpu",
        "--enable-unsafe-webgpu",
        f"--user-data-dir={profile}",
        f"http://127.0.0.1:{server.server_port}/",
    ]
    try:
        process = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        ready.wait(SECONDS)
        process.terminate()
        try:
            process.wait(SECONDS)
        except subprocess.TimeoutExpired:
            process.kill()
    except OSError as e:
        answer["failed"] = str(e)
    finally:
        server.shutdown()
        # A part of the browser may still be writing there.
        shutil.rmtree(profile, ignore_errors=True)
    if not answer or "failed" in answer:
        raise RuntimeError(answer.get("failed", "the browser does not answer"))
    return answer["files"]


def main():
    files = sys.argv[1:]
    if not files:
        sys.exit(__doc__)
    if not browser():
        print("no browser with WebGPU here")
        sys.exit(3)
    try:
        found = messages([pathlib.Path(f).read_text() for f in files])
    except RuntimeError as e:
        print(f"the browser has no WebGPU: {e}")
        sys.exit(3)
    for file, said in zip(files, found):
        for kind, line, column, text in said:
            print(f"{file}:{line}:{column}: {kind}: {text}")
    sys.exit(any(kind == "error" for said in found for kind, *_ in said))


if __name__ == "__main__":
    main()
