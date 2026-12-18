//! The lists of titles that people talk about. A daily job reads Reddit and Instagram, matches the titles on
//! AniList and signs the result with a key that is written into this file. The app shows the lists to a person
//! who added Akidev's own source list, and nobody else.

use crate::{date, http::client, http::read_capped, repo};
use anyhow::{Context, bail, ensure};
use serde::{Deserialize, Serialize};
use url::Url;

/// The address of Akidev's own source list. A person who added it sees the picks, and the picks are next to it.
pub const AKIDEV_LIST: &str = "https://sources.akidev.live/read/v1/";
/// The public half of the key the job signs with. It is fixed here: a key that the file named for itself would prove nothing.
pub const KEY: &str = "321c838747a6593258dafb0c1808218215b9fcb3d3c63de1e5bd3ce20bbd1f89";
const MAX_FILE: usize = 256 * 1024;
const SCHEMA: u32 = 1;
/// The genre index has its own schema, so an old app that reads `picks.json` never reads it by mistake.
const GENRES_SCHEMA: u32 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Picks {
    pub schema: u32,
    pub generated: String,
    pub lists: Vec<PickList>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PickList {
    pub id: String,
    pub title: String,
    pub picks: Vec<Pick>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pick {
    pub anilist: u64,
    pub title: String,
    /// Other names the same series goes by, for finding it in a source.
    #[serde(default)]
    pub names: Vec<String>,
    pub kind: String,
    /// A short plain-text synopsis (300 characters at most).
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub rating: Option<u32>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub mentions: u32,
    #[serde(default)]
    pub sources: Vec<PickSource>,
}

/// Where people talked about a title: a Reddit thread or an Instagram reel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PickSource {
    pub kind: String,
    pub label: String,
    pub url: String,
}

/// The genres that have a file of their own (`picks-genres.json`), in the order to show them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Genres {
    pub schema: u32,
    pub generated: String,
    pub genres: Vec<Genre>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Genre {
    pub id: String,
    pub title: String,
    pub count: u32,
    pub file: String,
}

impl Picks {
    /// When the lists were made, as milliseconds since the epoch.
    pub fn generated_ms(&self) -> Option<i64> {
        date::parse(&self.generated, &["iso".to_string()], 0)
    }
}

/// Checks the signature and the shape of a file, and drops what a person should not be shown or sent to:
/// a cover that is not an AniList picture, a link that is not Reddit or Instagram, a title with no text.
pub fn parse(bytes: &[u8], signature_hex: &str, key_hex: &str) -> anyhow::Result<Picks> {
    ensure!(bytes.len() <= MAX_FILE, "the picks file is too big");
    repo::verify(bytes, signature_hex, key_hex)?;
    let mut picks: Picks = serde_json::from_slice(bytes).context("the picks file is not valid")?;
    ensure!(picks.schema == SCHEMA, "the picks file is from a newer app");
    clean(&mut picks);
    Ok(picks)
}

/// A genre id goes into an address, so it is only letters, digits and dashes.
pub fn genre_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn genre_file(id: &str) -> String {
    format!("picks-genre-{id}.json")
}

/// Checks the signature and the shape of the genre index. A genre whose id or file name is odd is dropped.
pub fn parse_genres(bytes: &[u8], signature_hex: &str, key_hex: &str) -> anyhow::Result<Genres> {
    ensure!(bytes.len() <= MAX_FILE, "the genre file is too big");
    repo::verify(bytes, signature_hex, key_hex)?;
    parse_genres_kept(std::str::from_utf8(bytes)?)
}

/// Reads an index that was checked before and kept on this device.
pub fn parse_genres_kept(text: &str) -> anyhow::Result<Genres> {
    let mut genres: Genres = serde_json::from_str(text).context("the genre file is not valid")?;
    ensure!(
        genres.schema == GENRES_SCHEMA,
        "the genre file is from a newer app"
    );
    genres.genres.retain(|g| {
        genre_id_ok(&g.id)
            && g.file == genre_file(&g.id)
            && !g.title.trim().is_empty()
            && g.title.len() <= 60
    });
    genres.genres.truncate(40);
    Ok(genres)
}

/// Reads one genre file: it must hold exactly one list, and that list must be the genre that was asked for.
/// The signature does not tie a file to its address, so this check does.
pub fn parse_genre(
    bytes: &[u8],
    signature_hex: &str,
    key_hex: &str,
    id: &str,
) -> anyhow::Result<PickList> {
    ensure!(genre_id_ok(id), "that is not a genre");
    let picks = parse(bytes, signature_hex, key_hex)?;
    one_list(picks, id)
}

/// Reads a genre file that was checked before and kept on this device.
pub fn parse_genre_kept(text: &str, id: &str) -> anyhow::Result<PickList> {
    ensure!(genre_id_ok(id), "that is not a genre");
    one_list(parse_kept(text)?, id)
}

fn one_list(picks: Picks, id: &str) -> anyhow::Result<PickList> {
    ensure!(
        picks.lists.len() == 1 && picks.lists[0].id == id,
        "the file is not the {id} list"
    );
    Ok(picks.lists.into_iter().next().expect("one list"))
}

/// Reads a copy that was checked before and kept on this device.
pub fn parse_kept(text: &str) -> anyhow::Result<Picks> {
    let mut picks: Picks = serde_json::from_str(text).context("the kept picks are not valid")?;
    clean(&mut picks);
    Ok(picks)
}

fn clean(picks: &mut Picks) {
    for list in &mut picks.lists {
        list.picks
            .retain(|p| !p.title.trim().is_empty() && p.title.len() <= 200);
        for pick in &mut list.picks {
            pick.summary = pick
                .summary
                .take()
                .map(|text| text.chars().take(400).collect::<String>())
                .filter(|text| !text.trim().is_empty());
            pick.names
                .retain(|n| !n.trim().is_empty() && n.len() <= 200);
            pick.names.truncate(6);
            pick.tags.truncate(6);
            if !pick
                .cover
                .as_deref()
                .is_some_and(|url| host_ok(url, &["anilist.co"]))
            {
                pick.cover = None;
            }
            pick.sources
                .retain(|s| host_ok(&s.url, &["reddit.com", "instagram.com"]));
            pick.sources.truncate(3);
        }
    }
    picks.lists.retain(|l| !l.picks.is_empty());
}

/// Where people talk about a pick, in one short line: `r/manhwa · Instagram`, and `+1` when more than two places do.
pub fn from_line(sources: &[PickSource]) -> String {
    let mut places: Vec<String> = Vec::new();
    for source in sources {
        let place = if source.kind == "instagram" {
            "Instagram".to_string()
        } else {
            source.label.clone()
        };
        if !places.contains(&place) {
            places.push(place);
        }
    }
    let mut line = places
        .iter()
        .take(2)
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ");
    if places.len() > 2 {
        line.push_str(&format!(" +{}", places.len() - 2));
    }
    line
}

/// An https address on one of the sites (or a part of one of them).
fn host_ok(url: &str, sites: &[&str]) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    url.scheme() == "https"
        && url.host_str().is_some_and(|host| {
            sites
                .iter()
                .any(|s| host == *s || host.ends_with(&format!(".{s}")))
        })
}

