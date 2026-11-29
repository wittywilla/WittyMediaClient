// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

private func hex(_ bytes: [UInt8]) -> String { bytes.map { String(format: "%02x", $0) }.joined() }

/// The published vectors (FIPS 180-4 examples, RFC 4231, RFC 7914), as Node's crypto gives them too.
final class ScryptTests: XCTestCase {
    func testSHA256() {
        XCTAssertEqual(hex(Sha256.hash([])), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        XCTAssertEqual(hex(Sha256.hash(Array("abc".utf8))), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        XCTAssertEqual(hex(Sha256.hash(Array(repeating: UInt8(ascii: "a"), count: 1000))), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3")
    }

    func testHMAC() {
        XCTAssertEqual(hex(HmacSha256.mac(key: Array("Jefe".utf8), Array("what do ya want for nothing?".utf8))),
                       "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843")
        XCTAssertEqual(hex(HmacSha256.mac(key: Array(repeating: 0xaa, count: 131), Array("Test Using Larger Than Block-Size Key - Hash Key First".utf8))),
                       "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54", "a key longer than a block is hashed first")
    }

    func testPBKDF2() {
        XCTAssertEqual(hex(Pbkdf2.sha256(password: Array("passwd".utf8), salt: Array("salt".utf8), iterations: 1, length: 64)),
                       "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783")
    }

    func testScrypt() throws {
        XCTAssertEqual(hex(try Scrypt.derive(password: [], salt: [], n: 16, r: 1, p: 1, length: 64)),
                       "77d6576238657b203b19ca42c18a0497f16b4844e3074ae8dfdffa3fede21442fcd0069ded0948f8326a753a0fc81f17e8d3e0fb2e0d3628cf35e20c38d18906")
        XCTAssertEqual(hex(try Scrypt.derive(password: Array("password".utf8), salt: Array("NaCl".utf8), n: 1024, r: 8, p: 16, length: 64)),
                       "fdbabe1c9d3472007856e7190d01e9fe7c6ad7cbc8237830e77376634b3731622eaf30d92e22a3886ff109279d9830dac727afb94a83ee6d8360cbdfa2cc0640")
        XCTAssertThrowsError(try Scrypt.derive(password: [], salt: [], n: 15, r: 1, p: 1, length: 64), "N must be a power of two")
    }
}

final class WebJoinTests: XCTestCase {
    func testCodesAsTyped() {
        XCTAssertEqual(WebJoin.clean("abcd-2345"), "ABCD2345")
        XCTAssertEqual(WebJoin.clean(" abcd 2345 "), "ABCD2345")
        XCTAssertEqual(WebJoin.clean("ABCO-I2L5"), "ABC0-1215".replacingOccurrences(of: "-", with: ""), "O is 0, I and L are 1")
        XCTAssertEqual(WebJoin.clean("ABCD-234"), "", "too short")
        XCTAssertEqual(WebJoin.clean("ABCD-23456"), "", "too long")
        XCTAssertEqual(WebJoin.clean("ABCU-2345"), "", "U is never in a code")
        XCTAssertEqual(WebJoin.show("ABCD2345"), "ABCD-2345")
        XCTAssertTrue(WebJoin.looksLikeCode("abcd-2345"))
        XCTAssertTrue(WebJoin.looksLikeCode("ABCD2345"))
        XCTAssertFalse(WebJoin.looksLikeCode("nas.local"))
        XCTAssertFalse(WebJoin.looksLikeCode("homeserver"))
        XCTAssertFalse(WebJoin.looksLikeCode("192.168.1.5"))
    }

    // The same keys and proof as the server and the desktop app (Node's crypto.scryptSync, createHmac).
    func testKeysAndProofMatchTheServers() {
        let keys = WebJoin.derive("ABCD2345")
        XCTAssertEqual(hex(keys.find), "5245141ce8c9422484c740aaa45fc04dad21590fe2308a1f42b99d23ce3a08e6")
        XCTAssertEqual(hex(keys.proof), "0ccd8499cbc75d26233d742ae41a21d39a1587cfeb6e55559614abf7325b9d25")
        let proof = WebJoin.proof(key: keys.proof, role: "server", deviceNonce: [UInt8](repeating: 1, count: 16),
                                  serverNonce: [UInt8](repeating: 2, count: 16), identityKey: "pubkey-x")
        XCTAssertEqual(hex(proof), "015a53eff80eb96d7a5d885f2953fed2f2fe38975cc62d64668c0fd9be5ec98e")
    }

    /// A server that made the code, as api_connect.go answers. Small keys, so the test needn't wait for scrypt.
    private final class Made: @unchecked Sendable {
        let keys = WebJoin.Keys(find: Array(repeating: 7, count: 32), proof: Array(repeating: 9, count: 32))
        let identity = "server-key"
        var liar = false
        var refuse = false
        var asked: [String] = []
        let serverNonce = [UInt8](repeating: 3, count: 16)

        func post(_ path: String, _ body: Data) throws -> Data {
            asked.append(path)
            let o = try XCTUnwrap(JSONSerialization.jsonObject(with: body) as? [String: Any])
            XCTAssertEqual(o["find"] as? String, WebJoin.hex(keys.find))
            let deviceNonce = [UInt8](Data(base64Encoded: o["nonce"] as? String ?? "") ?? Data())
            if path == "/connect/hello" {
                let proof = WebJoin.proof(key: liar ? Array(repeating: 1, count: 32) : keys.proof, role: "server",
                                          deviceNonce: deviceNonce, serverNonce: serverNonce, identityKey: identity)
                return try JSONSerialization.data(withJSONObject: ["nonce": Data(serverNonce).base64EncodedString(),
                                                                   "proof": Data(proof).base64EncodedString(), "publicKey": identity])
            }
            if refuse { throw APIError(status: 403, message: "Too many tries. Show a new code.") }
            let expected = WebJoin.proof(key: keys.proof, role: "device", deviceNonce: deviceNonce, serverNonce: serverNonce, identityKey: identity)
            XCTAssertEqual(o["proof"] as? String, Data(expected).base64EncodedString(), "the device proves it knows the code")
            XCTAssertEqual(o["device"] as? String, "Apple TV")
            return try JSONSerialization.data(withJSONObject: ["token": "tok-1", "serverName": "Home\u{202E} server"])
        }
    }

    func testTheServerThatMadeTheCodeSignsIn() async throws {
        let made = Made()
        let answer = try await WebJoin.ask(post: { try made.post($0, $1) }, keys: made.keys, identityKey: made.identity, device: "Apple TV", platform: "tvOS")
        XCTAssertEqual(answer, .signedIn(token: "tok-1", serverName: "Home server"))
        XCTAssertEqual(made.asked, ["/connect/hello", "/connect/answer"])
    }

    func testAServerThatCantProveItGetsNothingMore() async throws {
        let made = Made()
        made.liar = true
        let answer = try await WebJoin.ask(post: { try made.post($0, $1) }, keys: made.keys, identityKey: made.identity, device: "Apple TV", platform: "tvOS")
        XCTAssertEqual(answer, .liar)
        XCTAssertEqual(made.asked, ["/connect/hello"], "no proof of the device's was sent")
        // Proved with another identity key than the one this app checked.
        let other = Made()
        let wrongKey = try await WebJoin.ask(post: { try other.post($0, $1) }, keys: other.keys, identityKey: "another-key", device: "Apple TV", platform: "tvOS")
        XCTAssertEqual(wrongKey, .liar)
    }

    func testOtherServersAndRefusals() async throws {
        let notHere = try await WebJoin.ask(post: { _, _ in throw APIError(status: 404, message: "No such code") },
                                            keys: WebJoin.Keys(find: [1], proof: [2]), identityKey: "k", device: "d", platform: "p")
        XCTAssertEqual(notHere, .notHere)
        let restarted = try await WebJoin.ask(post: { _, _ in throw APIError(status: 404, message: "The server restarted. Show a new code.", code: "restarted") },
                                              keys: WebJoin.Keys(find: [1], proof: [2]), identityKey: "k", device: "d", platform: "p")
        XCTAssertEqual(restarted, .restarted("The server restarted. Show a new code."))
        let made = Made()
        made.refuse = true
        let refused = try await WebJoin.ask(post: { try made.post($0, $1) }, keys: made.keys, identityKey: made.identity, device: "Apple TV", platform: "tvOS")
        XCTAssertEqual(refused, .refused("Too many tries. Show a new code."))
        do {
            _ = try await WebJoin.ask(post: { _, _ in throw URLError(.cannotConnectToHost) }, keys: WebJoin.Keys(find: [1], proof: [2]), identityKey: "k", device: "d", platform: "p")
            XCTFail("unreachable is thrown")
        } catch is URLError {}
    }

    func testWhatSeveralAnswersComeTo() {
        XCTAssertEqual(WebJoin.outcome([("a", .notHere), ("b", .signedIn(token: "t", serverName: "B")), ("c", .refused("no"))]),
                       .signedIn(url: "b", token: "t", serverName: "B"))
        XCTAssertEqual(WebJoin.outcome([("a", .restarted("again")), ("c", .refused("no"))]), .refused("no"))
        XCTAssertEqual(WebJoin.outcome([("a", .restarted("again")), ("b", .liar)]), .used("again"))
        XCTAssertEqual(WebJoin.outcome([("a", .notHere), ("b", .liar)]), .notFound)
        XCTAssertEqual(WebJoin.outcome([]), .notFound)
    }

    func testWhereToAsk() {
        let away = PeerInfo.placeholderAddress(serverID: "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5")
        let list = WebJoin.whereToAsk(home: "http://192.168.1.5:9797", found: ["http://192.168.1.5:9797", "http://10.0.0.2:9797"],
                                      saved: [away, "http://nas.local:9797", ""])
        XCTAssertEqual(list, ["http://192.168.1.5:9797", "http://10.0.0.2:9797", "http://nas.local:9797"])
    }
}

final class InviteHomeTests: XCTestCase {
    private let id = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5"
    private var base: String { "wittymedia://p2p/\(id)?s=abcdefghijklmnop0123" }

    func testTheQRCodesHomeAndCode() throws {
        let invite = try XCTUnwrap(PeerConnect.invite(from: base + "&h=http%3A%2F%2F192.168.1.5%3A9797&c=abcd-2345"))
        XCTAssertEqual(invite.home, "http://192.168.1.5:9797")
        XCTAssertEqual(invite.code, "ABCD2345")
    }

    func testBothOrNeither() throws {
        let noCode = try XCTUnwrap(PeerConnect.invite(from: base + "&h=http%3A%2F%2F192.168.1.5%3A9797"))
        XCTAssertEqual(noCode.home, "")
        XCTAssertEqual(noCode.code, "")
        let badCode = try XCTUnwrap(PeerConnect.invite(from: base + "&h=http%3A%2F%2F192.168.1.5&c=nope"))
        XCTAssertEqual(badCode.home, "")
        let noHome = try XCTUnwrap(PeerConnect.invite(from: base + "&c=ABCD2345"))
        XCTAssertEqual(noHome.code, "")
        let plain = try XCTUnwrap(PeerConnect.invite(from: base))
        XCTAssertEqual(plain.home, "")
    }

    func testOnlyAPlainWebAddressIsAHome() {
        XCTAssertEqual(PeerConnect.inviteHome("http://192.168.1.5:9797"), "http://192.168.1.5:9797")
        XCTAssertEqual(PeerConnect.inviteHome("https://media.example/"), "https://media.example")
        XCTAssertEqual(PeerConnect.inviteHome("HTTP://nas.local"), "http://nas.local")
        XCTAssertEqual(PeerConnect.inviteHome("ftp://nas.local"), "")
        XCTAssertEqual(PeerConnect.inviteHome("http://user:pw@nas.local"), "", "no one's sign-in in an address")
        XCTAssertEqual(PeerConnect.inviteHome("http://nas.local/settings"), "")
        XCTAssertEqual(PeerConnect.inviteHome("http://nas.local/?x=1"), "")
        XCTAssertEqual(PeerConnect.inviteHome("http://nas.local/#x"), "")
        XCTAssertEqual(PeerConnect.inviteHome("javascript:alert(1)"), "")
        XCTAssertEqual(PeerConnect.inviteHome("http://" + String(repeating: "a", count: 300)), "")
    }
}
