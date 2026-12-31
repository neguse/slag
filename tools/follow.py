#!/usr/bin/env python3
"""Checks what only this machine can judge, each time `master` has moved on GitHub.

    python3 tools/follow.py <log> [--once]

GitHub checks a commit before it goes to `master`, but it cannot judge the steps `cost` and `gpu`, as docs/conformance.md explains.
They run here afterwards, so that no change waits for this machine.
Only one commit is checked at a time, and `master` may move by several meanwhile.
When a step fails, the mistake is in one of the commits since the last one for which it was `ok`.

The log gets one line for each step: when it ended, the commit, the step, `ok` or `FAILED`, and how many seconds it took.
What a failed step has written lies beside the log.
The commit lies in a folder of its own, `target/follow`, so that changes in the working tree do not get into the check.
"""

import argparse
import pathlib
import shutil
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
TREE = ROOT / "target" / "follow"
STEPS = ("gpu", "cost")
# Nothing else changes what the compiler writes or how fast it is.
COMPILER = ("crates", "Cargo.toml", ":!crates/*/tests/*")


def git(*words, at=ROOT):
    return subprocess.run(["git", *words], cwd=at, capture_output=True, text=True, check=True).stdout.strip()


def newest():
    git("fetch", "-q", "origin", "master")
    return git("rev-parse", "FETCH_HEAD")


def last_lines(log):
    """For each step, where its last line stands in the log, and the commit that this line names."""
    found = dict.fromkeys(STEPS, (-1, None))
    for at, line in enumerate(log.read_text().splitlines() if log.exists() else []):
        _, commit, step, *_ = line.split("\t")
        found[step] = (at, commit)
    return found


def is_same_compiler(old, new):
    words = ["git", "diff", "--quiet", old, new, "--", *COMPILER]
    return subprocess.run(words, cwd=ROOT, capture_output=True).returncode == 0


def check(commit, step, log):
    if not TREE.exists():
        git("worktree", "add", "-q", "--detach", str(TREE), commit)
    git("checkout", "-q", "--detach", commit, at=TREE)
    start = time.monotonic()
    done = subprocess.run([sys.executable, "tools/check.py", step], cwd=TREE, capture_output=True, text=True, errors="replace")
    is_good = done.returncode == 0
    took = round(time.monotonic() - start)
    if not is_good:
        log.with_name(f"{log.stem}-{commit[:8]}-{step}.txt").write_text(done.stdout + done.stderr)
    line = "\t".join([time.strftime("%Y-%m-%d %H:%M:%S"), commit, step, "ok" if is_good else "FAILED", f"{took} s"])
    with log.open("a") as file:
        file.write(line + "\n")
    print(line, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("log", type=pathlib.Path, help="the file that gets the results")
    parser.add_argument("--once", action="store_true", help="stop when the newest commit is checked")
    options = parser.parse_args()
    if not shutil.which("cargo"):
        sys.exit("cargo is not on the path")
    log = options.log.resolve()
    while True:
        try:
            head = newest()
        except subprocess.CalledProcessError as mistake:
            # The network comes back, and nobody looks at this program all the time.
            print(f"cannot ask for the newest commit: {mistake.stderr.strip()}", file=sys.stderr, flush=True)
            time.sleep(60)
            continue
        last = last_lines(log)
        due = [step for step, (_, commit) in last.items() if not commit or not is_same_compiler(commit, head)]
        if due:
            # The step that has waited longer comes first, because `master` can move again before the other one starts.
            check(head, min(due, key=lambda step: last[step][0]), log)
        elif options.once:
            return
        else:
            time.sleep(30)


if __name__ == "__main__":
    main()