/// Reads and checks the picks next to a source list. `base` is the list's address, which ends in `/`.
/// Returns the text to keep and the picks.
pub async fn fetch(base: &str) -> anyhow::Result<(String, Picks)> {
    let url = format!("{base}picks.json");
    let bytes = get(&url, MAX_FILE).await?;
    let signature = get(&format!("{url}.sig"), 4096).await?;
    let picks = parse(&bytes, &String::from_utf8_lossy(&signature), KEY)?;
    Ok((String::from_utf8(bytes)?, picks))
}

/// Reads and checks the genre index next to a source list. Returns the text to keep and the index.
pub async fn fetch_genres(base: &str) -> anyhow::Result<(String, Genres)> {
    let url = format!("{base}picks-genres.json");
    let bytes = get(&url, MAX_FILE).await?;
    let signature = get(&format!("{url}.sig"), 4096).await?;
    let genres = parse_genres(&bytes, &String::from_utf8_lossy(&signature), KEY)?;
    Ok((String::from_utf8(bytes)?, genres))
}

/// Reads and checks one genre file. Returns the text to keep and the list.
pub async fn fetch_genre(base: &str, id: &str) -> anyhow::Result<(String, PickList)> {
    ensure!(genre_id_ok(id), "that is not a genre");
    let url = format!("{base}{}", genre_file(id));
    let bytes = get(&url, MAX_FILE).await?;
    let signature = get(&format!("{url}.sig"), 4096).await?;
    let list = parse_genre(&bytes, &String::from_utf8_lossy(&signature), KEY, id)?;
    Ok((String::from_utf8(bytes)?, list))
}

