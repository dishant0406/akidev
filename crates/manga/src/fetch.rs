//! Making the requests: a polite rate, the cookies and user agent a challenge handed over, and a
//! stand-in that answers from recorded pages so a definition can be tested without its site.

use crate::http::{client, read_capped};
use anyhow::{Context, bail};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::OnceCell;

const MAX_BODY: usize = 8 * 1024 * 1024;

/// A browser user agent: most of these sites turn away anything that says it is a script. A clearance cookie
/// the person pastes in is tied to the user agent it was issued to, so `set_user_agent` can match it.
pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148";

#[derive(Debug, Clone)]
pub struct Req {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub form: Vec<(String, String)>,
    pub json: Option<Value>,
}

impl Req {
    /// The key a recorded answer is filed under.
    pub fn key(&self) -> String {
        format!("{} {}", self.method, self.url)
    }
}

/// The site asked for a check (Cloudflare, a captcha) instead of answering. The app has no browser to pass it
/// in, so it says the site is not supported from here and points to a server that can (see docs/plans/MANGA_PLAN.md).
#[derive(Debug, Clone)]
pub struct Challenge {
    pub url: String,
    pub status: u16,
}

impl std::fmt::Display for Challenge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} wants a check before it answers (status {})",
            self.url, self.status
        )
    }
}

impl std::error::Error for Challenge {}

/// The site answered, with a status that is not a success.
#[derive(Debug, Clone)]
pub struct Rejected {
    pub url: String,
    pub status: reqwest::StatusCode,
}

impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} answered {}", self.url, self.status)
    }
}

impl std::error::Error for Rejected {}

/// The site could not be reached at all: no network, a name that does not resolve, a refused connection.
#[derive(Debug, Clone)]
pub struct Unreachable {
    pub url: String,
    pub reason: String,
}

impl std::fmt::Display for Unreachable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "could not reach {}: {}", self.url, self.reason)
    }
}

impl std::error::Error for Unreachable {}

/// What one asker gets from an answer another asker waited for. The three errors the app tells apart keep their type;
/// any other keeps its words.
fn copy_of(error: &anyhow::Error) -> anyhow::Error {
    if let Some(challenge) = error.downcast_ref::<Challenge>() {
        return challenge.clone().into();
    }
    if let Some(rejected) = error.downcast_ref::<Rejected>() {
        return rejected.clone().into();
    }
    if let Some(unreachable) = error.downcast_ref::<Unreachable>() {
        return unreachable.clone().into();
    }
    anyhow::anyhow!("{error:#}")
}

/// An error with everything beneath it ("error sending request: connection refused"): the top line alone says nothing.
fn cause(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut inner = error.source();
    while let Some(next) = inner {
        text.push_str(": ");
        text.push_str(&next.to_string());
        inner = next.source();
    }
    text
}

enum Transport {
    Live,
    /// Recorded answers by `Req::key`, and the requests that were made.
    Recorded {
        answers: HashMap<String, String>,
        seen: Mutex<Vec<String>>,
    },
    /// Asks the site for real and keeps every answer, to make fixtures from.
    Recording {
        taken: Mutex<Vec<(String, String)>>,
    },
}

/// The answer to a page being asked for: nothing until the first asker has it, then the same for every asker.
type Waited = OnceCell<Result<String, Arc<anyhow::Error>>>;

pub struct Fetcher {
    transport: Transport,
    gap: Duration,
    next_slot: Mutex<Instant>,
    cookies: Mutex<BTreeMap<String, String>>,
    user_agent: Mutex<String>,
    /// Plain GETs being asked for right now, each with the answer its askers wait for.
    asking: Mutex<HashMap<String, Arc<Waited>>>,
}

/// Marks only a check page carries. A Cloudflare interstitial is served as 403 and 503 and also as a plain 200, so these are
/// believed at any status: without that an interstitial reads as "the site changed", which blames the definition.
const STRONG_MARKS: [&str; 2] = ["cf-chl", "cf_chl_opt"];

/// Marks that also sit on ordinary pages: `challenge-platform` is the address of the script Cloudflare adds to normal pages
/// to detect bots, and `turnstile` is a widget a login or comment form embeds. They only count when the status already
/// says the request was refused.
const WEAK_MARKS: [&str; 4] = ["challenge-platform", "turnstile", "ddos-guard", "captcha"];

/// The titles check pages have.
const CHECK_TITLES: [&str; 3] = ["just a moment", "attention required", "ddos-guard"];

fn looks_like_challenge(status: u16, body: &str) -> bool {
    let body = body.to_lowercase();
    if STRONG_MARKS.iter().any(|mark| body.contains(mark)) {
        return true;
    }
    let title = body
        .split("<title>")
        .nth(1)
        .and_then(|rest| rest.split("</title>").next())
        .unwrap_or_default();
    if CHECK_TITLES.iter().any(|check| title.contains(check)) {
        return true;
    }
    matches!(status, 403 | 429 | 503) && WEAK_MARKS.iter().any(|mark| body.contains(mark))
}

