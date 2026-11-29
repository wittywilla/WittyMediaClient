// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// "{Server} was just updated": after a server updates across a minor version, an administrator finishes a short setup in
/// a web browser before anyone can use it (UPDATE-OOBE.md §4, client issue #154). Until then `/capabilities` says
/// `setupState: post-update`, and every other route answers 503 `post_update_required`. The app waits on a page of its own,
/// asks again every `checkEverySec`, and carries on by itself once the state is `done`.
public struct PostUpdate: Equatable, Sendable {
    /// The server's name, to say which one.
    public var server: String
    /// Where an administrator finishes: the server's `/setup/update`.
    public var finishAt: String

    public init(server: String, finishAt: String) {
        self.server = server
        self.finishAt = finishAt
    }

    public static let state = "post-update"
    public static let code = "post_update_required"
    public static let checkEverySec = 15.0

    /// A failed request's answer; nil unless it is the 503 `post_update_required`.
    public static func from(status: Int, body: Data) -> PostUpdate? {
        guard status == 503 else { return nil }
        struct Body: Decodable { let error: String?; let code: String?; let server: String?; let finishAt: String? }
        guard let b = try? JSONDecoder().decode(Body.self, from: body), b.code == code || b.error == code else { return nil }
        return PostUpdate(server: PeerConnect.shownName(b.server ?? "", limit: 80), finishAt: webAddress(b.finishAt ?? ""))
    }

    /// What `/capabilities` says; nil unless the server is waiting for its post-update setup.
    public static func from(_ caps: Capabilities) -> PostUpdate? {
        guard caps.setupState == state else { return nil }
        var at = webAddress(caps.setupURL ?? "")
        while at.hasSuffix("/") { at.removeLast() }
        if !at.isEmpty, !at.hasSuffix("/setup/update") { at += at.hasSuffix("/setup") ? "/update" : "/setup/update" }
        return PostUpdate(server: PeerConnect.shownName(caps.serverName ?? "", limit: 80), finishAt: at)
    }

    /// Whether the wait is over, by `/capabilities`.
    public static func isOver(_ caps: Capabilities) -> Bool { caps.setupState != state }

    /// Only an http or https address goes in a QR code or a link.
    static func webAddress(_ text: String) -> String {
        guard text.count <= 300, let u = URLComponents(string: text), let s = u.scheme?.lowercased(), s == "http" || s == "https",
              let host = u.host, !host.isEmpty, u.user == nil else { return "" }
        return text
    }

    /// The address as shown, without its scheme.
    public var shownAddress: String {
        finishAt.replacingOccurrences(of: "https://", with: "").replacingOccurrences(of: "http://", with: "")
    }

    /// The page's words, from the shared strings (`postUpdate*`, client issue #190), in English until they're there.
    public struct Words: Equatable, Sendable {
        public let title, lead, check, other, finish, finishHint, finishAtSpoken: String
    }

    public func words(_ lookup: (String) -> String?) -> Words {
        func w(_ key: String, _ english: String) -> String {
            let found = lookup(key) ?? ""
            return found.isEmpty || found == key ? english : found
        }
        let name = server.isEmpty ? "Your server" : server
        return Words(
            title: w("postUpdateTitle", "{name} was just updated").replacingOccurrences(of: "{name}", with: name),
            lead: w("postUpdateLead", "An admin needs to finish setting it up before you can use it. This page will carry on by itself once they have."),
            check: w("postUpdateCheck", "Check again"),
            other: w("postUpdateOther", "Choose another server"),
            finish: w("postUpdateFinish", "Finish setup on a computer"),
            finishHint: w("postUpdateFinishHint", "Open this address in a web browser, or scan the code with a phone, and sign in as an admin."),
            finishAtSpoken: w("postUpdateFinishAt", "Finish setup at {address}").replacingOccurrences(of: "{address}", with: shownAddress))
    }
}

public extension Notification.Name {
    /// A request was answered 503 `post_update_required`: `userInfo` has `server`, `finishAt` and `base`.
    static let wittyPostUpdate = Notification.Name("WittyPostUpdate")
}
