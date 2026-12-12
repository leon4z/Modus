// System translation needs a visible SwiftUI host for Apple's language download permission sheet.
import AppKit
import SwiftUI
import Translation

private typealias Reply = @convention(c) (UInt64, UnsafePointer<CChar>?) -> Void

@_cdecl("modus_system_translate")
func systemTranslate(_ id: UInt64, _ json: UnsafePointer<CChar>, _ intoChinese: Bool,
                     _ reply: @escaping @convention(c) (UInt64, UnsafePointer<CChar>?) -> Void) {
    guard #available(macOS 15.0, *) else {
        reply(id, "system_unsupported")
        return
    }
    guard let parts = try? JSONDecoder().decode([String].self, from: Data(String(cString: json).utf8)) else {
        reply(id, "system_failed")
        return
    }
    DispatchQueue.main.async {
        TranslationWindow.start(parts, intoChinese, id, reply)
    }
}

@available(macOS 15.0, *)
@MainActor
private final class TranslationWindow: NSObject, NSWindowDelegate {
    private static var active: TranslationWindow?
    private let panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 340, height: 112),
                                styleMask: [.titled, .closable], backing: .buffered, defer: false)
    private let id: UInt64
    private let reply: Reply
    private var started = false

    private init(_ id: UInt64, _ reply: @escaping Reply) {
        self.id = id
        self.reply = reply
    }

    static func start(_ parts: [String], _ intoChinese: Bool, _ id: UInt64, _ reply: @escaping Reply) {
        guard active == nil else { reply(id, "system_busy"); return }
        let owner = TranslationWindow(id, reply)
        active = owner
        let source = Locale.Language(identifier: intoChinese ? "en" : "zh-Hans")
        let target = Locale.Language(identifier: intoChinese ? "zh-Hans" : "en")
        let zh = Locale.preferredLanguages.first?.hasPrefix("zh") == true
        let view = VStack(spacing: 12) {
            ProgressView().controlSize(.small)
            Text(zh ? "正在使用系统翻译…" : "Translating on this Mac…")
            Button(zh ? "取消" : "Cancel") { [weak owner] in owner?.finish("system_cancelled") }
                .keyboardShortcut(.cancelAction)
        }
        .frame(width: 340, height: 112)
        .translationTask(source: source, target: target) { [weak owner] session in
            await owner?.translate(parts, using: session)
        }
        owner.panel.title = "Modus"
        owner.panel.isReleasedWhenClosed = false
        owner.panel.delegate = owner
        owner.panel.contentView = NSHostingView(rootView: view)
        owner.panel.center()
        owner.panel.makeKeyAndOrderFront(nil)
    }

    private func translate(_ parts: [String], using session: TranslationSession) async {
        guard Self.active === self, !started else { return }
        started = true
        do {
            try await session.prepareTranslation()
            var output = [String]()
            for offset in stride(from: 0, to: parts.count, by: 64) {
                guard Self.active === self else { return }
                let batch = parts[offset..<min(offset + 64, parts.count)].map {
                    TranslationSession.Request(sourceText: $0)
                }
                let results = try await session.translations(from: batch)
                output.append(contentsOf: results.map(\.targetText))
            }
            finish(String(decoding: try JSONEncoder().encode(output), as: UTF8.self))
        } catch is CancellationError {
            finish("system_cancelled")
        } catch {
            finish("system_failed")
        }
    }

    func windowWillClose(_ notification: Notification) {
        finish("system_cancelled", close: false)
    }

    private func finish(_ result: String, close: Bool = true) {
        guard Self.active === self else { return }
        Self.active = nil
        panel.delegate = nil
        if close { panel.close() }
        panel.contentView = nil
        result.withCString { reply(id, $0) }
    }
}
