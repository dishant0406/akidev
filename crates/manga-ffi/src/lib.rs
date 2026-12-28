//! The Swift-facing face of the manga engine: one `Engine` object holding the sources, the library
//! database and the settings a challenge hands over. Every type here mirrors one in `akidev-manga`;
//! uniffi cannot derive across crates, so they are converted at this edge and nowhere else.

use akidev_manga::fetch::{Challenge, Unreachable};
use akidev_manga::model as m;
use akidev_manga::picks;
use akidev_manga::repo;
use akidev_manga::source::{Info, Source};
use akidev_manga::store::{BookMarkRow, BookRow, Export, Progress, Store};
use akidev_manga::theme::Themes;
use akidev_manga::{downloads, local};
use anyhow::Context;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock, Weak};
use std::time::{Duration, Instant};

mod share;
pub use share::*;

uniffi::setup_scaffolding!();

// ---------------------------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------------------------

#[derive(Debug, uniffi::Error)]
pub enum MangaError {
    /// The site wants a check first (Cloudflare, a captcha). There is no browser in the app to pass it in, so
    /// the screen says the site is not supported from here.
    Challenge {
        url: String,
        status: u16,
    },
    /// The site could not be reached at all (no network, a blocked address).
    Offline {
        url: String,
        reason: String,
    },
    // Not called `message`: that is already a member of Kotlin's exceptions.
    Failed {
        reason: String,
    },
}

impl std::fmt::Display for MangaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MangaError::Challenge { url, .. } => write!(f, "{url} wants a check before it answers"),
            MangaError::Offline { url, reason } => write!(f, "cannot reach {url}: {reason}"),
            MangaError::Failed { reason } => f.write_str(reason),
        }
    }
}

impl std::error::Error for MangaError {}

impl From<anyhow::Error> for MangaError {
    fn from(error: anyhow::Error) -> MangaError {
        if let Some(challenge) = error.downcast_ref::<Challenge>() {
            return MangaError::Challenge {
                url: challenge.url.clone(),
                status: challenge.status,
            };
        }
        if let Some(down) = error.downcast_ref::<Unreachable>() {
            return MangaError::Offline {
                url: down.url.clone(),
                reason: down.reason.clone(),
            };
        }
        MangaError::Failed {
            reason: format!("{error:#}"),
        }
    }
}

type Result<T> = std::result::Result<T, MangaError>;

fn failed(message: impl Into<String>) -> MangaError {
    MangaError::Failed {
        reason: message.into(),
    }
}

