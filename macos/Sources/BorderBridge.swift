// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import BeonuxTerminalBorder
import Foundation

/// RGB color triplet matching `BeonuxTheme` / `BeonuxRun`.
struct TerminalRGB: Equatable, Sendable {
    let red: UInt8
    let green: UInt8
    let blue: UInt8

    var tuple: (UInt8, UInt8, UInt8) { (red, green, blue) }

    init(_ hex: UInt32) {
        red = UInt8((hex >> 16) & 0xFF)
        green = UInt8((hex >> 8) & 0xFF)
        blue = UInt8(hex & 0xFF)
    }

    init(tuple: (UInt8, UInt8, UInt8)) {
        red = tuple.0
        green = tuple.1
        blue = tuple.2
    }
}

/// Exact Beonux WCAG AAA terminal palettes (`DUSK` and `PORCELAIN`).
enum TerminalPalettes {
    static let dusk: BeonuxTheme = makeTheme(
        text: TerminalRGB(0xF1F0F8),
        ground: TerminalRGB(0x0D0D18),
        cursor: TerminalRGB(0xACB2FF),
        ansi: [
            0x16172A, 0xFFA9A3, 0x8CE0A5, 0xF5D27F,
            0xACB2FF, 0xE2A6FF, 0x7FDCE6, 0xF1F0F8,
            0x7E80A8, 0xFFC2BD, 0xA8F0BE, 0xFCE29F,
            0xC7CBFF, 0xEDC2FF, 0xA3EAF2, 0xFFFFFF,
        ]
    )

    static let porcelain: BeonuxTheme = makeTheme(
        text: TerminalRGB(0x2A2320),
        ground: TerminalRGB(0xF2ECE3),
        cursor: TerminalRGB(0x3E429A),
        ansi: [
            0x2A2320, 0x8C1D18, 0x166534, 0x7C4D00,
            0x3E429A, 0x6B21A8, 0x0E5A6D, 0x4A403A,
            0x6E6259, 0xA62620, 0x1E7E45, 0x995F00,
            0x4C51BF, 0x7E22CE, 0x157087, 0x2A2320,
        ]
    )

    private static func makeTheme(
        text: TerminalRGB,
        ground: TerminalRGB,
        cursor: TerminalRGB,
        ansi: [UInt32]
    ) -> BeonuxTheme {
        var theme = BeonuxTheme()
        theme.text = text.tuple
        theme.ground = ground.tuple
        theme.cursor = cursor.tuple
        withUnsafeMutableBytes(of: &theme.numbered) { raw in
            for (index, hex) in ansi.prefix(16).enumerated() {
                let rgb = TerminalRGB(hex)
                raw[index * 3] = rgb.red
                raw[index * 3 + 1] = rgb.green
                raw[index * 3 + 2] = rgb.blue
            }
        }
        return theme
    }
}

/// Line index window reported by `beonux_terminal_lines`.
struct TerminalLines: Equatable, Sendable {
    let first: UInt64
    let top: UInt64
    let end: UInt64
}

/// Cursor state reported by `beonux_terminal_cursor`.
struct TerminalCursor: Equatable, Sendable {
    let line: UInt64
    let column: UInt32
    let shape: UInt8
    let isShown: Bool
    let blinks: Bool
}

/// Styled run of adjacent characters on a terminal line.
struct TerminalRun: Equatable, Sendable {
    let bytes: Int
    let columns: Int
    let link: UInt16
    let attributes: UInt8
    let underline: UInt8
    let text: TerminalRGB
    let ground: TerminalRGB
    let hasGround: Bool
}

/// Lifecycle stage of an OSC 133 command block.
enum TerminalBlockStage: UInt8, Equatable, Sendable {
    case asking = 0
    case running = 1
    case ended = 2
}

/// Structured command block read across `border/`.
struct TerminalBlock: Identifiable, Equatable, Sendable {
    let number: UInt32
    let stage: TerminalBlockStage
    let exitCode: Int32?
    let durationMs: UInt64
    let command: String
    let folder: String

    var id: UInt32 { number }
}

/// Safety classification for agentic command execution gates.
enum CommandSafety: Equatable, Sendable {
    case readOnly
    case localMutate
    case destructiveNeedsApproval
}

/// Safe Swift owner of a `BeonuxTerminal` C handle.
final class TerminalEngine {
    private let pointer: OpaquePointer

    init(rows: UInt16 = 24, columns: UInt16 = 80, keptLines: UInt32 = 10_000, dark: Bool = true) {
        var theme = dark ? TerminalPalettes.dusk : TerminalPalettes.porcelain
        pointer = beonux_terminal_new(rows, columns, keptLines, &theme)!
    }

    deinit {
        beonux_terminal_free(pointer)
    }

    func writeBytes(_ data: Data) {
        data.withUnsafeBytes { raw in
            let base = raw.bindMemory(to: UInt8.self).baseAddress
            beonux_terminal_write(pointer, base, data.count)
        }
    }

    func writeString(_ text: String) {
        writeBytes(Data(text.utf8))
    }

    func resize(rows: UInt16, columns: UInt16) {
        beonux_terminal_resize(pointer, rows, columns)
    }

    func setDarkTheme(_ dark: Bool) {
        var theme = dark ? TerminalPalettes.dusk : TerminalPalettes.porcelain
        beonux_terminal_set_theme(pointer, &theme)
    }

