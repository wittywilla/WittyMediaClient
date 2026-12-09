// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
#if os(tvOS)
import SwiftUI
import WittyKit

// "Coming up next" over the live picture, drawn as the server's page draws it (web/src/pages/tv/TvPlayer.tsx,
// UpNextStrip and SqueezePromo, and tv.css's .ctv-upnext and .ctv-squeeze) and as the Android app's TvUpNext.kt does:
// the same in every app. Every size is a share of the player, as the page's are (its cqh and cqw). The rules of when
// are WittyKit's UpNextRules. The What's next screen between programmes needs nothing here: the server draws it into
// the stream.

/// The picture's own dark, that everything here sits on: rgb(8 10 16).
private let pictureDark = Color(red: 8 / 255, green: 10 / 255, blue: 16 / 255)

/// The page's --r-sm and --r-xs at its theme radius (10): the strip's corners and the art's.
private let rSm: CGFloat = 6
private let rXs: CGFloat = 4

/// How small the picture gets over the end credits, and the point of the screen it shrinks towards (its top right).
enum Squeeze {
    static let scale: CGFloat = 0.42
    static let anchor = UnitPoint(x: 0.96, y: 0.06)
    /// The page's cubic-bezier(.2, .8, .2, 1), over .7 s.
    static let motion = Animation.timingCurve(0.2, 0.8, 0.2, 1, duration: 0.7)
}

private func clamp(_ low: CGFloat, _ v: CGFloat, _ high: CGFloat) -> CGFloat { max(low, min(v, high)) }

/// The channel's own colour pushed from the look's background, as the page's channelVars, else the look's accent; the
/// words that read on it; and the squeeze-back's dark, with a little of it.
struct UpNextColours {
    let accent: Color
    let onAccent: Color
    let glow: Color

    init(dress: TvDress, info: Tuned?) {
        let c = dress.look.colours
        let hex = TvLook.channelAccent(info?.accent, on: c.bg) ?? String(c.accent.prefix(7))
        accent = Color(hex: hex)
        onAccent = Color(hex: TvLook.readableOn(hex))
        // color-mix(in srgb, the accent 35%, the dark).
        let parts = [1, 3, 5].map { i -> Double in
            let from = hex.index(hex.startIndex, offsetBy: i)
            return Double(Int(hex[from..<hex.index(from, offsetBy: 2)], radix: 16) ?? 0) / 255
        }
        glow = Color(red: 8 / 255 * 0.65 + parts[0] * 0.35, green: 10 / 255 * 0.65 + parts[1] * 0.35, blue: 16 / 255 * 0.65 + parts[2] * 0.35)
    }
}

/// A picture from the server for over the live picture (the next programme's, a channel's logo), at its own shape: `failed` when there's none to be had.
struct TvServerPicture: View {
    @Environment(\.client) private var client
    let path: String
    /// The most it's shown at, in points, for decoding it no larger.
    let size: CGFloat
    var fill = false
    var failed: () -> Void = {}
    @State private var image: CGImage?

    var body: some View {
        Group {
            if let image {
                if fill {
                    Image(decorative: image, scale: 1).resizable().scaledToFill()
                } else {
                    Image(decorative: image, scale: 1).resizable().scaledToFit()
                }
            } else {
                Color.clear
            }
        }
        .task(id: path) {
            guard let url = client.mediaURL(path) else { failed(); return }
            let key = "\(url.absoluteString)#\(Int(size * 2))" as NSString
            if let cached = ArtCache.shared.object(forKey: key) { image = cached; return }
            guard let data = try? await client.imageData(url),
                  let decoded = await Task.detached(priority: .utility, operation: { decodeArt(data, maxPixels: Int(size * 2)) }).value else {
                if !Task.isCancelled { failed() }
                return
            }
            ArtCache.shared.setObject(decoded, forKey: key, cost: decoded.bytesPerRow * decoded.height)
            image = decoded
        }
    }
}

/// The channel's logo, as tall as it's given; without one its number (and name), as the page's ChannelLogo fallback.
private struct ChannelMark: View {
    @Environment(\.client) private var client
    @ObservedObject private var logos = TvLogos.shared
    let dress: TvDress
    let channel: GuideChannel?
    let info: Tuned
    let colours: UpNextColours
    let height: CGFloat
    let maxWidth: CGFloat
    let size: CGFloat
    let numberOnly: Bool

    /// On the picture's own dark, whatever the look's background is.
    private var url: String? {
        guard dress.look.logos, let channel else { return nil }
        if let own = channel.logo, own.hasPrefix("/") { return own }
        guard let info = logos.info(channel.brand), info.has == true else { return nil }
        return client.logoImageURL(info, variant: info.opaque == true ? "original" : "white")?.absoluteString
    }

    var body: some View {
        if let url {
            TvServerPicture(path: url, size: maxWidth)
                .frame(maxWidth: maxWidth, maxHeight: height, alignment: numberOnly ? .center : .leading)
                .accessibilityLabel(channel?.name ?? "")
        } else {
            let number = info.number ?? channel?.number ?? ""
            let name = info.name ?? channel?.name ?? ""
            Text(numberOnly ? number : "\(number) \(name)".trimmingCharacters(in: .whitespaces))
                .font(dress.font(size, .bold)).foregroundStyle(numberOnly ? colours.accent : .white).lineLimit(1)
        }
    }
}

