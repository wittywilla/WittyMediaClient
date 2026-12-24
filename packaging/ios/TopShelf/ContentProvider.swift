// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

import Foundation
import TVServices

// What an Apple TV shows at the top of its home screen when the app is in the top row. It never goes to the network and
// has no sign-in: it reads the rows the app wrote into their shared folder (crates/witty-client/src/system/shelf_file.rs),
// and the pictures beside them. Choosing a title opens the app with a link, and the app takes it from there.

private let group = "group.com.wittywilla.wittymediaclient.next"

private struct Row: Decodable {
    let title: String
    let items: [Title]
}

private struct Title: Decodable {
    let id: String
    let title: String
    let line: String
    let picture: String
    let link: String
    let shape: String
    let display: String
    let play: String
    let positionMs: Int64
    let durationMs: Int64
}

final class ContentProvider: TVTopShelfContentProvider {
    override func loadTopShelfContent(completionHandler: @escaping (TVTopShelfContent?) -> Void) {
        guard let folder = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group),
              let data = try? Data(contentsOf: folder.appendingPathComponent("shelf.json")),
              let rows = try? JSONDecoder().decode([Row].self, from: data)
        else {
            completionHandler(nil)
            return
        }
        let pictures = folder.appendingPathComponent("shelf", isDirectory: true)
        let sections = rows.compactMap { row -> TVTopShelfItemCollection<TVTopShelfSectionedItem>? in
            let items = row.items.compactMap { title -> TVTopShelfSectionedItem? in
                guard let link = URL(string: title.display.isEmpty ? title.link : title.display) else { return nil }
                let item = TVTopShelfSectionedItem(identifier: title.id)
                item.title = title.line.isEmpty ? title.title : "\(title.title) · \(title.line)"
                switch title.shape {
                case "wide": item.imageShape = .hdtv
                case "square": item.imageShape = .square
                default: item.imageShape = .poster
                }
                item.displayAction = TVTopShelfAction(url: link)
                if let play = URL(string: title.play), !title.play.isEmpty { item.playAction = TVTopShelfAction(url: play) }
                if title.durationMs > 0 {
                    item.playbackProgress = Double(title.positionMs) / Double(title.durationMs)
                }
                if !title.picture.isEmpty {
                    let file = pictures.appendingPathComponent(title.picture)
                    if FileManager.default.fileExists(atPath: file.path) {
                        item.setImageURL(file, for: [.screenScale1x, .screenScale2x])
                    }
                }
                return item
            }
            guard !items.isEmpty else { return nil }
            let collection = TVTopShelfItemCollection(items: items)
            collection.title = row.title
            return collection
        }
        completionHandler(sections.isEmpty ? nil : TVTopShelfSectionedContent(sections: sections))
    }
}
