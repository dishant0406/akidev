import AkiAnalytics
import AkiManga
import Foundation

extension AppModel {
    /// A book or a comic opened from Files, Mail or another app with "Open in Akidev".
    func open(file url: URL) {
        let engine = engine
        let ext = url.pathExtension.lowercased()
        guard ["epub", "cbz", "zip"].contains(ext) else {
            fileNotice = (Copy.Settings.couldNotOpenThisFile, Copy.Share.opensEpubAndCbz)
            return
        }
        let scoped = url.startAccessingSecurityScopedResource()
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("opened-\(UUID().uuidString)")
        let copy = folder.appendingPathComponent(url.lastPathComponent)
        let copied = (try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)) != nil && (try? FileManager.default.copyItem(at: url, to: copy)) != nil
        if scoped { url.stopAccessingSecurityScopedResource() }
        guard copied else {
            fileNotice = (Copy.Settings.couldNotReadFile, Copy.Share.fileDamaged)
            return
        }
        Task {
            defer { try? FileManager.default.removeItem(at: folder) }
            do {
                if ext == "epub" {
                    let book = try await Task.detached { try engine.importBook(path: copy.path) }.value
                    booksRevision += 1
                    Events.bookAdded(via: .file, ok: true)
                    fileNotice = (Copy.Share.addedToBooks, book.title)
                } else {
                    _ = try await Task.detached { try engine.importFile(path: copy.path) }.value
                    refresh()
                    Events.cbzOpened(ok: true)
                    fileNotice = (Copy.Settings.addedToLibrary, Copy.Settings.findInLibrary)
                }
            } catch {
                if ext == "epub" { Events.bookAdded(via: .file, ok: false) } else { Events.cbzOpened(ok: false) }
                fileNotice = describe(error, Copy.Settings.couldNotOpenThisFile)
            }
        }
    }
}
