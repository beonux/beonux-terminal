#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Writes src/shapes/table.rs: which lines each box drawing character has, by its Unicode name."""

import sys
import unicodedata

SIDES = {"LEFT": 0, "RIGHT": 1, "UP": 2, "DOWN": 3}
WEIGHTS = {"LIGHT": 1, "SINGLE": 1, "HEAVY": 2, "DOUBLE": 3}
WORDS = {"HORIZONTAL": ("LEFT", "RIGHT"), "VERTICAL": ("UP", "DOWN")}


def arms(name: str) -> list[int]:
    """The weight of the line to the left, right, top and bottom, or four times 0."""
    found = [0, 0, 0, 0]
    if "DASH" in name or "DIAGONAL" in name or "ARC" in name:
        return found
    weight = 1
    parts = name.removeprefix("BOX DRAWINGS ").split(" AND ")
    # "LIGHT DOWN AND RIGHT" names the weight once, "DOWN LIGHT AND RIGHT HEAVY" for each side.
    for part in parts:
        words = part.split()
        weights = [WEIGHTS[word] for word in words if word in WEIGHTS]
        weight = weights[0] if weights else weight
        for word in words:
            for side in WORDS.get(word, (word,) if word in SIDES else ()):
                found[SIDES[side]] = weight
    return found


def main() -> None:
    lines = [
        "// SPDX-License-" + "Identifier: MIT OR Apache-2.0",
        "//! Made by scripts/make_box_table.py from the names of the characters. Do not edit.",
        "",
        "/// The lines to the left, right, top and bottom of U+2500 to U+257F: 0 is none, 1 light,",
        "/// 2 heavy and 3 double.",
        "pub const ARMS: [[u8; 4]; 128] = [",
    ]
    for code in range(0x2500, 0x2580):
        lines.append(f"    {arms(unicodedata.name(chr(code)))},")
    lines.append("];")
    text = "\n".join(lines) + "\n"
    if sys.argv[1:] == ["--check"]:
        sys.exit(open("src/shapes/table.rs", encoding="utf-8").read() != text)
    with open("src/shapes/table.rs", "w", encoding="utf-8", newline="\n") as file:
        file.write(text)


if __name__ == "__main__":
    main()
