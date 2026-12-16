// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

// The games routes this app uses: exactly the ones the website's player uses. Playing (/games/…, /play/…,
// bezels, controls) is WittyPlay's, under /api/v1/modules/wittyplay; a game's item, metadata and pictures stay the
// server's, under /api/v1. Nothing here sends or receives a game's file.

extension WittyClient {
    private static let gamesDecoder = JSONDecoder()

    private func decode<T: Decodable>(_ method: String, _ path: String, body: Data? = nil) async throws -> T {
        try Self.gamesDecoder.decode(T.self, from: try await call(method, path, body: body))
    }

    private func decodeAs<T: Decodable>(_ type: T.Type, _ method: String, _ path: String, body: Data? = nil, wait: TimeInterval? = nil) async throws -> T {
        try Self.gamesDecoder.decode(T.self, from: try await call(method, path, body: body, wait: wait))
    }

    /// How long starting a game may take. A disc game is read and set up first, which took 83
    /// seconds for a PlayStation game on a Mac: the server's docs say to let it.
    public static let gameStartWait: TimeInterval = 300

    private func json<T: Encodable>(_ value: T) throws -> Data { try JSONEncoder().encode(value) }

    public func gamesHome(library: Int64) async throws -> GamesHome { try await decode("GET", Self.wittyPlay + "/games/home?library=\(library)") }

    /// Every console, with that library's count of games for each when one is given.
    public func gameConsoles(library: Int64? = nil) async throws -> [GameConsole] {
        try await decodeAs([GameConsole]?.self, "GET", Self.wittyPlay + "/games/consoles" + (library.map { "?library=\($0)" } ?? "")) ?? []
    }

    /// `sort` is `title`, `newest`, `oldest`, `rating` or `added`, as the website's. `players`
    /// keeps games for at least that many, as the website's Made for two shelf (`players=2`).
    public func games(library: Int64, console: String? = nil, players: Int? = nil, sort: String = "rating", offset: Int = 0, limit: Int = 60) async throws -> GameItemPage {
        try await decode("GET", Self.gamesPath(library: library, console: console, players: players, sort: sort, offset: offset, limit: limit))
    }

    static func gamesPath(library: Int64, console: String? = nil, players: Int? = nil, sort: String = "rating", offset: Int = 0, limit: Int = 60) -> String {
        let descending = sort == "rating" || sort == "added"
        var path = "/items?library=\(library)&kind=game&sort=\(queryValue(sort))&desc=\(descending ? 1 : 0)&offset=\(offset)&limit=\(limit)"
        if let console, !console.isEmpty { path += "&console=\(queryValue(console))" }
        if let players, players > 1 { path += "&players=\(players)" }
        return path
    }

    public func gameItem(_ id: Int64) async throws -> GameItem { try await decode("GET", "/items/\(id)") }
    public func gameCheck(_ id: Int64) async throws -> GameCheck { try await decode("GET", Self.wittyPlay + "/games/\(id)/check") }
    public func gameDetails(_ id: Int64) async throws -> GameDetails { try await decode("GET", "/games/\(id)/metadata") }
    public func gamePersonal(_ id: Int64) async throws -> GamePersonal { try await decode("GET", Self.wittyPlay + "/games/\(id)/meta") }

    @discardableResult
    public func setGameFavourite(_ id: Int64, _ on: Bool) async throws -> GamePersonal {
        try await decode("PUT", Self.wittyPlay + "/games/\(id)/meta", body: try json(["favourite": on]))
    }

    public func gameSaves(_ id: Int64) async throws -> [GameSave] {
        try await decodeAs([GameSave]?.self, "GET", Self.wittyPlay + "/games/\(id)/saves") ?? []
    }

    public func deleteGameSave(_ id: Int64, slot: Int) async throws {
        _ = try await call("DELETE", Self.gameSavePath(id, slot: slot))
    }

    /// Renames a save, `PATCH /games/{id}/saves/{slot}`; an empty name clears it. The answer is the slot's save.
    @discardableResult
    public func renameGameSave(_ id: Int64, slot: Int, name: String) async throws -> GameSave {
        try await decode("PATCH", Self.gameSavePath(id, slot: slot), body: GameSaveNames.renameBody(name))
    }

    static func gameSavePath(_ id: Int64, slot: Int) -> String { wittyPlay + "/games/\(id)/saves/\(slot)" }

    /// A state's picture. `version` is its `updatedAt`, so a newer save is a new picture.
    public func gameSaveThumbURL(_ id: Int64, slot: Int, version: Int64) -> URL? {
        mediaURL("/api/v1" + Self.wittyPlay + "/games/\(id)/saves/\(slot)/thumb?v=\(version)")
    }

    /// Covers come as smaller copies, as big as they'll be seen.
    public func gamePosterURL(_ game: GameItem, width: Int) -> URL? {
        mediaURL("/api/v1/items/\(game.id)/poster?v=\(game.updatedAt ?? 0)&w=\(min(640, max(64, width)))")
    }

    public func gameBackdropURL(_ game: GameItem) -> URL? {
        mediaURL("/api/v1/items/\(game.id)/backdrop?v=\(game.updatedAt ?? 0)")
    }

    public func gameBezelURL(_ bezel: Int64) -> URL? { mediaURL("/api/v1" + Self.wittyPlay + "/game-bezels/\(bezel)") }

