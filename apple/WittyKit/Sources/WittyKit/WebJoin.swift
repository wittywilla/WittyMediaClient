// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// Enter a code: the code a server shows under Connect a device (Settings, Remote Access), typed here or read from
/// its QR code. The same steps as the desktop app's desktop/code.js, the Android app's WebJoin.kt and the server's
/// internal/server/api_connect.go. The app doesn't know which server on the network made the code, so it may ask
/// several, and none of them learns it: both ends turn the code into two keys with scrypt; the app sends the first,
/// which only says which code it means; the server has to prove it knows the code, bound to its identity key and
/// both random numbers, before the app proves it does. A server that didn't make the code can't, and gets nothing.
public enum WebJoin {
    /// No I, L, O or U, which read as other symbols across a room.
    public static let alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    public static let length = 8
    static let salt = Array("wittymedia-web-join-v1".utf8)
    static let nonceBytes = 16

    /// A code as a person typed it: either case, with or without the dash or spaces, and the letters that look like
    /// digits taken for them. "" when it can't be one.
    public static func clean(_ typed: String) -> String {
        var out = ""
        for typedChar in typed.uppercased() {
            if typedChar == " " || typedChar == "-" || typedChar == "\t" { continue }
            let c: Character = typedChar == "O" ? "0" : (typedChar == "I" || typedChar == "L") ? "1" : typedChar
            guard alphabet.contains(c) else { return "" }
            out.append(c)
            if out.count > length { return "" }
        }
        return out.count == length ? out : ""
    }

    /// As a server shows it: four, a dash, four.
    public static func show(_ clean: String) -> String {
        clean.count == length ? String(clean.prefix(4)) + "-" + String(clean.suffix(4)) : clean
    }

    /// Typed where an address goes, does this read as a code rather than a computer's name? Only as a code is shown:
    /// its own symbols (no I, O or U, which are in most names), four and four.
    public static func looksLikeCode(_ typed: String) -> Bool {
        let t = typed.trimmingCharacters(in: .whitespaces).uppercased()
        let shape = Set("0123456789ABCDEFGHJKLMNPQRSTVWXYZ")
        let parts = t.split(whereSeparator: { $0 == "-" || $0 == " " }).map(String.init)
        let joined = parts.joined()
        guard joined.count == 8, joined.allSatisfy(shape.contains) else { return false }
        return parts.count == 1 || (parts.count == 2 && parts[0].count == 4)
    }

    public struct Keys: Equatable, Sendable {
        /// Says which code is meant, and nothing more.
        public let find: [UInt8]
        /// Proves knowing it.
        public let proof: [UInt8]
    }

    /// The server's p2p.DeriveWebJoin: scrypt, N=2^15, r=8, p=1, 32 MiB for a moment. Slow on purpose: off the
    /// main thread.
    public static func derive(_ clean: String) -> Keys {
        let out = (try? Scrypt.derive(password: Array(clean.utf8), salt: salt, n: 1 << 15, r: 8, p: 1, length: 64)) ?? []
        return Keys(find: Array(out.prefix(32)), proof: Array(out.dropFirst(32)))
    }

    /// The server's p2p.WebJoinProof: each part with its length first, so no two sets of parts read the same.
    public static func proof(key: [UInt8], role: String, deviceNonce: [UInt8], serverNonce: [UInt8], identityKey: String) -> [UInt8] {
        var mac = HmacSha256(key: key)
        for part in [Array("wittymedia web join 1".utf8), Array(role.utf8), deviceNonce, serverNonce, Array(identityKey.utf8)] {
            mac.update([UInt8(truncatingIfNeeded: part.count >> 8), UInt8(truncatingIfNeeded: part.count)])
            mac.update(part)
        }
        return mac.finish()
    }

    public enum Answer: Equatable, Sendable {
        /// The server made the code, proved it, and signed this device in.
        case signedIn(token: String, serverName: String)
        /// It doesn't know the code: another server's, or used, run out, or replaced by a newer one.
        case notHere
        /// It made the code but restarted since, which ends codes: its words, which say to show a new one.
        case restarted(String)
        /// Something answered but couldn't prove it made the code: nothing more was sent to it.
        case liar
        /// It made the code but signed nobody in (too many tries, a wrong proof): its own words.
        case refused(String)
    }

    /// Sends a body to a path of the server's API and gives back its answer, or throws `APIError` for a refusal.
    public typealias Post = @Sendable (_ path: String, _ body: Data) async throws -> Data