impl Fetcher {
    pub fn live(rate_per_second: Option<f64>) -> Fetcher {
        Fetcher::new(Transport::Live, rate_per_second)
    }

    /// A live fetcher that remembers each answer (see `taken`).
    pub fn recording(rate_per_second: Option<f64>) -> Fetcher {
        Fetcher::new(
            Transport::Recording {
                taken: Mutex::new(Vec::new()),
            },
            rate_per_second,
        )
    }

    /// What a recording fetcher was answered, as (request key, body) in the order asked, once each.
    pub fn taken(&self) -> Vec<(String, String)> {
        match &self.transport {
            Transport::Recording { taken } => taken.lock().unwrap().clone(),
            _ => Vec::new(),
        }
    }

    pub fn recorded(answers: HashMap<String, String>) -> Fetcher {
        Fetcher::new(
            Transport::Recorded {
                answers,
                seen: Mutex::new(Vec::new()),
            },
            None,
        )
    }

    fn new(transport: Transport, rate_per_second: Option<f64>) -> Fetcher {
        let gap = rate_per_second
            .filter(|rate| *rate > 0.0)
            .map_or(Duration::ZERO, |rate| Duration::from_secs_f64(1.0 / rate));
        Fetcher {
            transport,
            gap,
            next_slot: Mutex::new(Instant::now()),
            cookies: Mutex::default(),
            user_agent: Mutex::new(DEFAULT_USER_AGENT.to_string()),
            asking: Mutex::default(),
        }
    }

    pub fn set_cookies(&self, cookies: impl IntoIterator<Item = (String, String)>) {
        self.cookies.lock().unwrap().extend(cookies);
    }

    pub fn set_user_agent(&self, user_agent: &str) {
        *self.user_agent.lock().unwrap() = user_agent.to_string();
    }

    /// What this source's requests say they are.
    pub fn user_agent(&self) -> String {
        self.user_agent.lock().unwrap().clone()
    }

    /// The requests a recorded fetcher was asked for, in order.
    pub fn seen(&self) -> Vec<String> {
        match &self.transport {
            Transport::Recorded { seen, .. } => seen.lock().unwrap().clone(),
            _ => Vec::new(),
        }
    }

