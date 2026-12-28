//! The routes. See API.md for what each takes and returns.

use crate::config::Settings;
use crate::deliver::{self, Deliverer, Registry};
use crate::dto::{DetailOut, HomeOut, PageOut, RowOut, media_list};
use crate::fallback::{Failure, Fallback, Hit, categories};
use crate::hls::Hls;
use crate::limits::{Limiter, Usage, client_of};
use crate::party;
use crate::play::{Outcome, Player};
use akidev_core::links;
use akidev_core::media_id;
use akidev_core::model::{Filters, Kind, Media, Release, Sort};
use akidev_core::{providers, search};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<Settings>,
    pub player: Arc<Player>,
    pub hls: Arc<Hls>,
    pub registry: Arc<Registry>,
    pub limiter: Arc<Limiter>,
    pub usage: Arc<Usage>,
    pub engine: Option<Arc<akidev_core::torrent::Engine>>,
    pub images: Arc<crate::img::Images>,
    pub subs: Arc<crate::subs::Subs>,
    pub parties: Arc<crate::party::Parties>,
    /// Absent unless Prowlarr is set up.
    pub fallback: Option<Arc<Fallback>>,
    pub ffmpeg: bool,
}

const PER_PAGE: u32 = 24;
const FEATURED: usize = 9;
const SEARCH_MAX: usize = 60;
/// How long a browser and the edge keep a list, and how long past that they may show it while a
/// fresh one is fetched. A list changes over hours, and showing the last one at once is what makes a
/// page seen before open instantly.
const CATALOGUE_CACHE: &str = "public, max-age=300, stale-while-revalidate=3600";
const TITLE_CACHE: &str = "public, max-age=900, stale-while-revalidate=3600";

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

fn cached<T: serde::Serialize>(policy: &'static str, body: T) -> Response {
    ([(header::CACHE_CONTROL, policy)], Json(body)).into_response()
}

pub fn router(state: AppState) -> Router {
    // JSON is compressed. The video routes are not: compressing a range response would break its
    // length, and video does not compress anyway.
    let api = Router::new()
        .route("/health", get(health))
        .route("/v1/screens", get(screens))
        .route("/v1/home", get(home))
        .route("/v1/catalogue", get(catalogue))
        .route("/v1/search", get(search_route))
        .route("/v1/titles/{id}", get(title))
        .route("/v1/img", get(image))
        .route("/v1/releases", get(releases))
        .route("/v1/fallback/search", get(fallback_search))
        .route("/v1/subtitles", get(subtitle_list))
        .route("/v1/subtitles/file/{token}", get(subtitle_file))
        .route(
            "/v1/play",
            post(play).layer(DefaultBodyLimit::max(PLAY_BODY_LIMIT)),
        )
        .layer(CompressionLayer::new().gzip(true))
        .with_state(state.clone());

    // Never kept by the edge (an answer here is about now: who is waiting, whether the party is
    // still there), and small: nothing a party sends is bigger than an SDP.
    let party = Router::new()
        .route("/v1/party", post(party_create))
        .route("/v1/party/{code}", delete(party_end).put(party_register))
        .route("/v1/party/{code}/ice", get(party_ice))
        .route("/v1/party/{code}/join", post(party_join))
        .route("/v1/party/{code}/offers", get(party_offers))
        .route(
            "/v1/party/{code}/answer/{guest}",
            get(party_take_answer).post(party_answer),
        )
        .route("/v1/party/{code}/guests/{guest}", delete(party_guest_gone))
        .layer(DefaultBodyLimit::max(party::MAX_SDP + 1024))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .with_state(state.clone());

    let deliverer = Deliverer {
        registry: state.registry.clone(),
        hls: state.hls.clone(),
        usage: state.usage.clone(),
        daily_allowance: state.settings.max_stream_bytes_per_day,
    };
    let streams = Router::new()
        .route("/s/{token}", get(deliver::direct))
        .route("/s/{token}/{file}", get(deliver::hls))
        .with_state(deliverer);
    api.merge(party).merge(streams).layer(cors(&state.settings))
}

#[derive(Deserialize)]
struct ImageQuery {
    u: String,
    w: Option<u32>,
    q: Option<u8>,
}

/// A poster or banner at the size asked for. The answer never changes for the same address, so it
/// is cached for good by the edge and by the browser.
async fn image(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<ImageQuery>,
) -> Response {
    // A page shows dozens at once, so pictures have an allowance of their own.
    let client = client_of(&headers, Some(peer));
    if !state
        .limiter
        .allow(&client, "img", 2400, Duration::from_secs(60))
    {
        return too_many();
    }
    match state
        .images
        .get(&query.u, query.w.unwrap_or(640), query.q.unwrap_or(75))
        .await
    {
        Ok(picture) => (
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static(picture.content_type),
                ),
                (
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=31536000, immutable"),
                ),
                // The site loads these from another origin, with no credentials.
                (
                    HeaderName::from_static("cross-origin-resource-policy"),
                    HeaderValue::from_static("cross-origin"),
                ),
            ],
            picture.bytes,
        )
            .into_response(),
        Err(crate::img::Error::Refused) => error(
            StatusCode::BAD_REQUEST,
            "That picture is not one this server fetches.",
        ),
        Err(crate::img::Error::Unavailable) => {
            error(StatusCode::BAD_GATEWAY, "The picture could not be fetched.")
        }
    }
}

