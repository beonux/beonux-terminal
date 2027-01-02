// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import Darwin
import Foundation

/// Manages a live macOS PTY shell (`$SHELL`) connected to `TerminalEngine`.
final class PTYSession {
    private let masterHandle: FileHandle
    private let process: Process

    init(
        rows: UInt16,
        columns: UInt16,
        workingDirectory: URL? = nil,
        onOutput: @escaping @Sendable (Data) -> Void,
        onExit: @escaping @Sendable (Int32) -> Void
    ) throws {
        var master: Int32 = 0
        var slave: Int32 = 0
        var size = winsize(ws_row: rows, ws_col: columns, ws_xpixel: 0, ws_ypixel: 0)
        guard openpty(&master, &slave, nil, nil, &size) == 0 else {
            throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
        }
        masterHandle = FileHandle(fileDescriptor: master, closeOnDealloc: true)
        let slaveHandle = FileHandle(fileDescriptor: slave, closeOnDealloc: true)

        let shellPath = ProcessInfo.processInfo.environment["SHELL"] ?? "/bin/zsh"
        let child = Process()
        child.executableURL = URL(fileURLWithPath: shellPath)
        child.arguments = ["-l"]
        if let workingDirectory {
            child.currentDirectoryURL = workingDirectory
        }
        var env = ProcessInfo.processInfo.environment
        env["TERM"] = "xterm-256color"
        env["COLORTERM"] = "truecolor"
        env["TERM_PROGRAM"] = "BeonuxTerminal"
        child.environment = env
        child.standardInput = slaveHandle
        child.standardOutput = slaveHandle
        child.standardError = slaveHandle
        child.terminationHandler = { ended in
            onExit(ended.terminationStatus)
        }

        masterHandle.readabilityHandler = { handle in
            let chunk = handle.availableData
            if !chunk.isEmpty {
                onOutput(chunk)
            }
        }
        try child.run()
        try? slaveHandle.close()
        process = child
    }

    deinit {
        masterHandle.readabilityHandler = nil
        if process.isRunning {
            process.terminate()
        }
    }

    func send(_ data: Data) {
        guard !data.isEmpty else { return }
        try? masterHandle.write(contentsOf: data)
    }

    func resize(rows: UInt16, columns: UInt16) {
        var size = winsize(ws_row: rows, ws_col: columns, ws_xpixel: 0, ws_ypixel: 0)
        _ = ioctl(masterHandle.fileDescriptor, TIOCSWINSZ, &size)
    }
}
