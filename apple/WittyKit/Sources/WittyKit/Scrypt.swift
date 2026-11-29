// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

// SHA-256 (FIPS 180-4), HMAC-SHA256 (RFC 2104), PBKDF2-HMAC-SHA256 (RFC 8018) and scrypt (RFC 7914), written out
// here because Apple's CryptoKit has no scrypt and this package takes nothing from outside: it builds on Linux too,
// so CI tests it anywhere. Only Enter a code uses them (WebJoin.swift), with the server's own parameters. The
// tests check each against its standard's published vectors.

public enum Sha256 {
    private static let k: [UInt32] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ]

    public static func hash(_ message: [UInt8]) -> [UInt8] {
        var h: [UInt32] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19]
        var data = message
        let bitLength = UInt64(message.count) &* 8
        data.append(0x80)
        while data.count % 64 != 56 { data.append(0) }
        for i in (0..<8).reversed() { data.append(UInt8(truncatingIfNeeded: bitLength >> (UInt64(i) * 8))) }
        var w = [UInt32](repeating: 0, count: 64)
        func rotr(_ x: UInt32, _ n: UInt32) -> UInt32 { (x >> n) | (x << (32 - n)) }
        for chunk in stride(from: 0, to: data.count, by: 64) {
            for i in 0..<16 {
                let j = chunk + i * 4
                w[i] = UInt32(data[j]) << 24 | UInt32(data[j + 1]) << 16 | UInt32(data[j + 2]) << 8 | UInt32(data[j + 3])
            }
            for i in 16..<64 {
                let s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >> 3)
                let s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >> 10)
                w[i] = w[i - 16] &+ s0 &+ w[i - 7] &+ s1
            }
            var a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7]
            for i in 0..<64 {
                let s1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25)
                let ch = (e & f) ^ (~e & g)
                let t1 = hh &+ s1 &+ ch &+ k[i] &+ w[i]
                let s0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22)
                let maj = (a & b) ^ (a & c) ^ (b & c)
                let t2 = s0 &+ maj
                hh = g; g = f; f = e; e = d &+ t1; d = c; c = b; b = a; a = t1 &+ t2
            }
            h[0] = h[0] &+ a; h[1] = h[1] &+ b; h[2] = h[2] &+ c; h[3] = h[3] &+ d
            h[4] = h[4] &+ e; h[5] = h[5] &+ f; h[6] = h[6] &+ g; h[7] = h[7] &+ hh
        }
        var out: [UInt8] = []
        out.reserveCapacity(32)
        for v in h { out += [UInt8(v >> 24), UInt8(truncatingIfNeeded: v >> 16), UInt8(truncatingIfNeeded: v >> 8), UInt8(truncatingIfNeeded: v)] }
        return out
    }
}

/// HMAC-SHA256 with the key's two pads made once, for PBKDF2's many rounds and for a proof built from parts.
public struct HmacSha256 {
    private let inner: [UInt8]
    private let outer: [UInt8]
    private var message: [UInt8] = []

    public init(key: [UInt8]) {
        var k = key.count > 64 ? Sha256.hash(key) : key
        k += [UInt8](repeating: 0, count: 64 - k.count)
        inner = k.map { $0 ^ 0x36 }
        outer = k.map { $0 ^ 0x5c }
    }

    public mutating func update(_ part: [UInt8]) { message += part }

    public func finish() -> [UInt8] { Sha256.hash(outer + Sha256.hash(inner + message)) }

    public static func mac(key: [UInt8], _ message: [UInt8]) -> [UInt8] {
        var m = HmacSha256(key: key)
        m.update(message)
        return m.finish()
    }
}

public enum Pbkdf2 {
    public static func sha256(password: [UInt8], salt: [UInt8], iterations: Int, length: Int) -> [UInt8] {
        var out: [UInt8] = []
        out.reserveCapacity(length)
        var block: UInt32 = 1
        while out.count < length {
            var u = HmacSha256.mac(key: password, salt + [UInt8(block >> 24), UInt8(truncatingIfNeeded: block >> 16), UInt8(truncatingIfNeeded: block >> 8), UInt8(truncatingIfNeeded: block)])
            var t = u
            if iterations > 1 {
                for _ in 1..<iterations {
                    u = HmacSha256.mac(key: password, u)
                    for i in 0..<t.count { t[i] ^= u[i] }
                }
            }
            out += t
            block += 1
        }
        return Array(out.prefix(length))
    }
}

