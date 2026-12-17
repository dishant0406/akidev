import AkiAnalytics
import AkiManga
import SwiftUI

/// "Add this repository?": shows what an address offers before anything is kept. A repository is code that
/// decides which sites the app contacts, so the person sees its name, whether it is signed and what it lists.
struct RepoAddSheet: View {
    let pending: PendingRepo
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var view: RepoView?
    @State private var error: (title: String, message: String)?
    @State private var adding = false

    var body: some View {
        ScrollView {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 12) {
                AkiLogo(size: 36)
                AkiText(Copy.Sources.addRepository, .title).accessibilityAddTraits(.isHeader)
            }
            if let error {
                AkiEmptyState(title: error.title, message: error.message, action: (Copy.Home.tryAgain, { Task { await load() } }))
            } else if let view {
                AkiText(view.info.name, .heading).accessibilityAddTraits(.isHeader)
                AkiText(Copy.Sources.fromHost(URL(string: pending.address)?.host ?? pending.address), .caption, tone: .muted)
                AkiText(view.info.signed ? Copy.Sources.repositoryPreviewSigned : Copy.Sources.repositoryPreviewNotSigned, .caption, tone: .muted)
                // One tap adds the list and installs every source in it. Adult sources are not listed in this app, so they are not installed.
                let toInstall = view.sources.filter { !$0.nsfw && ($0.state == .notInstalled || $0.state == .updateAvailable) }.map(\.id)
                AkiButton(adding ? Copy.Sources.adding : Copy.Sources.addAllSources, variant: .primary, size: .large, fullWidth: true) { Task { await add(toInstall) } }
                AkiCard(padding: 4) {
                    VStack(spacing: 0) {
                        ForEach(view.sources, id: \.id) { source in
                            AkiRow(title: source.name, subtitle: source.nsfw ? Copy.Sources.repositoryLanguagesAdult(source.languages.joined(separator: ", ").uppercased()) : source.languages.joined(separator: ", ").uppercased())
                        }
                    }
                }
                AkiText(Copy.Sources.repositoryDisclaimer, .caption, tone: .muted)
            } else {
                AkiSpinner().frame(maxWidth: .infinity, minHeight: 160)
            }
            AkiButton(Copy.Sources.cancel, variant: .ghost, fullWidth: true) { dismiss() }
        }
        .padding(24)
        }
        .analyticsScreen(.repoAddSheet)
        .task { await load() }
    }

    private func load() async {
        error = nil
        do { view = try await model.engine.previewRepo(link: pending.address) } catch { self.error = describe(error, Copy.Sources.couldNotReadRepository) }
    }

    private func add(_ install: [String]) async {
        guard !adding else { return }
        adding = true
        defer { adding = false }
        var listIsIn = false
        do {
            let added = try await model.engine.addRepo(link: pending.address)
            listIsIn = true
            model.reportRepoAdded(pending.address, via: pending.via, ok: true)
            for source in install {
                _ = try await model.engine.installFromRepo(base: added.info.base, source: source)
                Events.sourceInstalled(via: .list, ok: true)
            }
            model.refresh()
            model.tab = .sources
            dismiss()
        } catch {
            if error is CancellationError { return }
            if listIsIn { Events.sourceInstalled(via: .list, ok: false, failure: errorKind(error)) }
            else { model.reportRepoAdded(pending.address, via: pending.via, ok: false, failure: error) }
            self.error = describe(error, Copy.Sources.couldNotAddRepository)
        }
    }
}
