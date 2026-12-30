# Development (beonux-terminal)

| Command | What it does | Needs |
| :--- | :--- | :--- |
| `make test` | Format, lints, documentation, licences of crates, complexity, names, pages, tests | cargo-deny, rust-code-analysis-cli, shellcheck, nightly Rust for the fuzz lints; bash, zsh and fish |
| `make app`, `make install DESTDIR=…` | Builds the program and its starter, and puts them where a package has them | GTK 4.14 |
| `make window` | The window: lints, and its tests on a screen that nobody sees | GTK 4.14, mutter |
| `make coverage` | Fails below 100 percent of lines, functions and regions of the engine and the session | cargo-llvm-cov, llvm-tools |
| `make bench` | How fast the engine reads each kind of text | Rust |
| `make work` | The work and the memory with one and with eight busy windows; fails above the limits | GTK 4.14, mutter, Python |
| `make fuzz` | Sends the engine whatever comes | cargo-fuzz, nightly Rust |
| `make licences` | Checks that every file names its licence | reuse |

`make test` leaves the window out, so the engine and the session build on a computer without GTK. A test of the window can also be run alone, and can save what it saw:

```sh
SHOTS=/tmp/pictures scripts/hidden_screen.sh cargo test -p beonux-terminal-app --test hidden -- found
```

Start the tests from a terminal, or with `env --default-signal=INT,QUIT`. A script that runs in the background ignores Ctrl+C, and so does all that it starts.

See `AGENTS.md` for repository rules and versioning (`0.0.1` increments).