    /// Where WittyPlay answers its own calls (module API 6): everything after this prefix is the module's. A server
    /// without WittyPlay answers 424 there, naming the module.
    public static let wittyPlay = "/modules/wittyplay"
    /// WittyCouch's routes (game PCs on the network, played from here): its module's own paths, module API 6.
    public static let wittyCouch = "/modules/wittycouch"
    /// WittyRigs's routes (someone's own PC, its games and its sessions): its module's own paths, module API 6.
    public static let wittyRigs = "/modules/wittyrigs"

    static func controlsPath(console: String, device: String, game: Int64?) -> String {
        var path = wittyPlay + "/consoles/\(pathPart(console))/controls?device=\(queryValue(device))"
        if let game { path += "&game=\(game)" }
        return path
    }

    static func resolvePadPath(controller: String, console: String, game: Int64) -> String {
        wittyPlay + "/game-profiles/resolve?kind=gamepad&controller=\(queryValue(controller))&console=\(queryValue(console))&game=\(game)"
    }

    static let backgroundPath = wittyPlay + "/game-background"

    public func gameControls(console: String, device: String, game: Int64? = nil) async throws -> GameControls {
        try await decode("GET", Self.controlsPath(console: console, device: device, game: game))
    }

    /// `controller` is `vendor:product` in lowercase hex, or `id:<name>` for a pad without numbers.
    public func resolvePad(controller: String, console: String, game: Int64) async throws -> ResolvedPad {
        try await decode("GET", Self.resolvePadPath(controller: controller, console: console, game: game))
    }

    public func gameSettings(item: Int64) async throws -> GameSettings { try await decode("GET", Self.wittyPlay + "/games/settings?item=\(item)") }

    public func gameBackground() async throws -> GameBackground { try await decode("GET", Self.backgroundPath) }

    /// For a game in an archive: ask about once a second until it's ready, then play.
    public func prepareGame(_ id: Int64) async throws -> GamePrepare {
        try await decode("POST", Self.wittyPlay + "/games/\(id)/prepare", body: Data("{}".utf8))
    }

    /// Starts a game. Starting another saves and ends whatever this account was playing, anywhere.
    public func playGame(_ id: Int64, resume: Bool, safeMode: Bool = false) async throws -> GameSession {
        struct Start: Encodable { let resume: Bool; let client: String; let safeMode: Bool? }
        return try await decodeAs(GameSession.self, "POST", Self.wittyPlay + "/games/\(id)/play", body: try json(Start(resume: resume, client: "native", safeMode: safeMode ? true : nil)),
                                  wait: Self.gameStartWait)
    }

    public func gameSession(_ sid: String) async throws -> GameSession {
        try await decode("GET", Self.wittyPlay + "/play/\(Self.pathPart(sid))?client=native")
    }

    /// What accepting an invite answers: the session to play as a seat.
    public struct AcceptedInvite: Decodable, Sendable {
        public let sid: String
        public let seat: Int?
    }

    /// Accepts a friend's invite to a game: a seat in it, the lowest player free or watching when all are taken.
    public func acceptGameInvite(_ id: String) async throws -> AcceptedInvite {
        try await decode("POST", Self.wittyPlay + "/games/online/invites/\(Self.pathPart(id))/accept", body: Data("{}".utf8))
    }

    /// Gives up a seat in someone else's game; their game goes on.
    public func leaveGameSeat(_ sid: String, user: Int64) async throws {
        _ = try await call("DELETE", Self.wittyPlay + "/play/\(Self.pathPart(sid))/seats/\(user)")
    }

    public func gameAction(_ sid: String, _ action: GameAction) async throws {
        _ = try await call("POST", Self.wittyPlay + "/play/\(Self.pathPart(sid))/action", body: try json(action))
    }

    /// Saves and stops (or, with `save` false, stops without writing where the person is: the game's own battery
    /// save is still kept). The answer comes once everything is written.
    public func stopGame(_ sid: String, save: Bool = true) async throws {
        _ = try await call("DELETE", Self.stopGamePath(sid, save: save))
    }

    static func stopGamePath(_ sid: String, save: Bool) -> String {
        wittyPlay + "/play/\(pathPart(sid))" + (save ? "" : "?save=false")
    }

    /// The stream's WebRTC offer, `POST /play/{sid}/stream`, signed in by header.
    public func gameStreamOfferRequest(_ sid: String) -> URLRequest? {
        guard let url = mediaURL("/api/v1" + Self.wittyPlay + "/play/\(Self.pathPart(sid))/stream") else { return nil }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.timeoutInterval = 15
        for (name, value) in authHeaders { request.setValue(value, forHTTPHeaderField: name) }
        return request
    }

    /// The stream's WebSocket: the hello goes first, as text. The sign-in goes in its header, never the address.
    public func gameStreamRequest(_ sid: String) -> URLRequest? {
        socketRequest("/api/v1" + Self.wittyPlay + "/play/\(Self.pathPart(sid))/stream")
    }

    /// A WebSocket's request, signed in by header: the token never goes in the address.
    private func socketRequest(_ path: String) -> URLRequest? {
        guard let http = mediaURL(path),
              var parts = URLComponents(url: http, resolvingAgainstBaseURL: false) else { return nil }
        parts.scheme = parts.scheme == "https" ? "wss" : "ws"
        guard let url = parts.url else { return nil }
        var request = URLRequest(url: url)
        for (name, value) in authHeaders { request.setValue(value, forHTTPHeaderField: name) }
        return request
    }
}
