"""Runs the workspace's tests, each in its own process and many at once, optimized but with debug assertions.

usage: python3 tools/run_tests.py [--jobs N]

`cargo test` runs one test target at a time, and some targets hold a lock so that their searches run one after
another, since a search's trial settings are process-wide. A test in a process of its own needs no lock, so every
test can run beside every other. The tests are built in the `checked` profile (Cargo.toml), which optimizes as
`release` does and keeps the debug assertions and overflow checks. Prints the output of each test that fails, and
exits non-zero if any does.
"""

import json
import os
import pathlib
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parent.parent
BUILD = [
    "cargo",
    "test",
    "--workspace",
    "--profile",
    "checked",
    "--no-run",
    "--message-format=json-render-diagnostics",
]


def test_targets():
    """Builds the tests and returns each test executable with its package's folder, where cargo runs it."""
    built = subprocess.run(BUILD, cwd=ROOT, stdout=subprocess.PIPE, text=True, check=False)
    if built.returncode != 0:
        sys.exit(built.returncode)
    targets = []
    for line in built.stdout.splitlines():
        message = json.loads(line)
        is_test = message.get("reason") == "compiler-artifact" and message["profile"]["test"]
        if is_test and message.get("executable"):
            targets.append((message["executable"], os.path.dirname(message["manifest_path"])))
    return targets


def tests_of(target):
    executable, folder = target
    listing = [executable, "--list", "--format", "terse"]
    listed = subprocess.run(listing, cwd=folder, capture_output=True, text=True, check=True)
    names = [line.removesuffix(": test") for line in listed.stdout.splitlines() if line.endswith(": test")]
    return [(executable, folder, name) for name in names]


def run(test):
    executable, folder, name = test
    command = [executable, "--exact", name, "--quiet"]
    ran = subprocess.run(command, cwd=folder, capture_output=True, text=True, check=False)
    return f"{pathlib.Path(executable).name} {name}", ran.returncode, ran.stdout + ran.stderr


def main():
    args = sys.argv[1:]
    jobs = int(args[args.index("--jobs") + 1]) if "--jobs" in args else os.cpu_count()
    start = time.monotonic()
    tests = [test for target in test_targets() for test in tests_of(target)]
    with ThreadPoolExecutor(jobs) as pool:
        failed = [(name, output) for name, code, output in pool.map(run, tests) if code != 0]
    for name, output in failed:
        print(f"---- {name} ----\n{output}")
    took = time.monotonic() - start
    print(f"{len(tests) - len(failed)} of {len(tests)} tests passed in {took:.0f} s")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
