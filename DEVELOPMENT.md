# Development (beonux-terminal)

| Command | What it does | Needs |
| :--- | :--- | :--- |
| `make test` | Format, lints, documentation, licences of crates, complexity, names, pages, tests | cargo-deny, rust-code-analysis-cli, shellcheck, nightly Rust for the fuzz lints; bash, zsh and fish |
| `make app`, `make install DESTDIR=…` | Builds the program and its starter, and puts them where a package has them | GTK 4.14 |
| `make uninstall DESTDIR=…` | Takes them away again | |
| `make verify-install` | Compares an installation with the list, the manual page with `--help`, and looks that nothing stays after `make uninstall` | GTK 4.14, groff, Python |
| `make window` | The window: lints, and its tests on a screen that nobody sees | GTK 4.14, mutter |
| `make coverage` | Fails below 100 percent of lines, functions and regions of the engine and the session | cargo-llvm-cov, llvm-tools |
| `make bench` | How fast the engine reads each kind of text | Rust |
| `make work` | The work and the memory with one and with eight busy windows; fails above the limits | GTK 4.14, mutter, Python |
| `make border` | The calls for the Mac app, from a program in C | a C compiler |
| `make lean` | Checks the proofs | the Lean that `proofs/lean-toolchain` names |
| `ruff check .` | The lint of our Python programs | ruff 0.17.8 |
| `cargo +1.85.1 build --locked`, `cargo +1.85.1 test --locked -p beonux-terminal` | The engine, the session and the border with the oldest Rust that they promise. The window promises 1.92.0: `cargo +1.92.0 build --locked -p beonux-terminal-app` | both versions of Rust |
| `make fuzz` | Sends the engine whatever comes | cargo-fuzz, nightly Rust |
| `make licences` | Checks that every file names its licence | reuse |

`make test` leaves the window out, so the engine and the session build on a computer without GTK. A test of the window can also be run alone, and can save what it saw:

```sh
SHOTS=/tmp/pictures scripts/hidden_screen.sh cargo test -p beonux-terminal-app --test hidden -- found
```

On a Mac, CI runs `cargo test --locked -p beonux-terminal -p beonux-terminal-border`, `cargo check --locked -p beonux-terminal-session` and `make border`.

Start the tests from a terminal, or with `env --default-signal=INT,QUIT`. A script that runs in the background ignores Ctrl+C, and so does all that it starts.

## Releases

`.github/workflows/release.yml` writes the files of a release. A change of it on a `feat/` branch or in a pull request, or a start by hand, is a trial: the files stay with the run for a week, and nothing is published. A signed tag whose checks have passed makes a draft, and only the owner publishes it. The same files can be made here:

```sh
for part in source program sums; do scripts/release.sh beonux-terminal "$part"; done
scripts/release.sh beonux-terminal notes
```

The package of these files is tried in a new container, here Arch Linux. Debian, Ubuntu and Fedora are in `release.yml`:

```sh
docker run --rm -v "$PWD/dist:/dist:ro" -v "$PWD/scripts:/scripts:ro" archlinux:base-devel \
  /scripts/try_package.sh /dist beonux-terminal "$(python3 -I scripts/check_versions.py --print)" beonux-terminal
```

[Packaging](docs/PACKAGING.md) says what is in them.

See `AGENTS.md` for repository rules and versioning (`0.0.1` increments).