/// "Up next": a strip along the bottom of the picture naming the next programme, by its logo where the library has one,
/// with when it starts and the channel's logo. Centred, so a logo in either bottom corner stays clear. Give it an id of
/// the moment it went up, so each showing comes in afresh.
struct UpNextStrip: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let dress: TvDress
    let info: Tuned
    let channel: GuideChannel?
    @State private var broken = false
    @State private var shown = false

    var body: some View {
        if let next = info.next, let plan = info.upNext {
            GeometryReader { g in
                let h = g.size.height / 100, w = g.size.width / 100
                let height = clamp(48, h * 11, 130)
                let border = h * 0.6
                let colours = UpNextColours(dress: dress, info: info)
                let art = UpNextRules.art(plan)
                let pic = art.kind != .title && !broken
                HStack(spacing: h * 2) {
                    let label = clamp(12, h * 2.6, 30)
                    Text(say("tvUpNext").uppercased())
                        .font(dress.font(label, .heavy)).tracking(label * 0.06).lineLimit(1).fixedSize()
                        .foregroundStyle(colours.onAccent)
                        .padding(.horizontal, h * 2.2)
                        .frame(maxHeight: .infinity)
                        .background(colours.accent)
                    if pic {
                        let artH = (height - border) * 0.78
                        if art.kind == .logo {
                            TvServerPicture(path: art.src, size: h * 26, failed: { broken = true })
                                .frame(maxWidth: h * 26, maxHeight: artH)
                                .shadow(color: .black.opacity(0.6), radius: h * 0.4)
                                .accessibilityLabel(next.title)
                        } else {
                            TvServerPicture(path: art.src, size: artH, fill: true, failed: { broken = true })
                                .frame(width: artH * 2 / 3, height: artH)
                                .clipShape(RoundedRectangle(cornerRadius: rXs, style: .continuous))
                                .accessibilityHidden(true)
                        }
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        if !pic || art.kind == .poster {
                            Text(next.title).font(dress.font(clamp(14, h * 3.4, 40), .bold)).lineLimit(1)
                        }
                        Text((next.sub.map { $0.isEmpty ? "" : $0 + " · " } ?? "") + tvClock(next.start))
                            .font(dress.font(clamp(11, h * 2.4, 28))).monospacedDigit().opacity(0.9).lineLimit(1)
                    }
                    .foregroundStyle(.white)
                    ChannelMark(dress: dress, channel: channel, info: info, colours: colours, height: (height - border) * 0.55, maxWidth: h * 16,
                                size: clamp(14, h * 3, 34), numberOnly: true)
                        .frame(maxHeight: (height - border) * 0.55)
                        .padding(.leading, h * 2)
                        // A hairline before the channel, on the strip's dark.
                        .overlay(alignment: .leading) { Rectangle().fill(.white.opacity(0.25)).frame(width: 1) }
                }
                .padding(.trailing, h * 2)
                .padding(.bottom, border)
                .frame(height: height)
                .background(LinearGradient(colors: [pictureDark.opacity(0.92), pictureDark.opacity(0.78)], startPoint: .leading, endPoint: .trailing))
                // The channel's colour along the foot, as the page's border.
                .overlay(alignment: .bottom) { colours.accent.frame(height: border) }
                .clipShape(RoundedRectangle(cornerRadius: rSm, style: .continuous))
                .shadow(color: .black.opacity(0.68), radius: h * 1.5, y: h)
                .frame(maxWidth: min(w * 66, 1100))
                .opacity(shown ? 1 : 0)
                .offset(y: shown ? 0 : h * 2)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                .padding(.bottom, h * 7)
                .accessibilityElement(children: .combine)
            }
            .ignoresSafeArea()
            .allowsHitTesting(false)
            .onAppear {
                if reduceMotion { shown = true } else { withAnimation(.easeOut(duration: 0.45)) { shown = true } }
            }
        }
    }
}

/// The squeeze-back's dark behind the picture's box (the page's .ctv-squeezed): radial-gradient(120% 120% at 0% 100%,
/// the channel's colour in the dark, the dark at 70%), an ellipse from the bottom left reaching 1.2 times the screen.
struct SqueezeDark: View {
    let colours: UpNextColours

    var body: some View {
        EllipticalGradient(stops: [.init(color: colours.glow, location: 0), .init(color: pictureDark, location: 0.7)],
                           center: .bottomLeading, startRadiusFraction: 0, endRadiusFraction: 2.4)
            .ignoresSafeArea()
    }
}

