// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import SwiftUI
import WittyKit

// Cast and crew under a title's header (the server's docs/SDUI.md, Cast and crew, Credits): every part of it (the
// cast, the guest stars, then each crew department) as a heading and one row of the same round person cards, the
// name and the part played or the job under each, as every client draws it; Show all, the first row's last card, asks
// for everyone. Each person opens their own page (`/person/<id>`).

struct SDUICreditsView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var center: SDUICenter
    @EnvironmentObject private var store: SDUIPageStore
    @Environment(\.palette) private var palette
    @Environment(\.sduiLayout) private var layout
    @Environment(\.sduiFocus) private var focus
    let credits: SDUIElement
    /// The room a line has, measured; 0 until it is.
    @State private var width: CGFloat = 0
    /// What was typed in the find box (a section with many people has one).
    @State private var query = ""
    @State private var askedForAll = false

    private var finding: Bool { findable && !query.trimmingCharacters(in: .whitespaces).isEmpty }
    private var findable: Bool {
        max(Int(credits.props.number("total") ?? 0), credits.children.count) > SDUICreditRows.findFrom && credits.state != .error
    }

    /// The cards still shown: all of them, or those the find box finds.
    private var shownCards: [SDUIElement] {
        finding ? credits.children.filter { SDUICreditRows.matches(name: $0.shown("title"), part: $0.shown("subtitle"), query: query) } : credits.children
    }

    /// Each part of the credits as a row, the same on every client (WittyKit's SDUICreditRows).
    private var rows: [SDUICreditRows.Row] {
        let groups = credits.props.items("groups").compactMap { $0.object }.map { (id: $0.text("id"), label: $0.text("label")) }
        return SDUICreditRows.plan(groups: groups, cards: shownCards.map { $0.props.text("group") }, hasMore: credits.hasMore && !finding)
    }

    private func cards(_ row: SDUICreditRows.Row) -> [SDUIElement] { shownCards.filter { $0.props.text("group") == row.id } }

    /// How many of a part the server has that it hasn't sent.
    private func unsent(_ row: SDUICreditRows.Row) -> Int {
        guard !finding, let group = credits.props.items("groups").compactMap({ $0.object }).first(where: { $0.text("id") == row.id }) else { return 0 }
        return max(0, (group.whole("total") ?? 0) - (group.whole("shown") ?? 0))
    }

    private var portrait: CGFloat {
        let sent = CGFloat(credits.cardWidth)
        return sent > 0 ? sent : (layout.isTV ? 140 : 96)
    }

    private var gap: CGFloat { layout.isTV ? 40 : layout.sp("m") }

    /// The rows as lines: parts that fit side by side share one, a thin rule between them (WittyKit's
    /// SDUICreditRows.lines, the same rule as the web's and Android's).
    private var lines: [[SDUICreditRows.Row]] {
        let all = rows
        let ids = SDUICreditRows.lines(parts: all.map { (id: $0.id, cards: cards($0).count + ($0.showAll ? 1 : 0)) },
                                       width: Double(max(0, width - layout.margin * 2)), card: Double(portrait), gap: Double(gap), separator: Double(gap * 2 + 1))
        return ids.map { line in line.compactMap { id in all.first { $0.id == id } } }
    }

    private var actor: SDUIActor { SDUIActor(model: model, center: center, store: store) }

    var body: some View {
        VStack(alignment: .leading, spacing: layout.sp("m")) {
            heading
            switch credits.state {
            case .error:
                SDUISectionError(id: credits.id) { Task { await store.retry(credits, center: center) } }
            case .deferred:
                SDUIPlaceholderRow(count: 6, width: portrait, height: portrait, circle: true)
            default:
                if finding { foundLine }
                ForEach(lines, id: \.first?.id) { line in
                    if line.count == 1, let row = line.first {
                        peopleRow(row)
                    } else {
                        sharedLine(line)
                    }
                }
            }
        }
        .background(GeometryReader { g in Color.clear.preference(key: CreditsWidth.self, value: g.size.width) })
        .onPreferenceChange(CreditsWidth.self) { width = $0 }
        .onChange(of: query) { typed in
            // Finding asks for everyone first, so no one is missed for not having been sent yet.
            if !typed.trimmingCharacters(in: .whitespaces).isEmpty, credits.hasMore, !askedForAll { askedForAll = true; askForAll() }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(credits.label)
        .accessibilityIdentifier("sdui.section." + credits.id)
        .task(id: credits.stateName) { await store.fill(credits, center: center) }
    }

    private func askForAll() { Task { await store.retry(credits, center: center) } }

    private var heading: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .center, spacing: layout.sp("m")) { title; Spacer(minLength: 0); if findable { findBox.frame(maxWidth: 360) } }
            VStack(alignment: .leading, spacing: layout.sp("s")) { title; if findable { findBox } }
        }
        .padding(.horizontal, layout.margin)
    }

    private var title: some View {
        Text(credits.shown("title"))
            .sduiFont("heading")
            .foregroundStyle(palette.text)
            .lineLimit(1)
            .accessibilityAddTraits(.isHeader)
    }

    /// Find someone among many: by name, part or job, across every part.
    private var findBox: some View {
        HStack(spacing: layout.sp("xs")) {
            Image(systemName: "magnifyingglass").foregroundStyle(palette.textSecondary).accessibilityHidden(true)
            TextField("Find in the cast and crew", text: $query)
                .sduiFont("body")
                .foregroundStyle(palette.text)
                .autocorrectionDisabled()
                .accessibilityLabel("Find in the cast and crew")
                .accessibilityIdentifier("sdui.credits.find")
            #if !os(tvOS)
            if !query.isEmpty {
                Button { query = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(palette.textHint) }
                    .buttonStyle(.plain)
                    .frame(minWidth: 44, minHeight: 44)
                    .accessibilityLabel("Clear")
            }
            #endif
        }
        #if !os(tvOS)
        .padding(.horizontal, layout.sp("s"))
        .frame(minHeight: 44)
        .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(palette.card))
        #endif
    }

    /// How many the find box found, read out as it changes.
    private var foundLine: some View {
        let found = shownCards.count
        let words = found > 0 ? "Matches: \(found)" : "No one in the cast and crew matches “\(query.trimmingCharacters(in: .whitespaces))”."
        return Text(words)
            .sduiFont("caption")
            .foregroundStyle(palette.textSecondary)
            .padding(.horizontal, layout.margin)
            .onChange(of: words) { UIAccessibility.post(notification: .announcement, argument: $0) }
            .onAppear { UIAccessibility.post(notification: .announcement, argument: words) }
    }

    // MARK: Each part

    /// A part's heading: its name, and how many more the server has, which asks for everyone.
    @ViewBuilder private func partHeading(_ row: SDUICreditRows.Row) -> some View {
        if row.heading {
            HStack(alignment: .firstTextBaseline, spacing: layout.sp("s")) {
                Text(row.label).sduiFont("title").foregroundStyle(palette.text).lineLimit(1)
                    .accessibilityAddTraits(.isHeader)
                if unsent(row) > 0 {
                    Button(action: askForAll) {
                        Text("\(unsent(row)) more").sduiFont("caption").foregroundStyle(palette.textSecondary).underline()
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Show all of \(row.label)")
                    .accessibilityIdentifier("sdui.credits.more." + row.id)
                }
            }
        }
    }

    /// One part's cards, and Show all at the end of the first.
    @ViewBuilder private func cardsOf(_ row: SDUICreditRows.Row) -> some View {
        ForEach(cards(row)) { card in
            // A card with no route is a focus stop only where the section says `focusable` (a friend in a lobby).
            if card.action != nil || credits.props.flag("focusable") == true {
                Button { actor.perform(card.action) } label: { PersonCard(card: card, side: portrait) }
                    .personButtonStyle()
                    .sduiFocusable(card.isFocusable ? focus : nil, card.id)
                    // A button is one element already; wrapping it in another hides it from a TV's focus.
                    .accessibilityLabel(card.label)
                    .accessibilityIdentifier("sdui.card." + card.id)
            } else {
                // With no route the card opens nothing: not a button, and no stop for focus.
                PersonCard(card: card, side: portrait)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(card.label)
                    .accessibilityIdentifier("sdui.card." + card.id)
            }
        }
        if row.showAll {
            Button(action: askForAll) { ShowAllTile(side: portrait) }
                .personButtonStyle()
                .accessibilityIdentifier("sdui.credits.showAll")
        }
    }

    /// A part alone on its line: round portraits with the part played or the job under each, in a row that scrolls
    /// sideways. A cast with nothing else needs no heading of its own under "Cast and crew".
    private func peopleRow(_ row: SDUICreditRows.Row) -> some View {
        VStack(alignment: .leading, spacing: layout.sp("xs")) {
            partHeading(row).padding(.horizontal, layout.margin)
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(alignment: .top, spacing: gap) { cardsOf(row) }
                    .padding(.horizontal, layout.margin)
                    .padding(.vertical, layout.isTV ? Tokens.focusRoom : 2)
            }
            .unclippedScroll()
            .remoteSection()
            .accessibilityElement(children: .contain)
            .accessibilityLabel(row.label)
        }
    }

    /// Parts that fit side by side on one line, a thin rule between them. It fits by construction, so it doesn't scroll.
    private func sharedLine(_ line: [SDUICreditRows.Row]) -> some View {
        HStack(alignment: .top, spacing: 0) {
            ForEach(Array(line.enumerated()), id: \.element.id) { i, row in
                if i > 0 {
                    Rectangle().fill(palette.border).frame(width: 1).padding(.horizontal, gap).accessibilityHidden(true)
                }
                VStack(alignment: .leading, spacing: layout.sp("xs")) {
                    partHeading(row)
                    HStack(alignment: .top, spacing: gap) { cardsOf(row) }
                        .padding(.vertical, layout.isTV ? Tokens.focusRoom : 2)
                }
                .frame(width: CGFloat(cards(row).count + (row.showAll ? 1 : 0)) * portrait + CGFloat(max(0, cards(row).count + (row.showAll ? 1 : 0) - 1)) * gap, alignment: .leading)
                .accessibilityElement(children: .contain)
                .accessibilityLabel(row.label)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.horizontal, layout.margin)
        .remoteSection()
    }
}

