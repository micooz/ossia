import Foundation
import Testing
@testable import tauri_plugin_ossia_native

struct PageThumbnailTests {
    @Test func lateReplyOnlyUpdatesItsOwnRevision() {
        let cache = ThumbnailCache()
        let original = cache.item(for: row())
        let revised = cache.item(for: row(savedAt: 2))
        let other = cache.item(for: row("other"))
        cache.receive(ThumbnailReply(id: "score", savedAt: 1, png: pagePNG()))
        #expect(cache.item(for: row()) === original)
        #expect(original.image != nil)
        #expect(original.requested)
        #expect(revised.image == nil)
        #expect(other.image == nil)
    }

    @Test func missingOrCorruptReplyAllowsRetry() {
        let cache = ThumbnailCache()
        let item = cache.item(for: row())
        for png in [nil, Data([1, 2])] {
            item.requested = true
            cache.receive(ThumbnailReply(id: "score", savedAt: 1, png: png))
            #expect(item.image == nil)
            #expect(!item.requested)
        }
    }
}
