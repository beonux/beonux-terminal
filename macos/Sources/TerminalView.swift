// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import AppKit
import BeonuxTerminalBorder
import SwiftUI

/// Exact Beonux golden-step constants for `beonux-terminal` on macOS.
enum TerminalGolden {
    static let hairline: CGFloat = 1
    static let gap: CGFloat = 5
    static let innerPad: CGFloat = 8
    static let outerPad: CGFloat = 13
    static let logoSize: CGFloat = 21
    static let macSafeTop: CGFloat = 21
    static let controlMin: CGFloat = 34
    static let hitTarget: CGFloat = 44
    static let blocksWidth: CGFloat = 233
    static let menuWidth: CGFloat = 233
    static let idealWidth: CGFloat = 780
    static let idealHeight: CGFloat = 482
}

/// Exact Beonux WCAG AAA window theme (`DUSK` / `PORCELAIN`).
struct TerminalWindowTheme {
    let page: Color
    let card: Color
    let raised: Color
    let text: Color
    let quiet: Color
    let accent: Color
    let ink: Color
    let danger: Color
    let edge: Color
    let rim: Color
    let pageNSColor: NSColor

    static let dusk = TerminalWindowTheme(
        page: rgbColor(0x0D0D18),
        card: rgbColor(0x16172A),
        raised: rgbColor(0x1D1E33),
        text: rgbColor(0xF1F0F8),
        quiet: rgbColor(0xB4B4CE),
        accent: rgbColor(0xACB2FF),
        ink: rgbColor(0x0D0D18),
        danger: rgbColor(0xFFA9A3),
        edge: rgbColor(0x7E80A8),
        rim: Color(red: 168.0 / 255.0, green: 172.0 / 255.0, blue: 230.0 / 255.0, opacity: 0.18),
        pageNSColor: NSColor(srgbRed: 13 / 255, green: 13 / 255, blue: 24 / 255, alpha: 1)
    )

    static let porcelain = TerminalWindowTheme(
        page: rgbColor(0xF2ECE3),
        card: rgbColor(0xFBF8F3),
        raised: rgbColor(0xFFFFFF),
        text: rgbColor(0x2A2320),
        quiet: rgbColor(0x4A403A),
        accent: rgbColor(0x3E429A),
        ink: rgbColor(0xFFFFFF),
        danger: rgbColor(0x8C1D18),
        edge: rgbColor(0x85776B),
        rim: Color(red: 74.0 / 255.0, green: 58.0 / 255.0, blue: 46.0 / 255.0, opacity: 0.18),
        pageNSColor: NSColor(srgbRed: 242 / 255, green: 236 / 255, blue: 227 / 255, alpha: 1)
    )

    static func forScheme(_ scheme: ColorScheme) -> TerminalWindowTheme {
        scheme == .dark ? .dusk : .porcelain
    }
}

private func rgbColor(_ hex: UInt32) -> Color {
    Color(
        red: Double((hex >> 16) & 0xFF) / 255.0,
        green: Double((hex >> 8) & 0xFF) / 255.0,
        blue: Double(hex & 0xFF) / 255.0
    )
}

/// Native macOS Beonux Terminal window.
struct TerminalView: View {
    @ObservedObject var model: TerminalModel
    @Environment(\.colorScheme) private var colorScheme

    private var theme: TerminalWindowTheme {
        TerminalWindowTheme.forScheme(colorScheme)
    }

    var body: some View {
        VStack(spacing: 0) {
            topBar
            if model.showSearch {
                searchBar
            }
            HStack(spacing: 0) {
                terminalGrid
                if model.showBlocks {
                    Rectangle().fill(theme.rim).frame(width: TerminalGolden.hairline)
                    blocksSidebar
                }
            }
        }
        .background(theme.page.ignoresSafeArea())
        .background(
            TerminalWindowBridge(
                backgroundColor: theme.pageNSColor,
                model: model
            )
        )
        .onChange(of: colorScheme) { _, newScheme in
            model.setDarkTheme(newScheme == .dark)
        }
        .frame(
            minWidth: 420,
            idealWidth: TerminalGolden.idealWidth,
            minHeight: 300,
            idealHeight: TerminalGolden.idealHeight
        )
    }