/// The width the credits have, for which parts share a line.
private struct CreditsWidth: PreferenceKey {
    static var defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

/// The first row's last tile: Show all, round like the portraits.
private struct ShowAllTile: View {
    @Environment(\.palette) private var palette
    @Environment(\.sduiLayout) private var layout
    @Environment(\.metrics) private var metrics
    @Environment(\.isFocused) private var focused
    let side: CGFloat

    var body: some View {
        VStack(spacing: layout.sp("xs")) {
            Circle().fill(palette.card).frame(width: side, height: side)
                .overlay(Image(systemName: "arrow.right").font(.wm(size: side * 0.25, weight: .semibold))
                    .foregroundStyle(palette.text))
                .overlay(Circle().strokeBorder(palette.tvRing, lineWidth: metrics.focusRing).padding(-metrics.focusRoom)
                    .opacity(focused ? 1 : 0))
                .scaleEffect(focused ? metrics.focusScale : 1)
                .animation(.easeOut(duration: Tokens.Motion.focus), value: focused)
            Text("Show all").sduiFont("body", weight: .medium).foregroundStyle(palette.text)
                .lineLimit(2).multilineTextAlignment(.center)
        }
        .frame(width: side)
    }
}

/// A round portrait, the name under it and the part played under that. Without a photo, the person's initials on `bg3`.
private struct PersonCard: View {
    @Environment(\.palette) private var palette
    @Environment(\.sduiLayout) private var layout
    @Environment(\.metrics) private var metrics
    /// The button around it has a TV's focus.
    @Environment(\.isFocused) private var focused
    let card: SDUIElement
    let side: CGFloat

