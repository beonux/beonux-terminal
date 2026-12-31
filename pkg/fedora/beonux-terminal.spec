# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
# Cargo strips the programs, so there is nothing for a package of symbols.
%global debug_package %{nil}

Name:           beonux-terminal
Version:        0.0.1
Release:        1%{?dist}
Summary:        A small terminal in which each command is a block
License:        MIT OR Apache-2.0
URL:            https://github.com/beonux/beonux-terminal
Source0:        %{url}/releases/download/v%{version}/%{name}-%{version}.tar.gz
Source1:        %{url}/releases/download/v%{version}/%{name}-%{version}-crates.tar.gz
ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo >= 1.92
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  pkgconfig(gtk4) >= 4.14
# The tests start the real shells.
BuildRequires:  bash
BuildRequires:  fish
BuildRequires:  less
BuildRequires:  zsh

%description
Beonux Terminal shows each command with its output, its result and its time as
one block, which can be copied or run again. It has tabs, a search, and light
and dark colours with a contrast of at least 7 to 1. All its windows share one
limit for their work, so that many busy programs do not slow the computer.

%prep
%setup -q -b 1

%build
export CARGO_NET_OFFLINE=true RUSTFLAGS="--remap-path-prefix=$PWD=/usr/src/%{name}"
make build PREFIX=%{_prefix}

%check
make test-package

%install
make install PREFIX=%{_prefix} DESTDIR=%{buildroot}

%files
%license %{_datadir}/licenses/%{name}
%{_bindir}/beonux-terminal
%{_prefix}/lib/%{name}/
%{_datadir}/%{name}/
%{_datadir}/applications/org.beonux.Terminal.desktop
%{_datadir}/bash-completion/completions/beonux-terminal
%{_datadir}/fish/vendor_completions.d/beonux-terminal.fish
%{_datadir}/zsh/site-functions/_beonux-terminal
%{_mandir}/man1/beonux-terminal.1*

%changelog
* Thu Dec 31 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> - 0.0.1-1
- First version. It is not released yet.
