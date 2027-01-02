#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Measures the work and the memory of the terminal with busy windows, and holds its limits.

Run it on a screen that nobody sees:

    scripts/hidden_screen.sh python3 -I scripts/measure_work.py target/release/beonux-terminal

Each case opens windows of one process. In each window runs a program that behaves like an AI
agent (9,000 lines, then a box that it draws anew 12 times a second) or like a build (three lines
60 times a second), or it writes without an end. Work is the time on a processor as a share of one core. Memory is what the
process has for itself alone (Private_Dirty).
"""

import os
import subprocess
import sys
import tempfile
import time

AGENT = r"""
import sys, time
for i in range(9000):
    print(f"\x1b[3{i % 8}mline {i}\x1b[m of an answer, with some \x1b[1mbold\x1b[m words")
bar = "─" * 70
i = 0
while True:
    i += 1
    print(f"\x1b[?2026h\x1b[4A\r\x1b[J╭{bar}╮\n│ {'⠋⠙⠹⠸⠼⠴'[i % 6]} Thinking {i:<59}│\n│ >{' ' * 68}│\n╰{bar}╯\n\x1b[?2026l", end="", flush=True)
    time.sleep(0.08)
"""
BUILD = r"""
import time
i = 0
while True:
    for _ in range(3):
        i += 1
        print(f"\x1b[32m{i:6}\x1b[m \x1b[1msrc/file.rs\x1b[m: a line that a build writes")
    time.sleep(1 / 60)
"""
# Writes without an end: colours, other languages and lists of files, a third of a megabyte a second.
STREAM = r"""
import random, sys, time
i = 0
while True:
    i += 1
    print(f"\x1b[3{i % 8}m{i} 漢字かな \x1b[1mwörter 端末\x1b[m " + "x" * random.randrange(80))
    if i % 50 == 0:
        for k in range(400):
            print(f"\x1b[01;34mfile-{k:<14}\x1b[0m", end="\r\n" if k % 5 == 4 else "  ")
        sys.stdout.flush()
        time.sleep(0.05)
"""
# Titles, signs and how far it has come, without a pause: each of them is for the window.
TITLES = r"""
import sys
i = 0
while True:
    i += 1
    state = ("working", "waiting", "done", "failed")[i % 4]
    sys.stdout.write(f"\x1b]0;title {i}\x07\x1b]7501;state={state}:app=x\x1b\\\x1b]9;4;1;{i % 100}\x07")
    sys.stdout.flush()
"""
# Name, program, windows, most work in percent of one core, most memory in MB.
CASES = [
    ("one agent", AGENT, 1, 5.0, 20.0),
    ("eight agents", AGENT, 8, 5.0, 25.0),
    ("in one tab", AGENT, 8, 5.0, 20.0),
    ("64 in tabs", AGENT, 64, 5.0, 50.0),
    ("one build", BUILD, 1, 5.0, 20.0),
    ("eight builds", BUILD, 8, 5.0, 25.0),
    # So much text is an exception from the limit of the work, which is only shown. That of the
    # memory holds here too.
    ("eight streams", STREAM, 8, 100.0, 20.0),
    # No program in use does this. The limit sees to it that one that does stays bearable.
    ("one of titles", TITLES, 1, 20.0, 20.0),
]
# These have all their shells in one tab.
DIVIDED = ("in one tab", "eight streams")
# These have a tab for each shell, in one window.
TABBED = ("64 in tabs",)
# Opens seven more shells in the first tab, each on half of another one.
DIVISIONS = """shell-beside shell-below shell-beside shell-below
    go-left shell-below shell-beside shell-below"""
QUIET = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}


def used(process: int) -> float:
    """Seconds on a processor."""
    fields = open(f"/proc/{process}/stat").read().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def own_memory(process: int) -> float:
    """Megabytes that no other program shares, also those that a busy computer has put aside."""
    parts = {"Private_Dirty:", "SwapPss:"}
    lines = [line.split() for line in open(f"/proc/{process}/smaps_rollup")]
    found = [int(words[1]) for words in lines if words[0] in parts]
    if len(found) == len(parts):
        return sum(found) / 1024
    raise SystemExit("the kernel does not say how much memory is used")


def wait_for(sign: str, process: subprocess.Popen) -> None:
    """Until the program in the first window runs. Before that, another window could become the
    main process on a busy computer, and the first one would hand itself over and end."""
    for _ in range(400):
        if os.path.exists(sign):
            return
        if process.poll() is not None:
            break
        time.sleep(0.05)
    raise SystemExit("the first window did not open")


def act(action: str) -> None:
    """Does this in the first window. The desktop does so by the same way as the menu."""
    path = "/org/beonux/Terminal/window/1"
    call = ["gdbus", "call", "--session", "--dest", "org.beonux.Terminal", "--object-path", path]
    words = [*call, "--method", "org.gtk.Actions.Activate", action, "[]", "{}"]
    subprocess.run(words, check=True, **QUIET)


def divide() -> None:
    """Divides the first tab."""
    for action in DIVISIONS.split():
        act(action)
        time.sleep(0.3)


def programs(process: int) -> int:
    """How many programs this process has started that still run."""
    words = ["pgrep", "--count", "--parent", str(process)]
    return int(subprocess.run(words, check=False, capture_output=True, text=True).stdout)


def open_tabs(process: int, wanted: int) -> None:
    """Opens tabs one after the other: a tab starts its program when it is first seen."""
    for number in range(2, wanted + 1):
        act("new-tab")
        for _ in range(200):
            if programs(process) >= number:
                break
            time.sleep(0.02)
        else:
            raise SystemExit(f"tab {number} did not start its program")


def open_others(name: str, words: list[str], process: int, windows: int) -> None:
    """Opens the other shells of a case, where the case wants them."""
    if name in DIVIDED:
        divide()
    elif name in TABBED:
        open_tabs(process, windows)
    else:
        for _ in range(windows - 1):
            subprocess.Popen(words, **QUIET)


def measured(terminal: str, script: str, windows: int, name: str) -> tuple[float, float]:
    """Work and memory of the first process, which holds all windows."""
    words = [terminal, "-e", "python3", script]
    first = subprocess.Popen(words, env={**os.environ, "SHELL": script, "XDG_STATE_HOME": f"{script}.state"}, **QUIET)
    try:
        wait_for(f"{script}.runs", first)
        time.sleep(2)
        open_others(name, words, first.pid, windows)
        time.sleep(3)
        start, before = time.monotonic(), used(first.pid)
        time.sleep(6)
        share = (used(first.pid) - before) / (time.monotonic() - start) * 100
        return share, own_memory(first.pid)
    finally:
        first.terminate()
        first.wait()


def main() -> int:
    terminal = os.path.abspath(sys.argv[1])
    wanted = sys.argv[2:]
    broken = 0
    with tempfile.TemporaryDirectory() as folder:
        for name, program, windows, most_work, most_memory in CASES:
            if wanted and name not in wanted:
                continue
            script = os.path.join(folder, f"{name.replace(' ', '-')}.py")
            with open(script, "w", encoding="utf-8") as file:
                file.write("#!/usr/bin/env python3\nimport os\n")
                file.write(f"open(f'{{__file__}}.runs', 'w').close()\n{program}")
            os.chmod(script, 0o700)
            work, memory = measured(terminal, script, windows, name)
            is_kept = work <= most_work and memory <= most_memory
            broken += not is_kept
            print(
                f"{name:13} {work:4.1f} % of a core (at most {most_work:.0f}), "
                f"{memory:5.1f} MB (at most {most_memory:.0f}){'' if is_kept else '  TOO MUCH'}",
                flush=True,
            )
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())