    private var topBar: some View {
        HStack(spacing: TerminalGolden.gap) {
            Button {
                model.showAppMenu.toggle()
            } label: {
                Text("b")
                    .font(.system(size: 18, weight: .bold))
                    .foregroundStyle(theme.text)
                    .frame(width: TerminalGolden.hitTarget, height: TerminalGolden.hitTarget)
            }
            .buttonStyle(.plain)
            .help("App menu")
            .popover(isPresented: $model.showAppMenu, arrowEdge: .bottom) {
                appMenuPopover
            }

            Text(model.windowTitle)
                .font(.system(size: 13, weight: .medium))
                .foregroundStyle(theme.quiet)
                .lineLimit(1)

            Spacer()

            Button {
                model.showSearch.toggle()
            } label: {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 16, weight: .medium))
                    .foregroundStyle(model.showSearch ? theme.ink : theme.text)
                    .frame(width: TerminalGolden.controlMin, height: TerminalGolden.controlMin)
                    .background(model.showSearch ? theme.accent : Color.clear)
                    .clipShape(Circle())
                    .frame(width: TerminalGolden.hitTarget, height: TerminalGolden.hitTarget)
            }
            .buttonStyle(.plain)
            .help("Search")

            Button {
                model.showBlocks.toggle()
            } label: {
                Image(systemName: "rectangle.stack")
                    .font(.system(size: 16, weight: .medium))
                    .foregroundStyle(model.showBlocks ? theme.ink : theme.text)
                    .frame(width: TerminalGolden.controlMin, height: TerminalGolden.controlMin)
                    .background(model.showBlocks ? theme.accent : Color.clear)
                    .clipShape(Circle())
                    .frame(width: TerminalGolden.hitTarget, height: TerminalGolden.hitTarget)
            }
            .buttonStyle(.plain)
            .help("Command blocks")
        }
        .padding(.horizontal, TerminalGolden.outerPad)
        .padding(.top, TerminalGolden.macSafeTop)
        .padding(.bottom, TerminalGolden.gap)
    }

    private var appMenuPopover: some View {
        VStack(alignment: .leading, spacing: 2) {
            menuRow("Find", shortcut: "⌘ F") {
                model.showAppMenu = false
                model.showSearch.toggle()
            }
            menuRow("Command Blocks", shortcut: "⌘ B") {
                model.showAppMenu = false
                model.showBlocks.toggle()
            }
            menuRow("Paste", shortcut: "⌘ V") {
                model.showAppMenu = false
                if let text = NSPasteboard.general.string(forType: .string) {
                    model.pasteText(text)
                }
            }
            Rectangle().fill(theme.rim).frame(height: 1).padding(.vertical, 3)
            menuRow("About Terminal", shortcut: "") {
                model.showAppMenu = false
                NSApp.orderFrontStandardAboutPanel(nil)
            }
            menuRow("Quit Terminal", shortcut: "⌘ Q") {
                model.showAppMenu = false
                NSApp.terminate(nil)
            }
        }
        .padding(TerminalGolden.gap)
        .frame(minWidth: TerminalGolden.menuWidth)
        .fixedSize(horizontal: true, vertical: true)
        .background(theme.card)
        .clipShape(RoundedRectangle(cornerRadius: TerminalGolden.outerPad))
        .overlay(RoundedRectangle(cornerRadius: TerminalGolden.outerPad).strokeBorder(theme.edge, lineWidth: 1))
    }

    private func menuRow(_ title: String, shortcut: String, perform: @escaping () -> Void) -> some View {
        Button(action: perform) {
            HStack(spacing: TerminalGolden.outerPad) {
                Text(title).font(.system(size: 13))
                Spacer(minLength: TerminalGolden.outerPad)
                if !shortcut.isEmpty {
                    Text(shortcut).font(.system(size: 11)).foregroundStyle(theme.quiet)
                }
            }
            .foregroundStyle(theme.text)
            .padding(.horizontal, TerminalGolden.outerPad)
            .frame(minHeight: TerminalGolden.controlMin)
        }
        .buttonStyle(.plain)
    }

    private var searchBar: some View {
        HStack(spacing: TerminalGolden.innerPad) {
            TextField("Find in terminal…", text: $model.searchQuery)
                .textFieldStyle(.plain)
                .font(.system(size: 13))
                .foregroundStyle(theme.text)
                .padding(.horizontal, TerminalGolden.innerPad)
                .frame(minHeight: TerminalGolden.controlMin)
                .background(theme.raised)
                .clipShape(RoundedRectangle(cornerRadius: TerminalGolden.innerPad))
                .overlay(RoundedRectangle(cornerRadius: TerminalGolden.innerPad).strokeBorder(theme.edge, lineWidth: 1))
            Text("\(model.matchingLineNumbers().count)")
                .font(.system(size: 11))
                .monospacedDigit()
                .foregroundStyle(theme.quiet)
        }
        .padding(.horizontal, TerminalGolden.outerPad)
        .padding(.bottom, TerminalGolden.gap)
    }

    private var terminalGrid: some View {
        GeometryReader { geometry in
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(model.visibleLines) { line in
                            let isHit = !model.searchQuery.isEmpty
                                && line.text.localizedCaseInsensitiveContains(model.searchQuery)
                            let isCursorLine = model.cursor.isShown && line.number == model.cursor.line
                            HStack(spacing: 0) {
                                Text(line.text.isEmpty ? " " : line.text)
                                    .font(.system(size: 13, design: .monospaced))
                                    .foregroundStyle(theme.text)
                                if isCursorLine {
                                    Rectangle()
                                        .fill(theme.accent)
                                        .frame(width: 7, height: 15)
                                        .padding(.leading, 1)
                                }
                                Spacer(minLength: 0)
                            }
                            .background(isHit ? theme.accent.opacity(0.22) : Color.clear)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .textSelection(.enabled)
                            .id(line.number)
                        }
                    }
                    .padding(.horizontal, TerminalGolden.outerPad)
                    .padding(.bottom, TerminalGolden.outerPad)
                }
                .onChange(of: model.visibleLines.last?.number) { _, lastLine in
                    if let lastLine {
                        proxy.scrollTo(lastLine, anchor: .bottom)
                    }
                }
            }
            .onAppear {
                resizeGridForCanvas(geometry.size)
            }
            .onChange(of: geometry.size) { _, nextSize in
                resizeGridForCanvas(nextSize)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func resizeGridForCanvas(_ size: CGSize) {
        let usableWidth = max(160, size.width - TerminalGolden.outerPad * 2)
        let usableHeight = max(72, size.height - TerminalGolden.outerPad)
        let nextCols = UInt16(max(20, Int(usableWidth / 7.8)))
        let nextRows = UInt16(max(4, Int(usableHeight / 17.5)))
        model.resizeGrid(rows: nextRows, columns: nextCols)
    }

    private var blocksSidebar: some View {
        VStack(alignment: .leading, spacing: TerminalGolden.gap) {
            Text("Command Blocks")
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(theme.text)
                .padding(.horizontal, TerminalGolden.outerPad)
                .padding(.top, TerminalGolden.innerPad)
            if model.blocks.isEmpty {
                Spacer()
                Text("Structured OSC 133 command blocks appear here.")
                    .font(.system(size: 11))
                    .foregroundStyle(theme.quiet)
                    .padding(TerminalGolden.outerPad)
                Spacer()
            } else {
                ScrollView {
                    LazyVStack(spacing: TerminalGolden.gap) {
                        ForEach(model.blocks.reversed()) { block in
                            VStack(alignment: .leading, spacing: 3) {
                                HStack {
                                    Text(block.command.isEmpty ? "(prompt)" : block.command)
                                        .font(.system(size: 12, weight: .medium, design: .monospaced))
                                        .foregroundStyle(theme.text)
                                        .lineLimit(1)
                                    Spacer()
                                    if let code = block.exitCode {
                                        Text("\(code)")
                                            .font(.system(size: 11, weight: .semibold))
                                            .foregroundStyle(code == 0 ? theme.accent : theme.danger)
                                    }
                                    Button(action: {
                                        NSPasteboard.general.clearContents()
                                        NSPasteboard.general.setString(block.command, forType: .string)
                                    }) {
                                        Image(systemName: "doc.on.doc")
                                            .font(.system(size: 10))
                                            .foregroundStyle(theme.quiet)
                                    }
                                    .buttonStyle(.plain)
                                    .accessibilityLabel("Copy command")
                                }
                                Text("\(block.durationMs) ms")
                                    .font(.system(size: 11))
                                    .foregroundStyle(theme.quiet)
                            }
                            .padding(TerminalGolden.innerPad)
                            .background(theme.card)
                            .clipShape(RoundedRectangle(cornerRadius: TerminalGolden.innerPad))
                        }
                    }
                    .padding(.horizontal, TerminalGolden.innerPad)
                }
            }
        }
        .frame(width: TerminalGolden.blocksWidth)
        .background(theme.page)
    }
}

