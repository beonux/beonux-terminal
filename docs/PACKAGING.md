<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Packaging beonux-terminal

For people who make a package for a distribution. The addresses below are those of a release. [`pkg/`](../pkg/) has a recipe for Arch, one for Debian and Ubuntu, and one for Fedora. Each trial of a release builds all of them in clean containers, installs the package, asks the program for its version and takes it away again.

## What you take

A release has these files, and `SHA256SUMS` over all of them:

| File | What it is |
| :--- | :--- |
| `beonux-terminal-VERSION.tar.gz` | The source, as Git has it at the tag |
| `beonux-terminal-VERSION-crates.tar.gz` | Every crate it needs. Unpack it after the source, over it. Then nothing is fetched |
| `beonux-terminal-VERSION-x86_64-linux.tar.gz`, `-aarch64-linux.tar.gz` | The built files, laid out as below |
| `beonux-terminal-VERSION.spdx.json` | The list of parts, with licences and checksums |
| `beonux-terminal-VERSION.cdx.json` | The same list as CycloneDX 1.6, for programs that read that |
| `PKGBUILD` | The recipe for Arch, with the checksums of this release |

The built files need the GTK and the C library of the system that built them, Ubuntu 26.04, or newer ones. There is no static program, because GTK is not meant for that.

## Check where it comes from

The owner's signature, the checksums and the build on GitHub can each be checked: [VERIFYING.md](VERIFYING.md) shows how, and [KEYS.asc](../KEYS.asc) has the keys.

## Licence

The app is under `GPL-3.0-or-later`. The engine, `session/`, `border/` and the tools around them, such as tests and scripts, are under `MIT OR Apache-2.0`. The texts are in `LICENSES/`. `make deny` holds the list of licences that a crate may have, in [`deny.toml`](../deny.toml).

## What it needs

| To build | To run |
| :--- | :--- |
| Rust 1.92 or later, make, a C compiler, pkg-config, Python 3 | Linux with Wayland |
| GTK 4.14 or later, with its headers | GTK 4.14 or later |

- The engine and the session alone build with Rust 1.85, that of Debian Stable. The window needs 1.92, because the `gtk4` crate does.
- The oldest Rust goes up only when a release says so in the changelog.
- No font is part of it. The window asks for "Beonux Sans Mono", and without it GTK takes the usual font whose letters are equally wide.

## Build without a network

```sh
tar xf beonux-terminal-0.0.1.tar.gz
tar xf beonux-terminal-0.0.1-crates.tar.gz
cd beonux-terminal-0.0.1
CARGO_NET_OFFLINE=true make build
make install DESTDIR=/the/folder/of/your/package
```

Please keep `Cargo.lock`. The build uses `--locked`, and only these versions are tested.

## Where the files go

| File | Why there |
| :--- | :--- |
| `/usr/bin/beonux-terminal` | The window |
| `/usr/lib/beonux-terminal/beonux-terminal-start` | Starts the shell in its own terminal. The window looks for `lib` and `share` beside its own folder `bin` |
| `/usr/share/beonux-terminal/shell/` | What bash and zsh read to mark their commands. Without these files the window writes its own copy for each person |
| `/usr/share/applications/org.beonux.Terminal.desktop` | The entry in the menu |
| `/usr/share/man/man1/beonux-terminal.1` | The manual page |
| `/usr/share/bash-completion/completions/`, `/usr/share/fish/vendor_completions.d/`, `/usr/share/zsh/site-functions/` | What each shell offers on Tab. `make install` lets the program write them |
| `/usr/share/licenses/beonux-terminal/` | The licences. The recipes add `crates.txt`, with the licence text of every crate inside the program, as most of them ask |

`make verify-install` compares an installation with this list, and looks that `make uninstall` leaves nothing behind.

The menu entry names the icon `org.beonux.Terminal`. It is not in this repository: it belongs to [beonux-icons](https://github.com/beonux/beonux-icons), with a licence of its own. Without it the menu shows the sign for a missing icon.

## Another prefix

`make install PREFIX=/usr/local` puts everything under that folder, and `make uninstall` with the same prefix takes it away. The default is `/usr`.

## Tests

- `cargo test --frozen -p beonux-terminal` tests the engine, with nothing but Rust.
- `make test-package` tests the engine and the session. It starts real shells, and needs bash, fish, zsh and less.
- `make window` needs mutter and is meant for our CI.
