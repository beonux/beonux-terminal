<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# What beonux-terminal takes from others, and why

`make check` compares the tables with a version with the files of the repository: a new dependency without a reason fails, and so does a line about one that is gone. A new one also needs the owner's yes, by name.

## In the programs

| Name | Version | Why |
| :--- | :--- | :--- |
| `gtk4` | 0.11.5 | Draws the window on the graphics chip. Nearly every other foreign crate in `Cargo.lock` comes with it |
| `rustix` | 1.1 | Opens a terminal line for the shell without unsafe code of our own |
| `beonux-look` | a commit of beonux-common | Colours, type and buttons that all apps of Beonux share. Our own |
| `beonux-texts` | a commit of beonux-common | Chooses the French text for a person who reads French. Our own |

The engine, which reads what programs write, has no foreign crate at all. `dependency-baseline.txt` holds the number of foreign crates, and it only goes down.

## On the computer

| What | Needed for |
| :--- | :--- |
| GTK 4.14 or later, on Wayland | the window |
| bash, fish, zsh or another shell | what runs in it. The blocks work in these three and in Nushell |

## For tests and proofs

| Name | Version | Why |
| :--- | :--- | :--- |
| `libfuzzer-sys` | 0.4.13 | Sends random bytes to the engine. It is in no program |
| `gcr.io/oss-fuzz-base/base-builder-rust` | by digest | Builds the fuzz targets for ClusterFuzzLite |
| `google/clusterfuzzlite` | by commit | Runs the fuzz targets on each pull request |
| `leanprover/lean-action` | by commit | Checks the proofs with Lean |
| `cargo-deny` | 0.22.3 | Stops a crate with a known fault or another licence |
| `cargo-llvm-cov` | 0.9.4 | Fails when a line of the engine never runs in a test |
| `rust-code-analysis-cli` | 0.0.25 | Measures how hard a function is to read |
| `ubuntu` | 26.04, by digest | The development container, and a trial of the package |
| `debian` | 13, by digest | A trial of the package, in CI only |
| `fedora` | 44, by digest | A trial of the package, in CI only |
| `archlinux` | by digest | A trial of the package, in CI only |

`ruff`, in `.github/ruff.txt` with its checksum, checks our Python in CI.

`reuse` 6.3.0 with `chardet` 7.8.0 looks in CI that every file names its licence. Both, and what they need, are in `.github/reuse.txt` with their checksums.

## For CI and releases

| Name | Version | Why |
| :--- | :--- | :--- |
| `actions/checkout` | by commit | Fetches the source |
| `actions/upload-artifact` | by commit | Keeps the files of a release with the run |
| `actions/download-artifact` | by commit | Hands them to the next job |
| `actions/attest-build-provenance` | by commit | Signs who built the files of a release |
| `Swatinem/rust-cache` | by commit | Keeps built crates between two runs, so that the checks end sooner |
| `dtolnay/rust-toolchain` | by commit | Installs the current stable Rust |
| `github/codeql-action` | by commit | Looks for weaknesses, and takes the reports of the other scanners |
| `ossf/scorecard-action` | by commit | Measures how this repository is kept |