// ---------------------------------------------------------------------------------------------
// Records
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, uniffi::Record)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub cover: Option<String>,
    pub chapters: Option<u32>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CardPage {
    pub items: Vec<Card>,
    pub has_next: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Status {
    Ongoing,
    Completed,
    Hiatus,
    Cancelled,
    Unknown,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Detail {
    pub title: String,
    pub cover: Option<String>,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub tags: Vec<String>,
    pub status: Status,
}

/// A chapter and where the person is in it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChapterEntry {
    pub id: String,
    pub number: Option<f64>,
    pub title: Option<String>,
    pub date_ms: Option<i64>,
    pub scanlator: Option<String>,
    /// The source says this chapter needs an account.
    pub locked: bool,
    pub finished: bool,
    /// The page the person is on, in a chapter not yet finished.
    pub page: Option<u32>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ChapterList {
    /// Newest first.
    pub entries: Vec<ChapterEntry>,
    /// Chapters that appeared since the last time this series was fetched (none the first time).
    pub new_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Reading {
    LongStrip,
    Paged,
    PagedRtl,
    Unknown,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Header {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PageList {
    pub images: Vec<String>,
    pub reading: Reading,
    /// Headers every image request must carry.
    pub headers: Vec<Header>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub languages: Vec<String>,
    pub nsfw: bool,
    pub version: u64,
    pub can_popular: bool,
    pub can_latest: bool,
    pub can_search: bool,
    pub has_settings: bool,
    /// The source has an account to sign in to (paid or private titles).
    pub has_sign_in: bool,
    pub signed_in: bool,
    /// The source's own word for a locked chapter, when it gives one.
    pub locked_label: Option<String>,
    /// A tap on a locked chapter asks to sign in first.
    pub locked_prompts_sign_in: bool,
}

/// What the sign-in screen shows: where the account is typed to, and what is asked for.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SignInForm {
    /// The site the account goes to (and nowhere else), as `example.com`.
    pub host: String,
    pub fields: Vec<SignInField>,
}

/// One thing a person types to sign in to a source.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SignInField {
    pub id: String,
    pub name: String,
    /// Typed hidden.
    pub secret: bool,
}

/// Where the app keeps a source's session (what the site answered when the person signed in) safely: the
/// Keychain on iPhone, the Keystore on Android. The password is never given to it. The engine asks for the
/// session when a source loads and hands over every change, a refresh included; `None` means it is gone.
#[uniffi::export(with_foreign)]
pub trait SessionKeeper: Send + Sync {
    fn load(&self, source: String) -> Option<String>;
    fn save(&self, source: String, session: Option<String>);
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SettingOption {
    pub value: String,
    pub name: String,
}

/// A choice a source offers (a language, a content rating) and what is chosen now.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SettingInfo {
    pub id: String,
    pub name: String,
    pub options: Vec<SettingOption>,
    pub value: String,
}

/// What a link that opens the app asks for (see `akidev_manga::link`).
#[derive(Debug, Clone, uniffi::Enum)]
pub enum AppLink {
    Repository {
        address: String,
        source: Option<String>,
    },
    Source {
        address: String,
    },
}

/// What a link or a pasted text asks for; `None` when there is nothing to ask.
#[uniffi::export]
pub fn read_link(text: String) -> Option<AppLink> {
    use akidev_manga::link::{self, AppLink as Found};
    Some(match link::read_link(&text)? {
        Found::Repository { address, source } => AppLink::Repository { address, source },
        Found::Source { address } => AppLink::Source { address },
    })
}

/// A repository the person added.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RepoInfo {
    /// The folder the repository is read from (its identity).
    pub base: String,
    pub name: String,
    /// Whether the repository signs its index: a signed one cannot change hands unnoticed.
    pub signed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SourceState {
    NotInstalled,
    Installed,
    UpdateAvailable,
    /// Needs a newer app than this one.
    NeedsNewerApp,
}

/// A source a repository offers.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RepoSource {
    pub id: String,
    pub name: String,
    pub version: u64,
    pub languages: Vec<String>,
    pub nsfw: bool,
    pub state: SourceState,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PickSourceView {
    /// `reddit` or `instagram`.
    pub kind: String,
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PickView {
    pub anilist: u64,
    pub title: String,
    /// Other names of the same series, for finding it in a source.
    pub names: Vec<String>,
    /// `manga`, `manhwa` or `manhua`.
    pub kind: String,
    /// A short plain-text synopsis, when the list has one.
    pub summary: Option<String>,
    pub status: Option<String>,
    pub year: Option<u32>,
    pub rating: Option<u32>,
    pub tags: Vec<String>,
    pub cover: Option<String>,
    pub mentions: u32,
    /// Where people talk about it, in one line: `r/manhwa · Instagram`.
    pub from: String,
    pub sources: Vec<PickSourceView>,
}

/// What a source's title says about a pick (see `picks::classify`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct PickMatchView {
    /// The source's title with the bracket labels taken out.
    pub title: String,
    pub exact: bool,
    /// `Volumes`, `Novel`, `Official`, a language, ...
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PickListView {
    /// `new`, `now`, `week` or `gems`.
    pub id: String,
    pub title: String,
    pub picks: Vec<PickView>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PicksView {
    pub lists: Vec<PickListView>,
    /// When the job made the lists; 0 when the file does not say.
    pub generated_ms: i64,
}

/// A genre that has a list of its own. Open it with `pick_genre_kept` and `pick_genre_refresh`.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PickGenreView {
    /// Letters, digits and dashes only: `romance`, `sci-fi`.
    pub id: String,
    pub title: String,
    pub count: u32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct RepoView {
    pub info: RepoInfo,
    pub sources: Vec<RepoSource>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Cookie {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct LibraryEntry {
    pub source: String,
    pub id: String,
    pub title: String,
    pub cover: Option<String>,
    pub unread: u32,
    pub total: u32,
    pub last_read_ms: Option<i64>,
    pub saved_ms: i64,
    /// Ids of the categories it is in.
    pub categories: Vec<i64>,
    /// When its chapters were last asked of the site.
    pub checked_ms: Option<i64>,
    /// A finished series: worth checking rarely.
    pub completed: bool,
}

/// A saved series with its newest chapter.
#[derive(Debug, Clone, uniffi::Record)]
pub struct UpdateEntry {
    pub source: String,
    pub id: String,
    pub title: String,
    pub cover: Option<String>,
    pub unread: u32,
    pub latest_number: Option<f64>,
    pub latest_title: Option<String>,
    pub latest_date_ms: Option<i64>,
}

/// A page the person marked.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Bookmark {
    pub chapter: String,
    pub page: u32,
    /// How far down the page, 0 to 1 of its height.
    pub offset: f64,
    pub created_ms: i64,
    pub chapter_number: Option<f64>,
    pub chapter_title: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CategoryInfo {
    pub id: i64,
    pub name: String,
    /// How many saved series are on it, and how many books.
    pub count: u32,
    pub books: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FilterKind {
    Select,
    Text,
}

/// A way to narrow a search, with its choices.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FilterInfo {
    pub id: String,
    pub name: String,
    pub kind: FilterKind,
    pub options: Vec<SettingOption>,
    pub default: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Choice {
    pub id: String,
    pub value: String,
}

/// What a restore did.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RestoreReport {
    pub series: u32,
    pub sources_installed: Vec<String>,
    /// Sources the backup used that could not be brought back (the repository is gone, or it is a hand-made one).
    pub sources_missing: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct DownloadInfo {
    pub source: String,
    pub series: String,
    pub chapter: String,
    /// `queued`, `active`, `done` or `failed`.
    pub state: String,
    pub pages: u32,
    pub bytes: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Resume {
    pub chapter: String,
    pub page: u32,
    pub offset: f64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct HistoryEntry {
    pub source: String,
    pub series: String,
    pub title: String,
    pub cover: Option<String>,
    pub chapter: String,
    pub chapter_number: Option<f64>,
    pub chapter_title: Option<String>,
    pub at_ms: i64,
    pub finished: bool,
}

impl From<m::Card> for Card {
    fn from(card: m::Card) -> Card {
        Card {
            id: card.id,
            title: card.title,
            cover: card.cover,
            chapters: card.chapters,
        }
    }
}

impl From<m::Page<m::Card>> for CardPage {
    fn from(page: m::Page<m::Card>) -> CardPage {
        CardPage {
            items: page.items.into_iter().map(Card::from).collect(),
            has_next: page.has_next,
        }
    }
}

impl From<m::Status> for Status {
    fn from(status: m::Status) -> Status {
        match status {
            m::Status::Ongoing => Status::Ongoing,
            m::Status::Completed => Status::Completed,
            m::Status::Hiatus => Status::Hiatus,
            m::Status::Cancelled => Status::Cancelled,
            m::Status::Unknown => Status::Unknown,
        }
    }
}

impl From<m::Detail> for Detail {
    fn from(detail: m::Detail) -> Detail {
        Detail {
            title: detail.title,
            cover: detail.cover,
            description: detail.description,
            authors: detail.authors,
            tags: detail.tags,
            status: detail.status.into(),
        }
    }
}

impl From<m::Reading> for Reading {
    fn from(reading: m::Reading) -> Reading {
        match reading {
            m::Reading::LongStrip => Reading::LongStrip,
            m::Reading::Paged => Reading::Paged,
            m::Reading::PagedRtl => Reading::PagedRtl,
            m::Reading::Unknown => Reading::Unknown,
        }
    }
}

impl From<m::PageList> for PageList {
    fn from(list: m::PageList) -> PageList {
        PageList {
            images: list.images,
            reading: list.reading.into(),
            headers: list
                .headers
                .into_iter()
                .map(|(name, value)| Header { name, value })
                .collect(),
        }
    }
}

impl From<Info> for SourceInfo {
    fn from(info: Info) -> SourceInfo {
        SourceInfo {
            id: info.id,
            name: info.name,
            languages: info.languages,
            nsfw: info.nsfw,
            version: info.version,
            can_popular: info.can_popular,
            can_latest: info.can_latest,
            can_search: info.can_search,
            has_settings: info.has_settings,
            has_sign_in: info.has_sign_in,
            signed_in: info.signed_in,
            locked_label: info.locked_label,
            locked_prompts_sign_in: info.locked_prompts_sign_in,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------------------------

/// A name that is safe as a file name: lowercase letters, digits and dashes.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A cover the person chose is stored as `custom/<number>.jpg`; the picture is `covers/<number>.jpg` in the data folder.
const CUSTOM: &str = "custom/";
/// A chosen cover is a small JPEG (the app makes one under a megabyte at most); far more than this is not a cover.
const MAX_COVER: usize = 2 * 1024 * 1024;

fn custom_name_is_sound(name: &str) -> bool {
    name.strip_prefix(CUSTOM)
        .and_then(|rest| rest.strip_suffix(".jpg"))
        .is_some_and(|number| {
            !number.is_empty() && number.len() <= 20 && number.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Page lists fetched in the last few minutes, newest last: opening a chapter just seen, or one fetched ahead while the series
/// page was on screen, does not ask the site again. A list is dropped after ten minutes (some sites sign their picture
/// addresses for a short while) and the oldest goes when there are more than a couple of dozen.
#[derive(Default)]
struct PageCache {
    lists: Vec<(String, Instant, PageList)>,
}

impl PageCache {
    const LIFETIME: Duration = Duration::from_secs(600);
    const MOST: usize = 24;

    fn get(&self, key: &str, now: Instant) -> Option<PageList> {
        self.lists
            .iter()
            .find(|(name, at, _)| name == key && now.duration_since(*at) < Self::LIFETIME)
            .map(|(_, _, list)| list.clone())
    }

    fn put(&mut self, key: String, now: Instant, list: PageList) {
        self.lists.retain(|(name, _, _)| *name != key);
        self.lists.push((key, now, list));
        if self.lists.len() > Self::MOST {
            self.lists.remove(0);
        }
    }
}

fn now_ms() -> i64 {
    akidev_core::calendar::now_ms()
}

/// The source id comic archives from the device are filed under; it has no definition.
const DEVICE: &str = "device";

fn file_url(path: &std::path::Path) -> String {
    format!("file://{}", path.display())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Backup {
    version: u32,
    library: Export,
    /// The pictures chosen as covers, by name, as base64: a few tens of kilobytes each.
    #[serde(default)]
    covers: BTreeMap<String, String>,
    repos: Vec<String>,
    sources: Vec<BackupSource>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct BackupSource {
    id: String,
    /// The repository it came from; none for one installed by hand.
    repo: Option<String>,
    /// The whole definition, kept only when there is no repository to get it from.
    document: Option<serde_json::Value>,
    settings: Vec<(String, String)>,
}

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// This app is new enough for a source a list offers.
fn runs_here(offered: &repo::IndexSource) -> bool {
    offered
        .min_app
        .as_deref()
        .is_none_or(|wanted| repo::app_at_least(APP_VERSION, wanted))
}

/// The app is a renderer: it has no source of its own. Everything it reads comes from a definition the
/// person installed, usually from a repository they added.
#[derive(uniffi::Object)]
pub struct Engine {
    dir: PathBuf,
    store: Store,
    themes: RwLock<Themes>,
    sources: RwLock<BTreeMap<String, Arc<Source>>>,
    /// One turn at a time per chapter being downloaded, as `source/series/chapter`, so one is never fetched twice at once.
    /// Each is held by the calls it is for and goes with them, even when a call is abandoned half way.
    download_turns: std::sync::Mutex<BTreeMap<String, Weak<tokio::sync::Mutex<()>>>>,
    /// Page lists asked of a site in the last few minutes.
    page_lists: std::sync::Mutex<PageCache>,
    /// One turn at a time per chapter: a second ask for a chapter being fetched waits for that fetch and reuses its answer.
    page_turns: std::sync::Mutex<BTreeMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Voice models being downloaded now.
    installing: std::sync::Mutex<std::collections::HashSet<String>>,
    /// Where sessions are kept, once the app has said.
    keeper: RwLock<Option<Arc<dyn SessionKeeper>>>,
}

impl Engine {
    /// Puts back the session the app kept for this source, and passes on every change from now on.
    fn keep_session(&self, source: &Source) {
        let Some(keeper) = self.keeper.read().unwrap().clone() else {
            return;
        };
        if source.def().auth.is_none() {
            return;
        }
        let id = source.info().id;
        if let Some(saved) = keeper.load(id.clone())
            && let Ok(session) = serde_json::from_str(&saved)
        {
            source.restore_session(session);
        }
        source.watch_session(move |session| {
            keeper.save(
                id.clone(),
                session.and_then(|session| serde_json::to_string(&session).ok()),
            );
        });
    }

    fn keep_first_page(&self, source: &str, kind: &str, page: u32, found: &m::Page<m::Card>) {
        if page == 1
            && let Ok(body) = serde_json::to_string(found)
        {
            let _ = self.store.keep_listing(source, kind, &body, now_ms());
        }
    }

    fn source(&self, id: &str) -> Result<Arc<Source>> {
        self.sources
            .read()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| failed(format!("there is no source called {id}")))
    }

    fn read_dir_json(&self, name: &str) -> Vec<(String, serde_json::Value)> {
        let Ok(entries) = std::fs::read_dir(self.dir.join(name)) else {
            return Vec::new();
        };
        let mut found: Vec<(String, serde_json::Value)> = entries
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                (path.extension()? == "json").then_some(())?;
                let stem = path.file_stem()?.to_str()?.to_string();
                Some((
                    stem,
                    serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?,
                ))
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }

    /// A source from its document, with the person's settings put back.
    fn build(&self, document: serde_json::Value) -> anyhow::Result<Source> {
        let def = self.themes.read().unwrap().resolve(document)?;
        let source = Source::live(def)?;
        for (key, value) in self.store.settings(&source.info().id)? {
            // A choice the source no longer offers is dropped quietly.
            let _ = source.choose(&key, &value);
        }
        self.keep_session(&source);
        Ok(source)
    }

    /// Reads every installed theme and source again (after a theme changed).
    fn reload(&self) {
        let mut themes = Themes::default();
        for (name, theme) in self.read_dir_json("themes") {
            themes.insert(&name, theme);
        }
        *self.themes.write().unwrap() = themes;
        let mut sources = BTreeMap::new();
        for (name, document) in self.read_dir_json("sources") {
            // A saved source that no longer loads (its theme changed) is left out, not a reason to fail.
            match self.build(document) {
                Ok(source) => {
                    sources.insert(source.info().id, Arc::new(source));
                }
                Err(error) => eprintln!("akimanga: source {name} did not load: {error:#}"),
            }
        }
        *self.sources.write().unwrap() = sources;
    }

    fn save(&self, folder: &str, name: &str, text: &str) -> Result<()> {
        std::fs::create_dir_all(self.dir.join(folder))
            .and_then(|()| std::fs::write(self.dir.join(folder).join(format!("{name}.json")), text))
            .map_err(|error| failed(error.to_string()))
    }

    fn installed_version(&self, id: &str) -> Option<u64> {
        self.sources
            .read()
            .unwrap()
            .get(id)
            .map(|source| source.info().version)
    }

    fn view(&self, base: &str, name: &str, signed: bool, index: &repo::Index) -> RepoView {
        let sources = index
            .sources
            .iter()
            .map(|offered| {
                let state = if !runs_here(offered) {
                    SourceState::NeedsNewerApp
                } else {
                    match self.installed_version(&offered.id) {
                        None => SourceState::NotInstalled,
                        Some(have) if have < offered.version => SourceState::UpdateAvailable,
                        Some(_) => SourceState::Installed,
                    }
                };
                RepoSource {
                    id: offered.id.clone(),
                    name: offered.name.clone(),
                    version: offered.version,
                    languages: offered.lang.clone(),
                    nsfw: offered.nsfw,
                    state,
                }
            })
            .collect();
        RepoView {
            info: RepoInfo {
                base: base.to_string(),
                name: name.to_string(),
                signed,
            },
            sources,
        }
    }

    /// Fetches what a repository offers and installs one source (with the themes it extends).
    async fn install_one(
        &self,
        base: &str,
        index: &repo::Index,
        source_id: &str,
    ) -> anyhow::Result<SourceInfo> {
        let offered = index
            .sources
            .iter()
            .find(|offered| offered.id == source_id)
            .with_context(|| format!("the repository has no source called {source_id}"))?;
        if let Some(wanted) = &offered.min_app {
            anyhow::ensure!(
                repo::app_at_least(APP_VERSION, wanted),
                "{} needs Akidev {wanted} or newer (this is {APP_VERSION})",
                offered.name
            );
        }
        self.ensure_themes(base, index, &offered.requires).await?;
        let text = repo::fetch_file(base, &offered.path, &offered.sha256).await?;
        let info = self
            .install_document(&text, false)
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        anyhow::ensure!(
            info.id == offered.id && info.version == offered.version,
            "the file for {} is not the source the index lists (it is {} {})",
            offered.id,
            info.id,
            info.version
        );
        self.store.set_origin(&info.id, Some(base), info.version)?;
        Ok(info)
    }

    /// Installs these sources from a repository at the same time, after their themes (each downloaded once). The ids that
    /// were installed go in `done`. A source that needs a newer app is left as it is, and so is its theme.
    async fn install_together(
        &self,
        base: &str,
        index: &repo::Index,
        ids: &[&String],
        done: &mut Vec<String>,
    ) {
        let ready: Vec<&repo::IndexSource> = index
            .sources
            .iter()
            .filter(|offered| ids.contains(&&offered.id) && runs_here(offered))
            .collect();
        let themes: std::collections::BTreeSet<String> = ready
            .iter()
            .flat_map(|offered| offered.requires.clone())
            .collect();
        // A theme that cannot be had fails the sources that need it, one by one, below.
        let _ = self
            .ensure_themes(base, index, &themes.into_iter().collect::<Vec<_>>())
            .await;
        let results = futures::future::join_all(
            ready
                .iter()
                .map(|offered| self.install_one(base, index, &offered.id)),
        )
        .await;
        for (offered, result) in ready.iter().zip(results) {
            if result.is_ok() {
                done.push(offered.id.clone());
            }
        }
    }

    /// The file kept for a source is, byte for byte, the one the list offers.
    fn is_as_offered(&self, offered: &repo::IndexSource) -> bool {
        std::fs::read(
            self.dir
                .join("sources")
                .join(format!("{}.json", offered.id)),
        )
        .is_ok_and(|bytes| repo::sha256_hex(&bytes).eq_ignore_ascii_case(&offered.sha256))
    }

    /// Takes back sources that belong to no list and are exactly what this one offers: they came from it (or a copy of it)
    /// and were left behind when that list was removed. Without this they would never update again, even with the list back.
    fn adopt(&self, base: &str, index: &repo::Index) {
        for offered in &index.sources {
            if let Ok(Some((None, version))) = self.store.origin(&offered.id)
                && version == offered.version
                && self.is_as_offered(offered)
            {
                let _ = self.store.set_origin(&offered.id, Some(base), version);
            }
        }
    }

    /// Brings the themes of this list's installed sources to the version the list has: a fix in a theme reaches the sources
    /// that extend it even when none of them has a new version. A theme that would stop an installed source from loading (it
    /// needs a newer app, say) is not taken. The ids of the sources that got a new theme go in `changed`.
    async fn update_themes(&self, base: &str, index: &repo::Index, changed: &mut Vec<String>) {
        let mut followers: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
        for offered in &index.sources {
            let ours = matches!(self.store.origin(&offered.id), Ok(Some((Some(origin), _))) if origin == base);
            if ours && runs_here(offered) {
                for theme in &offered.requires {
                    followers.entry(theme).or_default().push(&offered.id);
                }
            }
        }
        let mut saved = false;
        for theme in &index.themes {
            let Some(sources) = followers.get(&theme.id) else {
                continue;
            };
            // By version and not by hash: two lists may each have a theme of this name, and must not take turns replacing it.
            let have = self.themes.read().unwrap().version(&theme.id);
            if !plain_name(&theme.id) || have.is_some_and(|have| have >= theme.version) {
                continue;
            }
            let Ok(text) = repo::fetch_file(base, &theme.path, &theme.sha256).await else {
                continue;
            };
            let Ok(document) = serde_json::from_str(&text) else {
                continue;
            };
            let mut with = self.themes.read().unwrap().clone();
            with.insert(&theme.id, document);
            let breaks = self
                .read_dir_json("sources")
                .into_iter()
                .any(|(id, source)| {
                    source.get("extends").is_some()
                        && self.installed_version(&id).is_some()
                        && with.resolve(source).and_then(Source::live).is_err()
                });
            if breaks || self.save("themes", &theme.id, &text).is_err() {
                continue;
            }
            *self.themes.write().unwrap() = with;
            saved = true;
            for id in sources {
                if !changed.contains(id) {
                    changed.push((*id).clone());
                }
            }
        }
        if saved {
            self.reload();
        }
    }

    /// Makes the themes a source extends the ones the repository offers. A theme this phone already has, byte for byte
    /// (the index gives each one's hash), is not downloaded again; the ones that are missing are downloaded at the same time.
    async fn ensure_themes(
        &self,
        base: &str,
        index: &repo::Index,
        ids: &[String],
    ) -> anyhow::Result<()> {
        let mut wanted: Vec<&repo::IndexTheme> = Vec::new();
        for theme_id in ids {
            anyhow::ensure!(
                plain_name(theme_id),
                "{theme_id} is not a name a theme may have"
            );
            let theme = index
                .themes
                .iter()
                .find(|theme| &theme.id == theme_id)
                .with_context(|| format!("the repository has no theme {theme_id}"))?;
            let path = self.dir.join("themes").join(format!("{theme_id}.json"));
            let have = std::fs::read(path)
                .is_ok_and(|bytes| repo::sha256_hex(&bytes).eq_ignore_ascii_case(&theme.sha256));
            if !have && !wanted.iter().any(|asked| asked.id == theme.id) {
                wanted.push(theme);
            }
        }
        let texts = futures::future::join_all(
            wanted
                .iter()
                .map(|theme| repo::fetch_file(base, &theme.path, &theme.sha256)),
        )
        .await;
        for (theme, text) in wanted.iter().zip(texts) {
            let text = text?;
            serde_json::from_str::<serde_json::Value>(&text)
                .with_context(|| format!("theme {} is not JSON", theme.id))?;
            self.save("themes", &theme.id, &text)
                .map_err(|error| anyhow::anyhow!("{error}"))?;
        }
        if !wanted.is_empty() {
            self.reload();
        }
        Ok(())
    }

    /// The ids a list offered at the last look. `None`: it was never looked at.
    fn seen_in(&self, base: &str) -> Option<Vec<String>> {
        let text = self.store.listing(LIST_SEEN, base).ok().flatten()?;
        serde_json::from_str(&text).ok()
    }

    fn keep_seen(&self, base: &str, ids: &[&String]) {
        if let Ok(text) = serde_json::to_string(ids) {
            let _ = self.store.keep_listing(LIST_SEEN, base, &text, now_ms());
        }
    }

    /// Makes what a list put on this phone follow the list: a source the list gained is installed, and a source it dropped
    /// is removed. The ids the list offered last time are kept, so a source a person removed by hand is not put back.
    /// The first look at Akidev's own list (`own`) installs all of it. The first look at any other list only remembers what
    /// it offers, because the person chose what to install from it. A list with no sources is a broken list: it changes
    /// nothing. Ids that changed go in `changed`.
    async fn mirror_list(
        &self,
        base: &str,
        index: &repo::Index,
        own: bool,
        changed: &mut Vec<String>,
    ) {
        if index.sources.is_empty() {
            return;
        }
        let seen = self.seen_in(base);
        let new: Vec<&String> = index
            .sources
            .iter()
            .filter(|offered| {
                seen.as_ref().map_or(own, |ids| !ids.contains(&offered.id))
                    && !offered.nsfw
                    && self.installed_version(&offered.id).is_none()
            })
            .map(|offered| &offered.id)
            .collect();
        let mut added = Vec::new();
        self.install_together(base, index, &new, &mut added).await;
        let mut seen_now = Vec::new();
        for offered in &index.sources {
            // A source that could not be installed is not marked as seen, so the next sync tries again.
            if !new.contains(&&offered.id) || added.contains(&offered.id) {
                seen_now.push(&offered.id);
            }
        }
        changed.append(&mut added);
        for (id, origin) in self.store.origins().unwrap_or_default() {
            let dropped = !index.sources.iter().any(|offered| offered.id == id);
            if origin.as_deref() == Some(base) && dropped && self.remove_source(id.clone()).is_ok()
            {
                changed.push(id);
            }
        }
        self.keep_seen(base, &seen_now);
    }

    /// The source a document makes, and the text it is kept as. One pasted on its own has the themes it
    /// extends merged in and is kept that way, so it stands alone; one from a repository keeps what it was
    /// given, so it follows its theme's updates.
    fn prepared(&self, json: &str, pasted: bool) -> Result<(Source, String)> {
        let given: serde_json::Value = serde_json::from_str(json)
            .map_err(|error| failed(format!("the definition is not JSON: {error}")))?;
        if !pasted {
            let source = self
                .build(given)
                .map_err(|error| failed(format!("{error:#}")))?;
            return Ok((source, json.to_string()));
        }
        let merged = self
            .themes
            .read()
            .unwrap()
            .resolve_document(given)
            .map_err(|error| failed(format!("{error:#}")))?;
        let text =
            serde_json::to_string_pretty(&merged).map_err(|error| failed(error.to_string()))?;
        let source = self
            .build(merged)
            .map_err(|error| failed(format!("{error:#}")))?;
        Ok((source, text))
    }

    /// The source a document makes, checked as if it were about to be kept: a preview and an install refuse
    /// the same things, so the sheet never offers an install that would then fail.
    fn checked(&self, json: &str, pasted: bool) -> Result<(Source, String)> {
        let (source, text) = self.prepared(json, pasted)?;
        let info = source.info();
        if !plain_name(&info.id) {
            return Err(failed(format!(
                "{} is not an id a source may have",
                info.id
            )));
        }
        if let Some(have) = self.installed_version(&info.id)
            && have > info.version
        {
            return Err(failed(format!(
                "{} {have} is installed; this is the older {}",
                info.name, info.version
            )));
        }
        Ok((source, text))
    }

    /// Installs a source from its document, checking it first.
    fn install_document(&self, json: &str, pasted: bool) -> Result<SourceInfo> {
        let (source, text) = self.checked(json, pasted)?;
        let info = source.info();
        self.save("sources", &info.id, &text)?;
        self.sources
            .write()
            .unwrap()
            .insert(info.id.clone(), Arc::new(source));
        Ok(info.into())
    }
}

const PICKS_KEPT: &str = "akidev-picks";

/// A kept copy this young is as new as the site can serve (the edge keeps a file for five minutes), so no call goes out.
const PICKS_FRESH_MS: i64 = 5 * 60_000;

/// Where the sync of a list (see `mirror_list`) keeps the ids the list offered last time, by the list's address.
const LIST_SEEN: &str = "akidev-list-seen";

/// Akidev's own list: on its site, or on the GitHub repository it is published from (what older apps added).
fn is_akidev_list(base: &str) -> bool {
    base.starts_with(picks::AKIDEV_LIST)
        || base.starts_with("https://raw.githubusercontent.com/dishant0406/manga-sources/")
}

impl Engine {
    /// The address of Akidev's own source list, when it was added.
    fn akidev_list(&self) -> Option<String> {
        let repos = self.store.repos().ok()?;
        repos
            .into_iter()
            .map(|(base, ..)| base)
            .find(|base| base.starts_with(picks::AKIDEV_LIST))
    }
}

fn list_view(list: picks::PickList) -> PickListView {
    PickListView {
        id: list.id,
        title: list.title,
        picks: list
            .picks
            .into_iter()
            .map(|p| PickView {
                anilist: p.anilist,
                title: p.title,
                names: p.names,
                kind: p.kind,
                summary: p.summary,
                status: p.status,
                year: p.year,
                rating: p.rating,
                tags: p.tags,
                cover: p.cover,
                mentions: p.mentions,
                from: picks::from_line(&p.sources),
                sources: p
                    .sources
                    .into_iter()
                    .map(|s| PickSourceView {
                        kind: s.kind,
                        label: s.label,
                        url: s.url,
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn picks_view(picks: picks::Picks) -> PicksView {
    PicksView {
        generated_ms: picks.generated_ms().unwrap_or(0),
        lists: picks.lists.into_iter().map(list_view).collect(),
    }
}

fn genre_views(genres: picks::Genres) -> Vec<PickGenreView> {
    genres
        .genres
        .into_iter()
        .map(|g| PickGenreView {
            id: g.id,
            title: g.title,
            count: g.count,
        })
        .collect()
}

#[uniffi::export(async_runtime = "tokio")]
impl Engine {
    /// Opens (or creates) the library in `data_dir` and loads the themes and sources installed there.
    #[uniffi::constructor]
    pub fn new(data_dir: String) -> Result<Arc<Engine>> {
        let dir = PathBuf::from(data_dir);
        std::fs::create_dir_all(&dir)
            .map_err(|error| failed(format!("cannot use {}: {error}", dir.display())))?;
        let store = Store::open(&dir.join("manga.db"))?;
        store.fail_interrupted_downloads()?;
        downloads::clear_unfinished(&dir.join("downloads"));
        akidev_manga::voice::clear_unfinished(&dir.join("voices"));
        let engine = Engine {
            dir,
            store,
            themes: RwLock::default(),
            sources: RwLock::default(),
            download_turns: Default::default(),
            page_lists: Default::default(),
            page_turns: Default::default(),
            installing: Default::default(),
            keeper: RwLock::default(),
        };
        engine.reload();
        Ok(Arc::new(engine))
    }

    pub fn version(&self) -> String {
        APP_VERSION.to_string()
    }

    // --- sources -------------------------------------------------------------------------------

    pub fn sources(&self) -> Vec<SourceInfo> {
        self.sources
            .read()
            .unwrap()
            .values()
            .map(|source| source.info().into())
            .collect()
    }

    /// Installs a theme (a base definition for sites on the same CMS), kept across launches. Repositories
    /// install their themes themselves; this is for a definition written by hand.
    pub fn install_theme(&self, name: String, json: String) -> Result<()> {
        if !plain_name(&name) {
            return Err(failed(
                "a theme's name is lowercase letters, digits and dashes",
            ));
        }
        serde_json::from_str::<serde_json::Value>(&json)
            .map_err(|error| failed(format!("the theme is not JSON: {error}")))?;
        self.save("themes", &name, &json)?;
        self.reload();
        Ok(())
    }

    /// Installs a source from its definition, checking it first. A source with the same id is replaced
    /// if the new one's version is not lower. The themes it extends are merged into it and it is kept that
    /// way, so one pasted on its own works without the repository that has the theme.
    pub fn install_source(&self, json: String) -> Result<SourceInfo> {
        let info = self.install_document(&json, true)?;
        self.store.set_origin(&info.id, None, info.version)?;
        Ok(info)
    }

    /// What a definition would install, without installing it: the "install this source?" sheet. Checks the
    /// whole definition, so a broken one says what is wrong before anything is kept.
    pub fn preview_source(&self, json: String) -> Result<SourceInfo> {
        Ok(self.checked(&json, true)?.0.info().into())
    }

    /// The repository an installed source came from, if any. Pasting over one of these replaces it with a
    /// standalone copy that no longer updates, which the sheet warns about first.
    pub fn installed_origin(&self, id: String) -> Option<String> {
        self.store
            .origin(&id)
            .ok()
            .flatten()
            .and_then(|(origin, _)| origin)
    }

    pub fn remove_source(&self, id: String) -> Result<()> {
        if !plain_name(&id) {
            return Err(failed("that is not a source"));
        }
        if let Some(keeper) = self.keeper.read().unwrap().as_ref() {
            keeper.save(id.clone(), None);
        }
        self.sources.write().unwrap().remove(&id);
        let _ = std::fs::remove_file(self.dir.join("sources").join(format!("{id}.json")));
        self.store.forget_source(&id)?;
        Ok(())
    }

    /// The choices a source offers (language, content) and what is chosen.
    pub fn source_settings(&self, source: String) -> Result<Vec<SettingInfo>> {
        Ok(self
            .source(&source)?
            .settings()
            .into_iter()
            .map(|setting| SettingInfo {
                id: setting.id,
                name: setting.name,
                options: setting
                    .options
                    .into_iter()
                    .map(|(value, name)| SettingOption { value, name })
                    .collect(),
                value: setting.value,
            })
            .collect())
    }

    // --- signing in ----------------------------------------------------------------------------

    /// Says where sessions are kept. The sources already loaded get theirs back from it.
    pub fn set_session_keeper(&self, keeper: Arc<dyn SessionKeeper>) {
        *self.keeper.write().unwrap() = Some(keeper);
        for source in self.sources.read().unwrap().values() {
            self.keep_session(source);
        }
    }

    /// What the sign-in screen needs for a source: its host and the fields to type, in order.
    pub fn sign_in_form(&self, source: String) -> Result<SignInForm> {
        let source = self.source(&source)?;
        let def = source.def();
        let host = source.host();
        let fields = def.auth.as_ref().map_or_else(Vec::new, |auth| {
            auth.fields
                .iter()
                .map(|field| SignInField {
                    id: field.id.clone(),
                    name: field.name.clone(),
                    secret: field.secret,
                })
                .collect()
        });
        Ok(SignInForm { host, fields })
    }

    /// Signs in. Gives the name the site calls the person, when it says. The password goes to the site and
    /// nowhere else.
    pub async fn sign_in(
        &self,
        source: String,
        fields: std::collections::HashMap<String, String>,
    ) -> Result<Option<String>> {
        let fields: BTreeMap<String, String> = fields.into_iter().collect();
        Ok(self.source(&source)?.sign_in(&fields).await?)
    }

    /// Tells the site, when it can be told, and forgets the session.
    pub async fn sign_out(&self, source: String) -> Result<()> {
        self.source(&source)?.sign_out().await;
        Ok(())
    }

    /// The name the site calls the signed-in person, when it said and someone is signed in.
    pub fn signed_in_as(&self, source: String) -> Result<Option<String>> {
        Ok(self.source(&source)?.session().get("user").cloned())
    }

    pub fn set_setting(&self, source: String, id: String, value: String) -> Result<()> {
        self.source(&source)?.choose(&id, &value)?;
        self.store.set_setting(&source, &id, &value)?;
        Ok(())
    }

    // --- repositories --------------------------------------------------------------------------

    /// Adds a repository by its address (a GitHub link, an https folder with an index.json, or any https address that returns the index), and
    /// returns what it offers. Nothing is installed.
    pub async fn add_repo(&self, link: String) -> Result<RepoView> {
        let (base, fetched) = repo::open(&link).await?;
        self.store.add_repo(
            &base,
            &fetched.index.name,
            fetched.index.key.as_deref(),
            fetched.signed,
            now_ms(),
        )?;
        // What a list offers now is for the person to choose from; what it gains after this, the sync installs.
        if !is_akidev_list(&base) && self.seen_in(&base).is_none() {
            let ids: Vec<&String> = fetched.index.sources.iter().map(|s| &s.id).collect();
            self.keep_seen(&base, &ids);
        }
        Ok(self.view(&base, &fetched.index.name, fetched.signed, &fetched.index))
    }

    /// What a repository offers, without keeping it: the "add this repository?" sheet.
    pub async fn preview_repo(&self, link: String) -> Result<RepoView> {
        let (base, fetched) = repo::open(&link).await?;
        Ok(self.view(&base, &fetched.index.name, fetched.signed, &fetched.index))
    }

    /// The text of a source definition at an address, for the "add a source" sheet. Nothing is kept.
    pub async fn fetch_source_document(&self, link: String) -> Result<String> {
        Ok(repo::fetch_document(&link).await?)
    }

    // --- picks: what people talk about -----------------------------------------------------------

    /// Whether Akidev's own source list is added. Only then the apps show the picks.
    pub fn picks_enabled(&self) -> bool {
        self.akidev_list().is_some()
    }

    /// The copy of the lists that is kept on this device, of any age, with no network call. `None`: Akidev's list is not added,
    /// or nothing was kept yet. A screen shows this at once and then calls `picks_refresh`.
    pub fn picks_kept(&self) -> Result<Option<PicksView>> {
        if self.akidev_list().is_none() {
            return Ok(None);
        }
        Ok(self
            .store
            .listing(PICKS_KEPT, "v1")?
            .and_then(|text| picks::parse_kept(&text).ok())
            .map(picks_view))
    }

    /// Asks the network for the lists and keeps what comes. It makes no call when the kept copy is under five minutes old,
    /// unless `force`. An error means the check failed: a screen that has a kept copy ignores it. `None`: Akidev's list is not added.
    pub async fn picks_refresh(&self, force: bool) -> Result<Option<PicksView>> {
        let Some(base) = self.akidev_list() else {
            return Ok(None);
        };
        let now = now_ms();
        if !force
            && let Some(text) = self
                .store
                .listing_since(PICKS_KEPT, "v1", now - PICKS_FRESH_MS)?
            && let Ok(picks) = picks::parse_kept(&text)
        {
            return Ok(Some(picks_view(picks)));
        }
        let (text, picks) = picks::fetch(&base).await?;
        self.store.keep_listing(PICKS_KEPT, "v1", &text, now)?;
        Ok(Some(picks_view(picks)))
    }

    /// The genres that have a list, from the copy kept on this device (any age, no network call). Empty: none kept yet.
    pub fn pick_genres_kept(&self) -> Result<Vec<PickGenreView>> {
        if self.akidev_list().is_none() {
            return Ok(Vec::new());
        }
        Ok(self
            .store
            .listing(PICKS_KEPT, "genres")?
            .and_then(|text| picks::parse_genres_kept(&text).ok())
            .map(genre_views)
            .unwrap_or_default())
    }

    /// Asks the network for the genre index and keeps it (not within five minutes of the last good check, unless `force`).
    pub async fn pick_genres_refresh(&self, force: bool) -> Result<Vec<PickGenreView>> {
        let Some(base) = self.akidev_list() else {
            return Ok(Vec::new());
        };
        let now = now_ms();
        if !force
            && let Some(text) =
                self.store
                    .listing_since(PICKS_KEPT, "genres", now - PICKS_FRESH_MS)?
            && let Ok(genres) = picks::parse_genres_kept(&text)
        {
            return Ok(genre_views(genres));
        }
        let (text, genres) = picks::fetch_genres(&base).await?;
        self.store.keep_listing(PICKS_KEPT, "genres", &text, now)?;
        Ok(genre_views(genres))
    }

    /// The list of one genre from the copy kept on this device (any age, no network call). `None`: none kept yet, or the id is not a genre.
    pub fn pick_genre_kept(&self, id: String) -> Result<Option<PickListView>> {
        if self.akidev_list().is_none() || !picks::genre_id_ok(&id) {
            return Ok(None);
        }
        Ok(self
            .store
            .listing(PICKS_KEPT, &format!("genre-{id}"))?
            .and_then(|text| picks::parse_genre_kept(&text, &id).ok())
            .map(list_view))
    }

    /// Asks the network for the list of one genre and keeps it (not within five minutes of the last good check, unless `force`).
    /// The file must be the genre that was asked for, or it is refused.
    pub async fn pick_genre_refresh(
        &self,
        id: String,
        force: bool,
    ) -> Result<Option<PickListView>> {
        let Some(base) = self.akidev_list() else {
            return Ok(None);
        };
        let kind = format!("genre-{id}");
        let now = now_ms();
        if !force
            && picks::genre_id_ok(&id)
            && let Some(text) = self
                .store
                .listing_since(PICKS_KEPT, &kind, now - PICKS_FRESH_MS)?
            && let Ok(list) = picks::parse_genre_kept(&text, &id)
        {
            return Ok(Some(list_view(list)));
        }
        let (text, list) = picks::fetch_genre(&base, &id).await?;
        self.store.keep_listing(PICKS_KEPT, &kind, &text, now)?;
        Ok(Some(list_view(list)))
    }

    /// Whether a title a source gave is the title of a pick (or one of its other names), and how sure. `None`: not a match.
    pub fn pick_match(&self, wanted: Vec<String>, found: String) -> Option<PickMatchView> {
        picks::classify(&wanted, &found).map(|m| PickMatchView {
            title: m.title,
            exact: m.exact,
            labels: m.labels,
        })
    }

    pub fn repos(&self) -> Result<Vec<RepoInfo>> {
        Ok(self
            .store
            .repos()?
            .into_iter()
            .map(|(base, name, signed)| RepoInfo { base, name, signed })
            .collect())
    }

    /// Removes a repository. Sources installed from it stay, but no longer update.
    pub fn remove_repo(&self, base: String) -> Result<()> {
        if base.starts_with(picks::AKIDEV_LIST) {
            self.store.forget_source(PICKS_KEPT)?;
        }
        self.store.forget_listing(LIST_SEEN, &base)?;
        Ok(self.store.remove_repo(&base)?)
    }

    /// What a repository offers now, and which of it is installed.
    pub async fn repo_sources(&self, base: String) -> Result<RepoView> {
        let fetched = repo::fetch_index(&base).await?;
        self.store.add_repo(
            &base,
            &fetched.index.name,
            fetched.index.key.as_deref(),
            fetched.signed,
            now_ms(),
        )?;
        Ok(self.view(&base, &fetched.index.name, fetched.signed, &fetched.index))
    }

    /// Installs (or updates) one source from a repository, with the themes it extends. Every file is
    /// checked against the hash the index gives.
    pub async fn install_from_repo(&self, base: String, source: String) -> Result<SourceInfo> {
        let fetched = repo::fetch_index(&base).await?;
        self.store.add_repo(
            &base,
            &fetched.index.name,
            fetched.index.key.as_deref(),
            fetched.signed,
            now_ms(),
        )?;
        Ok(self.install_one(&base, &fetched.index, &source).await?)
    }

    /// Makes the installed sources follow the lists they came from: what a list changed is updated, what it gained is
    /// installed (never an adult source) and what it dropped is removed. Returns the ids that changed. A list that cannot be
    /// reached, or does not verify, is skipped and changes nothing. It is a failure only when that is so for every list, so
    /// the app knows that nothing was checked and can ask again soon.
    pub async fn update_sources(&self) -> Result<Vec<String>> {
        let mut updated = Vec::new();
        // Every list is asked for at the same time; what each one changes is then done one list after another.
        let repos = self.store.repos()?;
        let answers =
            futures::future::join_all(repos.iter().map(|(base, _, _)| repo::fetch_index(base)))
                .await;
        let mut checked = false;
        let mut problem = None;
        for ((base, _, _), fetched) in repos.iter().zip(answers) {
            // A list that is now signed with another key may have changed hands: it is refused here too, not only on its page.
            let fetched = fetched.and_then(|fetched| {
                self.store.add_repo(
                    base,
                    &fetched.index.name,
                    fetched.index.key.as_deref(),
                    fetched.signed,
                    now_ms(),
                )?;
                Ok(fetched)
            });
            let index = match fetched {
                Ok(fetched) => fetched.index,
                Err(error) => {
                    problem = Some(error);
                    continue;
                }
            };
            checked = true;
            self.adopt(base, &index);
            self.mirror_list(base, &index, is_akidev_list(base), &mut updated)
                .await;
            let mut newer = Vec::new();
            for offered in &index.sources {
                let Some((Some(origin), version)) = self.store.origin(&offered.id)? else {
                    continue;
                };
                // The same version with another content is a change its author forgot to number.
                let differs = version < offered.version
                    || (version == offered.version && !self.is_as_offered(offered));
                if origin == *base && differs {
                    newer.push(&offered.id);
                }
            }
            self.install_together(base, &index, &newer, &mut updated)
                .await;
            self.update_themes(base, &index, &mut updated).await;
        }
        match problem {
            Some(error) if !checked => Err(error.into()),
            _ => Ok(updated),
        }
    }

    /// After the person has a clearance cookie for a site (pasted in, say), or a login: cookies a
    /// source sends. Nothing in the app gets them from a browser.
    pub fn set_cookies(&self, source: String, cookies: Vec<Cookie>) -> Result<()> {
        self.source(&source)?.fetcher().set_cookies(
            cookies
                .into_iter()
                .map(|cookie| (cookie.name, cookie.value)),
        );
        Ok(())
    }

    // --- asking a source -----------------------------------------------------------------------

    pub async fn popular(&self, source: String, page: u32) -> Result<CardPage> {
        let found = self.source(&source)?.popular(page).await?;
        self.keep_first_page(&source, "popular", page, &found);
        Ok(found.into())
    }

    pub async fn latest(&self, source: String, page: u32) -> Result<CardPage> {
        let found = self.source(&source)?.latest(page).await?;
        self.keep_first_page(&source, "latest", page, &found);
        Ok(found.into())
    }

    /// What `popular` or `latest` gave last time for page one, with no network: shown at once while the fresh page loads.
    pub fn remembered_listing(&self, source: String, latest: bool) -> Option<CardPage> {
        let body = self
            .store
            .listing(&source, if latest { "latest" } else { "popular" })
            .ok()??;
        serde_json::from_str::<m::Page<m::Card>>(&body)
            .ok()
            .map(CardPage::from)
    }

    /// Like `remembered_listing`, but only when it was kept in the last ten minutes: the app shows it and does not ask the site again.
    pub fn fresh_listing(&self, source: String, latest: bool) -> Option<CardPage> {
        let body = self
            .store
            .listing_since(
                &source,
                if latest { "latest" } else { "popular" },
                now_ms() - 10 * 60 * 1000,
            )
            .ok()??;
        serde_json::from_str::<m::Page<m::Card>>(&body)
            .ok()
            .map(CardPage::from)
    }

    /// The ways a source lets a search be narrowed.
    pub fn source_filters(&self, source: String) -> Result<Vec<FilterInfo>> {
        Ok(self
            .source(&source)?
            .filters()
            .iter()
            .map(|filter| FilterInfo {
                id: filter.id.clone(),
                name: filter.name.clone(),
                kind: match filter.kind {
                    akidev_manga::def::FilterKind::Select => FilterKind::Select,
                    akidev_manga::def::FilterKind::Text => FilterKind::Text,
                },
                options: filter
                    .options
                    .iter()
                    .map(|option| SettingOption {
                        value: option.value.clone(),
                        name: option.name.clone(),
                    })
                    .collect(),
                default: filter.default.clone().unwrap_or_default(),
            })
            .collect())
    }

    /// A search; `choices` are the filters the person set (the rest take their defaults).
    pub async fn search(
        &self,
        source: String,
        term: String,
        page: u32,
        choices: Vec<Choice>,
    ) -> Result<CardPage> {
        let chosen = choices
            .into_iter()
            .map(|choice| (choice.id, choice.value))
            .collect();
        Ok(self
            .source(&source)?
            .search(&term, page, &chosen)
            .await?
            .into())
    }

    /// The series' page. Also remembers it, so it can be saved to the library.
    pub async fn details(&self, source: String, id: String) -> Result<Detail> {
        if source == DEVICE {
            return Err(failed("a comic on the device has no page to fetch"));
        }
        let detail = self.source(&source)?.details(&id).await?;
        self.store.keep_detail(&source, &id, &detail, now_ms())?;
        self.store.upsert_series(
            &source,
            &id,
            &detail.title,
            detail.cover.as_deref(),
            detail.description.as_deref(),
            detail.status,
        )?;
        Ok(detail.into())
    }

    /// Asks the site for the chapters, keeps them, and returns them with how far each was read.
    pub async fn chapters(&self, source: String, id: String) -> Result<ChapterList> {
        if source == DEVICE {
            return Ok(ChapterList {
                entries: self.entries(&source, &id)?,
                new_ids: Vec::new(),
            });
        }
        let fetched = self.source(&source)?.chapters(&id).await?;
        let synced = self.store.sync_chapters(&source, &id, &fetched)?;
        self.store.set_checked(&source, &id, now_ms())?;
        Ok(ChapterList {
            entries: self.entries(&source, &id)?,
            new_ids: synced.new,
        })
    }

    /// What the site last said about a series, to show before asking it again.
    pub fn cached_details(&self, source: String, id: String) -> Result<Option<Detail>> {
        Ok(self.store.detail(&source, &id)?.map(Detail::from))
    }

    pub async fn pages(&self, source: String, series: String, chapter: String) -> Result<PageList> {
        // A chapter on the device (imported, or downloaded in full) is read from its files.
        if source == DEVICE && plain_name(&series) {
            let kept = downloads::pages(&self.dir.join("local").join(&series));
            if !kept.is_empty() {
                return Ok(PageList {
                    images: kept.iter().map(|page| file_url(page)).collect(),
                    reading: Reading::Unknown,
                    headers: Vec::new(),
                });
            }
        } else if source != DEVICE && self.store.is_downloaded(&source, &series, &chapter)? {
            let folder = downloads::folder(&self.dir.join("downloads"), &source, &series, &chapter);
            let kept = downloads::pages(&folder);
            if !kept.is_empty() {
                let reading = match std::fs::read_to_string(folder.join("reading.txt"))
                    .unwrap_or_default()
                    .trim()
                {
                    "long_strip" => Reading::LongStrip,
                    "paged" => Reading::Paged,
                    "paged_rtl" => Reading::PagedRtl,
                    _ => Reading::Unknown,
                };
                return Ok(PageList {
                    images: kept.iter().map(|page| file_url(page)).collect(),
                    reading,
                    headers: Vec::new(),
                });
            }
        }
        let site = self.source(&source)?;
        let key = format!("{source}/{series}/{chapter}");
        let turn = self
            .page_turns
            .lock()
            .unwrap()
            .entry(key.clone())
            .or_default()
            .clone();
        let result = {
            let _held = turn.lock().await;
            // Asked while another ask for it was running: that one has put its answer here by now.
            let cached = self.page_lists.lock().unwrap().get(&key, Instant::now());
            match cached {
                Some(list) => Ok(list),
                None => {
                    let fetched = site.pages(&series, &chapter).await;
                    fetched.map(PageList::from).inspect(|list| {
                        self.page_lists.lock().unwrap().put(
                            key.clone(),
                            Instant::now(),
                            list.clone(),
                        );
                    })
                }
            }
        };
        // The map's own handle and this one: nobody else is waiting, so the turn can go.
        let mut turns = self.page_turns.lock().unwrap();
        if turns
            .get(&key)
            .is_some_and(|held| Arc::strong_count(held) <= 2)
        {
            turns.remove(&key);
        }
        Ok(result?)
    }

    // --- the library ---------------------------------------------------------------------------

    /// The chapters last fetched, with progress; no network.
    pub fn cached_chapters(&self, source: String, series: String) -> Result<Vec<ChapterEntry>> {
        self.entries(&source, &series)
    }

    pub async fn set_in_library(&self, source: String, id: String, saved: bool) -> Result<()> {
        if !saved {
            return Ok(self.store.remove_from_library(&source, &id)?);
        }
        if self.store.add_to_library(&source, &id, now_ms()).is_err() {
            self.details(source.clone(), id.clone()).await?;
            self.store.add_to_library(&source, &id, now_ms())?;
        }
        Ok(())
    }

    pub fn in_library(&self, source: String, id: String) -> Result<bool> {
        Ok(self.store.in_library(&source, &id)?)
    }

    pub fn library(&self) -> Result<Vec<LibraryEntry>> {
        Ok(self
            .store
            .library()?
            .into_iter()
            .map(|item| LibraryEntry {
                source: item.source,
                id: item.id,
                title: item.title,
                cover: self.shown_cover(item.cover),
                unread: item.unread,
                total: item.total,
                last_read_ms: item.last_read_ms,
                saved_ms: item.saved_ms,
                categories: item.categories,
                checked_ms: item.checked_ms,
                completed: item.completed,
            })
            .collect())
    }

    /// Every saved series with its newest chapter, in one read: the Updates screen.
    pub fn updates(&self) -> Result<Vec<UpdateEntry>> {
        Ok(self
            .store
            .updates()?
            .into_iter()
            .map(|item| UpdateEntry {
                source: item.source,
                id: item.id,
                title: item.title,
                cover: self.shown_cover(item.cover),
                unread: item.unread,
                latest_number: item.latest_number,
                latest_title: item.latest_title,
                latest_date_ms: item.latest_date_ms,
            })
            .collect())
    }

    /// When a series' chapters were last asked of its site, to skip asking again at once.
    pub fn chapters_checked_ms(&self, source: String, series: String) -> Result<Option<i64>> {
        Ok(self.store.checked(&source, &series)?)
    }

    /// Notes an attempt to ask a site for a series' chapters that failed, so the next refresh waits instead of asking again at once.
    pub fn note_failed_check(&self, source: String, series: String) -> Result<()> {
        Ok(self.store.set_checked(&source, &series, now_ms())?)
    }

    pub fn set_progress(
        &self,
        source: String,
        series: String,
        chapter: String,
        page: u32,
        offset: f64,
        finished: bool,
    ) -> Result<()> {
        Ok(self.store.set_progress(
            &source,
            &series,
            &chapter,
            Progress {
                page,
                offset,
                finished,
            },
            now_ms(),
        )?)
    }

    // --- covers --------------------------------------------------------------------------------

    /// Makes a picture (a small JPEG) the series' cover, in place of the one the source gives, until it is cleared.
    pub fn set_custom_cover(&self, source: String, series: String, jpeg: Vec<u8>) -> Result<()> {
        let name = self.keep_cover(&jpeg)?;
        match self.store.set_custom_cover(&source, &series, Some(&name)) {
            Ok(old) => {
                if let Some(old) = old.filter(|old| *old != name) {
                    let _ = std::fs::remove_file(self.cover_file(&old));
                }
                Ok(())
            }
            Err(error) => {
                let _ = std::fs::remove_file(self.cover_file(&name));
                Err(error.into())
            }
        }
    }

    /// Goes back to the cover the source gives.
    pub fn clear_custom_cover(&self, source: String, series: String) -> Result<()> {
        if let Some(old) = self.store.set_custom_cover(&source, &series, None)? {
            let _ = std::fs::remove_file(self.cover_file(&old));
        }
        Ok(())
    }

    /// The address of the cover the person chose for a series, if they did.
    pub fn custom_cover(&self, source: String, series: String) -> Result<Option<String>> {
        Ok(self.shown_cover(self.store.custom_cover(&source, &series)?))
    }

    /// Marks a page; marking it again moves the mark within the page.
    pub fn add_bookmark(
        &self,
        source: String,
        series: String,
        chapter: String,
        page: u32,
        offset: f64,
    ) -> Result<()> {
        Ok(self
            .store
            .add_bookmark(&source, &series, &chapter, page, offset, now_ms())?)
    }

    pub fn remove_bookmark(
        &self,
        source: String,
        series: String,
        chapter: String,
        page: u32,
    ) -> Result<()> {
        Ok(self
            .store
            .remove_bookmark(&source, &series, &chapter, page)?)
    }

    /// The pages marked in a series, newest first.
    pub fn bookmarks(&self, source: String, series: String) -> Result<Vec<Bookmark>> {
        Ok(self
            .store
            .bookmarks(&source, &series)?
            .into_iter()
            .map(|row| Bookmark {
                chapter: row.chapter,
                page: row.page,
                offset: row.offset,
                created_ms: row.created_at,
                chapter_number: row.chapter_number,
                chapter_title: row.chapter_title,
            })
            .collect())
    }

    pub fn mark(
        &self,
        source: String,
        series: String,
        chapters: Vec<String>,
        read: bool,
    ) -> Result<()> {
        let ids: Vec<&str> = chapters.iter().map(String::as_str).collect();
        Ok(self.store.mark(&source, &series, &ids, read, now_ms())?)
    }

    /// Takes a series out of the history (and forgets which of its chapters were read).
    pub fn forget_history(&self, source: String, series: String) -> Result<()> {
        Ok(self.store.forget_history(&source, &series)?)
    }

    pub fn resume(&self, source: String, series: String) -> Result<Option<Resume>> {
        Ok(self.store.resume(&source, &series)?.map(|resume| Resume {
            chapter: resume.chapter,
            page: resume.page,
            offset: resume.offset,
        }))
    }

    // --- categories ----------------------------------------------------------------------------

    pub fn categories(&self) -> Result<Vec<CategoryInfo>> {
        Ok(self
            .store
            .categories()?
            .into_iter()
            .map(|category| CategoryInfo {
                id: category.id,
                name: category.name,
                count: category.count,
                books: category.books,
            })
            .collect())
    }

    pub fn add_category(&self, name: String) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            return Err(failed("a category needs a name"));
        }
        Ok(self.store.add_category(name)?)
    }

    pub fn rename_category(&self, id: i64, name: String) -> Result<()> {
        Ok(self.store.rename_category(id, name.trim())?)
    }

    /// Puts the categories in the order given (see `Store::reorder_categories`).
    pub fn reorder_categories(&self, ids: Vec<i64>) -> Result<()> {
        Ok(self.store.reorder_categories(&ids)?)
    }

    pub fn delete_category(&self, id: i64) -> Result<()> {
        Ok(self.store.delete_category(id)?)
    }

    pub fn set_category(
        &self,
        source: String,
        series: String,
        category: i64,
        member: bool,
    ) -> Result<()> {
        Ok(self
            .store
            .put_in_category(&source, &series, category, member)?)
    }

    // --- moving and removing -------------------------------------------------------------------

    /// Moves a series' library entry, categories and read chapters to the same series on another source.
    /// The other series must have been opened once (so its chapters are known). Returns the chapters carried over.
    pub fn migrate(
        &self,
        source: String,
        series: String,
        to_source: String,
        to_series: String,
    ) -> Result<u32> {
        Ok(self
            .store
            .migrate(&source, &series, &to_source, &to_series, now_ms())?)
    }

    /// Forgets a series entirely: library entry, read state and the downloads it had.
    pub fn forget_series(&self, source: String, series: String) -> Result<()> {
        for row in self
            .store
            .downloads()?
            .into_iter()
            .filter(|row| row.source == source && row.series == series)
        {
            let _ = std::fs::remove_dir_all(downloads::folder(
                &self.dir.join("downloads"),
                &row.source,
                &row.series,
                &row.chapter,
            ));
        }
        if let Some(name) = self.store.custom_cover(&source, &series)? {
            let _ = std::fs::remove_file(self.cover_file(&name));
        }
        if source == DEVICE && plain_name(&series) {
            let _ = std::fs::remove_dir_all(self.dir.join("local").join(&series));
        }
        Ok(self.store.delete_series(&source, &series)?)
    }

    // --- backup --------------------------------------------------------------------------------

    /// Everything that is the person's, as one text: library, read state, categories, the repositories and
    /// the sources installed (by repository where there is one, whole where there is not), and source settings.
    pub fn backup(&self) -> Result<String> {
        let mut sources = Vec::new();
        for (id, repo) in self.store.origins()? {
            let document = match &repo {
                None => {
                    std::fs::read_to_string(self.dir.join("sources").join(format!("{id}.json")))
                        .ok()
                        .and_then(|text| serde_json::from_str(&text).ok())
                }
                Some(_) => None,
            };
            sources.push(BackupSource {
                settings: self.store.settings(&id)?,
                id,
                repo,
                document,
            });
        }
        let library = self.store.export()?;
        let mut covers = BTreeMap::new();
        for name in library
            .series
            .iter()
            .filter_map(|series| series.custom_cover.as_deref())
        {
            if let Ok(bytes) = std::fs::read(self.cover_file(name)) {
                covers.insert(name.to_string(), BASE64.encode(bytes));
            }
        }
        let backup = Backup {
            version: 1,
            library,
            covers,
            repos: self
                .store
                .repos()?
                .into_iter()
                .map(|(base, _, _)| base)
                .collect(),
            sources,
        };
        serde_json::to_string(&backup).map_err(|error| failed(error.to_string()))
    }

    /// Puts a backup back: the library at once, then the repositories and sources as far as they can be
    /// reached. What could not come back is reported, not hidden.
    pub async fn restore(&self, text: String) -> Result<RestoreReport> {
        let backup: Backup = serde_json::from_str(&text)
            .map_err(|error| failed(format!("that is not a backup: {error}")))?;
        if backup.version != 1 {
            return Err(failed(format!(
                "this backup is version {}; this app reads version 1",
                backup.version
            )));
        }
        let library = backup.library;
        self.store.import(&library)?;
        // Then the pictures the library now names: one for a series that already had a cover of its own is not wanted, and
        // one that cannot be read or written leaves that series with the source's cover.
        for series in &library.series {
            let Some(name) = series.custom_cover.as_deref() else {
                continue;
            };
            if self
                .store
                .custom_cover(&series.source, &series.id)?
                .as_deref()
                != Some(name)
            {
                continue;
            }
            let bytes = custom_name_is_sound(name)
                .then(|| backup.covers.get(name))
                .flatten()
                .and_then(|text| BASE64.decode(text).ok())
                .filter(|bytes| bytes.len() <= MAX_COVER && bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
            let written = bytes.is_some_and(|bytes| {
                std::fs::create_dir_all(self.dir.join("covers")).is_ok()
                    && std::fs::write(self.cover_file(name), bytes).is_ok()
            });
            if !written {
                self.store
                    .set_custom_cover(&series.source, &series.id, None)?;
            }
        }
        for base in &backup.repos {
            let _ = self.add_repo(base.clone()).await;
        }
        let mut report = RestoreReport {
            series: library.series.len() as u32,
            sources_installed: Vec::new(),
            sources_missing: Vec::new(),
        };
        for source in &backup.sources {
            let installed = self.installed_version(&source.id).is_some();
            let outcome = match (&source.document, &source.repo) {
                _ if installed => Ok(()),
                (Some(document), _) => self
                    .install_document(&document.to_string(), false)
                    .map(|info| self.store.set_origin(&info.id, None, info.version))
                    .map(|_| ()),
                (None, Some(base)) => match repo::fetch_index(base).await {
                    Ok(fetched) => self
                        .install_one(base, &fetched.index, &source.id)
                        .await
                        .map(|_| ())
                        .map_err(MangaError::from),
                    Err(error) => Err(error.into()),
                },
                (None, None) => Err(failed("no way to get it back")),
            };
            match outcome {
                Ok(()) => {
                    for (key, value) in &source.settings {
                        let _ = self.set_setting(source.id.clone(), key.clone(), value.clone());
                    }
                    report.sources_installed.push(source.id.clone());
                }
                Err(_) => report.sources_missing.push(source.id.clone()),
            }
        }
        Ok(report)
    }

    // --- comics on the device ------------------------------------------------------------------

    /// Adds a comic archive (CBZ) from the device as a series of the `device` source and saves it to the library.
    /// Returns the series id.
    pub fn import_file(&self, path: String) -> Result<String> {
        let imported = local::import(std::path::Path::new(&path), &self.dir.join("local"))?;
        self.store.upsert_series(
            DEVICE,
            &imported.id,
            &imported.title,
            imported.pages.first().map(|page| file_url(page)).as_deref(),
            None,
            m::Status::Unknown,
        )?;
        let chapter = m::Chapter {
            id: "1".into(),
            number: Some(1.0),
            title: Some(imported.title.clone()),
            date_ms: None,
            scanlator: None,
            locked: false,
        };
        self.store.sync_chapters(DEVICE, &imported.id, &[chapter])?;
        self.store.add_to_library(DEVICE, &imported.id, now_ms())?;
        Ok(imported.id)
    }

    // --- downloads -----------------------------------------------------------------------------

    /// Keeps a chapter on the device. Returns when it is done; a failed one is recorded as such. A second ask for a chapter
    /// on its way waits for the first, and fetches it only if that one did not manage to.
    pub async fn download_chapter(
        &self,
        source: String,
        series: String,
        chapter: String,
    ) -> Result<()> {
        let turn = {
            let mut turns = self.download_turns.lock().unwrap();
            turns.retain(|_, turn| turn.strong_count() > 0);
            let key = format!("{source}/{series}/{chapter}");
            let running = turns.get(&key).and_then(Weak::upgrade);
            running.unwrap_or_else(|| {
                let turn = Arc::default();
                turns.insert(key, Arc::downgrade(&turn));
                turn
            })
        };
        let _held = match turn.try_lock() {
            Ok(held) => held,
            Err(_) => {
                let held = turn.lock().await;
                if self.store.is_downloaded(&source, &series, &chapter)? {
                    return Ok(());
                }
                held
            }
        };
        self.download_one(&source, &series, &chapter).await
    }

    pub fn downloads(&self) -> Result<Vec<DownloadInfo>> {
        Ok(self
            .store
            .downloads()?
            .into_iter()
            .map(|row| DownloadInfo {
                source: row.source,
                series: row.series,
                chapter: row.chapter,
                state: row.state,
                pages: row.pages,
                bytes: row.bytes,
            })
            .collect())
    }

    pub fn delete_download(&self, source: String, series: String, chapter: String) -> Result<()> {
        let _ = std::fs::remove_dir_all(downloads::folder(
            &self.dir.join("downloads"),
            &source,
            &series,
            &chapter,
        ));
        Ok(self.store.delete_download(&source, &series, &chapter)?)
    }
}

impl Engine {
    /// Writes a chosen picture (a small JPEG) to the covers folder under a name of its own and gives the name.
    fn keep_cover(&self, jpeg: &[u8]) -> Result<String> {
        if jpeg.len() > MAX_COVER || !jpeg.starts_with(&[0xFF, 0xD8, 0xFF]) {
            return Err(failed("that is not a picture the app can use as a cover"));
        }
        std::fs::create_dir_all(self.dir.join("covers"))
            .map_err(|error| failed(error.to_string()))?;
        // The time in milliseconds, or the next number free: two covers set in one millisecond must not share a file.
        let mut number = now_ms();
        while self.cover_file(&format!("{CUSTOM}{number}.jpg")).exists() {
            number += 1;
        }
        let name = format!("{CUSTOM}{number}.jpg");
        std::fs::write(self.cover_file(&name), jpeg).map_err(|error| failed(error.to_string()))?;
        Ok(name)
    }

    fn cover_file(&self, name: &str) -> PathBuf {
        self.dir
            .join("covers")
            .join(name.trim_start_matches(CUSTOM))
    }

    /// What a listing's `cover` means on screen: an address, or the name of a chosen picture, which becomes a file address
    /// (nothing, if the picture is gone).
    fn shown_cover(&self, cover: Option<String>) -> Option<String> {
        let cover = cover?;
        if !custom_name_is_sound(&cover) {
            return Some(cover);
        }
        // A picture that is gone (a restore that lacked it, iOS clearing storage) is no cover, not a broken one.
        let file = self.cover_file(&cover);
        file.exists().then(|| file_url(&file))
    }

    async fn download_one(&self, source: &str, series: &str, chapter: &str) -> Result<()> {
        let (source, series, chapter) =
            (source.to_string(), series.to_string(), chapter.to_string());
        let mut row = akidev_manga::store::DownloadRow {
            source: source.clone(),
            series: series.clone(),
            chapter: chapter.clone(),
            state: "active".into(),
            pages: 0,
            bytes: 0,
        };
        self.store.set_download(&row)?;
        let outcome = async {
            let site = self.source(&source)?;
            let list = site.pages(&series, &chapter).await?;
            let folder = downloads::folder(&self.dir.join("downloads"), &source, &series, &chapter);
            let client = downloads::client(&site.fetcher().user_agent())?;
            let headers: Vec<(String, String)> = list.headers.into_iter().collect();
            let bytes = downloads::fetch(&client, &list.images, &headers, &folder, |done| {
                row.pages = done;
                let _ = self.store.set_download(&row);
            })
            .await?;
            let reading = match list.reading {
                m::Reading::LongStrip => "long_strip",
                m::Reading::Paged => "paged",
                m::Reading::PagedRtl => "paged_rtl",
                m::Reading::Unknown => "unknown",
            };
            std::fs::write(folder.join("reading.txt"), reading)?;
            anyhow::Ok(bytes)
        }
        .await;
        match outcome {
            Ok(bytes) => {
                row.state = "done".into();
                row.bytes = bytes;
                self.store.set_download(&row)?;
                Ok(())
            }
            Err(error) => {
                row.state = "failed".into();
                self.store.set_download(&row)?;
                Err(error.into())
            }
        }
    }
}

#[uniffi::export]
impl Engine {
    pub fn history(&self, limit: u32) -> Result<Vec<HistoryEntry>> {
        Ok(self
            .store
            .history(limit)?
            .into_iter()
            .map(|item| HistoryEntry {
                source: item.source,
                series: item.series,
                title: item.title,
                cover: self.shown_cover(item.cover),
                chapter: item.chapter,
                chapter_number: item.chapter_number,
                chapter_title: item.chapter_title,
                at_ms: item.at_ms,
                finished: item.finished,
            })
            .collect())
    }
}

impl Engine {
    fn entries(&self, source: &str, series: &str) -> Result<Vec<ChapterEntry>> {
        Ok(self
            .store
            .chapters(source, series)?
            .into_iter()
            .map(|row| ChapterEntry {
                id: row.chapter.id,
                number: row.chapter.number,
                title: row.chapter.title,
                date_ms: row.chapter.date_ms,
                scanlator: row.chapter.scanlator,
                locked: row.chapter.locked,
                finished: row.finished,
                page: row.page,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn list(first: &str) -> PageList {
        PageList {
            images: vec![first.to_string()],
            reading: Reading::Unknown,
            headers: Vec::new(),
        }
    }

    #[test]
    fn a_page_list_is_reused_for_ten_minutes_and_the_oldest_goes_first() {
        let start = Instant::now();
        let mut cache = PageCache::default();
        assert!(cache.get("a", start).is_none());
        cache.put("a".into(), start, list("one"));
        assert_eq!(cache.get("a", start).unwrap().images, ["one"]);
        assert!(cache.get("a", start + Duration::from_secs(599)).is_some());
        assert!(cache.get("a", start + Duration::from_secs(601)).is_none());
        // Putting the same chapter again replaces it instead of keeping two.
        cache.put("a".into(), start, list("two"));
        assert_eq!(cache.get("a", start).unwrap().images, ["two"]);
        assert_eq!(cache.lists.len(), 1);
        // Beyond the most it keeps, the oldest is dropped.
        for n in 0..PageCache::MOST {
            cache.put(format!("k{n}"), start, list("x"));
        }
        assert_eq!(cache.lists.len(), PageCache::MOST);
        assert!(cache.get("a", start).is_none());
        assert!(cache.get("k0", start).is_some());
    }

    /// Serves the files of a folder over plain http on this machine, and returns its address.
    async fn serve_folder(dir: PathBuf) -> String {
        serve_counting_themes(dir).await.0
    }

    /// Like `serve_folder`, and also counts how many times a theme file was asked for.
    async fn serve_counting_themes(dir: PathBuf) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let theme_asks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = theme_asks.clone();
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let dir = dir.clone();
                let counted = counted.clone();
                tokio::spawn(async move {
                    let mut buffer = vec![0u8; 4096];
                    let read = socket.read(&mut buffer).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buffer[..read]).to_string();
                    let path = head.split_whitespace().nth(1).unwrap_or("/");
                    if path.starts_with("/themes/") {
                        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }
                    let (status, body) = match std::fs::read(dir.join(path.trim_start_matches('/')))
                    {
                        Ok(body) => ("200 OK", body),
                        Err(_) => ("404 Not Found", Vec::new()),
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = socket.write_all(head.as_bytes()).await;
                    let _ = socket.write_all(&body).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        (address, theme_asks)
    }

    /// Writes a list folder that offers exactly these sources, and returns its index.
    fn publish(dir: &Path, ids: &[&str]) -> repo::Index {
        let offers: Vec<Offer> = ids.iter().map(|id| (*id, 1, "")).collect();
        publish_all(dir, &offers, 1, None)
    }

    /// A source a test list offers: its id, its version, and more fields of its definition (text that starts with a comma).
    type Offer<'a> = (&'a str, u64, &'a str);

    /// Like `publish`, with each source's version and more fields, the version of the theme they share, and a key pair
    /// (secret, public) to sign the index with.
    fn publish_all(
        dir: &Path,
        offers: &[Offer],
        theme_version: u64,
        key: Option<&(String, String)>,
    ) -> repo::Index {
        let _ = std::fs::remove_dir_all(dir.join("sources"));
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        std::fs::create_dir_all(dir.join("sources")).unwrap();
        let theme = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../manga/testdata/themes/madara.json"),
        )
        .unwrap();
        let mut theme: serde_json::Value = serde_json::from_str(&theme).unwrap();
        theme["version"] = theme_version.into();
        std::fs::write(dir.join("themes/madara.json"), theme.to_string()).unwrap();
        std::fs::write(dir.join("repo.json"), r#"{"name":"Akidev sources"}"#).unwrap();
        for (id, version, more) in offers {
            let source = format!(
                r#"{{"extends":"madara","id":"{id}","name":"{id}","version":{version},"lang":["en"],"base_url":"http://127.0.0.1:1","rate_per_second":20{more}}}"#
            );
            std::fs::write(dir.join(format!("sources/{id}.json")), source).unwrap();
        }
        let index = repo::build_index(dir, key.map(|(_, public)| public.clone())).unwrap();
        let text = serde_json::to_string(&index).unwrap();
        if let Some((secret, _)) = key {
            let signature = repo::sign(text.as_bytes(), secret).unwrap();
            std::fs::write(dir.join("index.json.sig"), signature).unwrap();
        }
        std::fs::write(dir.join("index.json"), text).unwrap();
        index
    }

    /// A served list folder, its address, and an engine with nothing in it.
    async fn list_and_engine(name: &str) -> (PathBuf, PathBuf, String, Arc<Engine>) {
        let temp = std::env::temp_dir().join(format!("akimanga-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let list_dir = temp.join("list");
        std::fs::create_dir_all(&list_dir).unwrap();
        let base = format!("{}/", serve_folder(list_dir.clone()).await);
        let engine = Engine::new(temp.join("data").to_string_lossy().to_string()).unwrap();
        (temp, list_dir, base, engine)
    }

    fn version_of(engine: &Engine, id: &str) -> Option<u64> {
        engine.installed_version(id)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn any_list_updates_adds_and_removes_but_never_what_the_person_did_not_choose() {
        let (temp, list_dir, base, engine) = list_and_engine("follow").await;
        publish(&list_dir, &["a", "b", "left-out"]);
        engine.add_repo(base.clone()).await.unwrap();
        for id in ["a", "b"] {
            engine
                .install_from_repo(base.clone(), id.into())
                .await
                .unwrap();
        }
        // The person did not take "left-out" when they added the list: a sync does not install it.
        assert!(engine.update_sources().await.unwrap().is_empty());
        assert_eq!(installed(&engine), ["a", "b"]);

        // One publish: "a" is newer, "b" is gone, "c" and an adult "d" are new, and "e" needs an app that is not out yet.
        let next = [
            ("a", 2, ""),
            ("left-out", 1, ""),
            ("c", 1, ""),
            ("d", 1, r#","nsfw":true"#),
            ("e", 1, r#","min_app":"999.0.0""#),
        ];
        publish_all(&list_dir, &next, 1, None);
        let mut changed = engine.update_sources().await.unwrap();
        changed.sort();
        assert_eq!(changed, ["a", "b", "c"]);
        assert_eq!(installed(&engine), ["a", "c"]);
        assert_eq!(version_of(&engine, "a"), Some(2));

        // Nothing new: nothing changes. A source removed by hand stays away. One that can run now arrives.
        assert!(engine.update_sources().await.unwrap().is_empty());
        engine.remove_source("c".into()).unwrap();
        assert!(engine.update_sources().await.unwrap().is_empty());
        let mut next = next;
        next[4].2 = "";
        publish_all(&list_dir, &next, 1, None);
        assert_eq!(engine.update_sources().await.unwrap(), ["e"]);
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_list_that_cannot_be_read_removes_nothing() {
        let (temp, list_dir, base, engine) = list_and_engine("broken").await;
        publish(&list_dir, &["a", "b"]);
        engine.add_repo(base.clone()).await.unwrap();
        for id in ["a", "b"] {
            engine
                .install_from_repo(base.clone(), id.into())
                .await
                .unwrap();
        }
        let whole = std::fs::read_to_string(list_dir.join("index.json")).unwrap();
        // Cut short, not a list at all, and a schema this app does not read.
        for broken in [
            &whole[..whole.len() / 2],
            "",
            "<html>502</html>",
            r#"{"schema":2,"name":"x","sources":[]}"#,
        ] {
            std::fs::write(list_dir.join("index.json"), broken).unwrap();
            assert!(engine.update_sources().await.is_err(), "{broken:?}");
            assert_eq!(installed(&engine), ["a", "b"], "{broken:?}");
        }
        // A good answer with no sources in it is not believed either, and no answer at all is a failure.
        std::fs::write(
            list_dir.join("index.json"),
            r#"{"schema":1,"name":"x","sources":[]}"#,
        )
        .unwrap();
        assert!(engine.update_sources().await.unwrap().is_empty());
        std::fs::remove_file(list_dir.join("index.json")).unwrap();
        assert!(engine.update_sources().await.is_err());
        assert_eq!(installed(&engine), ["a", "b"]);

        // One list that cannot be read does not stop the others, and is not a failure.
        let (other_temp, other_dir, other, _) = list_and_engine("other").await;
        publish(&other_dir, &["z"]);
        engine.add_repo(other).await.unwrap();
        publish(&other_dir, &["z", "y"]);
        assert_eq!(engine.update_sources().await.unwrap(), ["y"]);
        assert_eq!(installed(&engine), ["a", "b", "y"]);
        let _ = std::fs::remove_dir_all(&temp);
        let _ = std::fs::remove_dir_all(&other_temp);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_source_follows_its_list_again_after_the_list_was_removed_and_added_back() {
        let (temp, list_dir, base, engine) = list_and_engine("adopt").await;
        publish(&list_dir, &["a", "b"]);
        engine.add_repo(base.clone()).await.unwrap();
        for id in ["a", "b"] {
            engine
                .install_from_repo(base.clone(), id.into())
                .await
                .unwrap();
        }
        // One pasted by hand over the list's own: it is the person's, and stays as it is.
        engine
            .install_source(std::fs::read_to_string(list_dir.join("sources/b.json")).unwrap())
            .unwrap();
        engine.remove_repo(base.clone()).unwrap();
        engine.add_repo(base.clone()).await.unwrap();
        assert!(engine.update_sources().await.unwrap().is_empty());

        publish_all(&list_dir, &[("a", 2, ""), ("b", 2, "")], 1, None);
        assert_eq!(engine.update_sources().await.unwrap(), ["a"]);
        assert_eq!(version_of(&engine, "a"), Some(2));
        assert_eq!(version_of(&engine, "b"), Some(1));
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_theme_or_a_file_that_changed_reaches_the_sources_without_a_new_source_version() {
        let (temp, list_dir, base, engine) = list_and_engine("theme").await;
        publish(&list_dir, &["a", "b"]);
        engine.add_repo(base.clone()).await.unwrap();
        for id in ["a", "b"] {
            engine
                .install_from_repo(base.clone(), id.into())
                .await
                .unwrap();
        }
        let theme = || engine.themes.read().unwrap().version("madara");
        assert_eq!(theme(), Some(1));

        // Only the theme is newer: both sources get it, once.
        publish_all(&list_dir, &[("a", 1, ""), ("b", 1, "")], 2, None);
        let mut changed = engine.update_sources().await.unwrap();
        changed.sort();
        assert_eq!(changed, ["a", "b"]);
        assert_eq!(theme(), Some(2));
        assert!(engine.update_sources().await.unwrap().is_empty());

        // An older one is not taken back, so two lists with a theme of one name do not take turns.
        publish_all(&list_dir, &[("a", 1, ""), ("b", 1, "")], 1, None);
        assert!(engine.update_sources().await.unwrap().is_empty());
        assert_eq!(theme(), Some(2));

        // A newer theme that the installed sources cannot load with is left alone, and they go on working.
        std::fs::write(
            list_dir.join("themes/madara.json"),
            r#"{"theme":true,"version":3,"schema":1,"popular":"new kind"}"#,
        )
        .unwrap();
        let index = repo::build_index(&list_dir, None).unwrap();
        std::fs::write(
            list_dir.join("index.json"),
            serde_json::to_string(&index).unwrap(),
        )
        .unwrap();
        assert!(engine.update_sources().await.unwrap().is_empty());
        assert_eq!(
            (theme(), installed(&engine)),
            (Some(2), vec!["a".into(), "b".into()])
        );

        // A source whose file changed under the same version is updated too, once.
        publish_all(
            &list_dir,
            &[("a", 1, r#","nsfw":false"#), ("b", 1, "")],
            2,
            None,
        );
        assert_eq!(engine.update_sources().await.unwrap(), ["a"]);
        assert!(engine.update_sources().await.unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_list_signed_with_another_key_changes_nothing() {
        let (temp, list_dir, base, engine) = list_and_engine("rekey").await;
        let (first, second) = (repo::generate_key().unwrap(), repo::generate_key().unwrap());
        publish_all(&list_dir, &[("a", 1, "")], 1, Some(&first));
        engine.add_repo(base.clone()).await.unwrap();
        engine
            .install_from_repo(base.clone(), "a".into())
            .await
            .unwrap();
        let next = [("a", 2, ""), ("b", 1, "")];
        for key in [Some(&second), None] {
            publish_all(&list_dir, &next, 1, key);
            assert!(engine.update_sources().await.is_err());
            assert_eq!(installed(&engine), ["a"]);
            assert_eq!(version_of(&engine, "a"), Some(1));
        }
        publish_all(&list_dir, &next, 1, Some(&first));
        assert_eq!(engine.update_sources().await.unwrap(), ["b", "a"]);
        let _ = std::fs::remove_dir_all(&temp);
    }

    fn installed(engine: &Engine) -> Vec<String> {
        let mut ids: Vec<String> = engine
            .sources()
            .into_iter()
            .map(|source| source.id)
            .collect();
        ids.sort();
        ids
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_theme_that_several_new_sources_need_is_downloaded_once_and_not_again() {
        let temp = std::env::temp_dir().join(format!("akimanga-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let (list_dir, data_dir) = (temp.join("list"), temp.join("data"));
        let (address, theme_asks) = serve_counting_themes(list_dir.clone()).await;
        let base = format!("{address}/");
        let engine = Engine::new(data_dir.to_string_lossy().to_string()).unwrap();
        let mut changed = Vec::new();

        // Three new sources share one theme: it is downloaded once, and all three are installed.
        let index = publish(&list_dir, &["a", "b", "c"]);
        engine.mirror_list(&base, &index, true, &mut changed).await;
        assert_eq!(installed(&engine), ["a", "b", "c"]);
        assert_eq!(theme_asks.load(std::sync::atomic::Ordering::SeqCst), 1);

        // A fourth source arrives later: the theme the phone has (the same bytes) is not downloaded again.
        let index = publish(&list_dir, &["a", "b", "c", "d"]);
        engine.mirror_list(&base, &index, true, &mut changed).await;
        assert_eq!(installed(&engine), ["a", "b", "c", "d"]);
        assert_eq!(theme_asks.load(std::sync::atomic::Ordering::SeqCst), 1);
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn akidev_list_installs_what_it_gains_and_removes_what_it_drops() {
        let temp = std::env::temp_dir().join(format!("akimanga-mirror-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let (list_dir, data_dir) = (temp.join("list"), temp.join("data"));
        let base = format!("{}/", serve_folder(list_dir.clone()).await);
        let engine = Engine::new(data_dir.to_string_lossy().to_string()).unwrap();
        let mut changed = Vec::new();

        // The first sync installs what the list offers.
        let index = publish(&list_dir, &["a"]);
        engine.mirror_list(&base, &index, true, &mut changed).await;
        assert_eq!(
            (installed(&engine), changed.clone()),
            (vec!["a".to_string()], vec!["a".to_string()])
        );

        // The list gains a source: it is installed on the next sync, and "a" is left alone.
        changed.clear();
        let index = publish(&list_dir, &["a", "b"]);
        engine.mirror_list(&base, &index, true, &mut changed).await;
        assert_eq!(
            (installed(&engine), changed.clone()),
            (vec!["a".into(), "b".into()], vec!["b".to_string()])
        );

        // A person removes "a" by hand: the list still offers it, but it is not put back.
        changed.clear();
        engine.remove_source("a".into()).unwrap();
        engine.mirror_list(&base, &index, true, &mut changed).await;
        assert_eq!(
            (installed(&engine), changed.is_empty()),
            (vec!["b".to_string()], true)
        );

        // A broken list with no sources changes nothing.
        let mut empty = index.clone();
        empty.sources.clear();
        engine.mirror_list(&base, &empty, true, &mut changed).await;
        assert_eq!(
            (installed(&engine), changed.is_empty()),
            (vec!["b".to_string()], true)
        );

        // The list drops "b" and gains "c": "c" is installed and "b" is removed.
        let index = publish(&list_dir, &["c"]);
        engine.mirror_list(&base, &index, true, &mut changed).await;
        assert_eq!(
            (installed(&engine), changed),
            (
                vec!["c".to_string()],
                vec!["c".to_string(), "b".to_string()]
            )
        );
        let _ = std::fs::remove_dir_all(&temp);
    }

    fn picks_text(id: &str) -> String {
        serde_json::json!({
            "schema": 1, "generated": "2026-12-18T20:13:25.335Z",
            "lists": [{"id": id, "title": "T", "picks": [{"anilist": 1, "title": "A", "kind": "manhwa"}]}]
        })
        .to_string()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn picks_are_shown_from_the_kept_copy_and_a_young_copy_makes_no_call() {
        let temp = std::env::temp_dir().join(format!("akimanga-picks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let engine = Engine::new(temp.join("data").to_string_lossy().to_string()).unwrap();

        // Akidev's list is not added: nothing is shown and nothing is asked.
        assert!(engine.picks_kept().unwrap().is_none());
        assert!(engine.picks_refresh(false).await.unwrap().is_none());
        assert!(engine.pick_genres_kept().unwrap().is_empty());
        assert!(engine.pick_genre_kept("romance".into()).unwrap().is_none());

        engine
            .store
            .add_repo(picks::AKIDEV_LIST, "Akidev", None, true, 1)
            .unwrap();
        assert!(
            engine.picks_kept().unwrap().is_none(),
            "nothing was kept yet"
        );

        // A copy kept long ago is still shown at once, with no call.
        let old = 1_000;
        engine
            .store
            .keep_listing(PICKS_KEPT, "v1", &picks_text("new"), old)
            .unwrap();
        let kept = engine.picks_kept().unwrap().unwrap();
        assert_eq!(kept.lists.len(), 1);

        // A copy kept a minute ago is as new as the site can serve: the refresh returns it and makes no call.
        // (The test has no network, so a call would be an error.)
        engine
            .store
            .keep_listing(PICKS_KEPT, "v1", &picks_text("now"), now_ms() - 60_000)
            .unwrap();
        let fresh = engine.picks_refresh(false).await.unwrap().unwrap();
        assert_eq!(fresh.lists[0].id, "now");

        // The same for a genre, and a file kept under one genre is refused as another.
        engine
            .store
            .keep_listing(
                PICKS_KEPT,
                "genre-romance",
                &picks_text("romance"),
                now_ms() - 60_000,
            )
            .unwrap();
        assert_eq!(
            engine
                .pick_genre_kept("romance".into())
                .unwrap()
                .unwrap()
                .id,
            "romance"
        );
        let list = engine
            .pick_genre_refresh("romance".into(), false)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(list.picks.len(), 1);
        engine
            .store
            .keep_listing(PICKS_KEPT, "genre-horror", &picks_text("romance"), now_ms())
            .unwrap();
        assert!(engine.pick_genre_kept("horror".into()).unwrap().is_none());
        assert!(engine.pick_genre_kept("../x".into()).unwrap().is_none());
        assert!(
            engine
                .pick_genre_refresh("../x".into(), false)
                .await
                .is_err()
        );

        // Removing the list forgets all of it.
        engine.remove_repo(picks::AKIDEV_LIST.into()).unwrap();
        assert!(engine.picks_kept().unwrap().is_none());
        let _ = std::fs::remove_dir_all(&temp);
    }
}

// ---------------------------------------------------------------------------------------------
// Books
// ---------------------------------------------------------------------------------------------

/// A book on the shelf.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BookInfo {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub language: Option<String>,
    pub rtl: bool,
    pub bytes: u64,
    /// The cover shown: the one the person chose, or the book's own.
    pub cover: Option<String>,
    /// The cover is one the person chose.
    pub custom_cover: bool,
    /// The categories the book is on.
    pub categories: Vec<i64>,
    pub added_ms: i64,
    pub opened_ms: Option<i64>,
    /// Where the person is: the chapter, the place in it (see `BookBlock.start`), and how far through the book.
    pub chapter: u32,
    pub offset: u32,
    pub progress: f64,
    pub finished: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct BookEntry {
    pub title: String,
    pub depth: u32,
    pub chapter: u32,
    pub anchor: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct BookChapter {
    pub blocks: Vec<BookBlock>,
    pub anchors: Vec<BookAnchor>,
    pub fonts: Vec<BookFace>,
    pub vertical: bool,
}

/// A font the book carries: the name its styles use, where its file is (ask for it with `resource`), and its style.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BookFace {
    pub family: String,
    pub path: String,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct BookAnchor {
    pub id: String,
    pub offset: u32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct BookBlock {
    pub start: u32,
    pub kind: BookKind,
    pub heading: u8,
    pub align: BookAlign,
    pub left: f32,
    pub first_line: f32,
    pub space_before: f32,
    pub page_break_before: bool,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum BookKind {
    Text { runs: Vec<BookRun> },
    Image { src: String, ink: bool },
    Rule,
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum BookAlign {
    Start,
    Center,
    End,
    Justify,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct BookRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub small_caps: bool,
    pub mono: bool,
    pub shift: i8,
    pub size: f32,
    pub family: Option<String>,
    pub link: Option<String>,
}

/// What a chapter is, so the reader can open a book at its start and fold the rest away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookSection {
    Cover,
    Contents,
    Front,
    Body,
    Back,
}

/// A place a search found.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BookHit {
    pub chapter: u32,
    pub offset: u32,
    pub length: u32,
    pub snippet: String,
    /// The words are near the ones asked for, not the same.
    pub similar: bool,
}

/// A highlight, with the reader's note if there is one.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BookHighlight {
    pub id: i64,
    pub chapter: u32,
    pub start: u32,
    pub end: u32,
    pub colour: u8,
    pub note: Option<String>,
    pub quote: String,
}

/// A highlight and the book it is in.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BookHighlightIn {
    pub book: String,
    pub title: String,
    pub highlight: BookHighlight,
}

impl From<BookMarkRow> for BookHighlight {
    fn from(row: BookMarkRow) -> BookHighlight {
        BookHighlight {
            id: row.id,
            chapter: row.chapter,
            start: row.start,
            end: row.end,
            colour: row.colour,
            note: row.note,
            quote: row.quote,
        }
    }
}

/// A catalogue of books the person added.
#[derive(Debug, Clone, uniffi::Record)]
pub struct CatalogueInfo {
    pub url: String,
    pub name: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CatalogueFeed {
    pub title: String,
    pub items: Vec<CatalogueItem>,
    pub next: Option<String>,
    pub search: Option<String>,
}

/// A book to get or a shelf to open in a catalogue.
#[derive(Debug, Clone, uniffi::Record)]
pub struct CatalogueItem {
    pub title: String,
    pub author: Option<String>,
    pub cover: Option<String>,
    pub open: Option<String>,
    pub get: Option<String>,
}

impl From<akidev_manga::book::opds::Feed> for CatalogueFeed {
    fn from(feed: akidev_manga::book::opds::Feed) -> CatalogueFeed {
        CatalogueFeed {
            title: feed.title,
            items: feed
                .items
                .into_iter()
                .map(|item| CatalogueItem {
                    title: item.title,
                    author: item.author,
                    cover: item.cover,
                    open: item.open,
                    get: item.get,
                })
                .collect(),
            next: feed.next,
            search: feed.search,
        }
    }
}

/// Where a link inside a book goes.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BookTarget {
    pub chapter: u32,
    pub anchor: Option<String>,
}

impl From<akidev_manga::book::Chapter> for BookChapter {
    fn from(chapter: akidev_manga::book::Chapter) -> BookChapter {
        use akidev_manga::book as b;
        BookChapter {
            vertical: chapter.vertical,
            fonts: chapter
                .fonts
                .into_iter()
                .map(|face| BookFace {
                    family: face.family,
                    path: face.path,
                    bold: face.bold,
                    italic: face.italic,
                })
                .collect(),
            anchors: chapter
                .anchors
                .into_iter()
                .map(|anchor| BookAnchor {
                    id: anchor.id,
                    offset: anchor.offset,
                })
                .collect(),
            blocks: chapter
                .blocks
                .into_iter()
                .map(|block| BookBlock {
                    start: block.start,
                    kind: match block.kind {
                        b::Kind::Text(runs) => BookKind::Text {
                            runs: runs
                                .into_iter()
                                .map(|run| BookRun {
                                    text: run.text,
                                    bold: run.look.bold,
                                    italic: run.look.italic,
                                    underline: run.look.underline,
                                    strike: run.look.strike,
                                    small_caps: run.look.small_caps,
                                    mono: run.look.mono,
                                    shift: run.look.shift,
                                    size: run.look.size,
                                    family: run.look.family,
                                    link: run.look.link,
                                })
                                .collect(),
                        },
                        b::Kind::Image { src, ink } => BookKind::Image { src, ink },
                        b::Kind::Rule => BookKind::Rule,
                    },
                    heading: block.heading,
                    align: match block.align {
                        b::Align::Start => BookAlign::Start,
                        b::Align::Center => BookAlign::Center,
                        b::Align::End => BookAlign::End,
                        b::Align::Justify => BookAlign::Justify,
                    },
                    left: block.left,
                    first_line: block.first_line,
                    space_before: block.space_before,
                    page_break_before: block.page_break_before,
                })
                .collect(),
        }
    }
}

/// An open book: its chapters are read one at a time, when asked for.
#[derive(uniffi::Object)]
pub struct BookReader {
    book: std::sync::Mutex<Box<dyn akidev_manga::book::BookFile>>,
}

#[uniffi::export]
impl BookReader {
    pub fn chapter_count(&self) -> u32 {
        self.book.lock().unwrap().chapters() as u32
    }

    /// What each chapter is.
    pub fn sections(&self) -> Vec<BookSection> {
        use akidev_manga::book::Section;
        self.book
            .lock()
            .unwrap()
            .sections()
            .iter()
            .map(|section| match section {
                Section::Cover => BookSection::Cover,
                Section::Contents => BookSection::Contents,
                Section::Front => BookSection::Front,
                Section::Body => BookSection::Body,
                Section::Back => BookSection::Back,
            })
            .collect()
    }

    /// The chapter the book itself starts at.
    pub fn start_chapter(&self) -> u32 {
        self.book.lock().unwrap().start() as u32
    }

    /// The size of each chapter's file: how much of the book each is, for "how far through".
    pub fn chapter_sizes(&self) -> Vec<u64> {
        self.book.lock().unwrap().sizes().to_vec()
    }

    pub fn contents(&self) -> Vec<BookEntry> {
        self.book
            .lock()
            .unwrap()
            .contents()
            .iter()
            .map(|entry| BookEntry {
                title: entry.title.clone(),
                depth: entry.depth,
                chapter: entry.chapter,
                anchor: entry.anchor.clone(),
            })
            .collect()
    }

    /// One chapter as blocks. Reading and styling it takes a moment: call it off the main thread.
    pub fn chapter(&self, index: u32) -> Result<BookChapter> {
        Ok(self.book.lock().unwrap().chapter(index as usize)?.into())
    }

    /// The bytes of a picture inside the book, by the path a block gives.
    pub fn resource(&self, path: String) -> Result<Vec<u8>> {
        Ok(self.book.lock().unwrap().resource(&path)?)
    }

    /// The text of the footnote a link points at, when it points at one.
    pub fn note(&self, link: String) -> Option<String> {
        self.book.lock().unwrap().note(&link)
    }

    /// Which chapter a link in the text goes to, when it goes into the book.
    pub fn target(&self, link: String) -> Option<BookTarget> {
        let (chapter, anchor) = self.book.lock().unwrap().target(&link)?;
        Some(BookTarget {
            chapter: chapter as u32,
            anchor,
        })
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Engine {
    /// Adds a catalogue of books by its address, after reading it once to see that it is one.
    pub async fn add_catalogue(&self, url: String) -> Result<CatalogueInfo> {
        let url = url.trim().to_string();
        let url = if url.contains("://") {
            url
        } else {
            format!("https://{url}")
        };
        let feed = akidev_manga::book::opds::fetch(&url).await?;
        let name = if feed.title.is_empty() {
            url.clone()
        } else {
            feed.title
        };
        self.store.add_catalogue(&url, &name, now_ms())?;
        Ok(CatalogueInfo { url, name })
    }

    /// One page of a catalogue.
    pub async fn catalogue_feed(&self, url: String) -> Result<CatalogueFeed> {
        Ok(akidev_manga::book::opds::fetch(&url).await?.into())
    }

    /// The results of a search of a catalogue, from what its `search` said.
    pub async fn catalogue_search(&self, search: String, term: String) -> Result<CatalogueFeed> {
        let address = akidev_manga::book::opds::search_address(&search, &term).await?;
        Ok(akidev_manga::book::opds::fetch(&address).await?.into())
    }

    /// Downloads a book from a catalogue and puts it on the shelf.
    pub async fn get_book(&self, url: String) -> Result<BookInfo> {
        let folder = self.dir.join(format!("get-{}", now_ms()));
        let result = async {
            let file = akidev_manga::book::opds::download(&url, &folder).await?;
            self.import_book(file.to_string_lossy().into_owned())
        }
        .await;
        let _ = std::fs::remove_dir_all(&folder);
        result
    }
}

#[uniffi::export]
impl Engine {
    pub fn catalogues(&self) -> Result<Vec<CatalogueInfo>> {
        Ok(self
            .store
            .catalogues()?
            .into_iter()
            .map(|(url, name)| CatalogueInfo { url, name })
            .collect())
    }

    pub fn remove_catalogue(&self, url: String) -> Result<()> {
        Ok(self.store.remove_catalogue(&url)?)
    }

    /// Adds a book from the device to the shelf. A book already on the shelf is found, not added twice.
    pub fn import_book(&self, path: String) -> Result<BookInfo> {
        let imported = akidev_manga::book::import(
            std::path::Path::new(&path),
            &self.dir.join("books"),
            &self.dir.join("covers"),
        )?;
        self.store.add_book(&BookRow {
            id: imported.id.clone(),
            title: imported.meta.title,
            authors: imported.meta.authors.join("\n"),
            language: imported.meta.language,
            rtl: imported.meta.rtl,
            file: imported.file,
            bytes: imported.bytes as i64,
            cover: imported.cover,
            added_at: now_ms(),
            opened_at: None,
            chapter: 0,
            offset: 0,
            progress: 0.0,
            finished: false,
            custom_cover: None,
            categories: Vec::new(),
        })?;
        self.book_info(imported.id)
    }

    /// The shelf, the book read last first.
    pub fn books(&self) -> Result<Vec<BookInfo>> {
        Ok(self
            .store
            .books()?
            .into_iter()
            .map(|row| self.shown_book(row))
            .collect())
    }

    pub fn book_info(&self, id: String) -> Result<BookInfo> {
        let row = self
            .store
            .book(&id)?
            .ok_or_else(|| failed("that book is not on the shelf"))?;
        Ok(self.shown_book(row))
    }

    /// Opens a book to read. Reads its contents list and nothing else.
    pub fn open_book(&self, id: String) -> Result<Arc<BookReader>> {
        let row = self
            .store
            .book(&id)?
            .ok_or_else(|| failed("that book is not on the shelf"))?;
        let book = akidev_manga::book::open(&self.dir.join("books").join(&row.file))?;
        Ok(Arc::new(BookReader {
            book: std::sync::Mutex::new(book),
        }))
    }

    /// Remembers where the person is in a book.
    pub fn save_book_position(
        &self,
        id: String,
        chapter: u32,
        offset: u32,
        progress: f64,
        finished: bool,
    ) -> Result<()> {
        Ok(self
            .store
            .set_book_progress(&id, chapter, offset, progress, finished, now_ms())?)
    }

    /// Marks a book read to the end, or puts it back to never opened.
    pub fn finish_book(&self, id: String) -> Result<()> {
        Ok(self.store.finish_book(&id, now_ms())?)
    }

    pub fn reset_book(&self, id: String) -> Result<()> {
        Ok(self.store.reset_book(&id)?)
    }

    /// The newest highlights across all books, each with the title of its book.
    pub fn recent_highlights(&self, limit: u32) -> Result<Vec<BookHighlightIn>> {
        Ok(self
            .store
            .recent_book_marks(limit)?
            .into_iter()
            .map(|(row, title)| BookHighlightIn {
                book: row.book.clone(),
                title,
                highlight: row.into(),
            })
            .collect())
    }

    /// Every place in a book where the words are written (or, if nowhere, words near them), in reading order. It reads the book
    /// on its own, so it never holds up the page being read; call it off the main thread.
    pub fn search_book(&self, id: String, query: String) -> Result<Vec<BookHit>> {
        let row = self
            .store
            .book(&id)?
            .ok_or_else(|| failed("that book is not on the shelf"))?;
        let hits =
            akidev_manga::book::search(&self.dir.join("books").join(&row.file), &query, 300)?;
        Ok(hits
            .into_iter()
            .map(|hit| BookHit {
                chapter: hit.chapter,
                offset: hit.offset,
                length: hit.length,
                snippet: hit.snippet,
                similar: hit.similar,
            })
            .collect())
    }

    /// Keeps a highlight: the chapter, where it starts and ends, a colour (0 to 3) and the words themselves.
    pub fn add_book_mark(
        &self,
        book: String,
        chapter: u32,
        start: u32,
        end: u32,
        colour: u8,
        quote: String,
    ) -> Result<i64> {
        Ok(self.store.add_book_mark(&BookMarkRow {
            id: 0,
            book,
            chapter,
            start,
            end,
            colour,
            note: None,
            quote,
            created_at: now_ms(),
        })?)
    }

    /// A book's highlights in reading order.
    pub fn book_marks(&self, book: String) -> Result<Vec<BookHighlight>> {
        Ok(self
            .store
            .book_marks(&book)?
            .into_iter()
            .map(BookHighlight::from)
            .collect())
    }

    /// Changes a highlight's colour and note (an empty note is none).
    pub fn set_book_mark(&self, id: i64, colour: u8, note: Option<String>) -> Result<()> {
        Ok(self.store.set_book_mark(id, colour, note.as_deref())?)
    }

    pub fn remove_book_mark(&self, id: i64) -> Result<()> {
        Ok(self.store.remove_book_mark(id)?)
    }

    /// Takes a book off the shelf and deletes its file.
    pub fn remove_book(&self, id: String) -> Result<()> {
        if let Some(row) = self.store.remove_book(&id)? {
            let _ = std::fs::remove_file(self.dir.join("books").join(&row.file));
            if let Some(cover) = row.cover {
                let _ = std::fs::remove_file(self.dir.join("covers").join(cover));
            }
            if let Some(cover) = row.custom_cover {
                let _ = std::fs::remove_file(self.cover_file(&cover));
            }
        }
        Ok(())
    }

    /// Makes a picture (a small JPEG) the book's cover, in place of its own, until it is cleared.
    pub fn set_book_custom_cover(&self, id: String, jpeg: Vec<u8>) -> Result<()> {
        let name = self.keep_cover(&jpeg)?;
        match self.store.set_book_custom_cover(&id, Some(&name)) {
            Ok(old) => {
                if let Some(old) = old.filter(|old| *old != name) {
                    let _ = std::fs::remove_file(self.cover_file(&old));
                }
                Ok(())
            }
            Err(error) => {
                let _ = std::fs::remove_file(self.cover_file(&name));
                Err(error.into())
            }
        }
    }

    /// Goes back to the book's own cover.
    pub fn clear_book_custom_cover(&self, id: String) -> Result<()> {
        if let Some(old) = self.store.set_book_custom_cover(&id, None)? {
            let _ = std::fs::remove_file(self.cover_file(&old));
        }
        Ok(())
    }

    /// Puts a book on a category (the same ones series are put on), or takes it off.
    pub fn set_book_category(&self, id: String, category: i64, member: bool) -> Result<()> {
        Ok(self.store.put_book_in_category(&id, category, member)?)
    }
}

impl Engine {
    fn shown_book(&self, row: BookRow) -> BookInfo {
        let custom = row
            .custom_cover
            .as_deref()
            .map(|name| self.cover_file(name))
            .filter(|file| file.exists());
        let cover = custom
            .clone()
            .or_else(|| {
                row.cover
                    .map(|name| self.dir.join("covers").join(name))
                    .filter(|file| file.exists())
            })
            .map(|file| file_url(&file));
        BookInfo {
            id: row.id,
            title: row.title,
            authors: row
                .authors
                .lines()
                .map(str::to_string)
                .filter(|name| !name.is_empty())
                .collect(),
            language: row.language,
            rtl: row.rtl,
            bytes: row.bytes as u64,
            cover,
            custom_cover: custom.is_some(),
            categories: row.categories,
            added_ms: row.added_at,
            opened_ms: row.opened_at,
            chapter: row.chapter,
            offset: row.offset,
            progress: row.progress,
            finished: row.finished,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Reading aloud
// ---------------------------------------------------------------------------------------------

/// A voice model: one a repository offers, or one on the device.
#[derive(Debug, Clone, uniffi::Record)]
pub struct VoiceModel {
    pub id: String,
    pub name: String,
    pub version: u64,
    pub languages: Vec<String>,
    pub bytes: u64,
    pub licence: String,
    /// The licence allows use in a product that earns money.
    pub commercial: bool,
    /// This app can run it: it knows the kind of model and is new enough.
    pub usable: bool,
    /// The other voices it can speak in (for a model on the device).
    pub voices: Vec<VoiceOption>,
}

/// A voice a model can speak in.
#[derive(Debug, Clone, uniffi::Record)]
pub struct VoiceOption {
    pub id: String,
    pub name: String,
    pub gender: Option<String>,
    pub accent: Option<String>,
    pub age: Option<String>,
    pub description: String,
    /// It has been fetched, so the model can speak in it now.
    pub downloaded: bool,
}

/// Told how far a download has got, in bytes.
#[uniffi::export(with_foreign)]
pub trait VoiceProgress: Send + Sync {
    fn update(&self, done: u64, total: u64);
}

/// One sentence of a chapter to read, and where it is.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BookSpeech {
    pub start: u32,
    pub length: u32,
    pub text: String,
    pub heading: bool,
}

/// A voice model loaded and ready to speak.
#[derive(uniffi::Object)]
pub struct VoiceSpeaker {
    speaker: akidev_manga::voice::Speaker,
}

#[uniffi::export]
impl VoiceSpeaker {
    /// The speech for `text`: mono samples at `sample_rate()`. It takes a moment: call it off the main thread.
    pub fn speak(&self, text: String, voice: Option<String>) -> Result<Vec<f32>> {
        Ok(self.speaker.speak(&text, voice.as_deref())?)
    }

    pub fn sample_rate(&self) -> u32 {
        self.speaker.sample_rate()
    }
}

#[uniffi::export]
impl BookReader {
    /// The sentences of one chapter, in reading order, for reading aloud.
    pub fn speech(&self, chapter: u32) -> Result<Vec<BookSpeech>> {
        let chapter = self.book.lock().unwrap().chapter(chapter as usize)?;
        Ok(akidev_manga::book::speech::units(&chapter)
            .into_iter()
            .map(|unit| BookSpeech {
                start: unit.start,
                length: unit.length,
                text: unit.text,
                heading: unit.heading,
            })
            .collect())
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Engine {
    /// The voice models a repository offers. Reading the index is also how the app learns the repository can be
    /// reached: an error means it cannot.
    pub async fn voices_offered(&self, link: String) -> Result<Vec<VoiceModel>> {
        let index = repo::open(&link).await?.1.index;
        Ok(index
            .voices
            .into_iter()
            .map(|offered| VoiceModel {
                version: offered.version,
                usable: akidev_manga::voice::runs(&offered, APP_VERSION),
                id: offered.id,
                name: offered.name,
                languages: offered.languages,
                bytes: offered.bytes,
                licence: offered.licence,
                commercial: offered.commercial,
                voices: Vec::new(),
            })
            .collect())
    }

    /// Fetches one of a model's other voices, so it can be chosen.
    pub async fn get_voice_choice(&self, model: String, voice: String) -> Result<()> {
        Ok(akidev_manga::voice::get_choice(&self.voices_dir(), &model, &voice).await?)
    }

    /// Downloads a model a repository offers, checks it and keeps it on the device.
    pub async fn install_voice(
        &self,
        link: String,
        id: String,
        progress: Arc<dyn VoiceProgress>,
    ) -> Result<()> {
        let (base, fetched) = repo::open(&link).await?;
        let offered = fetched
            .index
            .voices
            .into_iter()
            .find(|voice| voice.id == id)
            .ok_or_else(|| failed(format!("the repository has no model called {id}")))?;
        if !self.installing.lock().unwrap().insert(id.clone()) {
            return Err(failed("that model is already downloading"));
        }
        let _downloading = Downloading {
            set: &self.installing,
            id,
        };
        akidev_manga::voice::install(
            &self.voices_dir(),
            &base,
            &offered,
            APP_VERSION,
            |done, total| progress.update(done, total),
        )
        .await?;
        Ok(())
    }
}

#[uniffi::export]
impl Engine {
    pub fn voices_installed(&self) -> Vec<VoiceModel> {
        akidev_manga::voice::installed(&self.voices_dir())
            .into_iter()
            .map(|model| VoiceModel {
                version: model.def.version,
                bytes: model.def.files.iter().map(|file| file.bytes).sum(),
                id: model.def.id,
                name: model.def.name,
                languages: model.def.languages,
                licence: model.def.licence.name,
                commercial: model.def.licence.commercial,
                usable: true,
                voices: model
                    .def
                    .voices
                    .into_iter()
                    .map(|voice| VoiceOption {
                        downloaded: akidev_manga::voice::has_choice(&model.folder, &voice.id),
                        id: voice.id,
                        name: voice.name,
                        gender: voice.gender,
                        accent: voice.accent,
                        age: voice.age,
                        description: voice.description,
                    })
                    .collect(),
            })
            .collect()
    }

    pub fn remove_voice(&self, id: String) -> Result<()> {
        Ok(akidev_manga::voice::remove(&self.voices_dir(), &id)?)
    }

    /// Loads an installed model so it can speak. It takes a moment: call it off the main thread.
    pub fn open_speaker(&self, id: String) -> Result<Arc<VoiceSpeaker>> {
        let model = akidev_manga::voice::installed(&self.voices_dir())
            .into_iter()
            .find(|model| model.def.id == id)
            .ok_or_else(|| failed("that voice model is not on this device"))?;
        let speaker = akidev_manga::voice::Speaker::open(&model.folder, &model.def.lang)?;
        Ok(Arc::new(VoiceSpeaker { speaker }))
    }
}

/// A model being downloaded: it leaves the set when this goes, even if the download is abandoned half way.
struct Downloading<'a> {
    set: &'a std::sync::Mutex<std::collections::HashSet<String>>,
    id: String,
}

impl Drop for Downloading<'_> {
    fn drop(&mut self) {
        self.set.lock().unwrap().remove(&self.id);
    }
}

impl Engine {
    fn voices_dir(&self) -> PathBuf {
        self.dir.join("voices")
    }
}