fn cors(settings: &Settings) -> CorsLayer {
    let origins: Vec<HeaderValue> = settings
        .cors_origins
        .iter()
        .filter_map(|origin| origin.parse().ok())
        .collect();
    let layer = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::HEAD,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE, header::RANGE, header::AUTHORIZATION])
        .expose_headers([
            header::CONTENT_RANGE,
            header::ACCEPT_RANGES,
            header::CONTENT_LENGTH,
        ])
        .max_age(Duration::from_secs(3600));
    if settings.cors_origins.iter().any(|origin| origin == "*") {
        layer.allow_origin(AllowOrigin::any())
    } else if let [only] = origins.as_slice() {
        // One origin is answered the same way for everyone, so the response carries no `Vary:
        // Origin`. That matters at the edge: a cached copy that was made for a request without an
        // Origin header would otherwise be handed to the page with no CORS headers at all.
        layer
            .allow_origin(AllowOrigin::exact(only.clone()))
            .vary([] as [HeaderName; 0])
    } else {
        layer.allow_origin(AllowOrigin::list(origins))
    }
}

/// Counts a catalogue request against the client's allowance.
fn within_api_limit(state: &AppState, headers: &HeaderMap, peer: SocketAddr) -> bool {
    let client = client_of(headers, Some(peer));
    state.limiter.allow(
        &client,
        "api",
        state.settings.api_limit,
        Duration::from_secs(60),
    )
}

/// The answer to a client that has been sent its day's allowance of video. It names the way out,
/// because the desktop app streams on the viewer's own machine and costs the server nothing.
pub fn daily_limit() -> Response {
    error(
        StatusCode::TOO_MANY_REQUESTS,
        "That is today's limit for watching on the web. It resets tomorrow, and the desktop app has no limit: akidev.live/download",
    )
}

fn too_many() -> Response {
    let mut response = error(
        StatusCode::TOO_MANY_REQUESTS,
        "Too many requests. Slow down a little.",
    );
    response.headers_mut().insert(
        HeaderName::from_static("retry-after"),
        HeaderValue::from_static("30"),
    );
    response
}

async fn health(State(state): State<AppState>) -> Response {
    // Liveness must not hang behind an upstream outage or a large cache walk. These checks run
    // concurrently and each has a shorter budget than the container's five-second health probe.
    let (debrid, fallback, cache) = tokio::join!(
        async {
            match state.player.debrid() {
                Some(debrid) => {
                    match tokio::time::timeout(Duration::from_secs(3), debrid.status()).await {
                        Ok(reachable) => json!({ "configured": true, "reachable": reachable }),
                        Err(_) => json!({ "configured": true, "reachable": false }),
                    }
                }
                None => json!({ "configured": false }),
            }
        },
        async {
            match &state.fallback {
                Some(fallback) => {
                    match tokio::time::timeout(Duration::from_secs(3), fallback.status()).await {
                        Ok(status) => status,
                        Err(_) => json!({ "configured": true, "reachable": false }),
                    }
                }
                None => json!({ "configured": false }),
            }
        },
        async {
            tokio::time::timeout(
                Duration::from_secs(2),
                crate::hls::dir_size(&state.settings.cache_dir),
            )
            .await
            .unwrap_or(0)
        }
    );
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "ffmpeg": state.ffmpeg,
        "sources": state.player.sources(),
        "debrid": debrid,
        "fallback": fallback,
        "active_torrents": state.engine.as_ref().map_or(0, |engine| engine.active_torrents()),
        "hls_sessions": state.hls.count(),
        "resolving": state.player.resolving(),
        "playback_totals": state.player.metrics(),
        "video_bytes_sent": state.usage.total(),
        "streams": state.registry.len(),
        "cache_bytes": cache,
    }))
    .into_response()
}

/// The tabs, sorts, genres and home rows the apps draw, as the sources document says them.
async fn screens(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !within_api_limit(&state, &headers, peer) {
        return too_many();
    }
    cached(CATALOGUE_CACHE, akidev_core::sources::screens())
}

