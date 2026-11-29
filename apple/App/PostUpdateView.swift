// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import SwiftUI
import WittyKit

/// "{Server} was just updated": the server waits for an administrator to finish a short setup in a web browser
/// (WittyKit's PostUpdate.swift, client issue #154). One centred card over everything: the server's name, what's
/// happening, for an administrator a QR code of the address to finish at, and two buttons. It asks the server again every
/// 15 seconds and goes by itself once the setup is done. On a TV only the two buttons take focus, Check again first.
struct PostUpdateView: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.palette) private var palette
    let wait: PostUpdate
    let done: () -> Void
    let other: () -> Void
    @State private var checking = false

    private var admin: Bool { model.user?.isAdmin == true }

    private func check() async {
        guard !checking else { return }
        checking = true
        defer { checking = false }
        if let caps = try? await model.client.capabilities(), PostUpdate.isOver(caps) { done() }
    }

    var body: some View {
        let words = wait.words { SharedData.strings[$0] }
        ZStack {
            palette.background.ignoresSafeArea()
            SignInGlow()
            VStack(spacing: Tokens.Space.s6) {
                SignInHeading(title: words.title, detail: words.lead)
                if admin, !wait.finishAt.isEmpty {
                    Text(words.finish).font(.wmLabel).foregroundStyle(palette.text)
                    Text(words.finishHint).font(.caption).foregroundStyle(palette.textSecondary)
                        .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
                    if let image = QRImage.make(for: wait.finishAt) { QRCard(image: image, caption: "") }
                    Text(wait.shownAddress).font(.wmLabel).foregroundStyle(palette.accentText).multilineTextAlignment(.center)
                        .accessibilityLabel(words.finishAtSpoken)
                }
                HStack(spacing: Tokens.Space.s4) {
                    Button(words.check) { Task { await check() } }.action(.primary, tall: true)
                        .accessibilityIdentifier("postUpdate.check")
                    Button(words.other, action: other).action(.secondary, tall: true)
                        .accessibilityIdentifier("postUpdate.other")
                }
            }
            .padding(Tokens.gutter)
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("postUpdate")
        }
        .task {
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 15_000_000_000)
                guard !Task.isCancelled else { return }
                await check()
            }
        }
    }
}
