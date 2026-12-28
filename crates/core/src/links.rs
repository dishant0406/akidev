//! Direct download links, for an episode that no torrent has. A source here is a Stremio addon: it
//! lists files by IMDb id, season and episode, and the player or the server reads one over HTTPS.
//! Asked only when nothing else could play, so a link is never a [`crate::model::Release`].

use std::sync::LazyLock;
use std::time::Duration;

use crate::definition::LinkDef;
use crate::media_id;
use crate::model::Kind;
use crate::releases::{Codec, parse_codec, parse_episode, parse_resolution, parse_season};

/// What a link's id starts with, which tells it from a torrent's info hash.
const PREFIX: &str = "link:";

/// An addon gathers its links as it is asked, so it can be slow.
const ASK_FOR: Duration = Duration::from_secs(20);
const SEARCH_FOR: Duration = Duration::from_secs(40);
const MAX_ANSWER: usize = 1 << 20;
const MAX_LINKS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Stays the same when the address changes, as signed addresses do, so it names the copy
    /// across a retry and between the devices of a watch party.
    pub id: String,
    pub title: String,
    pub url: String,
}

pub fn is_link(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// The IMDb id, season and episode of `id`, when it names an episode of a series.
fn episode_of(id: &str) -> Option<(String, u32, u32)> {
    let parsed = media_id::parse(id)?;
    let (Kind::Series, Some(season), Some(episode)) = (parsed.kind, parsed.season, parsed.episode)
    else {
        return None;
    };
    // A series id is the catalogue's IMDb id: "series-tt0445883".
    let key = parsed.key();
    let (_, imdb) = key.split_once('-')?;
    Some((imdb.to_string(), season, episode))
}

/// Whether a link could exist for `id`, so a film is not made to wait on a source that has none.
pub fn covers(id: &str) -> bool {
    episode_of(id).is_some() && !crate::sources::current().links.is_empty()
}

/// The links for one episode, best first. Empty for a film, or when no source has it or answers.
pub async fn find(id: &str) -> Vec<Link> {
    let Some((imdb, season, episode)) = episode_of(id) else {
        return Vec::new();
    };
    let sources = crate::sources::current();
    let mut links = Vec::new();
    for source in &sources.links {
        let url = source
            .url
            .replace("{imdb}", &imdb)
            .replace("{season}", &season.to_string())
            .replace("{episode}", &episode.to_string());
        match ask(&url).await {
            Ok(body) => links.extend(read(&body, source, season, episode)),
            Err(error) => tracing::warn!("[links] {}: {error:#}", source.name),
        }
    }
    links.sort_by_key(|link| preference(&link.title));
    links.truncate(MAX_LINKS);
    links
}

/// The first link for the episode that answers: the one called `only` if given, and never one of
/// `skip`.
pub async fn first(id: &str, only: Option<&str>, skip: &[String]) -> Option<Link> {
    let search = async {
        for link in find(id).await {
            if only.is_none_or(|only| link.id == only)
                && !skip.contains(&link.id)
                && size(&link.url).await.is_ok()
            {
                return Some(link);
            }
        }
        None
    };
    // The viewer is waiting, after the torrents have already had their turn.
    tokio::time::timeout(SEARCH_FOR, search)
        .await
        .ok()
        .flatten()
}

/// The length of the file behind `url`. Asked with a one byte range, because some hosts sign
/// their addresses for reading only, and because a host that ignores ranges cannot be seeked.
pub async fn size(url: &str) -> anyhow::Result<u64> {
    let response = direct()
        .get(url)
        .header(reqwest::header::RANGE, "bytes=0-0")
        .timeout(ASK_FOR)
        .send()
        .await
        // The address may carry a signature, so it stays out of the message.
        .map_err(|error| error.without_url())?;
    let status = response.status();
    if status.as_u16() != 206 {
        // A file host says in the body why it refused: a rate limit, or a captcha.
        let body = crate::http::read_capped(response, 1024)
            .await
            .unwrap_or_default();
        let why: String = String::from_utf8_lossy(&body).chars().take(200).collect();
        anyhow::bail!("the file host answered {status}: {why}");
    }
    response
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.rsplit_once('/'))
        .and_then(|(_, total)| total.parse().ok())
        .filter(|total| *total > 0)
        .ok_or_else(|| anyhow::anyhow!("the file host did not say how long the file is"))
}

/// Reads file hosts. It follows no redirect, which could leave the listed hosts, and has no total
/// timeout, which would cut a video off part way.
pub fn direct() -> &'static reqwest::Client {
    static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
        reqwest::Client::builder()
            .user_agent(crate::http::USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(Duration::from_secs(30))
            .build()
            .expect("http client builds")
    });
    &CLIENT
}

/// Whether a link is HTTPS and on one of `hosts` or a subdomain of one.
fn allowed(url: &str, hosts: &[String]) -> bool {
    let Ok(url) = reqwest::Url::parse(url) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && hosts.iter().any(|allowed| {
            host == allowed
                || host
                    .strip_suffix(allowed.as_str())
                    .is_some_and(|front| front.ends_with('.'))
        })
}

async fn ask(url: &str) -> anyhow::Result<Vec<u8>> {
    let response = crate::http::client()
        .get(url)
        .timeout(ASK_FOR)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| error.without_url())?;
    crate::http::read_capped(response, MAX_ANSWER).await
}

#[derive(serde::Deserialize)]
struct Answer {
    streams: Vec<Row>,
}

