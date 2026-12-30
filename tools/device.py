#!/usr/bin/env python3
"""Checks that slag gives the same results on other machines as on this one.

    python3 tools/device.py record BUNDLE -- COMMAND ...
        Runs a command that calls `slagc` through the variable SLAGC, and keeps what each call read and wrote.
    python3 tools/device.py run BUNDLE ... --on desktop | node | ios-simulator
        Repeats all of it there.
    python3 tools/device.py serve BUNDLE ...
        Shows an address at which a phone or another computer in the same network can repeat it in its browser.
"""

import argparse
import contextlib
import functools
import http.server
import json
import os
import pathlib
import re
import shutil
import socket
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
WEB = ROOT / "crates/slag-device/web"
SIMULATOR = "aarch64-apple-ios-sim"
WASM = "wasm32-unknown-unknown"


def output(*command):
    return subprocess.run([str(c) for c in command], check=True, text=True, stdout=subprocess.PIPE, cwd=ROOT).stdout


def build(profile="release", target=None, library=False):
    """The folder with what cargo makes."""
    command = ["cargo", "rustc" if library else "build", "-q", "-p", "slag-device", "--profile", profile]
    command += ["--lib", "--crate-type", "cdylib"] if library else ["--bins"]
    command += ["--target", target] if target else []
    environment = dict(os.environ)
    if target == SIMULATOR:
        # The linker takes the SDK of macOS if nobody says otherwise.
        environment["SDKROOT"] = output("xcrun", "--sdk", "iphonesimulator", "--show-sdk-path").strip()
    subprocess.run(command, check=True, cwd=ROOT, env=environment)
    metadata = output("cargo", "metadata", "--format-version", "1", "--no-deps")
    folder = pathlib.Path(json.loads(metadata)["target_directory"])
    return folder / (target or "") / profile


def record(bundle, command):
    folder = build()
    with tempfile.TemporaryDirectory() as cases:
        environment = dict(os.environ, SLAGC=str(folder / "slagc-record"), SLAG_RECORD=cases)
        code = subprocess.run(command, env=environment).returncode
        subprocess.run([folder / "slag-device", "pack", cases, bundle], check=True)
    return code


def on_desktop(bundles):
    program = build() / "slag-device"
    return [subprocess.Popen([program, "run", b]) for b in bundles]


def on_node(bundles):
    module = build("embed", WASM, library=True) / "slag_device.wasm"
    return [subprocess.Popen(["node", WEB / "run.mjs", module, b]) for b in bundles]


@contextlib.contextmanager
def simulator():
    """What starts a program in the simulator of iOS, or nothing if Xcode has none."""
    devices = json.loads(output("xcrun", "simctl", "list", "devices", "available", "--json"))["devices"]
    devices = [d for runtime, ds in devices.items() if ".iOS-" in runtime for d in ds]
    if not devices:
        yield None
        return
    running = next((d for d in devices if d["state"] == "Booted"), None)
    device = running or devices[0]
    if not running:
        subprocess.run(["xcrun", "simctl", "bootstatus", device["udid"], "-b"], check=True, stdout=subprocess.DEVNULL)
    print(f"on {device['name']}", flush=True)
    try:
        yield ["xcrun", "simctl", "spawn", device["udid"]]
    finally:
        # One that somebody else uses stays.
        if not running:
            subprocess.run(["xcrun", "simctl", "shutdown", device["udid"]], check=True)


def on_simulator(bundles):
    program = build("release", SIMULATOR) / "slag-device"
    with simulator() as start:
        if not start:
            sys.exit("Xcode has no simulator for iOS")
        started = [subprocess.Popen([*start, program, "run", b]) for b in bundles]
        for s in started:
            s.wait()
    return started


PLACES = {"desktop": on_desktop, "node": on_node, "ios-simulator": on_simulator}


class Page(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".js": "text/javascript", ".wasm": "application/wasm"}

    def do_POST(self):
        size = min(int(self.headers.get("Content-Length", 0)), 1 << 20)
        text = self.rfile.read(size).decode(errors="replace")
        # The text comes from the network, so nothing in it may control the terminal.
        print(re.sub(r"[^\n\x20-\x7e]", "?", text), flush=True)
        self.send_response(204)
        self.end_headers()

    def log_message(self, *_):
        pass


def serve(bundles, port):
    module = build("embed", WASM, library=True) / "slag_device.wasm"
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        for name in ["index.html", "device.js"]:
            shutil.copy(WEB / name, folder)
        shutil.copy(module, folder)
        program = build() / "slag-device"
        subprocess.run([program, "join", folder / "cases.bundle", *bundles], check=True)
        server = http.server.ThreadingHTTPServer(("", port), functools.partial(Page, directory=folder))
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            # Nothing is sent. It only finds out which of the addresses of this machine is used for the network.
            s.connect(("192.0.2.1", 9))
            address = s.getsockname()[0]
        print(f"open http://{address}:{server.server_port}/ on the device, and stop with Ctrl-C", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


def main():
    arguments = sys.argv[1:]
    command = []
    if "--" in arguments:
        at = arguments.index("--")
        arguments, command = arguments[:at], arguments[at + 1 :]
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("action", choices=["record", "run", "serve"])
    parser.add_argument("bundles", nargs="+", type=pathlib.Path)
    parser.add_argument("--on", choices=list(PLACES), action="append")
    parser.add_argument("--port", type=int, default=8000)
    options = parser.parse_args(arguments)
    bundles = [b.resolve() for b in options.bundles]
    if options.action == "record":
        if not command or len(bundles) != 1:
            parser.error("record needs one bundle, and a command after --")
        sys.exit(record(bundles[0], command))
    if options.action == "serve":
        return serve(bundles, options.port)
    failed = False
    for place in options.on or ["desktop"]:
        print(f"== {place}", flush=True)
        failed |= any(p.wait() != 0 for p in PLACES[place](bundles))
    sys.exit(failed)


if __name__ == "__main__":
    main()
