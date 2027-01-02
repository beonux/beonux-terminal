# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

# make test      everything that must pass before a push; CI runs the same
# make border    a program in C uses the engine, as the Mac app will
# make app       build the program as a package needs it
# make install   put it, the files for the shells, the menu entry and the licences under DESTDIR
# make uninstall take them away again
# make window    the window: lints, and its tests on a screen that nobody sees. Needs GTK 4.14 and
#                mutter
# make coverage  every line, function and region of the engine is reached by a test
# make bench     how fast the engine reads each kind of text
# make work      the work and the memory with one and with eight busy windows, held to their limits
# make fuzz      run each fuzz target for a while (nightly)
# make lean      what is proved about the rules, checked by Lean
# make macos          build the native macOS Beonux Terminal.app bundle
# make macos-test     run the native macOS Swift test suite
# make macos-coverage measure Swift coverage of the macOS bridge and model
# make macos-install  copy Beonux Terminal.app into /Applications (or MACOS_APP_DIR)
# make macos-uninstall remove Beonux Terminal.app from /Applications (or MACOS_APP_DIR)
# make licences       every file names its licence (reuse)

.PHONY: check test border app build test-package inventory install uninstall verify-install verify-prefix window macos macos-test macos-coverage macos-install macos-uninstall fmt lint doc deny complexity dependencies names tables pages coverage bench work fuzz lean licences clean

# The engine and the shells build without GTK. `make window` is for the window.
CORE := -p beonux-terminal -p beonux-terminal-border -p beonux-terminal-session

test: check border
	@cargo test --locked $(CORE)
	@python3 -I tests/test_cyclonedx.py --quiet
	@python3 -I tests/test_crate_licences.py --quiet
	@python3 -I tests/test_release_notes.py --quiet

# A program in C, with a watch over every use of memory. The library stays as it is in use.
border:
	@cargo build --locked -p beonux-terminal-border
	@$(CC) -std=c11 -Wall -Wextra -Werror -pedantic -g -fsanitize=address,undefined -Iborder/include \
		border/tests/program.c target/debug/libbeonux_terminal_border.a -lpthread -ldl -lm \
		-o target/border-in-c
	@target/border-in-c

app:
	@cargo build --release --locked -p beonux-terminal-app -p beonux-terminal-session

# Recipes for packages call it like this in every repository.
build: app

# What a recipe for a package can test: the engine and the shells, without a screen or a network.
test-package:
	@cargo test --release --locked $(CORE)

PREFIX ?= /usr

# The window finds lib and share beside its own folder bin, whatever the prefix is.
# After `make app` it builds nothing, so root needs no Rust.
install:
	@test -x target/release/beonux-terminal -a -x target/release/beonux-terminal-start || $(MAKE) --no-print-directory app
	@install -Dm0755 target/release/beonux-terminal "$(DESTDIR)$(PREFIX)/bin/beonux-terminal"
	@install -Dm0755 target/release/beonux-terminal-start "$(DESTDIR)$(PREFIX)/lib/beonux-terminal/beonux-terminal-start"
	@install -Dm0644 session/shell/bashrc "$(DESTDIR)$(PREFIX)/share/beonux-terminal/shell/bashrc"
	@install -Dm0644 session/shell/zsh/.zshenv "$(DESTDIR)$(PREFIX)/share/beonux-terminal/shell/zsh/.zshenv"
	@install -Dm0644 app/data/org.beonux.Terminal.desktop "$(DESTDIR)$(PREFIX)/share/applications/org.beonux.Terminal.desktop"
	@install -Dm0644 man/beonux-terminal.1 "$(DESTDIR)$(PREFIX)/share/man/man1/beonux-terminal.1"
	@install -Dm0644 -t "$(DESTDIR)$(PREFIX)/share/licenses/beonux-terminal" LICENSES/GPL-3.0-or-later.txt LICENSES/MIT.txt LICENSES/Apache-2.0.txt
	@mkdir -p "$(DESTDIR)$(PREFIX)/share/bash-completion/completions" "$(DESTDIR)$(PREFIX)/share/fish/vendor_completions.d" "$(DESTDIR)$(PREFIX)/share/zsh/site-functions"
	@target/release/beonux-terminal --completions bash > "$(DESTDIR)$(PREFIX)/share/bash-completion/completions/beonux-terminal"
	@target/release/beonux-terminal --completions fish > "$(DESTDIR)$(PREFIX)/share/fish/vendor_completions.d/beonux-terminal.fish"
	@target/release/beonux-terminal --completions zsh > "$(DESTDIR)$(PREFIX)/share/zsh/site-functions/_beonux-terminal"
	@chmod 0644 "$(DESTDIR)$(PREFIX)/share/bash-completion/completions/beonux-terminal" \
		"$(DESTDIR)$(PREFIX)/share/fish/vendor_completions.d/beonux-terminal.fish" \
		"$(DESTDIR)$(PREFIX)/share/zsh/site-functions/_beonux-terminal"