    private var initials: String {
        let words = card.shown("title").split(separator: " ").filter { $0.first?.isLetter == true }
        let letters = [words.first, words.count > 1 ? words.last : nil].compactMap { $0?.first }.map(String.init)
        return letters.joined().uppercased()
    }

    var body: some View {
        VStack(spacing: layout.sp("xs")) {
            ZStack {
                Circle().fill(palette.card)
                if card.picture != nil {
                    SDUIPicture(picture: card.picture, symbol: "person", shownWidth: side).clipShape(Circle())
                } else {
                    Text(initials)
                        .font(.wm(size: side * 0.32, weight: .semibold, design: .rounded))
                        .foregroundStyle(palette.textSecondary)
                        .accessibilityHidden(true)
                }
            }
            .frame(width: side, height: side)
            // Presence, by the style's badge tones (catalogue revision 8): ok, warn or muted.
            .overlay(alignment: .bottomTrailing) {
                if let tone = SDUIPresence.tone(badges: card.badges) {
                    Circle()
                        .fill(tone == .ok ? palette.ok : tone == .warn ? palette.warn : palette.textHint)
                        .frame(width: side * 0.22, height: side * 0.22)
                        .overlay(Circle().stroke(palette.background, lineWidth: max(2, side * 0.03)))
                        .offset(x: -side * 0.04, y: -side * 0.04)
                        .accessibilityHidden(true)
                }
            }
            .overlay(Circle().strokeBorder(palette.tvRing, lineWidth: metrics.focusRing).padding(-metrics.focusRoom)
                .opacity(focused ? 1 : 0))
            .scaleEffect(focused ? metrics.focusScale : 1)
            .animation(.easeOut(duration: Tokens.Motion.focus), value: focused)
            Text(card.shown("title")).sduiFont("body", weight: .medium).foregroundStyle(palette.text)
                .lineLimit(2).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            if !card.shown("subtitle").isEmpty {
                Text(card.shown("subtitle")).sduiFont("caption").foregroundStyle(palette.textSecondary)
                    .lineLimit(2).multilineTextAlignment(.center)
            }
            // A badge that isn't a presence (a presence is the dot on the portrait) is shown as words; both are in the label.
            if let badge = card.badges.first, SDUIPresence.tone(badges: card.badges) == nil {
                Text(badge).sduiFont("caption", weight: .semibold).foregroundStyle(palette.accentText)
                    .lineLimit(1)
                    .accessibilityHidden(true)
            }
        }
        .frame(width: side)
    }
}

private extension View {
    /// The portrait draws its own focus (a ring round the circle and a lift); a press dims it a little.
    func personButtonStyle() -> some View { buttonStyle(PersonPress()) }
}

private struct PersonPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .opacity(configuration.isPressed ? 0.7 : 1)
            .contentShape(Rectangle())
    }
}
