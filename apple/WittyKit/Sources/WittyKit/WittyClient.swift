// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

public struct APIError: LocalizedError {
    public let status: Int
    public let message: String
    /// Where a redirect that wasn't followed pointed.
    public let location: String?
    /// Signing in needs the code from an authenticator app, or the one given was wrong.
    public let twoFactor: Bool
    /// The refusal's name for programs (`code`, or `reason` on the pairing routes): "screen-time", "wrong-pin".
    /// Empty when the server gave none.
    public let code: String
    /// The whole answer, for the refusals that carry more than words (`screenTime`, `room`, `triesLeft`).
    public let body: Data
    /// How long the server asked this app to wait, from `Retry-After`, in seconds. 0 when it didn't say.
    public let retryAfter: Int
    public var errorDescription: String? { message }
    public var isExpiredSignIn: Bool { status == 401 }

    public init(status: Int, message: String, location: String? = nil, twoFactor: Bool = false, code: String = "",
                body: Data = Data(), retryAfter: Int = 0) {
        self.status = status
        self.message = message
        self.location = location
        self.twoFactor = twoFactor
        self.code = code
        self.body = body
        self.retryAfter = retryAfter
    }

    /// The refusal's own JSON read as something, for the few that carry a whole object beside the words.
    public func decoded<T: Decodable>(_ type: T.Type) -> T? { try? JSONDecoder().decode(T.self, from: body) }
}

/// How much of an answer this app will read. A server that hasn't proved itself gets very little,
/// since it can only have small things to say: asking it costs no more than that.
enum AnswerLimit {
    static let unproved = 256 * 1024
    static let signedIn = 32 * 1024 * 1024
    static let picture = 16 * 1024 * 1024
    static let report = 64 * 1024
}

/// One answer being read, with a limit. Only touched on the session's own queue, or under the lock.
private final class Transfer {
    let limit: Int
    var data = Data()
    var response: URLResponse?
    var tooBig = false
    var waiting: CheckedContinuation<(Data, URLResponse), Error>?

    init(limit: Int, waiting: CheckedContinuation<(Data, URLResponse), Error>) {
        self.limit = limit
        self.waiting = waiting
    }
}

/// The session's delegate. It reads answers up to their limit, and follows a redirect only
/// within the same server: same scheme, host and port, where the sign-in has already gone.
/// Anything else comes back as the redirect it was, with its `Location`, and is never
/// followed: a move from http to https has to be proved all over again at the new address.
private final class SessionGuard: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private var transfers: [Int: Transfer] = [:]

    func add(_ task: URLSessionTask, limit: Int, waiting: CheckedContinuation<(Data, URLResponse), Error>) {
        lock.lock()
        transfers[task.taskIdentifier] = Transfer(limit: limit, waiting: waiting)
        lock.unlock()
    }

    private func transfer(_ task: URLSessionTask) -> Transfer? {
        lock.lock()
        defer { lock.unlock() }
        return transfers[task.taskIdentifier]
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        guard let from = task.originalRequest?.url, let to = request.url, Origin.same(from, to) else {
            completionHandler(nil)
            return
        }
        completionHandler(request)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let transfer = transfer(dataTask) else {
            completionHandler(.cancel)
            return
        }
        transfer.response = response
        if response.expectedContentLength > Int64(transfer.limit) {
            transfer.tooBig = true
            completionHandler(.cancel)
            return
        }
        completionHandler(.allow)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard let transfer = transfer(dataTask), !transfer.tooBig else { return }
        if transfer.data.count + data.count > transfer.limit {
            transfer.tooBig = true
            transfer.data = Data()
            dataTask.cancel()
            return
        }
        transfer.data.append(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        lock.lock()
        let finished = transfers.removeValue(forKey: task.taskIdentifier)
        lock.unlock()
        guard let finished, let waiting = finished.waiting else { return }
        finished.waiting = nil
        if finished.tooBig {
            waiting.resume(throwing: APIError(status: 0, message: "The server sent more than this app will read."))
        } else if let error {
            waiting.resume(throwing: error)
        } else if let response = finished.response {
            waiting.resume(returning: (finished.data, response))
        } else {
            waiting.resume(throwing: URLError(.badServerResponse))
        }
    }
}

/// One connection to one server. The token goes in a header, so it stays out
/// of URLs and logs.
public final class WittyClient: @unchecked Sendable {
    /// The oldest API revision this app was written for: 20, WittyMediaServer 0.9's. A server below it is told to update.
    public static let minimumAPIRevision = 20
    /// This family's name in `minClientVersions`.
    public static let platform = "apple"

    /// The server's own address: where it is at home, and the name everything kept about it goes under.
    public let base: String
    public let token: String
    /// The other way to the server, when there is one: see PeerRoute.swift. Shared, so a connection
    /// made before the way changed follows it.
    public let route: RouteBox?
    let apiPath = "/api/v1" // the contract: docs/CLIENT-API.md
    private let session: URLSession
    private let sessionGuard = SessionGuard()
    private let answerLimit: Int
    private let decoder = JSONDecoder()

    /// Quick is for questions to an address not yet trusted, which get short waits and small answers.
    public init(base: String, token: String = "", quick: Bool = false, route: RouteBox? = nil) {
        self.base = base
        self.token = token
        self.route = route
        answerLimit = quick ? AnswerLimit.unproved : AnswerLimit.signedIn
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = quick ? 5 : 60 // the first play request probes the file
        // Starting a disc game can take minutes on a small server: see `playGame`.
        config.timeoutIntervalForResource = quick ? 5 : 600
        // Only ever the bearer token: no cookies, no remembered passwords, nothing kept on disk.
        config.httpCookieStorage = nil
        config.httpCookieAcceptPolicy = .never
        config.httpShouldSetCookies = false
        config.urlCredentialStorage = nil
        config.urlCache = nil
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        #if !canImport(FoundationNetworking)
        config.tlsMinimumSupportedProtocolVersion = .TLSv12
        #endif
        session = URLSession(configuration: config, delegate: sessionGuard, delegateQueue: nil)
    }

    // A session keeps itself and its delegate alive until it's told it can go.
    deinit { session.finishTasksAndInvalidate() }

    /// The headers an API or artwork request to this server needs. Video doesn't
    /// use these: its addresses carry a short-lived stream token instead.
    public var authHeaders: [String: String] {
        var headers = token.isEmpty ? [:] : ["Authorization": "Bearer \(token)"]
        // The address on this device answers nobody without this: see PeerRoute.swift.
        if let away = route?.current { headers[PeerConnect.secretHeader] = away.secret }
        return headers
    }

    /// Where requests go right now: the server's own address, or the one on this device that
    /// leads to it from away.
    public var root: String { route?.current?.origin ?? base }