async fn home(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !within_api_limit(&state, &headers, peer) {
        return too_many();
    }
    let screens = akidev_core::sources::screens();
    let featured = futures::future::join_all(screens.tabs.iter().map(|tab| async move {
        let filters = Filters {
            sort: Some(Sort::Trending),
            page: 1,
            per_page: 6,
            ..Default::default()
        };
        providers::list(tab.kind, &filters)
            .await
            .map(|page| page.results)
            .unwrap_or_default()
    }));
    let rows = futures::future::join_all(screens.home.iter().map(|row| async move {
        let filters = Filters {
            sort: Some(row.sort),
            genre: row.genre.clone(),
            page: 1,
            per_page: PER_PAGE,
            ..Default::default()
        };
        let items = providers::list_row(row.kind, row.provider.as_deref(), &filters)
            .await
            .map(|page| page.results)
            .unwrap_or_default();
        RowOut::of(row, items)
    }));
    let (featured, rows) = futures::future::join(featured, rows).await;
    // The banner draws from the front of each catalogue, so it features all three, and only
    // titles that have wide art.
    let featured: Vec<Media> = search::interleave(featured, FEATURED * 2)
        .into_iter()
        .filter(|media| media.banner.is_some())
        .take(FEATURED)
        .collect();
    // A home page with nothing on it is an outage, not a page.
    if featured.is_empty() && rows.iter().all(|row| row.items.is_empty()) {
        return error(StatusCode::BAD_GATEWAY, "No catalogue answered.");
    }
    cached(
        CATALOGUE_CACHE,
        HomeOut {
            featured: media_list(&featured),
            rows,
        },
    )
}

#[derive(Deserialize)]
struct CatalogueQuery {
    kind: Option<String>,
    sort: Option<String>,
    genre: Option<String>,
    page: Option<u32>,
}

async fn catalogue(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<CatalogueQuery>,
) -> Response {
    if !within_api_limit(&state, &headers, peer) {
        return too_many();
    }
    let kinds: Vec<Kind> = match query.kind.as_deref().unwrap_or("all") {
        "all" => akidev_core::sources::screens().kinds(),
        other => match Kind::parse(other) {
            Some(kind) => vec![kind],
            None => {
                return error(
                    StatusCode::BAD_REQUEST,
                    "kind must be anime, series, movie or all.",
                );
            }
        },
    };
    let sort = match query.sort.as_deref() {
        None => Sort::Popularity,
        Some(text) => match Sort::parse(text) {
            Some(sort) => sort,
            None => {
                return error(
                    StatusCode::BAD_REQUEST,
                    "sort must be popularity, trending, score, recent or title.",
                );
            }
        },
    };
    let genre = query
        .genre
        .filter(|genre| !genre.is_empty() && genre.len() <= 40);
    let page = query.page.unwrap_or(1).clamp(1, 500);
    let filters = Filters {
        sort: Some(sort),
        genre,
        page,
        per_page: PER_PAGE,
        ..Default::default()
    };

    let answers = futures::future::join_all(kinds.iter().map(|&kind| {
        let filters = filters.clone();
        async move { providers::list(kind, &filters).await }
    }))
    .await;
    let answered: Vec<_> = answers.into_iter().filter_map(Result::ok).collect();
    if answered.is_empty() {
        return error(StatusCode::BAD_GATEWAY, "No catalogue answered.");
    }
    let has_next = answered.iter().any(|page| page.has_next);
    let merged = search::interleave(
        answered.into_iter().map(|page| page.results).collect(),
        usize::MAX,
    );
    cached(
        CATALOGUE_CACHE,
        PageOut {
            results: media_list(&merged),
            has_next,
        },
    )
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    limit: Option<usize>,
}

