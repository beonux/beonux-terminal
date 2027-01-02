// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import Foundation

private func verifyEqual<Value: Equatable>(
    _ actual: Value,
    _ expected: Value,
    _ message: String = "",
    file: String = #file,
    line: Int = #line
) {
    if actual != expected {
        fputs("FAIL \(file):\(line): \(message) expected \(expected), got \(actual)\n", stderr)
        Foundation.exit(EXIT_FAILURE)
    }
}

private func verifyTrue(
    _ condition: Bool,
    _ message: String,
    file: String = #file,
    line: Int = #line
) {
    if !condition {
        fputs("FAIL \(file):\(line): \(message)\n", stderr)
        Foundation.exit(EXIT_FAILURE)
    }
}

private func engineWritesLinesRunsAndCursorAcrossBorder() {
    let engine = TerminalEngine(rows: 5, columns: 20, keptLines: 100, dark: true)
    engine.writeString("\u{1b}[1mhello\u{1b}[m world\r\nsecond")
    verifyEqual(engine.lineText(0), "hello world")
    verifyEqual(engine.lineText(1), "second")
    verifyEqual(engine.lineText(999), nil)

    let runs = engine.lineRuns(0)
    verifyTrue(runs.count >= 2, "styled line returns multiple runs")
    verifyEqual(runs[0].attributes & 1, 1, "first run is bold")
    verifyEqual(engine.cursor.line, 1)
    verifyEqual(engine.cursor.column, 6)
    verifyTrue(engine.cursor.isShown, "cursor is shown by default")

    engine.resize(rows: 3, columns: 10)
    engine.setDarkTheme(false)
    let keyData = engine.keyBytes(key: 0x110000, held: 0)
    verifyEqual(keyData, Data([0x0D]), "Enter encodes as CR")
    let pasteData = engine.pasteBytes("abc")
    verifyEqual(String(decoding: pasteData, as: UTF8.self), "abc")
}

private func structuredBlocksAndSafetyClassificationWork() {
    let engine = TerminalEngine(rows: 5, columns: 40, keptLines: 100, dark: true)
    engine.writeString(
        "\u{1b}]7;file://host/tmp/demo\u{07}"
            + "\u{1b}]133;A\u{07}$ \u{1b}]133;B\u{07}echo hi\u{1b}]133;C\u{07}hi\r\n"
            + "\u{1b}]133;D;0\u{07}"
    )
    let blocks = engine.blocks()
    verifyEqual(blocks.count, 1)
    verifyEqual(blocks[0].id, 1)
    verifyEqual(blocks[0].stage, .ended)
    verifyEqual(blocks[0].exitCode, 0)
    verifyEqual(blocks[0].command, "echo hi")
    verifyEqual(blocks[0].folder, "/tmp/demo")
    verifyTrue(engine.blocksJSON().contains("\"command\":\"echo hi\""), "blocksJSON exports command")

    verifyEqual(TerminalEngine.classifyCommand("ls -la"), .readOnly)
    verifyEqual(TerminalEngine.classifyCommand("cargo build"), .localMutate)
    verifyEqual(TerminalEngine.classifyCommand("rm -rf /tmp/foo"), .destructiveNeedsApproval)
    verifyEqual(TerminalEngine.classifyCommand("sudo reboot"), .destructiveNeedsApproval)
}

@MainActor
private func terminalModelSearchTitleResizeAndCommandLineWork() {
    let model = TerminalModel(rows: 6, columns: 40, dark: true, startShell: false)
    model.receiveBytes(Data("\u{1b}]2;Build Shell\u{07}\u{1b}[6nalpha\r\nbeta\r\nalpha two".utf8))
    verifyEqual(model.windowTitle, "Build Shell")
    verifyEqual(model.visibleLines.count, 6)
    verifyEqual(model.visibleLines[0].text, "alpha")
    verifyEqual(model.visibleLines[2].text, "alpha two")

    model.searchQuery = "alpha"
    verifyEqual(model.matchingLineNumbers(), [0, 2])
    model.searchQuery = ""
    verifyEqual(model.matchingLineNumbers(), [])

    model.resizeGrid(rows: 10, columns: 60)
    verifyEqual(model.rows, 10)
    verifyEqual(model.columns, 60)
    model.resizeGrid(rows: 10, columns: 60)
    model.setDarkTheme(false)
    model.setDarkTheme(true)
    model.sendKey(code: 0x110000, held: 0)
    model.pasteText("hello")
    verifyTrue(!model.applyDeepLink(URL(string: "https://beonux.com")!), "non-beonux URI rejected")
    verifyTrue(!model.applyDeepLink(URL(string: "beonux://calculator/open")!), "other host rejected")
    verifyTrue(!model.applyDeepLink(URL(string: "beonux://terminal/open")!), "empty cwd returns false")
    verifyTrue(model.applyDeepLink(URL(string: "beonux://terminal/open?cwd=/tmp")!), "terminal cwd deep link accepted")
    model.sendKey(code: 0x110000, held: 0)
    model.pasteText("exit\n")
    model.stopShell()

    let outcome = TerminalModel.evaluateCommandLine(["--run-json", "echo ok"])
    verifyEqual(outcome?.code, 0)
    verifyTrue(outcome?.output.contains("\"ok\":true") == true, "CLI receipt reports ok:true")
    verifyTrue(outcome?.output.contains("\"safety\":\"read_only\"") == true, "echo is read_only")
    let failed = TerminalModel.evaluateCommandLine(["--run-json", "exit 7"])
    verifyEqual(failed?.code, 7)
    verifyTrue(failed?.output.contains("\"ok\":false") == true, "CLI receipt reports ok:false on non-zero exit")
    verifyEqual(TerminalModel.evaluateCommandLine(["--run-json"])?.code, nil)
    verifyEqual(TerminalModel.evaluateCommandLine([])?.code, nil)
}

@main
struct TerminalTestRunner {
    @MainActor
    static func main() {
        let suite: [(String, @MainActor () -> Void)] = [
            ("engine writes lines runs and cursor across border", engineWritesLinesRunsAndCursorAcrossBorder),
            ("structured blocks and safety classification work", structuredBlocksAndSafetyClassificationWork),
            ("terminal model search title resize and command line work", terminalModelSearchTitleResizeAndCommandLineWork),
        ]
        for (name, check) in suite {
            check()
            print("ok    \(name)")
        }
    }
}