extension View {
    /// The live picture shrunk into its box towards the top right, framed in the channel's colour; scaled whole, the
    /// frame with it, as the page's transform scales its stage.
    func squeezed(_ on: Bool, colours: UpNextColours, reduceMotion: Bool) -> some View {
        clipShape(RoundedRectangle(cornerRadius: on ? 6 : 0, style: .continuous))
            .overlay { if on { RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(colours.accent, lineWidth: 3).padding(-3) } }
            .shadow(color: .black.opacity(on ? 0.6 : 0), radius: 20, y: 12)
            .scaleEffect(on ? Squeeze.scale : 1, anchor: Squeeze.anchor)
            .animation(reduceMotion ? nil : Squeeze.motion, value: on)
    }
}

/// While the end credits roll in their box (top right), the rest of the screen says what's on next, as stations did.
/// `controlsTop` is where the player's own banner or Dock starts while it shows, from the top of the screen: the promo
/// moves up out of its way, and the channel's name gives way to the banner's.
struct SqueezePromo: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let dress: TvDress
    let info: Tuned
    let channel: GuideChannel?
    let controlsTop: CGFloat?
    @State private var broken = false
    @State private var shown = false

    var body: some View {
        if let next = info.next, let plan = info.upNext {
            GeometryReader { g in
                let h = g.size.height / 100, w = g.size.width / 100
                let colours = UpNextColours(dress: dress, info: info)
                let art = UpNextRules.art(plan)
                let foot = max(h * 9, controlsTop.map { g.size.height - $0 + 24 } ?? 0)
                ZStack(alignment: .topLeading) {
                    ChannelMark(dress: dress, channel: channel, info: info, colours: colours, height: h * 9, maxWidth: w * 30, size: h * 4, numberOnly: false)
                        .frame(height: h * 9, alignment: .leading)
                        .padding(.leading, w * 6).padding(.top, h * 7)
                        .opacity(controlsTop == nil ? 1 : 0)
                    VStack(alignment: .leading, spacing: h * 1.2) {
                        let label = h * 3
                        Text(say("tvUpNext").uppercased())
                            .font(dress.font(label, .heavy)).tracking(label * 0.08).lineLimit(1)
                            .foregroundStyle(colours.onAccent)
                            .padding(.horizontal, h * 1.6).padding(.vertical, h * 0.6)
                            .background(RoundedRectangle(cornerRadius: rXs, style: .continuous).fill(colours.accent))
                        if art.kind == .logo, !broken {
                            TvServerPicture(path: art.src, size: w * 46, failed: { broken = true })
                                .frame(maxWidth: w * 46, maxHeight: h * 22, alignment: .bottomLeading)
                                .shadow(color: .black.opacity(0.6), radius: h * 0.5)
                                .accessibilityLabel(next.title)
                        } else {
                            Text(next.title).font(dress.font(h * 7, .heavy)).lineLimit(2).lineSpacing(0).foregroundStyle(.white)
                        }
                        if let sub = next.sub, !sub.isEmpty {
                            Text(sub).font(dress.font(h * 3.4)).foregroundStyle(.white.opacity(0.9)).lineLimit(1)
                        }
                        Text(tvClock(next.start)).font(dress.font(h * 5, .heavy)).monospacedDigit().foregroundStyle(colours.accent).lineLimit(1)
                    }
                    .frame(width: w * 46, alignment: .leading)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
                    .padding(.leading, w * 6).padding(.bottom, foot)
                    // The poster, bottom right: what the strip's art was, or beside a logo, the poster too. It keeps below
                    // the box the picture is in, smaller if the banner leaves it less room.
                    let poster = art.kind == .poster && !broken ? art.src : art.kind == .logo ? plan.poster : nil
                    let boxFoot = g.size.height * (Squeeze.anchor.y * (1 - Squeeze.scale) + Squeeze.scale)
                    let posterH = min(h * 42, g.size.height - boxFoot - foot - h * 2)
                    if let poster, !poster.isEmpty, posterH > h * 12 {
                        TvServerPicture(path: poster, size: posterH, fill: true, failed: { if art.kind == .poster { broken = true } })
                            .frame(width: posterH * 2 / 3, height: posterH)
                            .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
                            .shadow(color: .black.opacity(0.6), radius: h * 1.5, y: h)
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                            .padding(.trailing, w * 6).padding(.bottom, foot)
                            .accessibilityHidden(true)
                    }
                }
                .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: controlsTop)
            }
            .ignoresSafeArea()
            .allowsHitTesting(false)
            .opacity(shown ? 1 : 0)
            .accessibilityElement(children: .combine)
            .onAppear {
                if reduceMotion { shown = true } else { withAnimation(.easeOut(duration: 0.7)) { shown = true } }
            }
        }
    }
}

/// Where the player's banner or Dock starts, from the top of the screen, while one shows.
struct ControlsTopKey: PreferenceKey {
    static var defaultValue: CGFloat?
    static func reduce(value: inout CGFloat?, nextValue: () -> CGFloat?) {
        if let next = nextValue() { value = min(value ?? next, next) }
    }
}

extension View {
    /// Tells ControlsTopKey where this starts.
    func reportsControlsTop() -> some View {
        background(GeometryReader { g in Color.clear.preference(key: ControlsTopKey.self, value: g.frame(in: .global).minY) })
    }
}
#endif