async fn search_route(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Response {
    if !within_api_limit(&state, &headers, peer) {
        return too_many();
    }
    let term = query.q.unwrap_or_default();
    let term = term.trim();
    if term.is_empty() || term.chars().count() > 100 {
        return error(StatusCode::BAD_REQUEST, "q must be 1 to 100 characters.");
    }
    let limit = query.limit.unwrap_or(SEARCH_MAX).clamp(1, SEARCH_MAX);
    match search::search(term, &akidev_core::sources::screens().kinds(), limit).await {
        Ok(results) => cached(CATALOGUE_CACHE, json!({ "results": media_list(&results) })),
        Err(_) => error(StatusCode::BAD_GATEWAY, "No catalogue answered."),
    }
}

#[derive(Deserialize)]
struct FallbackQuery {
    q: Option<String>,
    kind: Option<String>,
    season: Option<String>,
    episode: Option<String>,
}

/// The header a request to the fallback search must carry. The `prowlarr` entry in the sources document
/// sets it, so an app that predates the `fallback` flag and asks every search is turned away at once.
pub const FALLBACK_HEADER: &str = "x-akidev-fallback";

/// What Prowlarr finds for a title, in the shape an indexer definition reads. The apps ask it only
/// when the other indexers found nothing worth opening, and say so with a header: an app that predates
/// that asks on every search, and is turned away here before it costs anything.
async fn fallback_search(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<FallbackQuery>,
) -> Response {
    let Some(fallback) = &state.fallback else {
        return error(StatusCode::NOT_FOUND, "There is no fallback search.");
    };
    if !headers.contains_key(FALLBACK_HEADER) {
        return error(
            StatusCode::BAD_REQUEST,
            "This search is for the apps' fallback.",
        );
    }
    let term = query.q.unwrap_or_default();
    let term = term.trim();
    if term.is_empty() || term.chars().count() > 100 {
        return error(StatusCode::BAD_REQUEST, "q must be 1 to 100 characters.");
    }
    // The apps send these empty for what has none (a film has no season).
    let number = |text: Option<String>| text.and_then(|text| text.parse::<u32>().ok());
    let (season, episode) = (number(query.season), number(query.episode));
    let kind = match query.kind.as_deref() {
        Some(name) => match Kind::parse(name) {
            Some(kind) => kind,
            None => return error(StatusCode::BAD_REQUEST, "That kind is not known."),
        },
        None => match (season, episode) {
            (Some(_), Some(_)) => Kind::Series,
            (None, Some(_)) => Kind::Anime,
            _ => Kind::Movie,
        },
    };
    if categories(kind).is_none() {
        return error(
            StatusCode::BAD_REQUEST,
            "There is no fallback search for that kind.",
        );
    }
    // A search made lately costs nothing, so it is not counted against the client.
    if let Some(results) = fallback.cached(term, kind, season, episode) {
        return found(results);
    }
    let client = client_of(&headers, Some(peer));
    if !state.limiter.allow(
        &client,
        "fallback",
        state.settings.play_limit * 3,
        Duration::from_secs(600),
    ) {
        return too_many();
    }
    match fallback.search(term, kind, season, episode).await {
        Ok(results) => found(results),
        Err(Failure::Busy) => error(StatusCode::SERVICE_UNAVAILABLE, "busy"),
        Err(Failure::RateLimited(retry)) => fallback_rate_limited(retry),
        Err(Failure::Failed) => error(StatusCode::BAD_GATEWAY, "The search failed."),
    }
}

fn fallback_rate_limited(retry: Option<u64>) -> Response {
    let mut response = error(
        StatusCode::TOO_MANY_REQUESTS,
        "The fallback provider is rate limited.",
    );
    response.headers_mut().insert(
        HeaderName::from_static("retry-after"),
        HeaderValue::from_str(&retry.unwrap_or(30).to_string()).unwrap(),
    );
    response
}

fn found(results: Vec<Hit>) -> Response {
    (
        [(header::CACHE_CONTROL, "private, max-age=300")],
        Json(json!({ "results": results })),
    )
        .into_response()
}

async fn title(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if !within_api_limit(&state, &headers, peer) {
        return too_many();
    }
    let Some(parsed) = media_id::parse(&id) else {
        return error(StatusCode::BAD_REQUEST, "That is not a media id.");
    };
    match providers::detail(&parsed.key()).await {
        Some(detail) => cached(TITLE_CACHE, DetailOut::from(&detail)),
        None => error(StatusCode::NOT_FOUND, "That title is not in the catalogue."),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayBody {
    id: String,
    #[serde(default)]
    hevc: bool,
    /// Where the viewer means to start, in seconds.
    start: Option<f64>,
    /// The selection id of a release picked from `/v1/releases`. It may also carry the file index
    /// of a source row within a pack. That one is played, and no other.
    release: Option<String>,
    /// Bare hashes or file-scoped selection ids that did not play, so the next best is found.
    #[serde(default)]
    skip: Vec<String>,
    /// The language code the viewer watches in (`hi`, `ta`): releases that name it come first.
    language: Option<String>,
}

/// The longest language code accepted.
const MAX_LANGUAGE_CODE: usize = 16;

/// The most releases a viewer may ask to skip.
const MOST_SKIPPED: usize = 24;
const MAX_PLAY_START: f64 = 12.0 * 60.0 * 60.0;
const MAX_PLAY_ID: usize = 128;
/// A link's id is its file name.
const MAX_LINK_ID: usize = 256;
const PLAY_BODY_LIMIT: usize = 4096;

impl PlayBody {
    fn validate(mut self) -> Result<Self, &'static str> {
        if self.id.is_empty() || self.id.len() > MAX_PLAY_ID {
            return Err("That is not an episode or a film.");
        }
        match media_id::parse(&self.id) {
            Some(parsed) if parsed.kind == Kind::Movie || parsed.episode.is_some() => {}
            _ => return Err("That is not an episode or a film."),
        }
        if self
            .start
            .is_some_and(|start| !start.is_finite() || !(0.0..=MAX_PLAY_START).contains(&start))
        {
            return Err("start must be between 0 and 43200 seconds.");
        }
        if let Some(release) = &mut self.release {
            *release = selection_id(release).ok_or("That release selection is not valid.")?;
        }
        if self.skip.len() > MOST_SKIPPED {
            return Err("skip must be a short list of release selection ids.");
        }
        for selection in &mut self.skip {
            *selection = selection_id(selection)
                .ok_or("skip must be a short list of release selection ids.")?;
        }
        let mut seen = std::collections::HashSet::new();
        self.skip.retain(|hash| seen.insert(hash.clone()));
        if let Some(language) = &self.language
            && (language.is_empty()
                || language.len() > MAX_LANGUAGE_CODE
                || !language
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
        {
            return Err("language must be a short language code.");
        }
        Ok(self)
    }
}

/// A release selection as the rest of the server writes it, or a download link's id as it is.
fn selection_id(id: &str) -> Option<String> {
    if links::is_link(id) {
        return (id.len() <= MAX_LINK_ID).then(|| id.to_string());
    }
    let (hash, file_idx) = Release::parse_selection_id(id)?;
    Some(match file_idx {
        Some(file_idx) => format!("{hash}:{file_idx}"),
        None => hash,
    })
}

fn valid_play_body(
    body: Result<Json<PlayBody>, axum::extract::rejection::JsonRejection>,
) -> Result<PlayBody, Box<Response>> {
    let Json(body) = body
        .map_err(|rejection| Box::new(error(rejection.status(), "Invalid play request JSON.")))?;
    body.validate()
        .map_err(|message| Box::new(error(StatusCode::BAD_REQUEST, message)))
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod play_request_tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    // Production JSON extraction/validation seam, without a player or external services.
    async fn boundary(
        body: Result<Json<PlayBody>, axum::extract::rejection::JsonRejection>,
    ) -> Response {
        match valid_play_body(body) {
            Ok(body) => {
                Json(json!({"start": body.start, "release": body.release, "skip": body.skip, "language": body.language}))
                    .into_response()
            }
            Err(response) => *response,
        }
    }

    async fn send(body: String, content_type: &str) -> (StatusCode, serde_json::Value) {
        let router = Router::new().route(
            "/v1/play",
            post(boundary).layer(DefaultBodyLimit::max(PLAY_BODY_LIMIT)),
        );
        let response = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/play")
                    .header(header::CONTENT_TYPE, content_type)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn play_json_rejections_are_generic_and_preserve_status() {
        for (body, content_type, status) in [
            ("{", "application/json", StatusCode::BAD_REQUEST),
            (
                r#"{"id":"movie-1","secret_field":"private"}"#,
                "application/json",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            (
                r#"{"id":1}"#,
                "application/json",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            (
                r#"{"id":"movie-1","hevc":"yes"}"#,
                "application/json",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            (
                r#"{"id":"movie-1"}"#,
                "text/plain",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ),
        ] {
            let (actual, message) = send(body.into(), content_type).await;
            assert_eq!(actual, status);
            assert_eq!(message, json!({"error": "Invalid play request JSON."}));
        }
        let (status, message) = send(" ".repeat(PLAY_BODY_LIMIT + 1), "application/json").await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(message, json!({"error": "Invalid play request JSON."}));
    }

    #[tokio::test]
    async fn play_start_and_id_bounds_are_enforced() {
        for start in [0.0, MAX_PLAY_START] {
            assert_eq!(
                send(
                    json!({"id":"movie-1", "start":start}).to_string(),
                    "application/json"
                )
                .await
                .0,
                StatusCode::OK
            );
        }
        for start in [-0.001, MAX_PLAY_START + 0.001] {
            assert_eq!(
                send(
                    json!({"id":"movie-1", "start":start}).to_string(),
                    "application/json"
                )
                .await
                .0,
                StatusCode::BAD_REQUEST
            );
        }
        // A download link's id is sent back as it was given, to retry and to follow a party.
        let link = "link:Show.S20E02.1080p.mkv";
        assert_eq!(
            send(
                json!({"id":"series-1-s20e2", "release":link, "skip":[link]}).to_string(),
                "application/json"
            )
            .await
            .0,
            StatusCode::OK
        );
        assert_eq!(
            send(
                json!({"id":"series-1-s20e2", "release":format!("link:{}", "a".repeat(MAX_LINK_ID))})
                    .to_string(),
                "application/json"
            )
            .await
            .0,
            StatusCode::BAD_REQUEST
        );
        for start in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut body: PlayBody = serde_json::from_str(r#"{"id":"movie-1"}"#).unwrap();
            body.start = Some(start);
            assert!(body.validate().is_err());
        }
        for id in [
            "".into(),
            "anime-1".into(),
            "movie-1-ep1".into(),
            format!("movie-{}", "a".repeat(MAX_PLAY_ID)),
        ] {
            assert_eq!(
                send(json!({"id":id}).to_string(), "application/json")
                    .await
                    .0,
                StatusCode::BAD_REQUEST
            );
        }
        assert_eq!(
            send(
                json!({"id":format!("movie-{}", "a".repeat(MAX_PLAY_ID - 6))}).to_string(),
                "application/json"
            )
            .await
            .0,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn play_hashes_are_validated_normalized_and_deduplicated() {
        let upper = "ABCDEF0123".repeat(4);
        let lower = upper.to_ascii_lowercase();
        let (status, body) = send(
            json!({"id":"movie-1", "release":upper, "skip":[upper, lower]}).to_string(),
            "application/json",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["release"], lower);
        assert_eq!(body["skip"], json!([lower]));
        let (status, body) = send(
            json!({"id":"movie-1", "release":format!("{upper}:0"), "skip":[format!("{upper}:0")]})
                .to_string(),
            "application/json",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["release"], format!("{lower}:0"));
        assert_eq!(body["skip"], json!([format!("{lower}:0")]));
        for bad in [
            "a".repeat(39),
            "a".repeat(41),
            "g".repeat(40),
            format!(" {}", "a".repeat(40)),
        ] {
            for value in [
                json!({"id":"movie-1", "release":bad}),
                json!({"id":"movie-1", "skip":[bad]}),
            ] {
                assert_eq!(
                    send(value.to_string(), "application/json").await.0,
                    StatusCode::BAD_REQUEST
                );
            }
        }
        for (count, expected) in [
            (MOST_SKIPPED, StatusCode::OK),
            (MOST_SKIPPED + 1, StatusCode::BAD_REQUEST),
        ] {
            assert_eq!(
                send(
                    json!({"id":"movie-1", "skip":vec!["a".repeat(40); count]}).to_string(),
                    "application/json"
                )
                .await
                .0,
                expected
            );
        }
    }

    #[tokio::test]
    async fn a_language_is_a_short_code_or_the_request_is_refused() {
        for (language, expected) in [
            ("hi", StatusCode::OK),
            ("pt-BR", StatusCode::OK),
            ("", StatusCode::BAD_REQUEST),
            ("hindi hindi hindi", StatusCode::BAD_REQUEST),
            ("h!", StatusCode::BAD_REQUEST),
            (&"a".repeat(MAX_LANGUAGE_CODE + 1), StatusCode::BAD_REQUEST),
        ] {
            let body = json!({"id":"movie-1", "language": language}).to_string();
            assert_eq!(
                send(body, "application/json").await.0,
                expected,
                "{language}"
            );
        }
    }
}

async fn play(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<PlayBody>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let body = match valid_play_body(body) {
        Ok(body) => body,
        Err(response) => return *response,
    };
    let client = client_of(&headers, Some(peer));
    if !state.limiter.allow(
        &client,
        "play",
        state.settings.play_limit,
        Duration::from_secs(600),
    ) {
        return too_many();
    }
    if state
        .usage
        .used_up(&client, state.settings.max_stream_bytes_per_day)
    {
        return daily_limit();
    }
    match state
        .player
        .play(
            &body.id,
            body.hevc,
            body.start,
            body.release,
            body.skip,
            body.language,
        )
        .await
    {
        Outcome::Ready(ready) => {
            // What the title says of its language, so the page can tell a viewer who asked for one
            // whether this is it.
            let mut value = serde_json::to_value(&ready).unwrap_or_default();
            value["languages"] = json!(akidev_core::languages::named_in(&ready.release));
            ([(header::CACHE_CONTROL, "no-store")], Json(value)).into_response()
        }
        Outcome::Failed(reason) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "available": false, "reason": reason, "retry": true })),
        )
            .into_response(),
        Outcome::Unavailable(reason) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "available": false, "reason": reason })),
        )
            .into_response(),
        Outcome::Busy => error(StatusCode::SERVICE_UNAVAILABLE, "busy"),
    }
}

/// What an episode or a film can be played from, for a viewer to pick. Which of them the debrid
/// service holds is said, because those start at once and the others wait for a swarm.
async fn releases(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<IdQuery>,
) -> Response {
    let client = client_of(&headers, Some(peer));
    // Finding them searches every indexer the first time, so this has an allowance like a play.
    if !state.limiter.allow(
        &client,
        "releases",
        state.settings.play_limit * 2,
        Duration::from_secs(600),
    ) {
        return too_many();
    }
    match media_id::parse(&query.id) {
        Some(parsed) if parsed.kind == Kind::Movie || parsed.episode.is_some() => {}
        _ => return error(StatusCode::BAD_REQUEST, "That is not an episode or a film."),
    }
    match state.player.releases(&query.id).await {
        Ok((choices, held)) => {
            let list: Vec<serde_json::Value> = choices
                .into_iter()
                .map(|choice| {
                    let cached = held.as_ref().map(|held| {
                        Release::parse_selection_id(&choice.id)
                            .is_some_and(|(hash, _)| held.contains(&hash))
                    });
                    let mut value = serde_json::to_value(&choice).unwrap_or_default();
                    value["cached"] = json!(cached);
                    value
                })
                .collect();
            // Searches are kept for ten minutes in the library, so a short life here is enough.
            (
                [(header::CACHE_CONTROL, "private, max-age=120")],
                Json(json!({ "releases": list })),
            )
                .into_response()
        }
        Err(reason) => error(StatusCode::NOT_FOUND, &reason),
    }
}

#[derive(Deserialize)]
struct IdQuery {
    id: String,
}

/// The subtitles there are for an episode or a film, a few per language, as a menu: where each came
/// from, what it is for, and an address on this server for the file as WebVTT.
async fn subtitle_list(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<IdQuery>,
) -> Response {
    if !within_api_limit(&state, &headers, peer) {
        return too_many();
    }
    let parsed = match media_id::parse(&query.id) {
        Some(parsed) if parsed.kind == Kind::Movie || parsed.episode.is_some() => parsed,
        _ => return error(StatusCode::BAD_REQUEST, "That is not an episode or a film."),
    };
    let Some(detail) = providers::detail(&parsed.key()).await else {
        return error(StatusCode::NOT_FOUND, "That title is not in the catalogue.");
    };
    let found = akidev_core::subtitles::find(
        &akidev_core::subtitles::query_for(&detail, &parsed),
        Duration::from_secs(8),
    )
    .await;
    let public = &state.settings.public_url;
    let mut list = Vec::with_capacity(found.len());
    for subtitle in found {
        let token = state.subs.register(&subtitle.url).await;
        list.push(json!({
            "id": subtitle.id,
            "provider": subtitle.provider,
            "lang": subtitle.lang,
            "language": subtitle.language,
            "label": subtitle.label,
            "hearing_impaired": subtitle.hearing_impaired,
            "url": format!("{public}/v1/subtitles/file/{token}.vtt"),
        }));
    }
    let policy = if list.is_empty() {
        // Nothing yet may be something soon, and a source that was down should not be remembered.
        "public, max-age=60"
    } else {
        "public, max-age=600, stale-while-revalidate=3600"
    };
    (
        [(header::CACHE_CONTROL, policy)],
        Json(json!({ "subtitles": list })),
    )
        .into_response()
}

async fn subtitle_file(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> Response {
    if !within_api_limit(&state, &headers, peer) {
        return too_many();
    }
    let token = token.strip_suffix(".vtt").unwrap_or(&token);
    match state.subs.vtt(token).await {
        Ok(text) => (
            [
                (header::CONTENT_TYPE, "text/vtt; charset=utf-8"),
                // A file never changes under its token, so it is kept for good.
                (header::CACHE_CONTROL, "public, max-age=604800, immutable"),
            ],
            text,
        )
            .into_response(),
        Err(crate::subs::Error::Unknown) => error(
            StatusCode::NOT_FOUND,
            "That subtitle is not listed. Ask for the list again.",
        ),
        Err(crate::subs::Error::Unavailable) => error(
            StatusCode::BAD_GATEWAY,
            "The subtitle could not be fetched.",
        ),
    }
}

// A watch party: see party.rs. Everything here is the first message each way between two devices.

/// The host's secret, from `Authorization: Bearer <token>`.
fn bearer(headers: &HeaderMap) -> &str {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or("")
}

fn no_such_party() -> Response {
    error(
        StatusCode::NOT_FOUND,
        "That party has ended or never existed.",
    )
}

fn not_the_host() -> Response {
    error(StatusCode::UNAUTHORIZED, "Only the host can do that.")
}

#[derive(Deserialize)]
struct OfferBody {
    offer: String,
}

#[derive(Deserialize)]
struct AnswerBody {
    answer: String,
}

fn sdp_ok(sdp: &str) -> bool {
    !sdp.is_empty() && sdp.len() <= party::MAX_SDP
}

async fn party_create(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let client = client_of(&headers, Some(peer));
    if !state
        .limiter
        .allow(&client, "party-create", 20, Duration::from_secs(3600))
    {
        return too_many();
    }
    let Some(created) = state.parties.create(&client) else {
        return error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Too many parties are open right now. Try again later.",
        );
    };
    Json(json!({
        "code": created.code,
        "host_token": created.host_token,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct RegisterBody {
    host_token: String,
}

/// The host opens its party again under the same code: the server forgot it (a restart, or the host's
/// device slept), or the page was reloaded and the code and token were kept.
async fn party_register(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(body): Json<RegisterBody>,
) -> Response {
    let client = client_of(&headers, Some(peer));
    if !state
        .limiter
        .allow(&client, "party-register", 60, Duration::from_secs(3600))
    {
        return too_many();
    }
    match state.parties.register(&client, &code, &body.host_token) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(party::NotRegistered::Malformed) => error(
            StatusCode::BAD_REQUEST,
            "That is not a party code and token.",
        ),
        // Finding out that a code is in use is a guess at a party, and counts as one.
        Err(party::NotRegistered::Taken) => {
            if guessing(&state, &headers, peer) {
                return too_many();
            }
            error(StatusCode::CONFLICT, "That code belongs to another party.")
        }
        Err(party::NotRegistered::TooMany) => error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Too many parties are open right now. Try again later.",
        ),
    }
}

/// A client that asks about codes that are not parties, faster than any person would, is guessing
/// them. Asking about a party that exists, as every guest and host does while connecting, does not
/// count.
fn guessing(state: &AppState, headers: &HeaderMap, peer: SocketAddr) -> bool {
    let client = client_of(headers, Some(peer));
    !state
        .limiter
        .allow(&client, "party-miss", 30, Duration::from_secs(600))
}

async fn party_ice(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(code): Path<String>,
) -> Response {
    if !state.parties.exists(&code) {
        return if guessing(&state, &headers, peer) {
            too_many()
        } else {
            no_such_party()
        };
    }
    let servers = party::ice_servers(&state.settings).await;
    Json(json!({ "ice_servers": servers })).into_response()
}

async fn party_join(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(body): Json<OfferBody>,
) -> Response {
    let client = client_of(&headers, Some(peer));
    if !state
        .limiter
        .allow(&client, "party-join", 60, Duration::from_secs(600))
    {
        return too_many();
    }
    if !sdp_ok(&body.offer) {
        return error(StatusCode::BAD_REQUEST, "That is not a connection offer.");
    }
    if !state.parties.exists(&code) {
        return no_such_party();
    }
    match state.parties.join(&code, body.offer) {
        Some(guest) => Json(json!({ "guest": guest })).into_response(),
        None => error(StatusCode::CONFLICT, "That party is full."),
    }
}

#[derive(Deserialize)]
struct OffersQuery {
    /// The guests the host has a connection to, comma separated.
    active: Option<String>,
}

async fn party_offers(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Query(query): Query<OffersQuery>,
    headers: HeaderMap,
) -> Response {
    let active: Option<Vec<String>> = query.active.map(|list| {
        list.split(',')
            .filter(|id| !id.is_empty() && id.len() <= 32)
            .take(party::MAX_GUESTS * 2)
            .map(str::to_string)
            .collect()
    });
    match state
        .parties
        .take_offers(&code, bearer(&headers), active.as_deref())
        .await
    {
        Some(offers) => {
            let offers: Vec<_> = offers
                .into_iter()
                .map(|offer| json!({ "guest": offer.guest, "offer": offer.sdp }))
                .collect();
            Json(json!({ "offers": offers })).into_response()
        }
        None if state.parties.exists(&code) => not_the_host(),
        None => no_such_party(),
    }
}

async fn party_answer(
    State(state): State<AppState>,
    Path((code, guest)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<AnswerBody>,
) -> Response {
    if !sdp_ok(&body.answer) {
        return error(StatusCode::BAD_REQUEST, "That is not a connection answer.");
    }
    match state
        .parties
        .answer(&code, bearer(&headers), &guest, body.answer)
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(party::Refused::NoParty) => no_such_party(),
        Err(party::Refused::NotTheHost) => not_the_host(),
        Err(party::Refused::NoGuest) => error(StatusCode::NOT_FOUND, "No such guest."),
    }
}

/// The host's answer to a guest's offer. 204 when it has not come yet: ask again.
async fn party_take_answer(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path((code, guest)): Path<(String, String)>,
) -> Response {
    match state.parties.take_answer(&code, &guest).await {
        Some(Some(answer)) => Json(json!({ "answer": answer })).into_response(),
        Some(None) => StatusCode::NO_CONTENT.into_response(),
        None if guessing(&state, &headers, peer) => too_many(),
        None => no_such_party(),
    }
}

async fn party_guest_gone(
    State(state): State<AppState>,
    Path((code, guest)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    if !state.parties.is_host(&code, bearer(&headers)) {
        return not_the_host();
    }
    state.parties.guest_gone(&code, &guest);
    StatusCode::NO_CONTENT.into_response()
}

async fn party_end(
    State(state): State<AppState>,
    Path(code): Path<String>,
    headers: HeaderMap,
) -> Response {
    if state.parties.end(&code, bearer(&headers)) {
        StatusCode::NO_CONTENT.into_response()
    } else {
        not_the_host()
    }
}