    func takeAnswers() -> Data {
        copyBytes { to, room in beonux_terminal_take_answers(pointer, to, room) }
    }

    func takeEvents() -> UInt32 {
        beonux_terminal_take_events(pointer)
    }

    var title: String {
        copyString { to, room in beonux_terminal_title(pointer, to, room) }
    }

    var lines: TerminalLines {
        let raw = beonux_terminal_lines(pointer)
        return TerminalLines(first: raw.first, top: raw.top, end: raw.end)
    }

    var cursor: TerminalCursor {
        let raw = beonux_terminal_cursor(pointer)
        return TerminalCursor(
            line: raw.line,
            column: raw.column,
            shape: raw.shape,
            isShown: raw.is_shown,
            blinks: raw.blinks
        )
    }

    func lineText(_ line: UInt64) -> String? {
        let needed = beonux_terminal_text(pointer, line, nil, 0)
        if needed < 0 { return nil }
        if needed == 0 { return "" }
        var buffer = [UInt8](repeating: 0, count: needed)
        _ = beonux_terminal_text(pointer, line, &buffer, needed)
        return String(decoding: buffer, as: UTF8.self)
    }

    func lineRuns(_ line: UInt64) -> [TerminalRun] {
        let needed = beonux_terminal_runs(pointer, line, nil, 0)
        if needed <= 0 { return [] }
        var buffer = [BeonuxRun](repeating: BeonuxRun(), count: needed)
        _ = beonux_terminal_runs(pointer, line, &buffer, needed)
        return buffer.map { raw in
            TerminalRun(
                bytes: Int(raw.bytes),
                columns: Int(raw.columns),
                link: raw.link,
                attributes: raw.attributes,
                underline: raw.underline,
                text: TerminalRGB(tuple: raw.text),
                ground: TerminalRGB(tuple: raw.ground),
                hasGround: raw.has_ground
            )
        }
    }

    func keyBytes(key: UInt32, held: UInt8) -> Data {
        copyBytes { to, room in beonux_terminal_key(pointer, key, held, to, room) }
    }

    func pasteBytes(_ text: String) -> Data {
        let bytes = Array(text.utf8)
        return bytes.withUnsafeBufferPointer { source in
            copyBytes { to, room in
                beonux_terminal_paste(pointer, source.baseAddress, source.count, to, room)
            }
        }
    }

    func blocks() -> [TerminalBlock] {
        let total = beonux_terminal_block_count(pointer)
        var list: [TerminalBlock] = []
        list.reserveCapacity(total)
        for offset in 0..<total {
            let raw = beonux_terminal_block_at(pointer, offset)
            let command = copyString { to, room in beonux_terminal_block_command(pointer, offset, to, room) }
            let folder = copyString { to, room in beonux_terminal_block_folder(pointer, offset, to, room) }
            list.append(
                TerminalBlock(
                    number: raw.number,
                    stage: TerminalBlockStage(rawValue: raw.stage) ?? .asking,
                    exitCode: raw.has_exit ? raw.exit : nil,
                    durationMs: raw.duration_ms,
                    command: command,
                    folder: folder
                )
            )
        }
        return list
    }

    func blocksJSON() -> String {
        let items = blocks().map { block in
            let exitField = block.exitCode.map(String.init) ?? "null"
            return "{\"number\":\(block.number),"
                + "\"stage\":\(block.stage.rawValue),"
                + "\"exit\":\(exitField),"
                + "\"duration_ms\":\(block.durationMs),"
                + "\"command\":\"\(TerminalEngine.escapeJSON(block.command))\","
                + "\"folder\":\"\(TerminalEngine.escapeJSON(block.folder))\"}"
        }
        return "[" + items.joined(separator: ",") + "]"
    }

    /// Classifies a shell command for agentic safety gates.
    static func classifyCommand(_ command: String) -> CommandSafety {
        let trimmed = command.trimmingCharacters(in: .whitespacesAndNewlines)
        let destructive = ["rm ", "sudo ", "dd ", "mkfs", "shutdown", "reboot", "chmod -R", "chown -R"]
        if destructive.contains(where: { trimmed.hasPrefix($0) || trimmed.contains(" \($0)") }) {
            return .destructiveNeedsApproval
        }
        let readPrefixes = ["ls", "pwd", "cat ", "echo ", "git status", "git log", "git diff", "uname", "whoami"]
        if readPrefixes.contains(where: { trimmed == $0 || trimmed.hasPrefix($0) }) {
            return .readOnly
        }
        return .localMutate
    }

    static func escapeJSON(_ text: String) -> String {
        text
            .replacingOccurrences(of: "\\", with: "\\\\")
            .replacingOccurrences(of: "\"", with: "\\\"")
            .replacingOccurrences(of: "\n", with: "\\n")
            .replacingOccurrences(of: "\r", with: "\\r")
            .replacingOccurrences(of: "\t", with: "\\t")
    }

    private func copyBytes(_ query: (UnsafeMutablePointer<UInt8>?, Int) -> Int) -> Data {
        let needed = query(nil, 0)
        if needed <= 0 || needed == Int.max { return Data() }
        var buffer = [UInt8](repeating: 0, count: needed)
        _ = buffer.withUnsafeMutableBufferPointer { query($0.baseAddress, needed) }
        return Data(buffer)
    }

    private func copyString(_ query: (UnsafeMutablePointer<UInt8>?, Int) -> Int) -> String {
        String(decoding: copyBytes(query), as: UTF8.self)
    }
}