/// Bridges native macOS window chrome and raw keyboard input to `TerminalModel`.
private struct TerminalWindowBridge: NSViewRepresentable {
    let backgroundColor: NSColor
    let model: TerminalModel

    func makeCoordinator() -> Coordinator {
        Coordinator(model: model)
    }

    func makeNSView(context: Context) -> NSView {
        let view = NSView(frame: .zero)
        context.coordinator.installMonitor()
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {
        DispatchQueue.main.async {
            guard let window = view.window else { return }
            window.titlebarAppearsTransparent = true
            window.titleVisibility = .hidden
            window.backgroundColor = backgroundColor
        }
    }

    final class Coordinator {
        private let model: TerminalModel
        private var monitor: Any?

        init(model: TerminalModel) {
            self.model = model
        }

        deinit {
            if let monitor {
                NSEvent.removeMonitor(monitor)
            }
        }

        func installMonitor() {
            guard monitor == nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
                guard let self else { return event }
                if NSApp.keyWindow?.firstResponder is NSTextView {
                    return event
                }
                if event.modifierFlags.contains(.command) {
                    return event
                }
                if event.keyCode == 109 {
                    Task { @MainActor in self.model.showAppMenu.toggle() }
                    return nil
                }
                if let code = self.keyCode(for: event) {
                    let held = self.modifierMask(from: event.modifierFlags)
                    Task { @MainActor in self.model.sendKey(code: code, held: held) }
                    return nil
                }
                return event
            }
        }

        private func modifierMask(from flags: NSEvent.ModifierFlags) -> UInt8 {
            var mask: UInt8 = 0
            if flags.contains(.shift) { mask |= 1 }
            if flags.contains(.option) { mask |= 2 }
            if flags.contains(.control) { mask |= 4 }
            if flags.contains(.command) { mask |= 8 }
            return mask
        }

        private func keyCode(for event: NSEvent) -> UInt32? {
            switch event.keyCode {
            case 36, 76: return UInt32(BEONUX_KEY_ENTER)
            case 48: return UInt32(BEONUX_KEY_TAB)
            case 51: return UInt32(BEONUX_KEY_BACKSPACE)
            case 53: return UInt32(BEONUX_KEY_ESCAPE)
            case 126: return UInt32(BEONUX_KEY_UP)
            case 125: return UInt32(BEONUX_KEY_DOWN)
            case 124: return UInt32(BEONUX_KEY_RIGHT)
            case 123: return UInt32(BEONUX_KEY_LEFT)
            default:
                return event.characters?.unicodeScalars.first?.value
            }
        }
    }
}
