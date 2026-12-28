"""Lets the WebGPU of a browser read WGSL, like the page of a user does.

    python3 tools/webgpu_check.py <file.wgsl> ...

naga does not know all of WGSL, and accepts some shaders that browsers refuse.
The browser is Chromium or Chrome: the one that the variable `CHROMIUM` names, one on the path, or the newest of those that Playwright has put here and the installed one.
It runs without a window and with an empty profile of its own, and gets its page from a server that only this machine reaches.
The exit code is 1 when the browser refuses a file, and 3 when nothing here can judge one.
"""

import atexit
import functools
import http.server
import itertools
import json
import os
import pathlib
import queue
import re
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
  const send = answer => fetch('/answer', {method: 'POST', body: JSON.stringify(answer)});
  try {
    const adapter = await navigator.gpu.requestAdapter();
    const device = await adapter.requestDevice({requiredFeatures: [...adapter.features]});
    for (;;) {
      const job = await (await fetch('/job')).json();
      const files = [];
      for (const code of job.texts) {
        const info = await device.createShaderModule({code}).getCompilationInfo();
        files.push(info.messages.map(m => [m.type, m.lineNum, m.linePos, m.message]));
      }
      await send({job: job.number, files});
    }
  } catch (e) { await send({failed: String(e)}); }
})();
</script>"""


def version(program):
    """The numbers that a browser says about itself."""
    try:
        said = subprocess.run([program, "--version"], capture_output=True, text=True, timeout=SECONDS).stdout
    except (OSError, subprocess.TimeoutExpired):
        return []
    return [int(n) for n in re.findall(r"\d+", said)]


@functools.cache
def browser():
    """The browser to ask, or nothing."""
    if named := os.environ.get("CHROMIUM"):
        return shutil.which(named)
    if found := next(filter(None, map(shutil.which, NAMES)), None):
        return found
    # The language grows, and only a new browser knows all of it.
    found = [str(f) for folder, pattern in FOLDERS for f in pathlib.Path(folder).expanduser().glob(pattern)]
    return max(found, key=version, default=None)


class Reader:
    """A browser that reads texts until this program ends. Starting one takes much longer than reading."""

    def __init__(self):
        self.jobs, self.open, self.numbers = queue.Queue(), {}, itertools.count()
        self.failed = None
        reader = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def give(self, body, kind):
                self.send_response(200)
                self.send_header("Content-Type", kind)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self):
                if self.path == "/job":
                    self.give(json.dumps(reader.jobs.get()).encode(), "application/json")
                else:
                    self.give(PAGE.encode(), "text/html")

            def do_POST(self):
                reader.take(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
                self.give(b"", "text/plain")

            def log_message(self, *_):
                pass

        class Server(http.server.ThreadingHTTPServer):
            def handle_error(self, *_):
                """A browser that is stopped leaves its last question open, and that is no error."""

        self.server = Server(("127.0.0.1", 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.profile = tempfile.mkdtemp(prefix="slag-webgpu-")
        command = [
            browser(),
            "--headless",
            "--no-first-run",
            "--disable-background-networking",
            "--disable-sync",
            "--use-mock-keychain",
            # Without this, a browser without a window computes everything on the processor and lacks numbers with 16 bits.
            # What only `--enable-unsafe-webgpu` gives is not there for the page of a user.
            "--enable-gpu",
            f"--user-data-dir={self.profile}",
            f"http://127.0.0.1:{self.server.server_port}/",
        ]
        self.process = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        atexit.register(self.close)

    def take(self, answer):
        if "failed" in answer:
            self.failed = answer["failed"]
            for waiting in list(self.open.values()):
                waiting.put(None)
        else:
            self.open[answer["job"]].put(answer["files"])

    def read(self, texts):
        number, answer = next(self.numbers), queue.Queue()
        self.open[number] = answer
        self.jobs.put({"number": number, "texts": texts})
        try:
            files = None if self.failed else answer.get(timeout=SECONDS)
        except queue.Empty:
            files, self.failed = None, "the browser does not answer"
        del self.open[number]
        if files is None:
            raise RuntimeError(self.failed)
        return files

    def close(self):
        self.process.terminate()
        try:
            self.process.wait(SECONDS)
        except subprocess.TimeoutExpired:
            self.process.kill()
        self.server.shutdown()
        # A part of the browser may still be writing there.
        shutil.rmtree(self.profile, ignore_errors=True)


@functools.cache
def reader():
    return Reader()


STARTING = threading.Lock()


def messages(texts):
    """What the browser says about each of the texts, as lists of kind, line, column and message. Raises `RuntimeError` when it says nothing."""
    with STARTING:
        if not browser():
            raise RuntimeError("there is no browser here")
        try:
            one = reader()
        except OSError as e:
            raise RuntimeError(str(e)) from e
    return one.read(texts)


def judge(files):
    """The exit code for some files, and all that the browser says about them."""
    try:
        found = messages([pathlib.Path(f).read_text() for f in files])
    except RuntimeError as e:
        return 3, f"the browser has no WebGPU: {e}\n"
    lines = [f"{f}:{line}:{at}: {kind}: {text}\n" for f, said in zip(files, found) for kind, line, at, text in said]
    is_refused = any(kind == "error" for said in found for kind, *_ in said)
    return int(is_refused), "".join(lines)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    code, said = judge(sys.argv[1:])
    print(said, end="")
    sys.exit(code)


if __name__ == "__main__":
    main()
