// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import AppKit
import SwiftUI

let arguments = Array(CommandLine.arguments.dropFirst())
if let outcome = TerminalModel.evaluateCommandLine(arguments) {
    print(outcome.output)
    Foundation.exit(outcome.code)
}

BeonuxTerminalApp.main()

struct BeonuxTerminalApp: App {
    @StateObject private var model = TerminalModel(startShell: true)

    var body: some Scene {
        WindowGroup("Terminal") {
            TerminalView(model: model)
                .onOpenURL { url in
                    _ = model.applyDeepLink(url)
                }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: TerminalGolden.idealWidth, height: TerminalGolden.idealHeight)
        .commands {
            CommandGroup(after: .pasteboard) {
                Button("Paste") {
                    if let text = NSPasteboard.general.string(forType: .string) {
                        model.pasteText(text)
                    }
                }
                .keyboardShortcut("v", modifiers: .command)
            }
            CommandMenu("Terminal") {
                Button("Find") {
                    model.showSearch.toggle()
                }
                .keyboardShortcut("f", modifiers: .command)

                Button("Command Blocks") {
                    model.showBlocks.toggle()
                }
                .keyboardShortcut("b", modifiers: .command)
            }
        }
    }
}