async fn get(url: &str, max: usize) -> anyhow::Result<Vec<u8>> {
    let response = client()
        .get(url)
        .send()
        .await
        .with_context(|| format!("could not reach {url}"))?;
    if !response.status().is_success() {
        bail!("{url} answered {}", response.status());
    }
    read_capped(response, max).await
}

/// How alike two names are, 0 to 1 (Dice coefficient on pairs of letters). The job uses the same test.
fn similarity(a: &str, b: &str) -> f64 {
    let letters = |text: &str| -> Vec<char> {
        text.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    };
    let (a, b) = (letters(a), letters(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    if a.len() < 2 || b.len() < 2 {
        return 0.0;
    }
    let mut pairs = std::collections::HashMap::new();
    for pair in a.windows(2) {
        *pairs.entry((pair[0], pair[1])).or_insert(0) += 1;
    }
    let mut shared = 0;
    for pair in b.windows(2) {
        if let Some(count) = pairs.get_mut(&(pair[0], pair[1])).filter(|c| **c > 0) {
            *count -= 1;
            shared += 1;
        }
    }
    2.0 * shared as f64 / (a.len() + b.len() - 2) as f64
}

/// What a source's title says about a pick: its own title with the labels taken out, whether it is the same title, and the labels.
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub title: String,
    /// The same title (after cleaning). Otherwise it is a close one.
    pub exact: bool,
    /// Words that were in brackets in the source's title, such as `Volumes` or `Novel`.
    pub labels: Vec<String>,
}

/// Bracket words that are shown as a label and taken out of the title. Other bracket text stays in the title.
const LABELS: &[(&str, &str)] = &[
    ("volume", "Volumes"),
    ("volumes", "Volumes"),
    ("vol", "Volumes"),
    ("tankobon", "Volumes"),
    ("novel", "Novel"),
    ("light novel", "Novel"),
    ("official", "Official"),
    ("licensed", "Official"),
    ("colored", "Colour"),
    ("colour", "Colour"),
    ("color", "Colour"),
    ("full color", "Colour"),
    ("full colour", "Colour"),
    ("uncensored", "Uncensored"),
    ("en", "English"),
    ("english", "English"),
    ("spanish", "Spanish"),
    ("portuguese", "Portuguese"),
    ("french", "French"),
    ("indonesian", "Indonesian"),
    ("raw", "Raw"),
];

/// Takes known bracket words out of a title. Returns the clean title and the labels.
fn split_labels(title: &str) -> (String, Vec<String>) {
    let mut clean = String::new();
    let mut labels: Vec<String> = Vec::new();
    let mut rest = title;
    while let Some(open) = rest.find(['(', '[']) {
        let closer = if rest[open..].starts_with('(') {
            ')'
        } else {
            ']'
        };
        let Some(close) = rest[open..].find(closer).map(|at| open + at) else {
            break;
        };
        let inside = rest[open + 1..close].trim().to_lowercase().replace('.', "");
        clean.push_str(&rest[..open]);
        match LABELS.iter().find(|(word, _)| *word == inside) {
            Some((_, label)) => {
                if !labels.iter().any(|known| known == label) {
                    labels.push(label.to_string());
                }
            }
            None => clean.push_str(&rest[open..=close]),
        }
        rest = &rest[close + 1..];
    }
    clean.push_str(rest);
    (
        clean.split_whitespace().collect::<Vec<_>>().join(" "),
        labels,
    )
}

/// Lower case, no apostrophes, only letters and digits with single spaces.
fn normal(text: &str) -> String {
    let text: String = text
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}'))
        .collect();
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The last word, when it is a number: `doom breaker 2` is another work than `doom breaker`.
fn trailing_number(text: &str) -> Option<&str> {
    text.rsplit(' ')
        .next()
        .filter(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()))
}

