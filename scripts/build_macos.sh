#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

# Build or test the native macOS Beonux Terminal app backed by border/.
#
#   scripts/build_macos.sh app     builds dist/Beonux Terminal.app
#   scripts/build_macos.sh test    builds and runs the native Swift test suite
#
# Optional environment variables:
#   MACOS_UNIVERSAL=1       build a universal arm64 + x86_64 binary
#   CODESIGN_IDENTITY=...   sign the bundle with hardened runtime + entitlements
set -euo pipefail

mode=${1:-app}
cd "$(dirname "$0")/.."

target_dir=${CARGO_TARGET_DIR:-target}
out_dir=${MACOS_OUT_DIR:-dist}
module_cache=${SWIFT_MODULE_CACHE:-/tmp/beonux-terminal-swift-cache}
mkdir -p "$module_cache"

shared_sources=(
    macos/Sources/BorderBridge.swift
    macos/Sources/PTYSession.swift
    macos/Sources/TerminalModel.swift
)

app_sources=(
    "${shared_sources[@]}"
    macos/Sources/TerminalView.swift
    macos/Sources/main.swift
)

compile_arch() {
    local rust_target=$1
    local swift_target=$2
    local out_bin=$3
    cargo build --release --locked --target "$rust_target" -p beonux-terminal-border
    swiftc -O -whole-module-optimization \
        -target "$swift_target" \
        -module-cache-path "$module_cache" \
        -module-name BeonuxTerminal \
        -I border/include \
        -L "$target_dir/$rust_target/release" \
        -lbeonux_terminal_border \
        -framework AppKit \
        -framework SwiftUI \
        -o "$out_bin" \
        "${app_sources[@]}"
}

build_icon() {
    local icns_out=$1
    local icon_tool="$target_dir/release/make-macos-icon"
    mkdir -p "$(dirname "$icon_tool")"
    swiftc -O \
        -module-cache-path "$module_cache" \
        -framework AppKit \
        -framework CoreGraphics \
        -o "$icon_tool" \
        scripts/make_macos_icon.swift
    "$icon_tool" "$icns_out"
}

case $mode in
app)
    bundle="$out_dir/Beonux Terminal.app"
    rm -rf "$bundle"
    mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
    if [ "${MACOS_UNIVERSAL:-0}" = "1" ]; then
        arm_bin="$target_dir/release/BeonuxTerminal-arm64"
        x64_bin="$target_dir/release/BeonuxTerminal-x86_64"
        compile_arch aarch64-apple-darwin arm64-apple-macos14.0 "$arm_bin"
        compile_arch x86_64-apple-darwin x86_64-apple-macos14.0 "$x64_bin"
        lipo -create -output "$bundle/Contents/MacOS/BeonuxTerminal" "$arm_bin" "$x64_bin"
    else
        cargo build --release --locked -p beonux-terminal-border
        swiftc -O -whole-module-optimization \
            -module-cache-path "$module_cache" \
            -module-name BeonuxTerminal \
            -I border/include \
            -L "$target_dir/release" \
            -lbeonux_terminal_border \
            -framework AppKit \
            -framework SwiftUI \
            -o "$bundle/Contents/MacOS/BeonuxTerminal" \
            "${app_sources[@]}"
    fi
    cp macos/Resources/Info.plist "$bundle/Contents/Info.plist"
    cp macos/Resources/PrivacyInfo.xcprivacy "$bundle/Contents/Resources/PrivacyInfo.xcprivacy"
    build_icon "$bundle/Contents/Resources/AppIcon.icns"
    if [ -n "${CODESIGN_IDENTITY:-}" ]; then
        codesign --force --options runtime --timestamp \
            --entitlements macos/Resources/BeonuxTerminal.entitlements \
            --sign "$CODESIGN_IDENTITY" \
            "$bundle"
        codesign --verify --deep --strict "$bundle"
    fi
    echo "built: $bundle"
    ;;
test)
    cargo build --locked -p beonux-terminal-border
    runner="$target_dir/debug/beonux-terminal-macos-tests"
    mkdir -p "$(dirname "$runner")"
    swiftc -Onone -parse-as-library \
        -module-cache-path "$module_cache" \
        -module-name BeonuxTerminalTests \
        -I border/include \
        -L "$target_dir/debug" \
        -lbeonux_terminal_border \
        -framework AppKit \
        -o "$runner" \
        "${shared_sources[@]}" \
        macos/Tests/TerminalTests.swift
    "$runner"
    ;;
*)
    echo "build_macos.sh: unknown mode '$mode' (expected 'app' or 'test')" >&2
    exit 2
    ;;
esac
