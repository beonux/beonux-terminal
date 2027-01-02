// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import AppKit
import Foundation

/// One rendered line ready for display.
struct RenderedLine: Identifiable, Equatable, Sendable {
    let number: UInt64
    let text: String
    let runs: [TerminalRun]

    var id: UInt64 { number }
}

/// Window state for the native macOS Beonux Terminal.
@MainActor
final class TerminalModel: ObservableObject {
    @Published private(set) var visibleLines: [RenderedLine] = []
    @Published private(set) var cursor: TerminalCursor
    @Published private(set) var windowTitle: String = "Terminal"
    @Published private(set) var blocks: [TerminalBlock] = []
    @Published var showBlocks: Bool = false
    @Published var showSearch: Bool = false
    @Published var showAppMenu: Bool = false
    @Published var searchQuery: String = ""
    @Published private(set) var rows: UInt16 = 24
    @Published private(set) var columns: UInt16 = 80

    let engine: TerminalEngine
    private var pty: PTYSession?

    init(rows: UInt16 = 24, columns: UInt16 = 80, dark: Bool = true, startShell: Bool = false) {
        self.rows = rows
        self.columns = columns
        engine = TerminalEngine(rows: rows, columns: columns, dark: dark)
        cursor = engine.cursor
        refreshSnapshot()
        if startShell {
            launchShell(workingDirectory: nil)
        }
    }

    func launchShell(workingDirectory: URL?) {
        pty = try? PTYSession(
            rows: rows,
            columns: columns,
            workingDirectory: workingDirectory,
            onOutput: { [weak self] data in
                Task { @MainActor in
                    self?.receiveBytes(data)
                }
            },
            onExit: { [weak self] status in
                Task { @MainActor in
                    self?.receiveBytes(Data("\r\n[process exited with status \(status)]\r\n".utf8))
                }
            }
        )
    }

    func stopShell() {
        pty = nil
    }

    func receiveBytes(_ data: Data) {
        engine.writeBytes(data)
        let answers = engine.takeAnswers()
        if !answers.isEmpty {
            pty?.send(answers)
        }
        let events = engine.takeEvents()
        if (events & 2) != 0 {
            let nextTitle = engine.title
            if !nextTitle.isEmpty {
                windowTitle = nextTitle
            }
        }
        refreshSnapshot()
    }

    func sendKey(code: UInt32, held: UInt8) {
        let bytes = engine.keyBytes(key: code, held: held)
        pty?.send(bytes)
    }

    func pasteText(_ text: String) {
        let bytes = engine.pasteBytes(text)
        pty?.send(bytes)
    }

    func resizeGrid(rows: UInt16, columns: UInt16) {
        let clampedRows = max(4, rows)
        let clampedCols = max(20, columns)
        guard clampedRows != self.rows || clampedCols != self.columns else { return }
        self.rows = clampedRows
        self.columns = clampedCols
        engine.resize(rows: clampedRows, columns: clampedCols)
        pty?.resize(rows: clampedRows, columns: clampedCols)
        refreshSnapshot()
    }

    func setDarkTheme(_ dark: Bool) {
        engine.setDarkTheme(dark)
        refreshSnapshot()
    }

    func matchingLineNumbers() -> [UInt64] {
        let needle = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !needle.isEmpty else { return [] }
        let bounds = engine.lines
        var hits: [UInt64] = []
        if bounds.end > bounds.first {
            for line in bounds.first..<bounds.end {
                if let text = engine.lineText(line), text.localizedCaseInsensitiveContains(needle) {
                    hits.append(line)
                }
            }
        }
        return hits
    }

    @discardableResult
    func applyDeepLink(_ url: URL) -> Bool {
        guard url.scheme == "beonux", url.host == "terminal" else { return false }
        let components = URLComponents(url: url, resolvingAgainstBaseURL: false)
        if let cwd = components?.queryItems?.first(where: { $0.name == "cwd" })?.value, !cwd.isEmpty {
            launchShell(workingDirectory: URL(fileURLWithPath: cwd))
            return true
        }
        return false
    }

    func refreshSnapshot() {
        let bounds = engine.lines
        var rendered: [RenderedLine] = []
        if bounds.end > bounds.top {
            rendered.reserveCapacity(Int(bounds.end - bounds.top))
            for line in bounds.top..<bounds.end {
                let text = engine.lineText(line) ?? ""
                let runs = engine.lineRuns(line)
                rendered.append(RenderedLine(number: line, text: text, runs: runs))
            }
        }
        visibleLines = rendered
        cursor = engine.cursor
        blocks = engine.blocks()
    }

    /// Headless CLI `--run-json COMMAND` returning a structured JSON execution receipt.
    nonisolated static func evaluateCommandLine(_ arguments: [String]) -> (code: Int32, output: String)? {
        guard arguments.count == 2, arguments[0] == "--run-json" else { return nil }
        let command = arguments[1]
        let safety = TerminalEngine.classifyCommand(command)
        let start = DispatchTime.now().uptimeNanoseconds
        let proc = Process()
        proc.executableURL = URL(fileURLWithPath: "/bin/sh")
        proc.arguments = ["-c", command]
        let pipe = Pipe()
        proc.standardOutput = pipe
        proc.standardError = pipe
        do {
            try proc.run()
            proc.waitUntilExit()
        } catch {
            return (1, "{\"ok\":false,\"error\":\"\(TerminalEngine.escapeJSON(error.localizedDescription))\"}")
        }
        let elapsedMs = (DispatchTime.now().uptimeNanoseconds - start) / 1_000_000
        let output = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        let safetyName = switch safety {
        case .readOnly: "read_only"
        case .localMutate: "local_mutate"
        case .destructiveNeedsApproval: "destructive"
        }
        let ok = proc.terminationStatus == 0
        let json = "{\"ok\":\(ok),\"exit\":\(proc.terminationStatus),"
            + "\"duration_ms\":\(elapsedMs),\"safety\":\"\(safetyName)\","
            + "\"command\":\"\(TerminalEngine.escapeJSON(command))\","
            + "\"output\":\"\(TerminalEngine.escapeJSON(output))\"}"
        return (proc.terminationStatus, json)
    }
}