/// Whether a title a source returned is the title we look for (or one of its other names), and how sure.
/// The same title is exact. The same words with nothing added, or a letter-pair likeness of 0.8, is close.
/// A different trailing number, or words added after a colon, is another work and is not a match.
pub fn classify(wanted: &[String], found: &str) -> Option<Match> {
    let (title, labels) = split_labels(found);
    let seen = normal(&title);
    if seen.is_empty() {
        return None;
    }
    let names: Vec<(String, bool)> = wanted
        .iter()
        .map(|name| split_labels(name).0)
        .map(|name| (normal(&name), name.contains(':')))
        .filter(|(name, _)| !name.is_empty())
        .collect();
    if names.iter().any(|(name, _)| *name == seen) {
        return Some(Match {
            title,
            exact: true,
            labels,
        });
    }
    let close = names.iter().any(|(name, colon)| {
        trailing_number(name) == trailing_number(&seen)
            && (*colon || !title.contains(':'))
            && (similarity(name, &seen) >= 0.8
                || seen.starts_with(&format!("{name} "))
                || seen.starts_with(&format!("{name}s ")))
    });
    close.then_some(Match {
        title,
        exact: false,
        labels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> String {
        serde_json::json!({
            "schema": 1,
            "generated": "2026-12-12T18:06:20.642Z",
            "lists": [{
                "id": "new", "title": "New",
                "picks": [{
                    "anilist": 1, "title": "Doom Breaker", "names": ["Doombreaker"], "kind": "manhwa",
                    "cover": "https://s4.anilist.co/a.jpg", "mentions": 2,
                    "sources": [
                        {"kind": "reddit", "label": "r/manhwa", "url": "https://www.reddit.com/r/manhwa/comments/x"},
                        {"kind": "reddit", "label": "bad", "url": "https://evil.example/x"},
                        {"kind": "instagram", "label": "reel", "url": "http://www.instagram.com/reel/x"}
                    ]
                }, {"anilist": 2, "title": "  ", "kind": "manga"}]
            }, {"id": "empty", "title": "Empty", "picks": []}]
        })
        .to_string()
    }

    fn signed(text: &str) -> (Vec<u8>, String, String) {
        let (secret, public) = repo::generate_key().unwrap();
        (
            text.as_bytes().to_vec(),
            repo::sign(text.as_bytes(), &secret).unwrap(),
            public,
        )
    }

    #[test]
    fn a_signed_file_is_read_and_cleaned() {
        let (bytes, signature, key) = signed(&file());
        let picks = parse(&bytes, &signature, &key).unwrap();
        assert_eq!(picks.lists.len(), 1, "a list with no picks is dropped");
        let pick = &picks.lists[0].picks;
        assert_eq!(pick.len(), 1, "a pick with no title is dropped");
        assert_eq!(
            pick[0].sources.len(),
            1,
            "only an https link on Reddit or Instagram stays"
        );
        assert_eq!(
            pick[0].cover.as_deref(),
            Some("https://s4.anilist.co/a.jpg")
        );
        assert!(picks.generated_ms().unwrap() > 1_700_000_000_000);
    }

    #[test]
    fn a_changed_file_or_another_key_is_refused() {
        let (bytes, signature, key) = signed(&file());
        let mut changed = bytes.clone();
        changed.extend_from_slice(b" ");
        assert!(parse(&changed, &signature, &key).is_err());
        let (_, other) = repo::generate_key().unwrap();
        assert!(parse(&bytes, &signature, &other).is_err());
    }

    #[test]
    fn a_newer_schema_or_a_big_file_is_refused() {
        let (bytes, signature, key) = signed(&file().replace("\"schema\":1", "\"schema\":2"));
        assert!(parse(&bytes, &signature, &key).is_err());
        let big = format!("{}{}", file(), " ".repeat(MAX_FILE));
        let (bytes, signature, key) = signed(&big);
        assert!(parse(&bytes, &signature, &key).is_err());
    }

    #[test]
    fn a_cover_off_anilist_is_dropped() {
        let (bytes, signature, key) = signed(&file().replace("s4.anilist.co", "tracker.example"));
        assert_eq!(
            parse(&bytes, &signature, &key).unwrap().lists[0].picks[0].cover,
            None
        );
    }

    fn source(kind: &str, label: &str) -> PickSource {
        PickSource {
            kind: kind.to_string(),
            label: label.to_string(),
            url: "https://www.reddit.com/r/x".to_string(),
        }
    }

    #[test]
    fn the_from_line_names_two_places_and_counts_the_rest() {
        assert_eq!(from_line(&[]), "");
        assert_eq!(from_line(&[source("reddit", "r/manhwa")]), "r/manhwa");
        assert_eq!(
            from_line(&[
                source("reddit", "r/manhwa"),
                source("instagram", "Instagram reel"),
                source("instagram", "Instagram reel")
            ]),
            "r/manhwa · Instagram"
        );
        assert_eq!(
            from_line(&[
                source("reddit", "r/a"),
                source("reddit", "r/b"),
                source("instagram", "Instagram reel")
            ]),
            "r/a · r/b +1"
        );
    }

    fn wanted() -> Vec<String> {
        vec!["Doom Breaker".to_string(), "Doombreaker".to_string()]
    }

    #[test]
    fn the_same_title_is_exact_and_labels_come_out_of_it() {
        let found = classify(&wanted(), "DOOM-BREAKER!").unwrap();
        assert!(found.exact);
        let found = classify(&wanted(), "Doom Breaker (Volume)").unwrap();
        assert_eq!(
            (found.title.as_str(), found.exact, found.labels),
            ("Doom Breaker", true, vec!["Volumes".to_string()])
        );
        let found = classify(
            &["Tower of God".to_string()],
            "Tower of God [Official] (EN)",
        )
        .unwrap();
        assert_eq!(
            (found.title.as_str(), found.exact, found.labels),
            (
                "Tower of God",
                true,
                vec!["Official".to_string(), "English".to_string()]
            )
        );
    }

    #[test]
    fn a_title_with_more_words_is_close() {
        let found = classify(
            &["Omniscient Reader".to_string()],
            "Omniscient Reader's Viewpoint",
        )
        .unwrap();
        assert!(!found.exact);
        assert!(classify(&wanted(), "Doom Breaker Reborn").is_some());
        assert!(classify(&wanted(), "Doom Breakr").is_some_and(|m| !m.exact));
    }

    #[test]
    fn another_work_is_not_a_match() {
        assert_eq!(
            classify(&wanted(), "Doom Breaker 2"),
            None,
            "a different number is another series"
        );
        assert_eq!(
            classify(&["Solo Leveling".to_string()], "Solo Leveling: Ragnarok"),
            None,
            "a subtitle after a colon is a spin-off"
        );
        assert_eq!(classify(&wanted(), "Solo Leveling"), None);
        assert_eq!(classify(&wanted(), "  "), None);
        assert!(
            classify(&["Mob Psycho 100".to_string()], "Mob Psycho 100").is_some(),
            "a number that is part of the title"
        );
        assert!(
            classify(&["Re: Zero".to_string()], "Re: Zero Chapter").is_some(),
            "the wanted title has the colon too"
        );
    }

    #[test]
    fn unknown_bracket_words_stay_in_the_title() {
        let found = classify(&wanted(), "Doom Breaker (Remastered)");
        assert!(found.is_some_and(|m| m.title == "Doom Breaker (Remastered)" && !m.exact));
        assert_eq!(
            classify(&wanted(), "Doom Breaker (Season 2)"),
            None,
            "a season is another entry in a source"
        );
    }

    #[test]
    fn the_pinned_key_is_a_valid_public_key() {
        assert!(repo::verify(b"x", &"0".repeat(128), KEY).is_err());
        assert_eq!(KEY.len(), 64);
    }

    fn genre_file_text(id: &str) -> String {
        serde_json::json!({
            "schema": 1, "generated": "2026-12-18T20:13:25.335Z",
            "lists": [{"id": id, "title": "Romance", "picks": [
                {"anilist": 5, "title": "A", "kind": "manhwa"}]}]
        })
        .to_string()
    }

    fn genres_text() -> String {
        serde_json::json!({
            "schema": 2, "generated": "2026-12-18T20:13:25.335Z",
            "genres": [
                {"id": "romance", "title": "Romance", "count": 30, "file": "picks-genre-romance.json"},
                {"id": "../x", "title": "Bad id", "count": 1, "file": "picks-genre-../x.json"},
                {"id": "sports", "title": "Sports", "count": 25, "file": "other.json"},
                {"id": "sci-fi", "title": "Sci-Fi", "count": 30, "file": "picks-genre-sci-fi.json"}
            ]
        })
        .to_string()
    }

    #[test]
    fn the_genre_index_drops_an_odd_id_or_file_name() {
        let (bytes, signature, key) = signed(&genres_text());
        let genres = parse_genres(&bytes, &signature, &key).unwrap();
        let ids: Vec<&str> = genres.genres.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["romance", "sci-fi"]);
    }

    #[test]
    fn the_genre_index_needs_its_own_schema_and_a_good_signature() {
        let (bytes, signature, key) =
            signed(&genres_text().replace("\"schema\":2", "\"schema\":1"));
        assert!(parse_genres(&bytes, &signature, &key).is_err());
        // an old app's picks file is not an index
        let (bytes, signature, key) = signed(&file());
        assert!(parse_genres(&bytes, &signature, &key).is_err());
        let (bytes, signature, _) = signed(&genres_text());
        let (_, other) = repo::generate_key().unwrap();
        assert!(parse_genres(&bytes, &signature, &other).is_err());
    }

    #[test]
    fn a_genre_file_must_be_the_genre_that_was_asked_for() {
        let (bytes, signature, key) = signed(&genre_file_text("romance"));
        let list = parse_genre(&bytes, &signature, &key, "romance").unwrap();
        assert_eq!(list.picks.len(), 1);
        // a signed horror file served at the romance address is refused
        assert!(parse_genre(&bytes, &signature, &key, "horror").is_err());
        // a bad id is refused before anything is read
        assert!(parse_genre(&bytes, &signature, &key, "../romance").is_err());
        assert!(parse_genre(&bytes, &signature, &key, "").is_err());
    }

    #[test]
    fn a_genre_file_with_two_lists_or_none_is_refused() {
        let two = serde_json::json!({
            "schema": 1, "generated": "2026-12-18T20:13:25.335Z",
            "lists": [
                {"id": "romance", "title": "R", "picks": [{"anilist": 1, "title": "A", "kind": "manhwa"}]},
                {"id": "horror", "title": "H", "picks": [{"anilist": 2, "title": "B", "kind": "manhwa"}]}
            ]
        })
        .to_string();
        let (bytes, signature, key) = signed(&two);
        assert!(parse_genre(&bytes, &signature, &key, "romance").is_err());
        let none = genre_file_text("romance").replace("\"title\":\"A\"", "\"title\":\" \"");
        let (bytes, signature, key) = signed(&none);
        assert!(parse_genre(&bytes, &signature, &key, "romance").is_err());
    }

    #[test]
    fn a_kept_genre_file_is_checked_for_its_id_too() {
        assert!(parse_genre_kept(&genre_file_text("romance"), "romance").is_ok());
        assert!(parse_genre_kept(&genre_file_text("romance"), "horror").is_err());
    }
}