public enum Scrypt {
    public enum Failure: Error { case parameters }

    /// scrypt(password, salt, N, r, p, length). N a power of two above 1; memory is 128 × r × N bytes.
    public static func derive(password: [UInt8], salt: [UInt8], n: Int, r: Int, p: Int, length: Int) throws -> [UInt8] {
        guard n > 1, n & (n - 1) == 0, r > 0, p > 0, length > 0, r * p < 1 << 30, n <= Int(Int32.max) / (128 * r) else { throw Failure.parameters }
        let blockBytes = 128 * r
        var b = Pbkdf2.sha256(password: password, salt: salt, iterations: 1, length: p * blockBytes)
        let words = 32 * r
        var x = [UInt32](repeating: 0, count: words)
        var y = [UInt32](repeating: 0, count: words)
        var v = [UInt32](repeating: 0, count: words * n)
        for chunk in 0..<p {
            let start = chunk * blockBytes
            for i in 0..<words {
                let j = start + i * 4
                x[i] = UInt32(b[j]) | UInt32(b[j + 1]) << 8 | UInt32(b[j + 2]) << 16 | UInt32(b[j + 3]) << 24
            }
            x.withUnsafeMutableBufferPointer { xp in
                y.withUnsafeMutableBufferPointer { yp in
                    v.withUnsafeMutableBufferPointer { vp in
                        roMix(xp, yp, vp, r: r, n: n)
                    }
                }
            }
            for i in 0..<words {
                let j = start + i * 4, w = x[i]
                b[j] = UInt8(truncatingIfNeeded: w); b[j + 1] = UInt8(truncatingIfNeeded: w >> 8)
                b[j + 2] = UInt8(truncatingIfNeeded: w >> 16); b[j + 3] = UInt8(truncatingIfNeeded: w >> 24)
            }
        }
        return Pbkdf2.sha256(password: password, salt: b, iterations: 1, length: length)
    }

    private static func roMix(_ x: UnsafeMutableBufferPointer<UInt32>, _ y: UnsafeMutableBufferPointer<UInt32>,
                              _ v: UnsafeMutableBufferPointer<UInt32>, r: Int, n: Int) {
        let words = 32 * r
        for i in 0..<n {
            for k in 0..<words { v[i * words + k] = x[k] }
            blockMix(x, y, r: r)
        }
        for _ in 0..<n {
            let j = Int(x[(2 * r - 1) * 16]) & (n - 1)
            for k in 0..<words { x[k] ^= v[j * words + k] }
            blockMix(x, y, r: r)
        }
    }