# Takes away what `make install` has put there, and no file of anybody else.
uninstall:
	@rm -f "$(DESTDIR)$(PREFIX)/bin/beonux-terminal" \
		"$(DESTDIR)$(PREFIX)/lib/beonux-terminal/beonux-terminal-start" \
		"$(DESTDIR)$(PREFIX)/share/beonux-terminal/shell/bashrc" \
		"$(DESTDIR)$(PREFIX)/share/beonux-terminal/shell/zsh/.zshenv" \
		"$(DESTDIR)$(PREFIX)/share/applications/org.beonux.Terminal.desktop" \
		"$(DESTDIR)$(PREFIX)/share/man/man1/beonux-terminal.1" \
		"$(DESTDIR)$(PREFIX)/share/bash-completion/completions/beonux-terminal" \
		"$(DESTDIR)$(PREFIX)/share/fish/vendor_completions.d/beonux-terminal.fish" \
		"$(DESTDIR)$(PREFIX)/share/zsh/site-functions/_beonux-terminal" \
		"$(DESTDIR)$(PREFIX)/share/licenses/beonux-terminal/GPL-3.0-or-later.txt" \
		"$(DESTDIR)$(PREFIX)/share/licenses/beonux-terminal/MIT.txt" \
		"$(DESTDIR)$(PREFIX)/share/licenses/beonux-terminal/Apache-2.0.txt"
	@for folder in lib/beonux-terminal share/beonux-terminal/shell/zsh share/beonux-terminal/shell share/beonux-terminal share/licenses/beonux-terminal; do \
		[ ! -d "$(DESTDIR)$(PREFIX)/$$folder" ] || rmdir --ignore-fail-on-non-empty "$(DESTDIR)$(PREFIX)/$$folder"; \
	done

verify-install: app
	@$(MAKE) --no-print-directory verify-prefix PREFIX=/usr
	@$(MAKE) --no-print-directory verify-prefix PREFIX=/usr/local

verify-prefix:
	@$(MAKE) --no-print-directory install DESTDIR="$(CURDIR)/target/stage"
	@python3 -I scripts/check_install.py target/stage $(PREFIX)
	@python3 -I scripts/check_manual.py man/beonux-terminal.1 target/stage$(PREFIX)/bin/beonux-terminal
	@python3 -I scripts/check_snippets.py "beonux-terminal=target/stage$(PREFIX)/bin/beonux-terminal --help"
	@bash -n target/stage$(PREFIX)/share/bash-completion/completions/beonux-terminal
	@fish --no-execute target/stage$(PREFIX)/share/fish/vendor_completions.d/beonux-terminal.fish
	@zsh -n target/stage$(PREFIX)/share/zsh/site-functions/_beonux-terminal
	@$(MAKE) --no-print-directory uninstall DESTDIR="$(CURDIR)/target/stage"
	@test -z "$$(find target/stage -type f)" || { echo "uninstall leaves files behind" >&2; exit 1; }

window:
	@cargo clippy -p beonux-terminal-app --all-targets --locked -- -D warnings
	@RUSTDOCFLAGS='-D warnings' cargo doc -p beonux-terminal-app --no-deps --locked
	@cargo build --locked -p beonux-terminal-session
	@scripts/hidden_screen.sh cargo test --locked -p beonux-terminal-app

MACOS_APP_DIR ?= /Applications

macos:
	@scripts/build_macos.sh app

macos-test:
	@scripts/build_macos.sh test

macos-coverage:
	@python3 -I scripts/coverage_swift.py

macos-install: macos
	@mkdir -p "$(MACOS_APP_DIR)"
	@rm -rf "$(MACOS_APP_DIR)/Beonux Terminal.app"
	@cp -R "dist/Beonux Terminal.app" "$(MACOS_APP_DIR)/Beonux Terminal.app"

macos-uninstall:
	@rm -rf "$(MACOS_APP_DIR)/Beonux Terminal.app"

check: fmt lint doc deny complexity dependencies inventory names tables pages

fmt:
	@cargo fmt --all -- --check
	@cargo fmt --manifest-path fuzz/Cargo.toml -- --check

lint:
	@cargo clippy $(CORE) --all-targets --locked -- -D warnings
	@cargo clippy --manifest-path fuzz/Cargo.toml --locked -- -D warnings
	@shellcheck session/shell/bashrc scripts/*.sh

doc:
	@RUSTDOCFLAGS='-D warnings' cargo doc $(CORE) --no-deps --locked

deny:
	@cargo deny --locked --workspace check

complexity:
	@python3 -I scripts/complexity_check.py

dependencies:
	@python3 -I scripts/dependency_check.py

# Every direct dependency has its reason in docs/DEPENDENCIES.md.
inventory:
	@python3 -I scripts/check_inventory.py

names:
	@python3 -I scripts/check_names.py

# Both tables are what the scripts write from the names and widths of Unicode.
tables:
	@python3 -I scripts/make_box_table.py --check

pages:
	@python3 scripts/check-readme.py
	@python3 scripts/check-name.py
	@python3 scripts/check-diagrams.py
	@python3 -I scripts/check_links.py
	@python3 -I scripts/check_versions.py

coverage:
	@cargo llvm-cov --locked $(CORE) --fail-under-lines 100 --fail-under-functions 100 --fail-under-regions 100

bench:
	@cargo bench --locked $(CORE)

work: app
	@scripts/hidden_screen.sh python3 -I scripts/measure_work.py target/release/beonux-terminal

fuzz:
	@for target in stream window history paste settings places border; do \
		cargo +nightly fuzz run $$target -- -max_total_time=20 -max_len=4000 || exit 1; \
	done

# The proofs and the program have to speak of the same numbers.
lean:
	@grep -q '^const PAGE: usize = 256;' src/history.rs
	@grep -q '^const PARTS: u32 = 34;' app/src/budget.rs
	@grep -q '^const DEAREST: Duration = Duration::from_millis(20);' app/src/budget.rs
	@! grep -rnwE 'sorry|admit|axiom|native_decide' proofs --include='*.lean' --exclude-dir=.lake
	@PATH="$$HOME/.elan/bin:$$PATH" bash -c 'cd proofs && lake build'

licences:
	@reuse lint --quiet

clean:
	@cargo clean
