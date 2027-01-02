import SwiftUI

struct ThumbnailReply: Decodable {
    let id: String
    let savedAt: Int64
    let png: Data?
}

// Observe the individual revision, not the whole list, when an image arrives.
final class Thumbnail: ObservableObject {
    @Published var image: UIImage?
    var requested = false
}

final class ThumbnailCache {
    private let images = NSCache<NSString, Thumbnail>()

    init() {
        images.countLimit = 48
    }

    func item(for row: LibraryRow) -> Thumbnail {
        let key = "\(row.id):\(row.savedAt)" as NSString
        if let item = images.object(forKey: key) { return item }
        let item = Thumbnail()
        images.setObject(item, forKey: key)
        return item
    }

    func receive(_ reply: ThumbnailReply) {
        let key = "\(reply.id):\(reply.savedAt)" as NSString
        guard let item = images.object(forKey: key) else { return }
        item.image = reply.png.flatMap { UIImage(data: $0) }
        item.requested = item.image != nil
    }
}

struct PageThumbnail: View {
    let model: LibraryModel
    let row: LibraryRow
    @ObservedObject private var thumbnail: Thumbnail

    init(model: LibraryModel, row: LibraryRow) {
        self.model = model
        self.row = row
        thumbnail = model.thumbnails.item(for: row)
    }

    var body: some View {
        Color.white
            .aspectRatio(0.707, contentMode: .fit)
            .overlay {
                if let image = thumbnail.image {
                    Image(uiImage: image).resizable().scaledToFit()
                } else {
                    Image(systemName: "music.note").foregroundStyle(.gray)
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 3))
            .overlay(RoundedRectangle(cornerRadius: 3).strokeBorder(.black.opacity(0.10), lineWidth: 0.5))
            .shadow(color: .black.opacity(0.10), radius: 3, y: 2)
            .accessibilityHidden(true)
            .onAppear {
                guard !thumbnail.requested else { return }
                thumbnail.requested = true
                model.send("thumbnail", row: row)
            }
    }
}