    /// Waits for this source's turn: one request per `gap`, however many are asked at once.
    async fn wait_turn(&self) {
        if self.gap.is_zero() {
            return;
        }
        let wait = {
            let mut next = self.next_slot.lock().unwrap();
            let now = Instant::now();
            let slot = (*next).max(now);
            *next = slot + self.gap;
            slot - now
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }

    /// Asks the site. The same page asked for twice at once (a series' details and its chapters are often one page) is
    /// fetched once: the second asker waits for the first one's answer, and takes no turn of its own.
    pub async fn send(&self, req: &Req) -> anyhow::Result<String> {
        if !matches!(self.transport, Transport::Live) || req.method != "GET" {
            return self.send_alone(req).await;
        }
        let key = format!("{} {:?}", req.key(), req.headers);
        let waiting = self
            .asking
            .lock()
            .unwrap()
            .entry(key.clone())
            .or_default()
            .clone();
        let answer = waiting
            .get_or_init(|| async {
                let answer = self.send_alone(req).await.map_err(Arc::new);
                // Gone before the answer is handed on: a later ask is a new request, never an old answer.
                self.asking.lock().unwrap().remove(&key);
                answer
            })
            .await;
        match answer {
            Ok(body) => Ok(body.clone()),
            Err(error) => Err(copy_of(error)),
        }
    }

    async fn send_alone(&self, req: &Req) -> anyhow::Result<String> {
        match &self.transport {
            Transport::Recorded { answers, seen } => {
                seen.lock().unwrap().push(req.key());
                match answers.get(&req.key()) {
                    Some(body) => Ok(body.clone()),
                    None => bail!(
                        "no recorded answer for {} (have: {})",
                        req.key(),
                        answers.keys().cloned().collect::<Vec<_>>().join(", ")
                    ),
                }
            }
            Transport::Live | Transport::Recording { .. } => {
                self.wait_turn().await;
                let method =
                    reqwest::Method::from_bytes(req.method.as_bytes()).context("bad method")?;
                let mut builder = client()
                    .request(method, &req.url)
                    .header("user-agent", self.user_agent());
                let cookie = self
                    .cookies
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|(name, value)| format!("{name}={value}"))
                    .collect::<Vec<_>>()
                    .join("; ");
                if !cookie.is_empty() {
                    builder = builder.header("cookie", cookie);
                }
                for (name, value) in &req.headers {
                    builder = builder.header(name.as_str(), value.as_str());
                }
                if !req.form.is_empty() {
                    builder = builder.form(&req.form);
                }
                if let Some(json) = &req.json {
                    builder = builder.json(json);
                }
                // The address is already in the message, so the error's own copy of it is dropped.
                let response = builder.send().await.map_err(|error| Unreachable {
                    url: req.url.clone(),
                    reason: cause(&error.without_url()),
                })?;
                let status = response.status();
                let body =
                    String::from_utf8_lossy(&read_capped(response, MAX_BODY).await?).into_owned();
                if looks_like_challenge(status.as_u16(), &body) {
                    return Err(Challenge {
                        url: req.url.clone(),
                        status: status.as_u16(),
                    }
                    .into());
                }
                if !status.is_success() {
                    return Err(Rejected {
                        url: req.url.clone(),
                        status,
                    }
                    .into());
                }
                if let Transport::Recording { taken } = &self.transport {
                    let mut taken = taken.lock().unwrap();
                    if !taken.iter().any(|(key, _)| *key == req.key()) {
                        taken.push((req.key(), body.clone()));
                    }
                }
                Ok(body)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_challenge_page_is_told_from_a_plain_error() {
        assert!(looks_like_challenge(403, "<title>Just a moment...</title>"));
        assert!(looks_like_challenge(503, "<div id=\"cf-chl-widget\">"));
        // An interstitial served as a plain 200 is still a check, not a broken definition.
        assert!(looks_like_challenge(
            200,
            "<!-- cf-chl-widget --><title>Just a moment...</title>"
        ));
        // The script Cloudflare adds to ordinary pages, and a Turnstile widget on a form, are not checks: a real
        // Madara page carries the first, and treating it as one made that whole source unreadable.
        assert!(!looks_like_challenge(
            200,
            "<title>Home - Site</title><script>a.src='/cdn-cgi/challenge-platform/scripts/jsd/main.js'</script>"
        ));
        assert!(!looks_like_challenge(
            200,
            "<title>Sign in</title><div class=\"cf-turnstile\" data-sitekey=\"x\">turnstile</div>"
        ));
        // The same marks on a refusal are a check.
        assert!(looks_like_challenge(
            403,
            "<div id=\"challenge-platform\"></div>"
        ));
        // The word itself is not enough: ordinary pages say it.
        assert!(!looks_like_challenge(200, "<p>Comment captcha below.</p>"));
        assert!(!looks_like_challenge(503, "Service unavailable"));
        assert!(!looks_like_challenge(404, "<title>Not found</title>"));
    }

    #[tokio::test]
    async fn a_recorded_fetcher_answers_by_method_and_address_and_says_what_it_lacks() {
        let fetcher = Fetcher::recorded(HashMap::from([(
            "GET https://a.test/x".to_string(),
            "body".to_string(),
        )]));
        let req = |url: &str| Req {
            method: "GET".into(),
            url: url.into(),
            headers: vec![],
            form: vec![],
            json: None,
        };
        assert_eq!(
            fetcher.send(&req("https://a.test/x")).await.unwrap(),
            "body"
        );
        let error = fetcher
            .send(&req("https://a.test/y"))
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("no recorded answer for GET https://a.test/y"),
            "{error}"
        );
        assert_eq!(fetcher.seen().len(), 2);
    }

    /// A server that answers every request with `status` after 100 ms, and counts the requests.
    async fn counting_server(
        status: &'static str,
    ) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/page", listener.local_addr().unwrap());
        let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = hits.clone();
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let counted = counted.clone();
                tokio::spawn(async move {
                    let _ = socket.read(&mut [0u8; 2048]).await;
                    counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    let body = "hello";
                    let answer = format!(
                        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(answer.as_bytes()).await;
                });
            }
        });
        (url, hits)
    }

    fn get(url: &str) -> Req {
        Req {
            method: "GET".into(),
            url: url.into(),
            headers: vec![],
            form: vec![],
            json: None,
        }
    }

    #[tokio::test]
    async fn one_page_asked_twice_at_once_is_fetched_once() {
        let (url, hits) = counting_server("200 OK").await;
        let fetcher = Fetcher::live(None);
        let page = get(&url);
        let (first, second) = tokio::join!(fetcher.send(&page), fetcher.send(&page));
        assert_eq!(first.unwrap(), "hello");
        assert_eq!(second.unwrap(), "hello");
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
        // Asked again later, it is a new request: an old answer is never handed out.
        fetcher.send(&page).await.unwrap();
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn two_askers_of_a_page_that_fails_both_get_the_typed_error() {
        let (url, hits) = counting_server("404 Not Found").await;
        let fetcher = Fetcher::live(None);
        let page = get(&url);
        let (first, second) = tokio::join!(fetcher.send(&page), fetcher.send(&page));
        for error in [first.unwrap_err(), second.unwrap_err()] {
            assert!(error.is::<Rejected>(), "{error:#}");
        }
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn two_different_pages_are_both_fetched() {
        let (url, hits) = counting_server("200 OK").await;
        let fetcher = Fetcher::live(None);
        let (page, other) = (get(&url), get(&format!("{url}?b")));
        let (first, second) = tokio::join!(fetcher.send(&page), fetcher.send(&other));
        first.unwrap();
        second.unwrap();
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn the_rate_spaces_requests() {
        let fetcher = Fetcher::live(Some(2.0));
        let start = tokio::time::Instant::now();
        fetcher.wait_turn().await;
        fetcher.wait_turn().await;
        fetcher.wait_turn().await;
        assert!(start.elapsed() >= Duration::from_millis(1000));
    }
}
