#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Verify LLVM line coverage of the macOS Terminal Swift bridge and model."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCES = [
    "macos/Sources/BorderBridge.swift",
    "macos/Sources/TerminalModel.swift",
]
ALL_BUILD_SOURCES = [
    "macos/Sources/BorderBridge.swift",
    "macos/Sources/PTYSession.swift",
    "macos/Sources/TerminalModel.swift",
    "macos/Tests/TerminalTests.swift",
]


def run_tool(*words: str, env: dict[str, str] | None = None) -> str:
    """Run a toolchain command and return stdout."""
    return subprocess.run(words, check=True, text=True, stdout=subprocess.PIPE, cwd=ROOT, env=env).stdout


def measure_swift() -> dict:
    """Compile and run Swift tests with LLVM coverage mapping."""
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    module_cache = os.environ.get("SWIFT_MODULE_CACHE", "/tmp/beonux-terminal-swift-cache")
    Path(module_cache).mkdir(parents=True, exist_ok=True)
    run_tool("cargo", "build", "--locked", "-p", "beonux-terminal-border")

    with tempfile.TemporaryDirectory() as work:
        runner = Path(work) / "beonux-terminal-macos-cov"
        profraw = Path(work) / "default.profraw"
        profdata = Path(work) / "all.profdata"
        run_tool(
            "swiftc",
            "-Onone",
            "-parse-as-library",
            "-profile-generate",
            "-profile-coverage-mapping",
            "-module-cache-path",
            module_cache,
            "-module-name",
            "BeonuxTerminalTests",
            "-I",
            "border/include",
            "-L",
            str(target_dir / "debug"),
            "-lbeonux_terminal_border",
            "-framework",
            "AppKit",
            "-o",
            str(runner),
            *ALL_BUILD_SOURCES,
        )
        run_env = dict(os.environ, LLVM_PROFILE_FILE=str(profraw))
        subprocess.run([str(runner)], check=True, cwd=ROOT, env=run_env)
        run_tool("xcrun", "llvm-profdata", "merge", "-sparse", str(profraw), "-o", str(profdata))
        raw = run_tool(
            "xcrun",
            "llvm-cov",
            "export",
            str(runner),
            f"-instr-profile={profdata}",
            "--summary-only",
            *SOURCES,
        )
        return json.loads(raw)["data"][0]


def report_coverage(data: dict) -> bool:
    """Print Swift coverage summary and fail below 80% line coverage."""
    totals = data["totals"]["lines"]
    percent = totals["percent"]
    covered = totals["covered"]
    count = totals["count"]
    for entry in data["files"]:
        rel = os.path.relpath(entry["filename"], ROOT)
        lines = entry["summary"]["lines"]
        print(f"[swift-coverage] {rel}: {lines['percent']:.2f}% ({lines['covered']}/{lines['count']} lines)")
    print(f"[swift-coverage] total: {percent:.2f}% ({covered}/{count} lines)")
    return percent >= 80.0


def main() -> int:
    """Run Swift coverage on macOS."""
    return 0 if report_coverage(measure_swift()) else 1


if __name__ == "__main__":
    sys.exit(main())
