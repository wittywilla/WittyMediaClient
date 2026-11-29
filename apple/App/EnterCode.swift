// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation
import WittyKit

// Enter a code at home: the code a server shows under Connect a device, typed here or read from its QR code. Every
// server this device can reach at home is asked; the first that proves it made the code signs this device in. Nothing
// about a server is believed before it has proved, with the identity key it signed for here, that it holds the code
// (WittyKit's WebJoin.swift has the steps; the desktop app's desktop/main.js enterCode does the same).

/// One server's answer, with the key it proved.
private struct CodeTry: Sendable {
    let url: String
    let answer: WebJoin.Answer
    let serverId: String
    let publicKey: String
    let fingerprint: String
}

extension AppModel {
    enum CodeResult: Equatable {
        case signedIn
        /// Words to show.
        case problem(String)
    }

    /// `servers` are the addresses to ask, in order (`WebJoin.whereToAsk`). `clean` is a cleaned code.
    func enterCode(_ clean: String, servers: [String]) async -> CodeResult {
        guard !servers.isEmpty else { return .problem(say("errCodeNone")) }
        // scrypt takes a moment and 32 MiB: never on the main thread.
        let keys = await Task.detached(priority: .userInitiated) { WebJoin.derive(clean) }.value
        guard !keys.find.isEmpty else { return .problem(say("errCodeFormat")) }
        let saved = recent, device = deviceName, platform = platformName
        ClientLog.shared.info("network", "Asking \(servers.count == 1 ? "one server" : "\(servers.count) servers") about a code")
        let tries: [CodeTry] = await withTaskGroup(of: CodeTry?.self) { group in
            for url in servers {
                group.addTask {
                    let proof = await WittyClient.identify(url, saved: saved)
                    guard !proof.publicKey.isEmpty, proof.state != .bad, proof.state != .different, proof.state != .unreachable else { return nil }
                    let asking = WittyClient(base: url, quick: true)
                    guard let answer = try? await WebJoin.ask(post: { path, body in try await asking.connectStep(path, body) },
                                                              keys: keys, identityKey: proof.publicKey, device: device, platform: platform) else { return nil }
                    return CodeTry(url: url, answer: answer, serverId: proof.serverId, publicKey: proof.publicKey, fingerprint: proof.fingerprint)
                }
            }
            var all: [CodeTry] = []
            for await one in group {
                guard let one else { continue }
                all.append(one)
                // The first to sign this device in; the rest aren't waited for.
                if case .signedIn = one.answer {
                    group.cancelAll()
                    break
                }
            }
            return all
        }
        if tries.contains(where: { $0.answer == .liar }) {
            ClientLog.shared.warn("network", "A server answered about a code without proving it made it, and was told nothing")
        }
        switch WebJoin.outcome(tries.map { (url: $0.url, answer: $0.answer) }) {
        case .signedIn(let url, let token, let name):
            guard let won = tries.first(where: { $0.url == url }) else { return .problem(say("errCodeNotFound")) }
            let proof = ServerProof(state: .new, serverId: won.serverId, publicKey: won.publicKey, fingerprint: won.fingerprint)
            ClientLog.shared.info("network", "A code signed this device in")
            signedIn(byCode: proof.saved(url: url, name: name.isEmpty ? "WittyMediaServer" : name), token: token)
            return .signedIn
        case .refused(let words):
            return .problem(words.isEmpty ? say("errCodeNotFound") : words)
        case .used(let words):
            return .problem(words.isEmpty ? say("errCodeUsed") : words)
        case .notFound:
            return .problem(tries.contains { $0.answer == .liar } ? say("errCodeLiar") : say("errCodeNotFound"))
        }
    }
}
