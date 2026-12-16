// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import SwiftUI
import WittyKit

/// The short legal notices folded or spelled out, as the website's LegalNote: a signed-in person's Hide folds every one
/// to a small "Legal notice" that spells them out again, remembered in /me/ui ("legalNotes", WittyKit's LegalNotesPref)
/// so it follows them; Settings, Appearance has the same switch. Signed out there's no account to keep it, so they're
/// spelled out.
enum LegalHide {
    /// Hide's link, which the notice's openURL turns into folding.
    static let url = URL(string: "wittylegal:hide")!

    /// A notice's words, its link to Legal (underlined, in the tint) and, signed in, Hide after it, underlined in the
    /// notice's own quiet colour.
    static func spelled(_ words: String, link: String, url: URL?, signedIn: Bool, palette: Palette) -> AttributedString {
        var text = AttributedString(words + " ")
        var go = AttributedString(link)
        go.link = url
        go.underlineStyle = Text.LineStyle.single
        text.append(go)
        if signedIn {
            var hide = AttributedString(say("legalHide"))
            hide.link = Self.url
            hide.underlineStyle = Text.LineStyle.single
            hide.foregroundColor = palette.textHint
            text.append(AttributedString(" "))
            text.append(hide)
        }
        return text
    }
}

extension AppModel {
    /// Whether the short legal notices are folded: only for someone signed in, who chose it.
    var legalFolded: Bool { user != nil && !legalShown }
}

/// The folded legal notices: one small underlined "Legal notice" that spells them all out again.
struct LegalFolded: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var palette
    var size: CGFloat = 12

    var body: some View {
        Button { model.showLegal(true) } label: {
            Text(say("legalNotice")).font(.wm(size: size)).underline().foregroundStyle(palette.textHint)
        }
        .buttonStyle(.plain)
        .accessibilityHint(say("legalShowAgain"))
    }
}
