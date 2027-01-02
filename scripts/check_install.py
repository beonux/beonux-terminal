# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Check an installation: the files that belong there, and those of the shells where the window looks."""

import re
import sys
from pathlib import Path

stage, prefix = Path(sys.argv[1]), sys.argv[2].strip("/")
source = Path("app/src/program.rs").read_text(encoding="utf-8")
shells = re.search(r'const SHELLS: &str = "(.+)";', source)[1]
starter = re.search(r'const STARTER: &str = "(.+)";', source)[1]
wanted = {
    starter,
    "bin/beonux-terminal",
    f"{shells}/bashrc",
    f"{shells}/zsh/.zshenv",
    "share/applications/org.beonux.Terminal.desktop",
    "share/licenses/beonux-terminal/Apache-2.0.txt",
    "share/licenses/beonux-terminal/GPL-3.0-or-later.txt",
    "share/licenses/beonux-terminal/MIT.txt",
    "share/man/man1/beonux-terminal.1",
    "share/bash-completion/completions/beonux-terminal",
    "share/fish/vendor_completions.d/beonux-terminal.fish",
    "share/zsh/site-functions/_beonux-terminal",
}
wanted = {f"{prefix}/{name}" for name in wanted}
found = {str(path.relative_to(stage)) for path in stage.rglob("*") if path.is_file()}
if found != wanted:
    raise SystemExit(f"installation: missing {sorted(wanted - found)}, not expected {sorted(found - wanted)}")
print(f"installation in /{prefix}: {len(found)} files, those of the shells are where the window looks for them")
