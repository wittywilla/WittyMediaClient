// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
#if os(tvOS)
import SwiftUI
import WittyKit

/// The channel's logo over the picture (WittyKit's LogoBugRules says when), as the server's page draws it
/// (BugOverlay.tsx and bug.css) and the Android app's TvLogoBug.kt: in a box the size of the picture itself, not its
/// bars, its height a share of the picture's, 5% in from the corner, at the owner's opacity, fading in and out over
/// half a second. A picture, not a control: the banner already names the channel, so VoiceOver skips it. With no logo
/// for the channel, nothing.
struct PictureBug: View {
    @Environment(\.client) private var client
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ObservedObject private var logos = TvLogos.shared
    let bug: LogoBug
    let channel: GuideChannel?
    let ownLogo: String?
    let shown: Bool
    /// The picture's own shape, width over height; 0 until it's known.
    let aspect: CGFloat

    /// Always the logo, whatever the look's own "Channel logos" choice: this is the owner's. On the picture's dark.
    private var path: String? {
        if let own = channel?.logo ?? ownLogo, own.hasPrefix("/") { return own }
        guard let info = logos.info(channel?.brand), info.has == true else { return nil }
        return client.logoImageURL(info, variant: info.opaque == true ? "original" : "white")?.absoluteString
    }

    var body: some View {
        if let path {
            GeometryReader { g in
                let box = g.size
                let boxAspect = box.height > 0 ? box.width / box.height : 0
                // A video is fitted whole, so on a screen of another shape it has bars: the box is the picture between them.
                let picture = aspect <= 0 || boxAspect <= 0 ? box
                    : aspect > boxAspect ? CGSize(width: box.width, height: box.width / aspect) : CGSize(width: box.height * aspect, height: box.height)
                let unit = picture.height / 100
                let size = unit * CGFloat(min(max(bug.size, 1), 100))
                let corner: Alignment = switch bug.corner {
                case "top-left": .topLeading
                case "top-right": .topTrailing
                case "bottom-left": .bottomLeading
                default: .bottomTrailing
                }
                let right = bug.corner.hasSuffix("right")
                TvServerPicture(path: path, size: size * 3)
                    .frame(maxWidth: size * 3, maxHeight: size, alignment: right ? .trailing : .leading)
                    .frame(height: size)
                    .shadow(color: .black.opacity(0.45), radius: unit * 0.3)
                    .opacity(shown ? Double(min(max(bug.opacity, 0), 100)) / 100 : 0)
                    .animation(reduceMotion ? nil : .easeInOut(duration: 0.5), value: shown)
                    .padding(unit * 5)
                    .frame(width: picture.width, height: picture.height, alignment: corner)
                    .frame(width: box.width, height: box.height)
            }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
    }
}
#endif