    /// BlockMix with Salsa20/8: `b` is worked on in place, `y` is room for it.
    private static func blockMix(_ b: UnsafeMutableBufferPointer<UInt32>, _ y: UnsafeMutableBufferPointer<UInt32>, r: Int) {
        var t = (UInt32(0), UInt32(0), UInt32(0), UInt32(0), UInt32(0), UInt32(0), UInt32(0), UInt32(0),
                 UInt32(0), UInt32(0), UInt32(0), UInt32(0), UInt32(0), UInt32(0), UInt32(0), UInt32(0))
        let last = (2 * r - 1) * 16
        t = (b[last], b[last + 1], b[last + 2], b[last + 3], b[last + 4], b[last + 5], b[last + 6], b[last + 7],
             b[last + 8], b[last + 9], b[last + 10], b[last + 11], b[last + 12], b[last + 13], b[last + 14], b[last + 15])
        for i in 0..<(2 * r) {
            let o = i * 16
            t.0 ^= b[o]; t.1 ^= b[o + 1]; t.2 ^= b[o + 2]; t.3 ^= b[o + 3]
            t.4 ^= b[o + 4]; t.5 ^= b[o + 5]; t.6 ^= b[o + 6]; t.7 ^= b[o + 7]
            t.8 ^= b[o + 8]; t.9 ^= b[o + 9]; t.10 ^= b[o + 10]; t.11 ^= b[o + 11]
            t.12 ^= b[o + 12]; t.13 ^= b[o + 13]; t.14 ^= b[o + 14]; t.15 ^= b[o + 15]
            t = salsa8(t)
            // Even blocks to the first half, odd to the second.
            let d = (i % 2 == 0 ? i / 2 : r + i / 2) * 16
            y[d] = t.0; y[d + 1] = t.1; y[d + 2] = t.2; y[d + 3] = t.3
            y[d + 4] = t.4; y[d + 5] = t.5; y[d + 6] = t.6; y[d + 7] = t.7
            y[d + 8] = t.8; y[d + 9] = t.9; y[d + 10] = t.10; y[d + 11] = t.11
            y[d + 12] = t.12; y[d + 13] = t.13; y[d + 14] = t.14; y[d + 15] = t.15
        }
        for k in 0..<(32 * r) { b[k] = y[k] }
    }

    typealias Block = (UInt32, UInt32, UInt32, UInt32, UInt32, UInt32, UInt32, UInt32,
                       UInt32, UInt32, UInt32, UInt32, UInt32, UInt32, UInt32, UInt32)

    @inline(__always) private static func rotl(_ a: UInt32, _ n: UInt32) -> UInt32 { (a << n) | (a >> (32 - n)) }

    static func salsa8(_ input: Block) -> Block {
        var (x0, x1, x2, x3, x4, x5, x6, x7, x8, x9, x10, x11, x12, x13, x14, x15) = input
        for _ in 0..<4 {
            x4 ^= rotl(x0 &+ x12, 7); x8 ^= rotl(x4 &+ x0, 9); x12 ^= rotl(x8 &+ x4, 13); x0 ^= rotl(x12 &+ x8, 18)
            x9 ^= rotl(x5 &+ x1, 7); x13 ^= rotl(x9 &+ x5, 9); x1 ^= rotl(x13 &+ x9, 13); x5 ^= rotl(x1 &+ x13, 18)
            x14 ^= rotl(x10 &+ x6, 7); x2 ^= rotl(x14 &+ x10, 9); x6 ^= rotl(x2 &+ x14, 13); x10 ^= rotl(x6 &+ x2, 18)
            x3 ^= rotl(x15 &+ x11, 7); x7 ^= rotl(x3 &+ x15, 9); x11 ^= rotl(x7 &+ x3, 13); x15 ^= rotl(x11 &+ x7, 18)
            x1 ^= rotl(x0 &+ x3, 7); x2 ^= rotl(x1 &+ x0, 9); x3 ^= rotl(x2 &+ x1, 13); x0 ^= rotl(x3 &+ x2, 18)
            x6 ^= rotl(x5 &+ x4, 7); x7 ^= rotl(x6 &+ x5, 9); x4 ^= rotl(x7 &+ x6, 13); x5 ^= rotl(x4 &+ x7, 18)
            x11 ^= rotl(x10 &+ x9, 7); x8 ^= rotl(x11 &+ x10, 9); x9 ^= rotl(x8 &+ x11, 13); x10 ^= rotl(x9 &+ x8, 18)
            x12 ^= rotl(x15 &+ x14, 7); x13 ^= rotl(x12 &+ x15, 9); x14 ^= rotl(x13 &+ x12, 13); x15 ^= rotl(x14 &+ x13, 18)
        }
        return (x0 &+ input.0, x1 &+ input.1, x2 &+ input.2, x3 &+ input.3, x4 &+ input.4, x5 &+ input.5, x6 &+ input.6,
                x7 &+ input.7, x8 &+ input.8, x9 &+ input.9, x10 &+ input.10, x11 &+ input.11, x12 &+ input.12,
                x13 &+ input.13, x14 &+ input.14, x15 &+ input.15)
    }
}
