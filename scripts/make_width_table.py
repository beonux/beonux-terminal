#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Write src/width/table.rs from the Unicode data that comes with Python."""

import sys
import unicodedata
from pathlib import Path

TARGET = Path(__file__).resolve().parent.parent / "src/width/table.rs"
# This stays one column wide, whatever its category says.
SOFT_HYPHEN = 0xAD
# Vowels and final consonants of Korean, which join the syllable before them.
JAMO = range(0x1160, 0x1200)
# Characters in one block, and bits for the width of each.
BLOCK, BITS = 256, 2


def width(code: int) -> int:
    """Columns that a character takes."""
    character = chr(code)
    category = unicodedata.category(character)
    if code == SOFT_HYPHEN:
        return 1
    if category in ("Mn", "Me", "Cf", "Cc") or code in JAMO:
        return 0
    return 2 if unicodedata.east_asian_width(character) in "WF" else 1


def packed(start: int) -> bytes:
    """The widths of one block, four in each byte."""
    codes = range(start, start + BLOCK, 4)
    return bytes(sum(width(code + place) << BITS * place for place in range(4)) for code in codes)


def rows(data: bytes) -> str:
    """Bytes as Rust source."""
    lines = (data[at : at + 24] for at in range(0, len(data), 24))
    return "".join("    " + " ".join(f"{byte}," for byte in line) + "\n" for line in lines)


def source() -> str:
    """The whole file. Blocks with the same widths are kept once."""
    blocks: dict[bytes, int] = {}
    places = [blocks.setdefault(packed(at), len(blocks)) for at in range(0, sys.maxunicode + 1, BLOCK)]
    data = b"".join(blocks)
    return (
        "// SPDX-License-" + "Identifier: MIT OR Apache-2.0\n"
        f"//! Made by scripts/make_width_table.py from Unicode {unicodedata.unidata_version}. Do not edit.\n"
        "\n/// Which block holds the widths of each 256 characters.\n#[rustfmt::skip]\n"
        f"pub(super) static PLACES: [u8; {len(places)}] = [\n{rows(bytes(places))}];\n"
        "\n/// Two bits for each character, four characters in a byte.\n#[rustfmt::skip]\n"
        f"pub(super) static BLOCKS: [u8; {len(data)}] = [\n{rows(data)}];\n"
    )


if __name__ == "__main__":
    TARGET.write_text(source(), encoding="utf-8")