    static func randomBytes(_ count: Int) -> [UInt8] {
        // The system's generator, which Swift documents as cryptographically secure.
        var generator = SystemRandomNumberGenerator()
        return (0..<count).map { _ in UInt8.random(in: .min ... .max, using: &generator) }
    }

    static func hex(_ bytes: [UInt8]) -> String { bytes.map { String(format: "%02x", $0) }.joined() }

    /// Equal without saying where they first differ.
    static func same(_ a: [UInt8], _ b: [UInt8]) -> Bool {
        guard a.count == b.count else { return false }
        var d: UInt8 = 0
        for i in 0..<a.count { d |= a[i] ^ b[i] }
        return d == 0
    }

    private struct Hello: Decodable { let nonce: String?; let proof: String?; let publicKey: String? }
    private struct Welcome: Decodable { let token: String?; let serverName: String? }

    /// Asks one server, whose identity key the caller has just had it prove (`WittyClient.identify`). Throws only
    /// when it can't be reached. `nonce` is for tests: a fresh random one otherwise.
    public static func ask(post: Post, keys: Keys, identityKey: String, device: String, platform: String,
                           nonce: [UInt8]? = nil) async throws -> Answer {
        let deviceNonce = nonce ?? randomBytes(nonceBytes)
        let find = hex(keys.find)
        let helloBody = try JSONSerialization.data(withJSONObject: ["v": 1, "find": find, "nonce": Data(deviceNonce).base64EncodedString()], options: [.sortedKeys])
        let hello: Hello
        do {
            hello = try JSONDecoder().decode(Hello.self, from: try await post("/connect/hello", helloBody))
        } catch let e as APIError {
            if e.status == 404, e.code == "restarted" { return .restarted(e.message) }
            return e.status == 404 || e.status == 405 ? .notHere : .refused(e.message)
        } catch is DecodingError {
            return .liar
        }
        let serverNonce = Data(base64Encoded: hello.nonce ?? "").map { [UInt8]($0) } ?? []
        let said = Data(base64Encoded: hello.proof ?? "").map { [UInt8]($0) } ?? []
        // The server proves first, with the key this app checked it holds. Anything else gets nothing more.
        let expected = proof(key: keys.proof, role: "server", deviceNonce: deviceNonce, serverNonce: serverNonce, identityKey: identityKey)
        guard hello.publicKey == identityKey, serverNonce.count == nonceBytes, same(said, expected) else { return .liar }
        let answerBody = try JSONSerialization.data(withJSONObject: [
            "v": 1, "find": find, "nonce": Data(deviceNonce).base64EncodedString(), "serverNonce": Data(serverNonce).base64EncodedString(),
            "proof": Data(proof(key: keys.proof, role: "device", deviceNonce: deviceNonce, serverNonce: serverNonce, identityKey: identityKey)).base64EncodedString(),
            "device": String(device.prefix(60)), "platform": String(platform.prefix(24)),
        ] as [String: Any], options: [.sortedKeys])
        let welcome: Welcome
        do {
            welcome = try JSONDecoder().decode(Welcome.self, from: try await post("/connect/answer", answerBody))
        } catch let e as APIError {
            return .refused(e.message)
        } catch is DecodingError {
            return .refused("")
        }
        guard let token = welcome.token, !token.isEmpty, token.count <= 512 else { return .refused("") }
        return .signedIn(token: token, serverName: PeerConnect.shownName(welcome.serverName ?? "", limit: 80))
    }

    /// What several servers' answers come to when none signed this device in: a refusal's words first, then a
    /// restart's, else not found. Nil when one did.
    public enum Outcome: Equatable, Sendable {
        case signedIn(url: String, token: String, serverName: String)
        case refused(String)
        case used(String)
        case notFound
    }

    public static func outcome(_ answers: [(url: String, answer: Answer)]) -> Outcome {
        for a in answers { if case .signedIn(let token, let name) = a.answer { return .signedIn(url: a.url, token: token, serverName: name) } }
        for a in answers { if case .refused(let words) = a.answer { return .refused(words) } }
        for a in answers { if case .restarted(let words) = a.answer { return .used(words) } }
        return .notFound
    }

    /// The servers to ask about a code, in order, each once: the one the QR code named, those found on the network,
    /// then those remembered. Only addresses at home: one reached only away from home can't be asked this way.
    public static func whereToAsk(home: String, found: [String], saved: [String]) -> [String] {
        var out: [String] = []
        for url in [home] + found + saved where !url.isEmpty && !PeerInfo.isPlaceholder(url) {
            guard case .ok(let clean) = Address.normalize(url), !out.contains(clean) else { continue }
            out.append(clean)
        }
        return Array(out.prefix(Discovery.maxServers))
    }
}
