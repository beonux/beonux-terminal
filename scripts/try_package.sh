#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Build the package for Debian and Ubuntu from the archives of a release, install it, ask it for
# its version, and take it away again. It is for a computer of CI, where all of this may be done.
#
#   scripts/try_package.sh FOLDER    the folder with the archives that scripts/release.sh wrote
set -euo pipefail

name=beonux-terminal
from=$(cd "$1" && pwd)
version=$(python3 -I "$(dirname "$0")/check_versions.py" --print)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tar -C "$work" -xf "$from/$name-$version.tar.gz"
tar -C "$work" -xf "$from/$name-$version-crates.tar.gz"
cd "$work/$name-$version"
cp -r pkg/debian debian
rustup toolchain install stable --profile minimal
dpkg-buildpackage -b -us -uc -nc
sudo apt-get install -y --no-install-recommends "$work/${name}_$version"-*.deb
test "$("$name" --version)" = "$name $version"
dpkg --verify "$name"
sudo apt-get purge -y "$name"
test ! -e "/usr/lib/$name" -a ! -e "/usr/share/$name"
echo "package: $name $version was built, installed, asked and taken away"
