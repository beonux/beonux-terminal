#!/usr/bin/env python3
"""Every command that a page shows is one that the programs know.

    check_snippets.py NAME=COMMAND [NAME=COMMAND ...]

Looked at are the shell blocks and the commands between backticks of README.md
and docs/USER-MANUAL.md. COMMAND prints what the program NAME knows, such as its
help. A NAME that is given twice knows what both print. No command of a page is
run: some of them change a computer.

A line of `make` has to name a target of the Makefile.
"""

import re
import shlex
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PAGES = ("README.md", "docs/USER-MANUAL.md")
WORD = re.compile(r"-{0,2}[a-z][a-z-]*")


def commands(text: str) -> list[tuple[int, str]]:
    """The commands of a page, each with its line."""
    found, block = [], None
    for number, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("```"):
            block = line.strip("` ") if block is None else None
        elif block == "sh":
            found.append((number, line))
        elif block is None:
            found += [(number, code) for code in re.findall(r"`([^`]+)`", line)]
    return found


def known(arguments: list[str]) -> dict[str, set[str]]:
    """The words that each program prints about itself."""
    words: dict[str, set[str]] = {}
    for argument in arguments:
        name, _, command = argument.partition("=")
        said = subprocess.run(shlex.split(command), cwd=ROOT, capture_output=True, text=True, check=True).stdout
        words.setdefault(name, set()).update(WORD.findall(said))
    return words


def fault(line: str, programs: dict[str, set[str]], targets: set[str]) -> str:
    """What is wrong with one command, or nothing."""
    try:
        words = shlex.split(line, comments=True)
    except ValueError:
        return "is not a whole command"
    if words[:1] == ["sudo"]:
        words = words[1:]
    name, *rest = words or [""]
    name = name.rpartition("/")[2]
    if name == "make":
        lost = [word for word in rest if "=" not in word and word not in targets]
    elif name in programs:
        # What follows -e is the command of another program. A path or a number is up to the person.
        rest = rest[: rest.index("-e") + 1] if "-e" in rest else rest
        lost = [word.partition("=")[0] for word in rest if WORD.fullmatch(word.partition("=")[0])]
        lost = [word for word in lost if word not in programs[name]]
    else:
        return ""
    return f"{name} does not know {', '.join(lost)}" if lost else ""


def main() -> int:
    """Look at both pages, and name each command that is not known."""
    if not sys.argv[1:]:
        print(__doc__, file=sys.stderr)
        return 2
    programs = known(sys.argv[1:])
    targets = set(re.findall(r"^([a-z][a-z-]*):", (ROOT / "Makefile").read_text(encoding="utf-8"), re.M))
    seen, faults = 0, []
    for page in PAGES:
        for number, line in commands((ROOT / page).read_text(encoding="utf-8")):
            seen += 1
            said = fault(line, programs, targets)
            faults += [f"{page}:{number}: {said}"] if said else []
    print("\n".join(faults) or f"commands on the pages: {seen} looked at, all known")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