    /// An address this connection made earlier, as it would be made now. The way to the server
    /// can change while a screen is up; a picture's address shouldn't die with the old way.
    /// Nil for an address that was never this server's.
    public func current(_ url: URL) -> URL? {
        guard let now = URL(string: root) else { return nil }
        if Origin.same(url, now) { return url }
        guard let home = URL(string: base), Origin.same(url, home) || PeerRoute.isLocalAddress(url),
              var parts = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return nil }
        parts.scheme = now.scheme
        parts.host = now.host
        parts.port = now.port
        return parts.url
    }

    /// A connection lost, or the way from away saying it can't get through, is worth telling
    /// whoever chooses the way: it may be time for the other one.
    private func noteTrouble(_ error: Error) {
        guard let route, let code = (error as? URLError)?.code, code != .cancelled else { return }
        route.trouble(code == .notConnectedToInternet ? .offline : .lost)
    }

    /// Reads one answer, no further than its limit. Leaving the screen cancels it.
    private func fetch(_ request: URLRequest, limit: Int) async throws -> (Data, URLResponse) {
        let task = session.dataTask(with: request)
        let keeper = sessionGuard
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (waiting: CheckedContinuation<(Data, URLResponse), Error>) in
                keeper.add(task, limit: limit, waiting: waiting)
                task.resume()
            }
        } onCancel: {
            task.cancel()
        }
    }

    /// `wait` is how long to wait for the answer, for the few routes that take minutes on purpose.
    func call(_ method: String, _ path: String, body: Data? = nil, wait: TimeInterval? = nil) async throws -> Data {
        try await send(method, path, body: body, wait: wait).data
    }

    /// One answer with its headers, for the routes that are asked again with an `ETag`. A 304 is an answer
    /// here and not a failure: `status` says which it was, and `data` is then empty.
    public struct Answer: Sendable {
        public let status: Int
        public let data: Data
        public let headers: [String: String]

        public init(status: Int, data: Data, headers: [String: String]) {
            self.status = status
            self.data = data
            self.headers = headers
        }

        /// A header by name, whatever case the server wrote it in.
        public func header(_ name: String) -> String? {
            let wanted = name.lowercased()
            return headers.first { $0.key.lowercased() == wanted }?.value
        }
    }

    /// The request every other one is made of. `headers` go beside the sign-in, never in its place.
    func send(_ method: String, _ path: String, body: Data? = nil, headers: [String: String] = [:],
              wait: TimeInterval? = nil) async throws -> Answer {
        guard let url = URL(string: root + apiPath + path) else {
            throw APIError(status: 0, message: "That server address can't be used.")
        }
        var request = URLRequest(url: url)
        if let wait { request.timeoutInterval = wait }
        request.httpMethod = method
        request.httpBody = body
        if body != nil { request.setValue("application/json", forHTTPHeaderField: "Content-Type") }
        for (name, value) in headers { request.setValue(value, forHTTPHeaderField: name) }
        for (name, value) in authHeaders { request.setValue(value, forHTTPHeaderField: name) }
        let place = "\(method) \(path.split(separator: "?").first.map(String.init) ?? path)"
        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await fetch(request, limit: answerLimit)
        } catch {
            // Leaving a screen cancels what it asked for, which is nothing to report.
            if !token.isEmpty, !(error is CancellationError), (error as? URLError)?.code != .cancelled {
                ClientLog.shared.warn("network", "\(place) failed: \((error as? URLError)?.code.rawValue ?? 0)")
            }
            noteTrouble(error)
            throw error
        }
        guard let http = response as? HTTPURLResponse else {
            throw APIError(status: 0, message: "The server sent an answer that can't be read.")
        }
        var said: [String: String] = [:]
        for (name, value) in http.allHeaderFields {
            if let name = name as? String, let value = value as? String { said[name] = value }
        }
        guard (200..<300).contains(http.statusCode) || (http.statusCode == 304 && headers["If-None-Match"] != nil) else {
            if http.statusCode == 502, http.value(forHTTPHeaderField: PeerConnect.errorHeader) != nil { route?.trouble(.lost) }
            struct Failure: Decodable {
                let error: String?
                let twoFactor: Bool?
                let code: String?
                let reason: String?
                let retryAfterSec: Int?
            }
            // A server still being set up answers every route with 503 setup_required: the app says so, on every route.
            if let setup = SetupRequired.from(status: http.statusCode, body: data), !token.isEmpty {
                NotificationCenter.default.post(name: .wittySetupRequired, object: nil, userInfo: ["url": setup.url, "base": base])
            }
            // Waiting for an administrator after an update: the app's page for it says so (PostUpdate.swift).
            if let wait = PostUpdate.from(status: http.statusCode, body: data) {
                NotificationCenter.default.post(name: .wittyPostUpdate, object: nil, userInfo: ["server": wait.server, "finishAt": wait.finishAt, "base": base])
            }
            let failure = try? decoder.decode(Failure.self, from: data)
            let words = failure?.error.map { PlainWords.clean($0) } ?? ""
            let message = words.isEmpty ? "The server answered with an error (\(http.statusCode))." : words
            reportFailure(place, method: method, status: http.statusCode, message: message, request: http.value(forHTTPHeaderField: "X-Request-Id") ?? "")
            let wait = failure?.retryAfterSec ?? Int(http.value(forHTTPHeaderField: "Retry-After") ?? "") ?? 0
            throw APIError(status: http.statusCode, message: message, location: http.value(forHTTPHeaderField: "Location"),
                           twoFactor: failure?.twoFactor == true,
                           code: PlainWords.clean(failure?.code ?? failure?.reason ?? "", limit: 40), body: data, retryAfter: max(0, wait))
        }
        return Answer(status: http.statusCode, data: data, headers: said)
    }

    /// Only for a signed-in connection: an address being tried has its own words on
    /// screen. A sign-in that has run out, a stream already gone and a module that isn't installed (424, which is
    /// how the app learns whether Game PCs and the like are there) are normal.
    private func reportFailure(_ place: String, method: String, status: Int, message: String, request: String) {
        guard !token.isEmpty, status != 401, status != 424, !(method == "DELETE" && status == 404) else { return }
        ClientLog.shared.report(status >= 500 ? "error" : "warn", "request", "\(place) answered \(status): \(message)", request: request)
    }

    /// This app's own errors, for the server's log. The answer is all that comes back:
    /// it skips `call`, so a report that fails can't become a report of its own.
    func sendClientLog(_ body: Data) async throws -> Int {
        guard let url = URL(string: root + apiPath + "/logs/client") else { return 0 }
        var request = URLRequest(url: url, timeoutInterval: 10)
        request.httpMethod = "POST"
        request.httpBody = body
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        for (name, value) in authHeaders { request.setValue(value, forHTTPHeaderField: name) }
        let (_, response) = try await fetch(request, limit: AnswerLimit.report)
        return (response as? HTTPURLResponse)?.statusCode ?? 0
    }

    func get<T: Decodable>(_ path: String) async throws -> T {
        try decoder.decode(T.self, from: try await call("GET", path))
    }

    /// A request with a JSON body whose answer is read as something.
    func ask<T: Decodable, B: Encodable>(_ method: String, _ path: String, _ body: B) async throws -> T {
        try decoder.decode(T.self, from: try await call(method, path, body: try JSONEncoder().encode(body)))
    }

    /// A request with a JSON body whose answer doesn't matter beyond its being a yes.
    func tell<B: Encodable>(_ method: String, _ path: String, _ body: B) async throws {
        _ = try await call(method, path, body: try JSONEncoder().encode(body))
    }

    public func capabilities() async throws -> Capabilities { try await get("/capabilities") }
    public func status() async throws -> ServerStatus { try await get("/status") }
    public func profiles() async throws -> Profiles { try await get("/profiles") }
    public func home() async throws -> Home { try await get("/home") }
    public func item(_ id: Int64) async throws -> Item { try await get("/items/\(id)") }
    public func show(_ id: Int64) async throws -> ShowDetail { try await get("/shows/\(id)") }
    public func shows(library: Int64) async throws -> ShowPage { try await get("/shows?library=\(library)&sort=title") }
    public func items(library: Int64, offset: Int, limit: Int) async throws -> ItemPage {
        try await get("/items?library=\(library)&offset=\(offset)&limit=\(limit)&sort=title")
    }

    /// Words go to the server as they are, in one query value. Shows and films are searched:
    /// a show's episodes are behind the show.
    public func search(_ words: String, limit: Int = 40) async throws -> SearchResults {
        guard let query = Self.searchQuery(words) else { return SearchResults(items: [], shows: []) }
        async let items: ItemPage = get("/items?search=\(query)&noEpisodes=1&limit=\(limit)")
        async let shows: ShowPage = get("/shows?search=\(query)&limit=\(limit)")
        return SearchResults(items: uniqued(try await items.items ?? []), shows: uniqued(try await shows.shows ?? []))
    }

    /// Percent-encoded so nothing typed can add a parameter. Nil when there's nothing worth asking.
    public static func searchQuery(_ words: String) -> String? {
        let trimmed = String(words.trimmingCharacters(in: .whitespacesAndNewlines).prefix(200))
        guard trimmed.count >= 2 else { return nil }
        var safe = CharacterSet.alphanumerics
        safe.insert(charactersIn: "-._~")
        return trimmed.addingPercentEncoding(withAllowedCharacters: safe)
    }

    /// A plain list, which a Go nil sends as null.
    func list<T: Decodable>(_ path: String) async throws -> [T] {
        try decoder.decode([T]?.self, from: try await call("GET", path)) ?? []
    }

    /// One value in a query, as it is: nothing in a name can add a parameter or end the address.
    public static func queryValue(_ text: String) -> String {
        var safe = CharacterSet.alphanumerics
        safe.insert(charactersIn: "-._~")
        return text.addingPercentEncoding(withAllowedCharacters: safe) ?? ""
    }

    public func libraries() async throws -> [Library] { try await list("/libraries") }

    // MARK: A library's page and saving, as the website has them: see Browse.swift

    /// A film or TV library's categories, studios, networks, collections and services, which its page starts with.
    public func shelves(library: Int64) async throws -> Shelves { try await get("/browse/shelves?library=\(library)") }

    /// Films and shows in a library, sorted and filtered: a row, or a page of a grid.
    public func browse(_ query: BrowseQuery, offset: Int = 0, limit: Int = 20) async throws -> BrowseResult {
        try await get(query.path(offset: offset, limit: limit))
    }

    /// The player's settings from the server: the speed limit.
    public func prefs() async throws -> ServerPrefs { try await get("/prefs") }

    /// Something to watch next when there's no next episode, for the player's Watch next.
    public func recommend(after item: Int64) async throws -> Recommendation { try await get("/items/\(item)/recommend") }

    // MARK: Music, as the website's player has it: see MusicLook.swift

    /// A song's lyrics, looked for online when the server has none yet and may.
    public func lyrics(item: Int64) async throws -> Lyrics { try await get("/music/lyrics/\(item)?fetch=1") }

    /// The listener's own timing for a song's words.
    public func setLyricsOffset(item: Int64, ms: Double) async throws {
        _ = try await call("PUT", "/music/lyrics/\(item)/offset", body: try JSONEncoder().encode(["offsetMs": ms]))
    }

    /// What this connection carries, in kilobits a second, for a robust stream: up to 4 MB of bytes that don't
    /// compress, timed for about a second from the first bytes (docs/CLIENT-API.md, Robust streaming). 0 when it
    /// couldn't be measured.
    public func measureSpeed() async -> Double {
        guard let url = URL(string: "\(root)\(apiPath)/playback/speedtest?kb=1024") else { return 0 }
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 3)
        for (name, value) in authHeaders { request.setValue(value, forHTTPHeaderField: name) }
        // A session of its own: the shared one's guard looks after the API's answers, which this isn't.
        let config = URLSessionConfiguration.ephemeral
        config.httpCookieStorage = nil
        config.urlCredentialStorage = nil
        config.urlCache = nil
        let timing = URLSession(configuration: config)
        defer { timing.finishTasksAndInvalidate() }
        #if canImport(FoundationNetworking)
        // Linux's Foundation has no byte stream: the whole answer, timed from the request.
        let start = Date()
        guard let (data, response) = try? await timing.data(for: request), (response as? HTTPURLResponse)?.statusCode == 200,
              data.count > 65_536 else { return 0 }
        return (Double(data.count) * 8 / 1000 / max(0.05, Date().timeIntervalSince(start))).rounded()
        #else
        guard let (bytes, response) = try? await timing.bytes(for: request), (response as? HTTPURLResponse)?.statusCode == 200 else { return 0 }
        var got = 0
        var first: Date?
        do {
            for try await _ in bytes {
                if first == nil { first = Date() }
                got += 1
                if got % 65_536 == 0, let first, Date().timeIntervalSince(first) > 1.5 { break }
            }
        } catch {}
        guard let first, got > 65_536 else { return 0 }
        let seconds = max(0.05, Date().timeIntervalSince(first))
        return (Double(got) * 8 / 1000 / seconds).rounded()
        #endif
    }

    /// The volume correction a song is tagged with.
    public func loudness(item: Int64) async throws -> Loudness { try await get("/music/loudness/\(item)") }

    /// Booklets and text beside a song's album.
    public func extras(item: Int64) async throws -> [Extra] { try await list("/music/extras/\(item)") }

    /// One of those, as text.
    public func extraText(item: Int64, name: String) async throws -> String {
        struct Text: Decodable { let text: String }
        let text: Text = try await get("/music/extras/\(item)/file?name=\(name.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? name)")
        return text.text
    }

    /// One of those as it is: a booklet's PDF.
    public func extraFile(item: Int64, name: String) -> URL? {
        URL(string: "\(root)\(apiPath)/music/extras/\(item)/file?name=\(name.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? name)")
    }

    /// Other versions of a song's words online (an owner's).
    public func searchLyrics(item: Int64, query: String) async throws -> [FoundLyrics] {
        try decoder.decode([FoundLyrics].self, from: try await call("POST", "/music/lyrics/\(item)/search", body: try JSONEncoder().encode(["q": query])))
    }

    /// Corrects a song's words on this server: one found online, the listener's own text, or none at all.
    public func chooseLyrics(item: Int64, provider: String, id: String) async throws {
        _ = try await call("PUT", "/music/lyrics/\(item)", body: try JSONEncoder().encode(["provider": provider, "id": id]))
    }

    public func saveLyrics(item: Int64, text: String) async throws {
        _ = try await call("PUT", "/music/lyrics/\(item)", body: try JSONEncoder().encode(["text": text]))
    }

    public func markInstrumental(item: Int64) async throws {
        _ = try await call("PUT", "/music/lyrics/\(item)", body: try JSONEncoder().encode(["instrumental": true]))
    }

    /// Back to what was found.
    public func forgetLyrics(item: Int64) async throws { _ = try await call("DELETE", "/music/lyrics/\(item)") }

    /// The person's interface choices, kept whole on the server: one part is changed and the rest kept.
    public func interfaceChoice<T: Decodable>(_ key: String, as type: T.Type) async throws -> T? {
        let data = try await call("GET", "/me/ui")
        guard let whole = try JSONSerialization.jsonObject(with: data) as? [String: Any], let part = whole[key] else { return nil }
        return try decoder.decode(T.self, from: try JSONSerialization.data(withJSONObject: part, options: [.fragmentsAllowed]))
    }

    public func setInterfaceChoice<T: Encodable>(_ key: String, _ value: T) async throws {
        let data = try await call("GET", "/me/ui")
        var whole = (try? JSONSerialization.jsonObject(with: data) as? [String: Any]) ?? [:]
        whole[key] = try JSONSerialization.jsonObject(with: try JSONEncoder().encode(value), options: [.fragmentsAllowed])
        _ = try await call("PUT", "/me/ui", body: try JSONSerialization.data(withJSONObject: whole))
    }

    /// Whether the short legal notices are spelled out (LegalNotesPref), and changing that with the rest of /me/ui kept.
    public func legalNotesShown() async throws -> Bool { LegalNotesPref.shown(try await call("GET", "/me/ui")) }

    public func setLegalNotesShown(_ on: Bool) async throws {
        _ = try await call("PUT", "/me/ui", body: LegalNotesPref.withShown(try await call("GET", "/me/ui"), on))
    }

    /// The songs this person likes in a library.
    public func likes(library: Int64) async throws -> [Int64] { try await list("/music/likes?library=\(library)") }

    public func setLike(item: Int64, _ on: Bool) async throws {
        _ = try await call("PUT", "/items/\(item)/reaction", body: try JSONEncoder().encode(["value": on ? 1 : 0]))
    }

    /// A station made from one song: songs like it, that one first.
    public func radio(from item: Int64) async throws -> [Item] { try await list("/music/radio/\(item)") }

    /// A new playlist of the person's own.
    public func makePlaylist(named name: String) async throws -> TitleCollection {
        try decoder.decode(TitleCollection.self, from: try await call("POST", "/collections", body: try JSONEncoder().encode(["name": name, "kind": "manual"])))
    }

    public func addToCollection(_ collection: Int64, items: [Int64]) async throws {
        _ = try await call("POST", "/collections/\(collection)/items", body: try JSONEncoder().encode(["items": items]))
    }

    /// Home's "Because you watch…" row.
    public func recommended() async throws -> Recommended { try await get("/me/recommended") }

    /// How this person arranged Home, and the newer version they put off, in one asking.
    public func homeChoices() async throws -> HomeChoices { try await get("/me/ui") }

    public func saveHomeLayout(_ layout: HomeLayout) async throws { try await setInterfaceChoice("home", layout) }

    /// Later, on the notice of a newer server: hidden until the version after this one.
    public func putOffUpdate(_ version: String) async throws { try await setInterfaceChoice("updateLater", version) }

    /// What's on the first channels now, for Home's On TV now.
    public func onNow() async throws -> Guide { try await get("/guide?hours=1&limit=\(OnNowLook.limit)") }

    /// One film or disc at random, for Can't decide?. Nil when there's nothing to choose from.
    public func shuffle() async throws -> Item? {
        let page: ItemPage = try await get("/items?sort=random&limit=1&noEpisodes=1&watchable=1")
        return page.items?.first
    }

    /// What's installed and what's available, for administrators. A build that can't update itself answers 404.
    public func updateStatus() async throws -> UpdateStatus { try await get("/update") }

    /// What a library's titles can be filtered by, for the Filters sheet.
    public func facets(library: Int64) async throws -> Facets { try await get("/browse/facets?library=\(library)") }

    /// Looks through a library's folders again. Administrators only.
    public func scan(library: Int64) async throws {
        _ = try await call("POST", "/libraries/\(library)/scan", body: Data("{}".utf8))
    }

    /// Whether a library is being scanned, and how far it has got.
    public func scanState(library: Int64) async throws -> ScanState { try await get("/libraries/\(library)/scan") }

    /// The account's saved views, of every library.
    public func savedViews() async throws -> [SavedView] {
        struct Answer: Decodable { let views: [SavedView]? }
        let answer: Answer = try await get("/views")
        return answer.views ?? []
    }

    /// Saves a view of a library: its filters and sort, as `LibraryState.savedQuery` writes them.
    @discardableResult
    public func saveView(library: Int64, name: String, query: String, pinned: Bool) async throws -> SavedView {
        try decoder.decode(SavedView.self, from: try await call("POST", "/views", body: Self.savedViewBody(library: library, name: name, query: query, pinned: pinned)))
    }

    static func savedViewBody(library: Int64, name: String, query: String, pinned: Bool) throws -> Data {
        struct Body: Encodable { let libraryId: Int64; let name: String; let query: String; let pinned: Bool }
        return try JSONEncoder().encode(Body(libraryId: library, name: name, query: query, pinned: pinned))
    }

    /// How many of a library's titles wait for an administrator to check their match.
    public func matchesWaiting(library: Int64) async throws -> Int {
        struct Answer: Decodable { let counts: [String: Int]? }
        let answer: Answer = try await get("/match/queue?library=\(library)&limit=1")
        return answer.counts?["review"] ?? 0
    }

    public func listingStatus() async throws -> ListingStatus { try await get("/listings/status") }

    /// What to show for studios, networks and services: a logo, or the name. 200 names at most, as the server takes.
    public func logos(_ names: [LogoRef]) async throws -> [LogoInfo] {
        guard !names.isEmpty else { return [] }
        struct Answer: Decodable { let logos: [LogoInfo]? }
        let body = try JSONEncoder().encode(["logos": Array(names.prefix(200))])
        return try decoder.decode(Answer.self, from: try await call("POST", "/logos/lookup", body: body)).logos ?? []
    }

    /// A logo's picture: `white`, `dark` or `original` (see `LogoLook.variant`).
    public func logoURL(_ logo: LogoInfo, variant: String) -> URL? {
        guard let id = logo.id else { return nil }
        return URL(string: "\(root)\(apiPath)/logos/\(id)/image?variant=\(Self.queryValue(variant))&v=\(logo.version ?? 0)")
    }

    public func collections() async throws -> [TitleCollection] { try await list("/collections") }

    /// The collections that already hold this item.
    public func collectionsHolding(item: Int64) async throws -> [Int64] { try await list("/collections/holding?item=\(item)&show=0") }

    /// Adds to the person's own Watch later, making it the first time. Says which collection that is.
    @discardableResult
    public func saveForLater(item: Int64) async throws -> Int64 {
        struct Answer: Decodable { let collectionId: Int64? }
        let data = try await call("POST", "/collections/watch-later/items", body: try JSONEncoder().encode(["items": [item]]))
        return (try? decoder.decode(Answer.self, from: data))?.collectionId ?? 0
    }

    public func setInCollection(_ collection: Int64, item: Int64, _ inIt: Bool) async throws {
        _ = try await call(inIt ? "POST" : "DELETE", "/collections/\(collection)/items", body: try JSONEncoder().encode(["items": [item]]))
    }

    /// Albums, books or podcasts: by `title`, `artist`, `added` or `year`. With an artist, only theirs.
    public func albums(library: Int64, sort: String, artist: String? = nil) async throws -> [Album] {
        try await list("/music/albums?library=\(library)&sort=\(Self.queryValue(sort))" + (artist.map { "&artist=\(Self.queryValue($0))" } ?? ""))
    }

    public func artists(library: Int64) async throws -> [Artist] { try await list("/music/artists?library=\(library)") }

    /// Modules' pages for the menus.
    public func moduleBundles() async throws -> [ModuleBundle] {
        struct Answer: Decodable { let bundles: [ModuleBundle]? }
        let answer: Answer = try await get("/modules/web")
        return answer.bundles ?? []
    }

    /// What the server is busy with, for those the owner lets see it.
    public func activity() async throws -> ActivityTasks { try await get("/system/tasks") }

    /// Pause, resume, cancel or retry a task.
    public func taskAction(_ id: String, _ action: String) async throws {
        _ = try await call("POST", "/system/tasks/\(Self.queryValue(id))/\(action)", body: Data("{}".utf8))
    }

    /// What's finished lately, newest first; only the failed ones if asked.
    public func taskHistory(failed: Bool, before: Double? = nil, limit: Int = 30) async throws -> [ActivityTasks.Task] {
        struct Answer: Decodable { let tasks: [ActivityTasks.Task]? }
        var path = "/system/tasks/history?limit=\(limit)"
        if failed { path += "&state=failed" }
        if let before { path += "&before=\(Int(before))" }
        let answer: Answer = try await get(path)
        return answer.tasks ?? []
    }

    /// A listening library's front page.
    public func musicHome(library: Int64) async throws -> MusicHome { try await get("/music/home?library=\(library)") }

    /// Albums of one genre, or of one artist, in an order.
    public func albums(library: Int64, sort: String, genre: String) async throws -> [Album] {
        try await list("/music/albums?library=\(library)&sort=\(Self.queryValue(sort))&genre=\(Self.queryValue(genre))")
    }

    /// The songs the Songs tab shows: a view (liked, played, recent, added), sorted, of a genre, matching words.
    public func songs(library: Int64, view: String, sort: String, desc: Bool, genre: String, search: String, limit: Int) async throws -> [Item] {
        var path = "/music/songs?library=\(library)&limit=\(limit)"
        if !view.isEmpty { path += "&view=\(Self.queryValue(view))" }
        if view.isEmpty || view == "liked" {
            path += "&sort=\(Self.queryValue(sort))"
            if desc { path += "&desc=1" }
        }
        if !genre.isEmpty { path += "&genre=\(Self.queryValue(genre))" }
        if !search.isEmpty { path += "&search=\(Self.queryValue(search))" }
        return try await list(path)
    }

    /// Every song, in a random order: Play my music.
    public func shuffledSongs(library: Int64, limit: Int = 500) async throws -> [Item] {
        try await list("/music/songs?library=\(library)&sort=random&limit=\(limit)")
    }

    /// The genres in a library.
    public func genres(library: Int64) async throws -> [String] { try await list("/genres?library=\(library)") }

    /// An artist's or author's page.
    public func artistPage(library: Int64, name: String) async throws -> ArtistPageInfo {
        try await get("/music/artist?library=\(library)&name=\(Self.queryValue(name))")
    }

    /// An artist's picture, or a cover of theirs.
    public func artistPhotoURL(library: Int64, name: String) -> URL? {
        URL(string: "\(root)\(apiPath)/music/artist-photo?library=\(library)&name=\(Self.queryValue(name))")
    }

    /// A title's picture by its number, for an album or a playlist cover.
    public func posterURL(id: Int64) -> URL? { URL(string: "\(root)\(apiPath)/items/\(id)/poster") }

    /// A music library's Music videos: the videos of every music video library this person can see, by artist, a
    /// page at a time, each with the song it's tied to. See MusicVideos.swift.
    public func musicVideos(search: String, offset: Int, limit: Int = MusicVideos.pageSize) async throws -> MusicVideoPage {
        try await get(MusicVideos.path(search: search, offset: offset, limit: limit))
    }

    /// The newest music videos, for a music library's Home.
    public func latestMusicVideos() async throws -> MusicVideoPage { try await get(MusicVideos.latestPath) }

    /// What a song or a music video is tied to: a song's videos, a video's song.
    public func musicLinks(item: Int64) async throws -> MusicLinks { try await get("/music/links/\(item)") }

    /// A video's picture at a width, as a video tile asks for it.
    public func videoThumbURL(id: Int64, width: Int, version: Int64) -> URL? {
        URL(string: "\(root)\(apiPath)/items/\(id)/poster?w=\(width)\(version > 0 ? "&v=\(version)" : "")")
    }

    /// A creator's own picture, beside their videos.
    public func creatorAvatarURL(id: Int64) -> URL? { URL(string: "\(root)\(apiPath)/creators/\(id)/art/avatar") }

    /// The tracks of one album, in order. An empty album or artist means none or unknown: it is still asked for by name.
    public func tracks(library: Int64, album: String, artist: String) async throws -> [Item] {
        try await list("/music/tracks?library=\(library)&album=\(Self.queryValue(album))&artist=\(Self.queryValue(artist))")
    }

    /// Every song in a music library, a page at a time, by title.
    public func songs(library: Int64, offset: Int, limit: Int) async throws -> [Item] {
        try await list("/music/songs?library=\(library)&offset=\(offset)&limit=\(limit)&sort=title")
    }

    /// Music has no place to save, but what was heard counts towards the server's yearly summary.
    public func recordListen(_ id: Int64, seconds: Double) async throws {
        let body = try JSONEncoder().encode(["seconds": seconds])
        _ = try await call("POST", "/items/\(id)/view", body: body)
    }

    public func playback(_ id: Int64, _ request: PlaybackRequest) async throws -> Playback {
        let body = try JSONEncoder().encode(request)
        return try decoder.decode(Playback.self, from: try await call("POST", "/items/\(id)/playback", body: body))
    }

    /// The player's speed changed: the server converts as far ahead as the new speed needs (PUT /hls/{id}/rate).
    public func setStreamRate(_ streamId: String, rate: Double) async throws {
        let body = try JSONEncoder().encode(["rate": rate])
        _ = try await call("PUT", "/hls/(streamId)/rate", body: body)
    }

    /// How the server's conversion of a stream keeps up with the player (GET /hls/{id}/work, pace); nil if it can't say.
    public func streamPace(_ streamId: String) async -> StreamPace? {
        struct Work: Decodable { var pace: StreamPace? }
        let work: Work? = try? await get("/hls/(streamId)/work")
        return work?.pace
    }

    /// Stops the conversion at once when the viewer leaves.
    public func stopStream(_ streamId: String) async throws {
        _ = try await call("DELETE", "/hls/\(streamId)")
    }

    public func pairStart(device: String, platform: String) async throws -> PairStart {
        let body = try JSONEncoder().encode(["device": device, "platform": platform])
        return try decoder.decode(PairStart.self, from: try await call("POST", "/pair/start", body: body))
    }

    /// Denied, expired and slow-down are normal answers here, not errors.
    public func pairPoll(deviceSecret: String) async throws -> PairPoll {
        let body = try JSONEncoder().encode(["deviceSecret": deviceSecret])
        do {
            return try decoder.decode(PairPoll.self, from: try await call("POST", "/pair/poll", body: body))
        } catch let error as APIError where [403, 410, 429].contains(error.status) {
            switch error.status {
            case 403: return PairPoll(status: "denied", token: nil, intervalSec: nil)
            case 410: return PairPoll(status: "expired", token: nil, intervalSec: nil)
            default: return PairPoll(status: "slow-down", token: nil, intervalSec: nil)
            }
        }
    }

    /// A refusal that wants the code from an authenticator app is an `APIError` with `twoFactor` set:
    /// ask for it, then sign in again with the same name and password and the `code`.
    public func login(name: String, password: String, device: String, code: String = "") async throws -> LoginResult {
        var fields = ["name": name, "password": password, "device": device]
        if !code.isEmpty { fields["code"] = code }
        let body = try JSONEncoder().encode(fields)
        return try decoder.decode(LoginResult.self, from: try await call("POST", "/login", body: body))
    }

    /// Errors carry the server's own plain words: a wrong, expired or used code, or too many tries.
    public func pairRedeem(code: String, device: String, platform: String) async throws -> LoginResult {
        let body = try JSONEncoder().encode(["code": code, "device": device, "platform": platform])
        return try decoder.decode(LoginResult.self, from: try await call("POST", "/pair/redeem", body: body))
    }

    public func identity(nonce: String) async throws -> IdentityAnswer {
        let body = try JSONEncoder().encode(["nonce": nonce])
        return try decoder.decode(IdentityAnswer.self, from: try await call("POST", "/identity", body: body))
    }

    public func saveProgress(_ id: Int64, positionSec: Double, durationSec: Double) async throws {
        let body = try JSONEncoder().encode(["positionSec": positionSec, "durationSec": durationSec])
        _ = try await call("POST", "/items/\(id)/progress", body: body)
    }

    public func couchStatus() async throws -> CouchStatus { try await get(Self.wittyCouch + "/status") }
    public func guide() async throws -> Guide { try await get("/guide?hours=3") }

    /// How this account's guide looks, as chosen on any device.
    public func tvSaved() async throws -> TvSaved? {
        let choices: AccountChoices = try await get("/me/ui")
        return choices.tvLook
    }

    /// Starts a channel's shared stream. A 503 means it's still starting: wait and ask again. `quality` is the
    /// viewer's choice or Auto's step (`LiveAuto.choice`), "" for none.
    public func tune(_ key: String, viewer: String, quality: String = "") async throws -> Tuned {
        try await get(Self.tunePath(key, viewer: viewer, quality: quality))
    }

    static func tunePath(_ key: String, viewer: String, quality: String) -> String {
        var path = "/tv/\(WittyClient.pathPart(key))/tune?streamToken=1&viewer=\(WittyClient.pathPart(viewer))"
        if !quality.isEmpty { path += "&quality=\(WittyClient.pathPart(quality))" }
        return path
    }

    /// Enter a code's two steps (`WebJoin.ask`): the body sent as it is, the answer given back as it is. No token goes.
    public func connectStep(_ path: String, _ body: Data) async throws -> Data { try await call("POST", path, body: body) }

    /// A start-over stream (`shift`) is this viewer's alone, so leaving stops it at once.
    public func leaveChannel(_ key: String, viewer: String, shift: Bool = false, quality: String = "") async throws {
        _ = try await call("POST", TimeShiftRules.leaveQuery(key: key, viewer: viewer, shift: shift, quality: quality), body: Data("{}".utf8))
    }

    /// A library channel from a moment (nil: the start of the programme on now), on a stream of this viewer's own;
    /// a tuner channel from its archive. 409: that moment is live.
    public func startOver(_ key: String, from: Int64?, viewer: String) async throws -> Tuned {
        try await get(TimeShiftRules.query(key: key, from: from, viewer: viewer))
    }

    /// A library channel's programme and breaks at a moment. Starts nothing.
    public func timeline(_ key: String, at: Int64) async throws -> Timeline {
        try await get("/tv/\(WittyClient.pathPart(key))/timeline?at=\(at)")
    }

    // MARK: WittyTV: the guide, recordings and reminders

    /// A page of the guide's channels with their schedule: see `GuideRules.query`.
    public func guidePage(_ query: String) async throws -> Guide { try await get(query) }

    /// Every channel's number and name, for going through them without the schedule.
    public func lineup() async throws -> Guide { try await get("/guide?list=1&limit=20000") }

    /// A day of one channel's schedule.
    public func guideDay(_ key: String, from: Int64) async throws -> [GuideProgramme] {
        let page: Guide = try await get("/guide?from=\(from)&hours=24&limit=1&channel=\(WittyClient.queryValue(key))")
        return page.channels?.first?.programmes ?? []
    }

    /// What's coming up that matches some words.
    public func searchGuide(_ words: String, days: Int = 7) async throws -> [GuideHit] {
        guard let query = Self.searchQuery(words) else { return [] }
        return try await list("/guide/search?q=\(query)&days=\(days)&limit=60")
    }

    public func setFavourite(_ key: String, _ on: Bool) async throws {
        _ = try await call(on ? "PUT" : "DELETE", "/tv/favourites/\(WittyClient.pathPart(key))", body: on ? Data("{}".utf8) : nil)
    }

    public func recordings() async throws -> [Recording] { try await list("/recordings") }
    public func recordingRules() async throws -> [RecordingRule] { try await list("/recording-rules") }

    /// Records one programme of a tuner channel.
    public func record(channel: String, title: String, sub: String?, start: Int64, stop: Int64) async throws {
        struct Ask: Encodable { let channel: String; let title: String; let sub: String?; let start: Int64; let stop: Int64 }
        _ = try await call("POST", "/recordings", body: try JSONEncoder().encode(Ask(channel: channel, title: title, sub: sub, start: start, stop: stop)))
    }

    /// Cancels one to come, or takes a finished one off the list. Only an administrator can delete its file too.
    public func removeRecording(_ id: Int64, deleteFile: Bool = false) async throws {
        _ = try await call("DELETE", "/recordings/\(id)" + (deleteFile ? "?deleteFile=1" : ""))
    }

    /// Records every airing of a title on a channel.
    public func recordSeries(channel: String, title: String) async throws {
        _ = try await call("POST", "/recording-rules", body: try JSONEncoder().encode(["channel": channel, "title": title]))
    }

    public func removeRecordingRule(_ id: Int64) async throws {
        _ = try await call("DELETE", "/recording-rules/\(id)")
    }

    // MARK: WittyTV: channel sets, finding a channel, from the start, recording options (ChannelSets.swift)

    /// Every set this profile can show, in the server's order (`tv-sets`).
    public func channelSets() async throws -> ChannelSetList { try await get("/tv-sets") }

    /// One custom set with its channels in its order.
    public func channelSet(_ id: String) async throws -> ChannelSetDetail { try await get("/tv-sets/\(try Self.setPath(id))") }

    public func createChannelSet(name: String, channels: [String], shared: Bool) async throws -> ChannelSetDetail {
        struct Ask: Encodable { let name: String; let channels: [String]; let shared: Bool }
        return try await ask("POST", "/tv-sets", Ask(name: name, channels: channels, shared: shared))
    }

    /// Changes what's given: `channels` replaces the list and its order.
    public func updateChannelSet(_ id: String, name: String? = nil, channels: [String]? = nil, shared: Bool? = nil) async throws {
        struct Ask: Encodable { let name: String?; let channels: [String]?; let shared: Bool? }
        try await tell("PUT", "/tv-sets/\(try Self.setPath(id))", Ask(name: name, channels: channels, shared: shared))
    }

    /// Adds channels to a set, or takes them out, without sending the rest: "Add to set…".
    public func changeChannelSet(_ id: String, add: [String] = [], remove: [String] = []) async throws {
        struct Ask: Encodable { let add: [String]; let remove: [String] }
        try await tell("POST", "/tv-sets/\(try Self.setPath(id))/channels", Ask(add: add, remove: remove))
    }

    public func deleteChannelSet(_ id: String) async throws {
        _ = try await call("DELETE", "/tv-sets/\(try Self.setPath(id))")
    }

    /// This account's order of the custom sets it sees.
    public func orderChannelSets(_ ids: [String]) async throws {
        try await tell("PUT", "/tv-sets/order", ["ids": ids])
    }

    private static func setPath(_ id: String) throws -> String {
        guard let number = ChannelSetRules.pathId(id) else { throw APIError(status: 0, message: "Only your own sets can be changed.") }
        return number
    }

    /// Channels without their schedule, a set's or all of them, matching `q`, with where `locate` is (`tv-guide-paging`).
    public func channelList(set: String = "", q: String = "", locate: String = "", offset: Int = 0, limit: Int) async throws -> Guide {
        try await get(GuidePaging.listQuery(set: set, q: q, locate: locate, offset: offset, limit: limit))
    }

    /// A programme from its start, on a channel whose source keeps it: the same answer as `tune` (`tv-catchup`).
    public func catchup(_ key: String, start: Int64, end: Int64, viewer: String) async throws -> Tuned {
        try await get(CatchupRules.query(key: key, start: start, end: end, viewer: viewer))
    }

    /// Records one programme with some minutes either side (`tv-dvr-rules-2`).
    public func record(channel: String, title: String, sub: String?, start: Int64, stop: Int64, options: RecordingOptions) async throws {
        struct Ask: Encodable { let channel: String; let title: String; let sub: String?; let start: Int64; let stop: Int64; let padBefore: Int; let padAfter: Int }
        try await tell("POST", "/recordings", Ask(channel: channel, title: title, sub: sub, start: start, stop: stop, padBefore: options.padBefore, padAfter: options.padAfter))
    }

    /// Records every airing of a title, with a series' options (`tv-dvr-rules-2`).
    public func recordSeries(channel: String, title: String, options: RecordingOptions) async throws {
        try await tell("POST", "/recording-rules", Self.ruleBody(channel: channel, title: title, options: options))
    }

    /// Changes a series rule's options.
    public func updateRecordingRule(_ id: Int64, options: RecordingOptions) async throws {
        try await tell("PUT", "/recording-rules/\(id)", Self.ruleBody(channel: nil, title: nil, options: options))
    }

    struct RuleBody: Encodable {
        let channel: String?
        let title: String?
        let anyChannel: Bool
        let newOnly: Bool
        let keep: Int
        let padBefore: Int
        let padAfter: Int
    }

    static func ruleBody(channel: String?, title: String?, options o: RecordingOptions) -> RuleBody {
        RuleBody(channel: channel, title: title, anyChannel: o.anyChannel, newOnly: o.newOnly, keep: o.keep, padBefore: o.padBefore, padAfter: o.padAfter)
    }

    public func reminders() async throws -> [TvReminder] { try await list("/tv/reminders") }

    public func addReminder(channel: String, title: String, sub: String?, start: Int64, end: Int64) async throws -> TvReminder {
        struct Ask: Encodable { let channel: String; let title: String; let sub: String?; let start: Int64; let end: Int64 }
        let body = try JSONEncoder().encode(Ask(channel: channel, title: title, sub: sub, start: start, end: end))
        return try decoder.decode(TvReminder.self, from: try await call("POST", "/tv/reminders", body: body))
    }

    public func removeReminder(_ id: Int64) async throws {
        _ = try await call("DELETE", "/tv/reminders/\(id)")
    }

    /// What the logo service has for some networks or studios, in one request.
    public func lookupLogos(_ brands: [GuideBrand]) async throws -> [LogoInfo] {
        struct Ask: Encodable { let logos: [[String: String]] }
        struct Answer: Decodable { let logos: [LogoInfo]? }
        let body = try JSONEncoder().encode(Ask(logos: brands.prefix(200).map { ["kind": $0.kind, "name": $0.name] }))
        return try decoder.decode(Answer.self, from: try await call("POST", "/logos/lookup", body: body)).logos ?? []
    }

    /// A logo's picture, white for a dark background, dark for a light one, or as it is for one on a plate.
    public func logoImageURL(_ logo: LogoInfo, variant: String) -> URL? {
        guard let id = logo.id else { return nil }
        return mediaURL("/api/logos/\(id)/image?variant=\(WittyClient.queryValue(variant))&v=\(logo.version ?? 0)")
    }

    /// The short legal notices' words by kind (`tv`, `logos`, `logosBrief` and so on): the same words everywhere.
    /// `legalNotices()` has them with their links to the Legal page.
    public func legalNoticeWords() async throws -> [String: String] {
        struct Notice: Decodable { let text: String }
        struct Notices: Decodable { let notices: [String: Notice]? }
        let all: Notices = try await get("/legal/notices")
        return (all.notices ?? [:]).mapValues(\.text)
    }

    /// What the server's theme suggests for WittyTV, from its tokens: the page reads the same from its CSS.
    public func themeSuggestsTv(_ themeId: String) async throws -> String? {
        struct Theme: Decodable { let other: [String: String]? }
        let theme: Theme = try await get("/themes/\(WittyClient.pathPart(themeId))/tokens.json")
        return theme.other?["tv-theme"]
    }

    /// GET /me/ui as it is: every interface choice the account has, for reading one and keeping the rest.
    public func rawUI() async throws -> Data { try await call("GET", "/me/ui") }

    /// Changes some of this account's WittyTV choices, and keeps everything else in /me/ui as it was,
    /// as the page does: the server keeps an account's interface choices whole.
    public func saveTvLook(_ change: [String: Any?]) async throws {
        let data = try await call("GET", "/me/ui")
        var ui = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
        var look = ui["tvLook"] as? [String: Any] ?? [:]
        for (key, value) in change {
            if let value { look[key] = value } else { look.removeValue(forKey: key) }
        }
        ui["tvLook"] = look
        _ = try await call("PUT", "/me/ui", body: try JSONSerialization.data(withJSONObject: ui))
    }

    /// A channel's key goes in the address as it is, and only ever as one piece of it.
    public static func pathPart(_ text: String) -> String {
        text.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-_"))) ?? ""
    }

    /// What this device can do to play a game on someone's own PC. It starts nothing there.
    public func rigPlay(_ gameId: Int64, client: String, os: String) async throws -> RigPlay {
        let body = try JSONEncoder().encode(["client": client, "os": os])
        return try decoder.decode(RigPlay.self, from: try await call("POST", Self.wittyRigs + "/games/\(gameId)/play", body: body))
    }

    /// Starts the game on the PC, so Moonlight can pick it up with Resume.
    public func rigStart(_ gameId: Int64) async throws -> RigStarted {
        try decoder.decode(RigStarted.self, from: try await call("POST", Self.wittyRigs + "/games/\(gameId)/start", body: Data("{}".utf8)))
    }

    public func rigWake(_ rigId: Int64) async throws -> RigWake {
        try decoder.decode(RigWake.self, from: try await call("POST", Self.wittyRigs + "/rigs/\(rigId)/wake", body: Data("{}".utf8)))
    }

    public func logout() async throws {
        _ = try await call("POST", "/logout", body: Data("{}".utf8))
    }

    // MARK: Themes

    /// Every theme the server has, with preview colours, and which is its default. Anyone may ask.
    public func themeList() async throws -> ThemeList { try await get("/themes") }

    /// One theme as data: docs/APP-DESIGN.md, Themes.
    public func themeTokens(_ id: String) async throws -> ThemeTokens {
        try await get("/themes/\(WittyClient.pathPart(id))/tokens.json")
    }

    /// The look this person made with the website's theme maker, if they did.
    public func customTheme() async throws -> ThemeMakerInput? {
        let choices: AccountChoices = try await get("/me/ui")
        return choices.customTheme
    }

    // MARK: Your own account

    /// Only what isn't nil changes. Kids and Guest profiles may change only `showUsername`.
    public func updateProfile(userId: Int64, displayName: String?, username: String?, showUsername: Bool?) async throws -> User {
        let body = try JSONEncoder().encode(ProfileChange(displayName: displayName, username: username, showUsername: showUsername))
        return try decoder.decode(User.self, from: try await call("PUT", "/users/\(userId)/profile", body: body))
    }

    /// The account's other sign-ins end. A wrong current password is a 403; `code` is needed with two-step on.
    public func changePassword(userId: Int64, password: String, current: String, code: String = "") async throws {
        var fields = ["password": password, "current": current]
        if !code.isEmpty { fields["code"] = code }
        _ = try await call("PUT", "/users/\(userId)/password", body: try JSONEncoder().encode(fields))
    }

    public func twoFactorState() async throws -> TwoFactorState { try await get("/me/2fa") }

    public func twoFactorSetup(password: String) async throws -> TwoFactorSetup {
        let body = try JSONEncoder().encode(["password": password])
        return try decoder.decode(TwoFactorSetup.self, from: try await call("POST", "/me/2fa/setup", body: body))
    }

    /// Returns the recovery codes, shown once. The account's other sign-ins end.
    public func twoFactorConfirm(code: String) async throws -> [String] {
        let body = try JSONEncoder().encode(["code": code])
        return try decoder.decode(RecoveryCodes.self, from: try await call("POST", "/me/2fa/confirm", body: body)).recovery ?? []
    }

    public func twoFactorDisable(password: String, code: String) async throws {
        let body = try JSONEncoder().encode(["password": password, "code": code])
        _ = try await call("POST", "/me/2fa/disable", body: body)
    }

    /// Everywhere this account is signed in, this device among them.
    public func signedInDevices() async throws -> [SignedInDevice] { try await list("/sessions") }

    public func signOutDevice(_ id: String) async throws {
        _ = try await call("DELETE", "/sessions/\(WittyClient.pathPart(id))")
    }

    /// Every sign-in of this account but this one.
    public func signOutOtherDevices() async throws {
        _ = try await call("DELETE", "/sessions")
    }

    /// A 404 carries the server's own words: a wrong or used code.
    public func pairInfo(code: String) async throws -> PairInfo {
        let body = try JSONEncoder().encode(["code": code])
        return try decoder.decode(PairInfo.self, from: try await call("POST", "/pair/info", body: body))
    }

    public func pairApprove(code: String, userId: Int64) async throws {
        struct Approve: Encodable { let code: String; let userId: Int64 }
        _ = try await call("POST", "/pair/approve", body: try JSONEncoder().encode(Approve(code: code, userId: userId)))
    }

    public func pairDeny(code: String) async throws {
        _ = try await call("POST", "/pair/deny", body: try JSONEncoder().encode(["code": code]))
    }

    public func pairInvite(userId: Int64) async throws -> PairInvite {
        struct Invite: Encodable { let userId: Int64 }
        return try decoder.decode(PairInvite.self, from: try await call("POST", "/pair/invite", body: try JSONEncoder().encode(Invite(userId: userId))))
    }

    /// Goes with the sign-in, so only ever to this server.
    public func imageData(_ url: URL) async throws -> Data {
        guard let url = current(url) else {
            throw APIError(status: 0, message: "No picture.")
        }
        var request = URLRequest(url: url)
        for (name, value) in authHeaders { request.setValue(value, forHTTPHeaderField: name) }
        let (data, response) = try await fetch(request, limit: AnswerLimit.picture)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            throw APIError(status: (response as? HTTPURLResponse)?.statusCode ?? 0, message: "No picture.")
        }
        return data
    }

    public func posterURL(_ item: Item) -> URL? { URL(string: "\(root)\(apiPath)/items/\(item.id)/poster?v=\(item.updatedAt ?? 0)") }
    /// An album's or an artist's cover: the poster of the track the server chose for it.
    /// A small picture of a video at a whole second, for the scenes panel (GET /items/{id}/scene/{sec}).
    public func sceneURL(_ item: Int64, sec: Int) -> URL? { URL(string: "\(root)\(apiPath)/items/\(item)/scene/\(sec)") }
    public func coverURL(_ item: Int64) -> URL? { URL(string: "\(root)\(apiPath)/items/\(item)/poster") }
    public func posterURL(_ show: Show) -> URL? { URL(string: "\(root)\(apiPath)/shows/\(show.id)/art/poster?v=\(show.updatedAt ?? 0)") }
    public func backdropURL(_ item: Item) -> URL? { URL(string: "\(root)\(apiPath)/items/\(item.id)/backdrop?v=\(item.updatedAt ?? 0)") }
    public func backdropURL(_ show: Show) -> URL? { URL(string: "\(root)\(apiPath)/shows/\(show.id)/art/backdrop?v=\(show.updatedAt ?? 0)") }
    /// The picture a category or collection shows: the backdrop of a title in it.
    public func backdropURL(_ art: CategoryArt) -> URL? {
        let path = art.isShow ? "/shows/\(art.id)/art/backdrop" : "/items/\(art.id)/backdrop"
        return URL(string: "\(root)\(apiPath)\(path)?v=\(art.v ?? 0)")
    }

    /// Addresses in answers start with /api/: the server's address goes in front, nothing else changes.
    /// One that would end up anywhere but this server comes back nil.
    public func mediaURL(_ path: String) -> URL? { Origin.join(base: root, path: path) }

    /// The owner's own logo, when `/status` names one; shown before anyone signs in, as on the web.
    public func brandLogoURL(version: String?) -> URL? {
        guard let version, !version.isEmpty else { return nil }
        let escaped = version.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? ""
        return Origin.join(base: root, path: "/api/branding/logo?v=\(escaped)")
    }
    /// A photo as it was taken, as big as the file is.
    public func originalURL(_ item: Int64) -> URL? { URL(string: "\(root)\(apiPath)/items/\(item)/original") }

    // MARK: A title's page, as the website's: see TitlePage.swift

    /// An item, and the rest of what its page shows, from one answer.
    public func itemPage(_ id: Int64) async throws -> (Item, ItemFacts) {
        let data = try await call("GET", "/items/\(id)")
        return (try decoder.decode(Item.self, from: data), try decoder.decode(ItemFacts.self, from: data))
    }

    /// A show with its seasons and episodes, and the rest of what its page shows, from one answer.
    public func showPage(_ id: Int64) async throws -> (ShowDetail, ShowFacts) {
        let data = try await call("GET", "/shows/\(id)")
        return (try decoder.decode(ShowDetail.self, from: data), try decoder.decode(ShowFacts.self, from: data))
    }

    public func attached(_ target: TitleTarget, _ id: Int64) async throws -> TitleAttached { try await get("/meta/\(target.rawValue)/\(id)/attached") }
    public func listings(_ target: TitleTarget, _ id: Int64) async throws -> TitleListings { try await get("/meta/\(target.rawValue)/\(id)/listings") }
    /// A title's logo, drawn in place of its name where it has one.
    public func titleLogoURL(_ target: TitleTarget, _ id: Int64, version: Int64?) -> URL? {
        URL(string: "\(root)\(apiPath)/meta/\(target.rawValue)/\(id)/art/logo?v=\(version ?? 0)")
    }
    /// A DVD's or a Blu-ray's sections: its feature and scenes, bonus titles and menus, with the names given them.
    public func discView(_ item: Int64, kind: String) async throws -> DiscView { try await get(Self.discPath(item, kind: kind)) }

    /// Where a disc's routes are (module API 6): WittyBluray's for a Blu-ray, WittyDVD's for a DVD.
    public static func discPath(_ item: Int64, kind: String) -> String {
        (kind.hasPrefix("bluray") ? "/modules/wittybluray" : "/modules/wittydvd") + "/discs/\(item)"
    }

    /// An administrator's names for a disc's titles and scenes, all at once; the server answers with what it kept.
    public func setDiscLabels(_ item: Int64, kind: String, _ labels: DiscLabels) async throws -> DiscLabels {
        try decoder.decode(DiscLabels.self, from: try await call("PUT", Self.discPath(item, kind: kind) + "/labels", body: try JSONEncoder().encode(labels)))
    }

    /// A picture of a disc's title (scene 0) or one of its scenes, made by the server the first time it's asked for.
    /// `retry` asks again for one that didn't come.
    public func discThumbURL(_ item: Int64, ttn: Int, scene: Int, retry: Int = 0) -> URL? {
        URL(string: "\(root)\(apiPath)\(DiscPage.thumbPath(item, ttn: ttn, scene: scene))" + (retry > 0 ? "?retry=\(retry)" : ""))
    }

    public func seasonPosterURL(_ show: Show, season: Int) -> URL? {
        URL(string: "\(root)\(apiPath)/shows/\(show.id)/art/season?n=\(season)&v=\(show.updatedAt ?? 0)")
    }

    /// What the logo service has for some studios, networks or streaming services: up to 200 at a time.
    public func lookUpLogos(_ names: [(kind: String, name: String)]) async throws -> [LogoAnswer] {
        struct Asked: Encodable { let kind: String; let name: String }
        struct Body: Encodable { let logos: [Asked] }
        struct Answer: Decodable { let logos: [LogoAnswer]? }
        let body = try JSONEncoder().encode(Body(logos: names.prefix(200).map { Asked(kind: $0.kind, name: $0.name) }))
        return try decoder.decode(Answer.self, from: try await call("POST", "/logos/lookup", body: body)).logos ?? []
    }

    /// A logo as a PNG: white for a dark page, dark for a light one, or as it was drawn.
    public func logoImageURL(_ logo: LogoAnswer, variant: String) -> URL? {
        guard let id = logo.id else { return nil }
        return URL(string: "\(root)\(apiPath)/logos/\(id)/image?variant=\(Self.queryValue(variant))&v=\(logo.version ?? 0)")
    }

    public func legalNotices() async throws -> LegalNotices { try await get("/legal/notices") }

    /// A show's episode layout for everyone: "cards", "list", or "" for the server's. Administrators only.
    public func setShowView(_ show: Int64, _ view: String) async throws {
        _ = try await call("PUT", "/shows/\(show)/view", body: try JSONEncoder().encode(["view": view]))
    }

    /// Saving a whole show, as an item is saved.
    public func collectionsHolding(show: Int64) async throws -> [Int64] { try await list("/collections/holding?item=0&show=\(show)") }

    @discardableResult
    public func saveForLater(show: Int64) async throws -> Int64 {
        struct Answer: Decodable { let collectionId: Int64? }
        let data = try await call("POST", "/collections/watch-later/items", body: try JSONEncoder().encode(["items": [], "shows": [show]]))
        return (try? decoder.decode(Answer.self, from: data))?.collectionId ?? 0
    }

    public func setInCollection(_ collection: Int64, show: Int64, _ inIt: Bool) async throws {
        _ = try await call(inIt ? "POST" : "DELETE", "/collections/\(collection)/items", body: try JSONEncoder().encode(["items": [], "shows": [show]]))
    }

    public enum Probe: Equatable {
        case found(ServerStatus)
        case failed(String)
        /// The address answered by moving to https on the same host: try that one instead.
        case moved(String)
    }

    /// What's wrong with this server for this app, in the words of `Probe.failed`, or nil if it's fine.
    /// Optional abilities don't come into it: those go by `Capabilities.has`.
    public static func judge(_ caps: Capabilities, appVersion: String) -> String? {
        guard caps.server == "WittyMediaServer" else { return "not-server" }
        guard caps.apiVersions?.contains(1) == true else { return "app-old" }
        guard (caps.apiRevision ?? 0) >= minimumAPIRevision else { return "server-old" }
        if let lowest = caps.minClientVersions?[platform], Version.isOlder(appVersion, than: lowest) { return "app-old" }
        // Waiting for an administrator after an update isn't "not set up": the app connects, and waits on its own page.
        if caps.setupRequired == true, caps.setupState != PostUpdate.state { return "not-set-up" }
        return nil
    }

    /// The version this app was built as.
    public static var appVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    /// Asks an address whether it is a WittyMediaServer this app can use.
    public static func probe(_ url: String, appVersion: String = WittyClient.appVersion) async -> Probe {
        guard await Address.plainHTTPStaysLocal(url) else { return .failed("public-http") }
        let client = WittyClient(base: url, quick: true)
        do {
            let caps = try await client.capabilities()
            if let reason = judge(caps, appVersion: appVersion) { return .failed(reason) }
            return .found(try await client.status())
        } catch let error as URLError {
            switch Problem.of(error) {
            case .certificate: return .failed("certificate")
            default: return .failed("unreachable")
            }
        } catch let error as APIError where (300..<400).contains(error.status) {
            // Never followed. It's only worth trying if it's the same host asking for https.
            if let safer = Address.upgrade(from: url, location: error.location) { return .moved(safer) }
            return .failed("not-server")
        } catch let error as APIError where error.status == 404 {
            // No /capabilities: an older server, if it says it is one at all.
            let old = (try? await client.status())?.name == "WittyMediaServer"
            return .failed(old ? "server-old" : "not-server")
        } catch {
            return .failed("not-server")
        }
    }

    /// Has the server at this address proved it holds its key, and is that a key we
    /// remember? A new nonce every time, and no token goes with the question. Every path
    /// to sending a token or a code comes through here first, so this is also where a local
    /// name that has started resolving to the internet is stopped.
    ///
    /// With a `route` in use the question goes that way, from away, and is judged as the server at
    /// `url`: the way itself only ever ends at the key it was made for, and this checks that the
    /// server behind it is still the one remembered at that address.
    public static func identify(_ url: String, saved: [SavedServer], route: RouteBox? = nil) async -> ServerProof {
        let away = route?.current != nil
        if !away {
            guard await Address.plainHTTPStaysLocal(url) else { return ServerProof(state: .bad) }
        }
        let nonce = Identity.newNonce()
        let client = WittyClient(base: url, quick: true, route: away ? route : nil)
        do {
            let answer = try await client.identity(nonce: nonce)
            let state = Identity.judge(answer, nonce: nonce, url: url, saved: saved)
            if state == .bad { return ServerProof(state: .bad) }
            return ServerProof(state: state, serverId: answer.serverId, publicKey: answer.publicKey, fingerprint: Identity.fingerprint(answer.publicKey))
        } catch is URLError {
            return ServerProof(state: .unreachable)
        } catch let error as APIError where error.status == 404 {
            return ServerProof(state: Identity.unanswered(url: url, saved: saved))
        } catch {
            return ServerProof(state: .bad)
        }
    }
}