#[derive(serde::Deserialize)]
struct Row {
    #[serde(default)]
    url: String,
    #[serde(default)]
    description: String,
}

/// The rows of a Stremio answer that are a video file of exactly this episode on a listed host.
/// An addon also lists neighbouring episodes, so the file's own name decides.
fn read(body: &[u8], source: &LinkDef, season: u32, episode: u32) -> Vec<Link> {
    let Ok(answer) = serde_json::from_slice::<Answer>(body) else {
        tracing::warn!("[links] {}: the answer is not a stream list", source.name);
        return Vec::new();
    };
    answer
        .streams
        .into_iter()
        .filter(|row| allowed(&row.url, &source.files))
        .filter_map(|row| {
            let title = file_name(&row.description)?;
            (parse_season(&title) == Some(season) && parse_episode(&title) == Some(episode)).then(
                || Link {
                    id: format!("{PREFIX}{title}"),
                    title,
                    url: row.url,
                },
            )
        })
        .collect()
}

/// The video file a description names, without the "[host] [size]" tags before it.
fn file_name(description: &str) -> Option<String> {
    let mut name = description.lines().next()?.trim();
    while name.starts_with('[') {
        name = name.split_once(']')?.1.trim_start();
    }
    let lower = name.to_ascii_lowercase();
    [".mkv", ".mp4"]
        .iter()
        .any(|end| lower.ends_with(end))
        .then(|| name.to_string())
}

/// 1080p before 720p before the rest, with 4K last, and what every player decodes first.
fn preference(title: &str) -> (u8, bool) {
    let size = match parse_resolution(title) {
        Some(1080) => 0,
        Some(720) => 1,
        Some(2160) => 3,
        _ => 2,
    };
    let hard = matches!(parse_codec(title), Some(Codec::Hevc | Codec::Av1));
    (size, hard)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> LinkDef {
        LinkDef {
            id: "addon".into(),
            name: "Addon".into(),
            url: "https://addon.example/stream/series/{imdb}:{season}:{episode}.json".into(),
            files: vec!["files.example".into(), "r2.example".into()],
        }
    }

    fn answer(rows: &[(&str, &str)]) -> Vec<u8> {
        let streams: Vec<_> = rows
            .iter()
            .map(|(url, description)| serde_json::json!({"url": url, "description": description}))
            .collect();
        serde_json::json!({ "streams": streams })
            .to_string()
            .into_bytes()
    }

    #[test]
    fn only_a_video_of_the_asked_episode_on_a_listed_host_is_kept() {
        let body = answer(&[
            ("", "Click here to donate"),
            (
                "https://files.example/a",
                "[Files] [1 GB] Show.S20E02.1080p.x264.mkv\nHindi",
            ),
            (
                "https://bucket.r2.example/b",
                "[R2] Show.S20E02.720p.mp4\nHindi",
            ),
            // Another episode the addon lists alongside, a pack, an unlisted host, a look-alike
            // host and plain HTTP.
            ("https://files.example/c", "Show.S20E29.1080p.mkv"),
            ("https://files.example/d", "Show.S20E02.1080p.zip"),
            ("https://other.example/e", "Show.S20E02.1080p.mkv"),
            ("https://evilfiles.example/f", "Show.S20E02.1080p.mkv"),
            ("http://files.example/g", "Show.S20E02.1080p.mkv"),
            ("https://files.example/h", "Show.S19E02.1080p.mkv"),
        ]);
        let links = read(&body, &source(), 20, 2);
        let urls: Vec<_> = links.iter().map(|link| link.url.as_str()).collect();
        assert_eq!(
            urls,
            ["https://files.example/a", "https://bucket.r2.example/b"]
        );
        assert_eq!(links[0].title, "Show.S20E02.1080p.x264.mkv");
        assert_eq!(links[0].id, "link:Show.S20E02.1080p.x264.mkv");
        assert!(is_link(&links[0].id));
    }

    #[test]
    fn an_answer_that_is_not_a_stream_list_gives_nothing() {
        assert!(read(b"<html>blocked</html>", &source(), 1, 1).is_empty());
    }

    #[test]
    fn what_every_player_decodes_comes_first_and_4k_last() {
        let mut titles = [
            "a.2160p.mkv",
            "b.720p.mkv",
            "c.1080p.x265.mkv",
            "d.1080p.x264.mkv",
        ];
        titles.sort_by_key(|title| preference(title));
        assert_eq!(
            titles,
            [
                "d.1080p.x264.mkv",
                "c.1080p.x265.mkv",
                "b.720p.mkv",
                "a.2160p.mkv"
            ]
        );
    }

    #[test]
    fn only_an_episode_of_a_series_is_looked_up() {
        assert_eq!(
            episode_of("series-tt1281973-s20e2"),
            Some(("tt1281973".into(), 20, 2))
        );
        assert_eq!(episode_of("movie-tt0111161"), None);
        assert_eq!(episode_of("anime-21-e3"), None);
    }

    /// The real addon and file host. `cargo test -p akidev-core -- --ignored live_link`
    #[tokio::test]
    #[ignore = "uses the network"]
    async fn a_live_link_is_found_and_says_its_length() {
        let link = first("series-tt1281973-s20e2", None, &[])
            .await
            .expect("a link");
        assert!(
            size(&link.url).await.unwrap() > 100_000_000,
            "{}",
            link.title
        );
    }
}
