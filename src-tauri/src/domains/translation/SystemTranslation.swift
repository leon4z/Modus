// System translation needs a SwiftUI host. It stays hidden unless Apple's language download permission sheet needs a window.
import AppKit
import SwiftUI
import Translation

private typealias Reply = @convention(c) (UInt64, UnsafePointer<CChar>?) -> Void

@available(macOS 15.0, *)
private let english = Locale.Language(identifier: "en")
@available(macOS 15.0, *)
private let chinese = Locale.Language(identifier: "zh-Hans")

@_cdecl("modus_system_translation_status")
func systemTranslationStatus(_ id: UInt64,
                             _ reply: @escaping @convention(c) (UInt64, UnsafePointer<CChar>?) -> Void) {
    guard #available(macOS 15.0, *) else {
        reply(id, "system_unsupported")
        return
    }
    // This query never creates a session, requests permission, or starts a download.
    Task {
        switch await LanguageAvailability().status(from: english, to: chinese) {
        case .installed: reply(id, "installed")
        case .supported: reply(id, "download_required")
        case .unsupported: reply(id, "system_unavailable")
        @unknown default: reply(id, "system_failed")
        }
    }
}

@_cdecl("modus_system_translate")
func systemTranslate(_ id: UInt64, _ json: UnsafePointer<CChar>, _ intoChinese: Bool,
                     _ uiLanguage: UnsafePointer<CChar>,
                     _ reply: @escaping @convention(c) (UInt64, UnsafePointer<CChar>?) -> Void) {
    guard #available(macOS 15.0, *) else {
        reply(id, "system_unsupported")
        return
    }
    guard let parts = try? JSONDecoder().decode([String].self, from: Data(String(cString: json).utf8)) else {
        reply(id, "system_failed")
        return
    }
    let preference = String(cString: uiLanguage)
    let zh = preference == "system" ? Locale.preferredLanguages.first?.hasPrefix("en") != true : preference == "zh"
    DispatchQueue.main.async {
        TranslationWindow.start(parts, intoChinese, zh, id, reply)
    }
}

@available(macOS 15.0, *)
@MainActor
private final class TranslationWindow: NSObject, NSWindowDelegate, ObservableObject {
    private static var active: TranslationWindow?
    private let panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 380, height: 136),
                                styleMask: [.titled, .closable], backing: .buffered, defer: false)
    private let id: UInt64
    private let reply: Reply
    private var started = false
    private enum Phase: String { case preparing, downloading, translating }
    @Published private var phase = Phase.preparing

    private init(_ id: UInt64, _ reply: @escaping Reply) {
        self.id = id
        self.reply = reply
    }

    private struct Content: View {
        @ObservedObject var owner: TranslationWindow
        let zh: Bool

        private var message: String {
            switch owner.phase {
            case .preparing: return zh ? "正在准备系统翻译…" : "Preparing system translation…"
            case .downloading:
                return zh ? "请在系统窗口确认下载中英文语言包。\n下载完成后会自动翻译。" :
                    "Confirm the language download in macOS.\nTranslation will start when both packs are ready."
            case .translating: return zh ? "正在使用系统翻译…" : "Translating on this Mac…"
            }
        }

        var body: some View {
            VStack(spacing: 12) {
                ProgressView().controlSize(.small)
                Text(verbatim: message).multilineTextAlignment(.center)
                Button(zh ? "取消" : "Cancel") { owner.finish("system_cancelled") }
                    .keyboardShortcut(.cancelAction)
            }
            .frame(width: 380, height: 136)
        }
    }

    static func start(_ parts: [String], _ intoChinese: Bool, _ zh: Bool, _ id: UInt64, _ reply: @escaping Reply) {
        if let current = active {
            guard !current.panel.isVisible else {
                current.panel.makeKeyAndOrderFront(nil)
                return reply(id, "system_busy")
            }
            // A hidden run has no window to cancel from, so the latest request replaces it.
            current.finish("system_cancelled")
        }
        let owner = TranslationWindow(id, reply)
        active = owner
        let source = intoChinese ? english : chinese
        let target = intoChinese ? chinese : english
        let view = Content(owner: owner, zh: zh)
            .translationTask(source: source, target: target) { [weak owner] session in
                await owner?.translate(parts, from: source, to: target, using: session)
            }
            .environment(\.locale, Locale(identifier: zh ? "zh-Hans" : "en"))
        owner.panel.title = "Modus"
        owner.panel.isReleasedWhenClosed = false
        owner.panel.delegate = owner
        owner.panel.contentView = NSHostingView(rootView: view)
    }

    private func show(_ next: Phase) {
        phase = next
        next.rawValue.withCString { reply(id, $0) }
    }

    private func translate(_ parts: [String], from source: Locale.Language, to target: Locale.Language,
                           using session: TranslationSession) async {
        guard Self.active === self, !started else { return }
        started = true
        do {
            // Recheck at use time. Pack installation can change outside Modus after Settings opens.
            let availability = LanguageAvailability()
            let status = await availability.status(from: source, to: target)
            guard Self.active === self else { return }
            switch status {
            case .unsupported: return finish("system_unavailable")
            case .supported:
                show(.downloading)
                panel.center()
                panel.makeKeyAndOrderFront(nil)
                // Done can dismiss Apple's sheet without installing anything. Calling translations
                // before both packs are ready would present a second permission sheet.
                try await session.prepareTranslation()
                guard Self.active === self else { return }
                let ready = await availability.status(from: source, to: target)
                guard Self.active === self else { return }
                guard ready == .installed else { return finish("system_not_ready") }
            case .installed: break
            @unknown default: return finish("system_failed")
            }
            show(.translating)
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
        } catch CocoaError.userCancelled {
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
