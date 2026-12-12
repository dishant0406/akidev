import SwiftUI
import ImageIO

/// Loads covers and pages: a request with the headers a source needs, decoded off the main thread at
/// the size it will be shown (a 12,000 px page is never held at full size).
actor ImageLoader {
    static let shared = ImageLoader()
    /// NSCache is safe to use from any thread, which is what lets a view ask for a picture already in memory without waiting.
    nonisolated(unsafe) private let cache = NSCache<NSString, UIImage>()
    /// Covers and pages keep their address for good, so what was fetched once is read from disk next time (and next launch).
    private let session: URLSession = {
        let configuration = URLSessionConfiguration.default
        configuration.urlCache = URLCache(memoryCapacity: 32 * 1024 * 1024, diskCapacity: 400 * 1024 * 1024)
        configuration.requestCachePolicy = .returnCacheDataElseLoad
        configuration.httpMaximumConnectionsPerHost = 6
        return URLSession(configuration: configuration)
    }()
    private var inflight: [String: Task<UIImage?, Never>] = [:]

    init() {
        cache.totalCostLimit = 160 * 1024 * 1024
    }

    /// The picture if it is already decoded at that width, at once; nothing is fetched. A row scrolled back into view shows
    /// it in its first frame instead of a placeholder that is replaced a moment later.
    nonisolated func cached(_ url: URL, widthPx: CGFloat) -> UIImage? {
        cache.object(forKey: "\(url.absoluteString)@\(Int(widthPx))" as NSString)
    }

    func clear() {
        cache.removeAllObjects()
        session.configuration.urlCache?.removeAllCachedResponses()
    }

    func image(_ url: URL, headers: [String: String], widthPx: CGFloat) async -> UIImage? {
        let key = "\(url.absoluteString)@\(Int(widthPx))"
        if let hit = cache.object(forKey: key as NSString) { return hit }
        if let running = inflight[key] { return await running.value }
        // Detached: a task made here would run on this actor, and decoding would take turns, one image at a time.
        let session = session
        let task = Task.detached(priority: .userInitiated) { () -> UIImage? in
            var request = URLRequest(url: url)
            for (name, value) in headers { request.setValue(value, forHTTPHeaderField: name) }
            guard let (data, response) = try? await session.data(for: request),
                  (response as? HTTPURLResponse).map({ (200..<300).contains($0.statusCode) }) ?? true else { return nil }
            return Self.downsample(data, widthPx: widthPx)
        }
        inflight[key] = task
        let image = await task.value
        inflight[key] = nil
        if let image {
            cache.setObject(image, forKey: key as NSString, cost: Int(image.size.width * image.size.height * image.scale * image.scale * 4))
        }
        return image
    }

    /// A picture's width over height, read from its first 32 KB, so a reader row can hold the right height before the picture arrives.
    /// Nothing is kept. A server that ignores the range is cut off after 32 KB. Nil when the head does not say.
    func shape(_ url: URL, headers: [String: String]) async -> CGFloat? {
        var request = URLRequest(url: url)
        for (name, value) in headers { request.setValue(value, forHTTPHeaderField: name) }
        request.setValue("bytes=0-32767", forHTTPHeaderField: "Range")
        guard let (stream, _) = try? await peekSession.bytes(for: request) else { return nil }
        var head = Data()
        do { for try await byte in stream { head.append(byte); if head.count >= 32768 { break } } } catch {}
        guard let source = CGImageSourceCreateWithData(head as CFData, nil),
              let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = properties[kCGImagePropertyPixelWidth] as? CGFloat,
              let height = properties[kCGImagePropertyPixelHeight] as? CGFloat, width > 0, height > 0 else { return nil }
        return width / height
    }

    /// No cache, so a cut-off body is never kept as the picture.
    private let peekSession = URLSession(configuration: .ephemeral)

    static func downsample(_ data: Data, widthPx: CGFloat) -> UIImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
              let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = properties[kCGImagePropertyPixelWidth] as? CGFloat,
              let height = properties[kCGImagePropertyPixelHeight] as? CGFloat, width > 0 else { return nil }
        let scale = min(1, widthPx / width)
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: max(width, height) * scale,
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
        return UIImage(cgImage: image)
    }
}
