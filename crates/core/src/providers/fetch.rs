//! Asking a provider: filling in a request, sending it and checking what comes back.

use super::disk;
use crate::cache::{EMPTY_TTL, peek, put};
use crate::calendar::now_ms;
use crate::definition::{Check, MAX_PAUSE_SECS, Method, ProviderDef, ProviderRequest};
use crate::expression::{Env, Row, matches, scalar, select};
use crate::http::{client, read_capped};
use crate::model::{Kind, Sort};
use crate::template::Fill;
use futures::FutureExt as _;
use futures::future::{BoxFuture, Shared};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A full day of a TV schedule is tens of megabytes of JSON; nothing legitimate is larger.
const MAX_BYTES: usize = 32 << 20;

/// What a request is about: the values its holes are filled with.
pub struct Asking<'a> {
    pub def: &'a ProviderDef,
    pub kind: Kind,
    pub sort: Option<Sort>,
    pub id: Option<&'a str>,
    pub term: Option<&'a str>,
    pub page: usize,
    /// How many rows the service is asked for.
    pub per_page: usize,
    pub skip: usize,
    pub genre: Option<&'a str>,
    pub year: Option<i32>,
}

impl<'a> Asking<'a> {
    pub fn new(def: &'a ProviderDef, kind: Kind) -> Asking<'a> {
        Asking {
            def,
            kind,
            sort: None,
            id: None,
            term: None,
            page: 1,
            per_page: 0,
            skip: 0,
            genre: None,
            year: None,
        }
    }

    fn hole(&self, name: &str) -> Option<String> {
        let def = self.def;
        match name {
            "base" => Some(def.base_url.clone()),
            "type" => def.types.get(&self.kind).cloned(),
            "sort" => self
                .sort
                .and_then(|sort| def.sorts.get(sort.as_str()))
                .or_else(|| def.sorts.get("default"))
                .cloned(),
            "id" => self.id.map(str::to_string),
            "term" => self
                .term
                .map(str::to_string)
                .filter(|term| !term.is_empty()),
            "page" => Some(self.page.to_string()),
            "per_page" => (self.per_page > 0).then(|| self.per_page.to_string()),
            "skip" => (self.skip > 0).then(|| self.skip.to_string()),
            "genre" => self.genre.map(str::to_string),
            "genre_lower" => self.genre.map(str::to_lowercase),
            "year" => self.year.map(|year| year.to_string()),
            _ => None,
        }
    }

    /// The request with its holes filled, or `None` when it needs something that is missing.
    pub fn prepare(&self, request: &ProviderRequest) -> Option<Prepared> {
        let hole = |name: &str| self.hole(name);
        let fill = Fill {
            kind: self.kind,
            sort: self.sort.map(Sort::as_str),
            hole: &hole,
        };
        let mut query = Vec::new();
        for (name, value) in &request.query {
            let (name, optional) = match name.strip_suffix('?') {
                Some(name) => (name, true),
                None => (name.as_str(), false),
            };
            match fill.value(value) {
                Some(Value::String(text)) => query.push((name.to_string(), text)),
                Some(other) => query.push((name.to_string(), other.to_string())),
                None if optional => {}
                None => return None,
            }
        }
        let json = match &request.json {
            Some(body) => Some(fill.value(body)?),
            None => None,
        };
        Some(Prepared {
            method: request.method,
            // The service's own address is not data to encode, only what goes after it.
            url: fill.address(&request.url.replace("{base}", &self.def.base_url))?,
            query,
            json,
            timeout: None,
            pause: (self.def.pause_secs > 0).then(|| Pause {
                provider: self.def.id.clone(),
                time: Duration::from_secs(self.def.pause_secs),
            }),
            code: self.def.code.as_ref().and_then(|export| {
                Some(Code {
                    module: self.def.module.clone()?,
                    export: export.clone(),
                    hosts: vec![
                        reqwest::Url::parse(&self.def.base_url)
                            .ok()?
                            .host_str()?
                            .to_string(),
                    ],
                })
            }),
        })
    }
}

/// A request ready to send.
pub struct Prepared {
    method: Method,
    url: String,
    query: Vec<(String, String)>,
    json: Option<Value>,
    /// Gives up sooner than the client's own limit. Not part of what is asked, so not of the key.
    timeout: Option<Duration>,
    /// Set when the service is to be left alone for a while after it refuses.
    pause: Option<Pause>,
    /// Set when the provider's plugin brings code to make the request: its module and export, and the
    /// host the module may ask.
    code: Option<Code>,
}

/// How long to leave a provider alone after it refuses.
#[derive(Clone)]
struct Pause {
    provider: String,
    time: Duration,
}

/// The providers that refused lately, and when each may be asked again. A service that refuses is not
/// helped by every visitor asking it again, and one that blocks for too many requests stays blocked.
fn paused() -> &'static Mutex<HashMap<String, Instant>> {
    static PAUSED: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    PAUSED.get_or_init(Default::default)
}

impl Pause {
    /// An error while the provider is being left alone.
    fn check(&self) -> anyhow::Result<()> {
        let mut paused = paused().lock().unwrap();
        match paused.get(&self.provider) {
            Some(until) if *until > Instant::now() => {
                anyhow::bail!("it refused lately and is left alone for now")
            }
            Some(_) => {
                paused.remove(&self.provider);
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Starts the pause if this answer is a refusal. A time the service names itself wins.
    fn note(&self, response: &reqwest::Response) {
        use reqwest::StatusCode;
        let status = response.status();
        if status != StatusCode::FORBIDDEN && status != StatusCode::TOO_MANY_REQUESTS {
            return;
        }
        let asked = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok()?.trim().parse::<u64>().ok())
            .map(|secs| Duration::from_secs(secs.clamp(1, MAX_PAUSE_SECS)));
        let time = asked.unwrap_or(self.time);
        tracing::warn!(
            "[providers] {} refused with {status}: not asked again for {}s",
            self.provider,
            time.as_secs()
        );
        paused()
            .lock()
            .unwrap()
            .insert(self.provider.clone(), Instant::now() + time);
    }
}

/// A provider's code, as `send` needs it.
#[derive(Clone)]
#[cfg_attr(not(feature = "code-plugins"), allow(dead_code))]
struct Code {
    module: crate::definition::Module,
    export: String,
    hosts: Vec<String>,
}

impl Prepared {
    /// Waits at most `timeout` for the answer.
    pub fn within(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    #[cfg(test)]
    pub fn json_for_test(&self) -> Value {
        self.json.clone().unwrap_or(Value::Null)
    }

    #[cfg(test)]
    pub fn url_for_test(&self) -> String {
        self.url.clone()
    }

    #[cfg(test)]
    pub fn query_for_test(&self) -> Vec<(String, String)> {
        self.query.clone()
    }

    fn key(&self, provider: &str) -> String {
        // What is kept is the service's own answer, read again each time, so it is good for any version
        // of the definitions that asks the same thing. The version rises every day (the tracker job), and
        // with it in the key every kept answer was lost and asked for again.
        format!(
            "{provider}:{:?}:{}:{:?}:{:?}",
            self.method, self.url, self.query, self.json
        )
    }
}

type Answer = Result<Option<Arc<Value>>, Arc<anyhow::Error>>;

/// The requests being made right now, by key. A page asks for many lists at once and several
/// of them need the same catalogue page, so a second ask for one that is on its way waits for
/// that one instead of making it again.
fn in_flight() -> &'static Mutex<HashMap<String, Shared<BoxFuture<'static, Answer>>>> {
    static FLIGHTS: OnceLock<Mutex<HashMap<String, Shared<BoxFuture<'static, Answer>>>>> =
        OnceLock::new();
    FLIGHTS.get_or_init(Default::default)
}

/// The answer to a request, or `None` when the service has nothing there (a 404). It is shared
/// rather than copied, because some are tens of megabytes. It is reused for `ttl`, and for a
/// short while only when it holds no rows at `rows`.
///
/// With `keep` the answer is also kept on disk. One from an earlier run that is not older than
/// a week is returned at once, and when it is past its `ttl` it is refreshed in the background
/// for the next time.
pub async fn get(
    provider: &str,
    kind: Kind,
    request: Prepared,
    check: Option<&Check>,
    ttl: Duration,
    rows: &str,
    keep: bool,
) -> anyhow::Result<Option<Arc<Value>>> {
    let key = request.key(provider);
    if let Some(answer) = peek::<Option<Arc<Value>>>(&key) {
        return Ok(answer);
    }
    let keep = keep && disk::enabled();
    match if keep { disk::read(&key) } else { None } {
        Some(kept) if kept.age <= ttl => {
            let body = Arc::new(kept.body);
            put(&key, Some(body.clone()), ttl - kept.age);
            Ok(Some(body))
        }
        Some(kept) => {
            // Shown now, and replaced when the fresh one arrives. If it never does, it is asked
            // for again the next time rather than trusted for long.
            let body = Arc::new(kept.body);
            put(&key, Some(body.clone()), STALE_FOR);
            let refresh = flight(&key, request, check, kind, ttl, rows, keep);
            tokio::spawn(async move {
                let _ = refresh.await;
            });
            Ok(Some(body))
        }
        None => flight(&key, request, check, kind, ttl, rows, keep)
            .await
            .map_err(|error| anyhow::anyhow!("{error:#}")),
    }
}

/// How long an answer that is being shown past its time is trusted before it is asked for again.
const STALE_FOR: Duration = Duration::from_secs(20);

/// The request being made for `key`: the one already on its way, or a new one.
fn flight(
    key: &str,
    request: Prepared,
    check: Option<&Check>,
    kind: Kind,
    ttl: Duration,
    rows: &str,
    keep: bool,
) -> Shared<BoxFuture<'static, Answer>> {
    in_flight()
        .lock()
        .unwrap()
        .entry(key.to_string())
        .or_insert_with(|| {
            let (check, rows, key) = (check.cloned(), rows.to_string(), key.to_string());
            async move {
                let answer = send(request, check, kind).await.map_err(Arc::new);
                if let Ok(body) = &answer {
                    let empty = body
                        .as_ref()
                        .is_none_or(|body| select(body, &rows).is_empty());
                    put(&key, body.clone(), if empty { EMPTY_TTL } else { ttl });
                    if let (true, false, Some(body)) = (keep, empty, body) {
                        disk::write(&key, body);
                    }
                }
                in_flight().lock().unwrap().remove(&key);
                answer
            }
            .boxed()
            .shared()
        })
        .clone()
}

/// Makes the request.
async fn send(
    request: Prepared,
    check: Option<Check>,
    kind: Kind,
) -> anyhow::Result<Option<Arc<Value>>> {
    let (status, bytes) = if let Some(code) = &request.code {
        // The plugin's own code makes the request and answers with the JSON the definitions read.
        let within = request.timeout.unwrap_or(Duration::from_secs(25));
        let answer = tokio::time::timeout(within, run_code(code, &request))
            .await
            .map_err(|_| anyhow::anyhow!("the plugin's code took too long"))??;
        (reqwest::StatusCode::OK, answer)
    } else {
        if let Some(pause) = &request.pause {
            pause.check()?;
        }
        let builder = match request.method {
            Method::Get => client().get(&request.url),
            Method::Post => client().post(&request.url),
        };
        let mut builder = builder.query(&request.query);
        if let Some(body) = &request.json {
            builder = builder.json(body);
        }
        if let Some(timeout) = request.timeout {
            builder = builder.timeout(timeout);
        }
        let response = builder.send().await?;
        if let Some(pause) = &request.pause {
            pause.note(&response);
        }
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        (status, read_capped(response, MAX_BYTES).await?)
    };
    // A service that reports an error in its own words is read before the status is, so the
    // words are what is shown.
    let body: Option<Value> = serde_json::from_slice(&bytes).ok();
    if let (Some(body), Some(check)) = (&body, &check) {
        failed(check, body, kind)?;
    }
    anyhow::ensure!(status.is_success(), "HTTP status {status}");
    body.map(|body| Some(Arc::new(body)))
        .ok_or_else(|| anyhow::anyhow!("not a JSON response"))
}

/// What the provider's code answers for a request: the filled address, query and body.
#[cfg(feature = "code-plugins")]
async fn run_code(code: &Code, request: &Prepared) -> anyhow::Result<Vec<u8>> {
    let input = serde_json::json!({
        "method": match request.method { Method::Get => "GET", Method::Post => "POST" },
        "url": request.url,
        "query": request.query,
        "json": request.json,
    });
    // The tests run a server on this machine, which the public address rules rightly refuse.
    #[cfg(test)]
    let allowed: fn(&str) -> anyhow::Result<()> = |_| Ok(());
    #[cfg(not(test))]
    let allowed: fn(&str) -> anyhow::Result<()> = crate::plugin::check_public_url;
    let answer = crate::code::run_with(
        code.module.0.to_vec(),
        &code.export,
        input,
        code.hosts.clone(),
        crate::code::Limits::default(),
        allowed,
    )
    .await?;
    Ok(serde_json::to_vec(&answer)?)
}

#[cfg(not(feature = "code-plugins"))]
async fn run_code(_: &Code, _: &Prepared) -> anyhow::Result<Vec<u8>> {
    anyhow::bail!("this build cannot run a plugin's code")
}

/// An error if the answer says it failed.
fn failed(check: &Check, body: &Value, kind: Kind) -> anyhow::Result<()> {
    let row = Row {
        value: body,
        parent: None,
        kind,
    };
    let env = Env {
        now_ms: now_ms(),
        active: &[],
    };
    let reported = check
        .error
        .as_deref()
        .is_some_and(|path| select(body, path).iter().any(|value| !value.is_null()))
        || check.ok.as_ref().is_some_and(|ok| !matches(ok, row, &env));
    if !reported {
        return Ok(());
    }
    let message = check
        .message
        .as_deref()
        .and_then(|path| select(body, path).into_iter().find_map(scalar))
        .unwrap_or_else(|| "the service reported an error".to_string());
    anyhow::bail!("{message}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn check(value: Value) -> Check {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn an_answer_that_says_it_failed_is_an_error_with_its_own_words() {
        let by_error = check(json!({ "error": "errors", "message": "errors.0.message" }));
        let failure = json!({ "errors": [{ "message": "Too Many Requests" }] });
        let error = failed(&by_error, &failure, Kind::Anime).unwrap_err();
        assert_eq!(error.to_string(), "Too Many Requests");
        assert!(failed(&by_error, &json!({ "data": {} }), Kind::Anime).is_ok());
        assert!(failed(&by_error, &json!({ "errors": null }), Kind::Anime).is_ok());

        let by_status = check(
            json!({ "ok": { "path": "status", "equals": "ok" }, "message": "status_message" }),
        );
        assert!(failed(&by_status, &json!({ "status": "ok" }), Kind::Movie).is_ok());
        let error = failed(
            &by_status,
            &json!({ "status": "error", "status_message": "Query was empty" }),
            Kind::Movie,
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "Query was empty");
        let error = failed(&by_status, &json!({}), Kind::Movie).unwrap_err();
        assert_eq!(error.to_string(), "the service reported an error");
    }

    /// A local server that counts the requests made to it and answers each after a pause.
    async fn counting_server(body: &'static str) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        use axum::{Router, routing::get};
        use std::sync::atomic::{AtomicUsize, Ordering};
        let hits = Arc::new(AtomicUsize::new(0));
        let counted = hits.clone();
        let app = Router::new().route(
            "/rows",
            get(move || {
                let counted = counted.clone();
                async move {
                    counted.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    body
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{address}/rows"), hits)
    }

    fn request(url: &str) -> Prepared {
        Prepared {
            method: Method::Get,
            url: url.to_string(),
            query: vec![("t".to_string(), url.to_string())],
            json: None,
            timeout: None,
            pause: None,
            code: None,
        }
    }

    async fn ask(url: &str, keep: bool) -> Option<Arc<Value>> {
        get(
            "test",
            Kind::Movie,
            request(url),
            None,
            Duration::from_secs(600),
            "rows",
            keep,
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn a_service_that_refuses_is_left_alone_for_a_while() {
        use axum::{Router, http::StatusCode, routing::get};
        use std::sync::atomic::{AtomicUsize, Ordering};
        let hits = Arc::new(AtomicUsize::new(0));
        let counted = hits.clone();
        let app = Router::new().route(
            "/{status}",
            get(
                move |axum::extract::Path(status): axum::extract::Path<u16>| {
                    let counted = counted.clone();
                    async move {
                        counted.fetch_add(1, Ordering::SeqCst);
                        StatusCode::from_u16(status).unwrap()
                    }
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let ask = async |provider: &str, status: u16, time: Duration| {
            let mut asked = request(&format!("{base}/{status}"));
            asked.pause = Some(Pause {
                provider: provider.into(),
                time,
            });
            let error = send(asked, None, Kind::Anime).await.unwrap_err();
            (error.to_string(), hits.swap(0, Ordering::SeqCst))
        };
        let hour = Duration::from_secs(3600);

        assert_eq!(ask("pause-a", 403, hour).await.1, 1);
        let (error, asked) = ask("pause-a", 200, hour).await;
        assert!(error.contains("left alone"), "{error}");
        assert_eq!(asked, 0);
        // Another provider is not held up by it.
        assert_eq!(ask("pause-b", 429, hour).await.1, 1);
        assert_eq!(ask("pause-b", 429, hour).await.1, 0);
        // An outage is not a refusal, and a pause ends.
        assert_eq!(ask("pause-c", 500, hour).await.1, 1);
        assert_eq!(ask("pause-c", 500, hour).await.1, 1);
        assert_eq!(ask("pause-d", 403, Duration::ZERO).await.1, 1);
        assert_eq!(ask("pause-d", 403, Duration::ZERO).await.1, 1);
    }

    #[tokio::test]
    async fn a_request_given_a_short_time_fails_rather_than_wait_for_a_slow_answer() {
        let _held = crate::sources::definitions_change_lock().lock().await;
        let (url, _) = counting_server(r#"{"rows":[1]}"#).await;
        let started = std::time::Instant::now();
        let answer = super::get(
            "test-short",
            Kind::Movie,
            request(&url).within(Duration::from_millis(40)),
            None,
            Duration::from_secs(600),
            "rows",
            false,
        )
        .await;
        assert!(answer.is_err());
        assert!(started.elapsed() < Duration::from_millis(140));
    }

    #[tokio::test]
    async fn the_same_request_made_together_is_made_once() {
        let _held = crate::sources::definitions_change_lock().lock().await;
        let (url, hits) = counting_server(r#"{"rows":[1]}"#).await;
        let answers = futures::future::join_all((0..6).map(|_| ask(&url, false))).await;
        assert!(
            answers
                .iter()
                .all(|answer| answer.as_deref() == Some(&json!({"rows":[1]})))
        );
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
        // And afterwards it is answered from memory.
        ask(&url, false).await;
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_answer_from_an_earlier_run_is_shown_at_once_and_refreshed_when_it_is_old() {
        use std::sync::atomic::Ordering;
        let _held = crate::sources::definitions_change_lock().lock().await;
        let dir = std::env::temp_dir().join(format!("akidev-fetch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        super::disk::start(dir.clone());

        // Not past its time: used as it is, with no request at all.
        let (fresh_url, fresh_hits) = counting_server(r#"{"rows":["new"]}"#).await;
        let key = request(&fresh_url).key("test");
        super::disk::write_aged(&key, &json!({"rows":["kept"]}), Duration::from_secs(60));
        assert_eq!(
            ask(&fresh_url, true).await.as_deref(),
            Some(&json!({"rows":["kept"]}))
        );
        assert_eq!(fresh_hits.load(Ordering::SeqCst), 0);

        // Past its time but not too old: shown at once, then replaced behind the scenes.
        let (old_url, old_hits) = counting_server(r#"{"rows":["new"]}"#).await;
        let key = request(&old_url).key("test");
        super::disk::write_aged(
            &key,
            &json!({"rows":["kept"]}),
            Duration::from_secs(3 * 3600),
        );
        let started = std::time::Instant::now();
        assert_eq!(
            ask(&old_url, true).await.as_deref(),
            Some(&json!({"rows":["kept"]}))
        );
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "it waited for the network"
        );
        for _ in 0..40 {
            if super::disk::read(&key).is_some_and(|kept| kept.body == json!({"rows":["new"]})) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(old_hits.load(Ordering::SeqCst), 1);
        assert_eq!(
            super::disk::read(&key).unwrap().body,
            json!({"rows":["new"]})
        );

        // Too old to be shown: the network is waited for.
        let (stale_url, stale_hits) = counting_server(r#"{"rows":["new"]}"#).await;
        let key = request(&stale_url).key("test");
        super::disk::write_aged(
            &key,
            &json!({"rows":["kept"]}),
            Duration::from_secs(10 * 24 * 3600),
        );
        assert_eq!(
            ask(&stale_url, true).await.as_deref(),
            Some(&json!({"rows":["new"]}))
        );
        assert_eq!(stale_hits.load(Ordering::SeqCst), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A catalogue whose requests are made by a plugin's code, which signs each address: a server that
    /// answers only a signed request is read through the real module.
    #[cfg(feature = "code-plugins")]
    #[tokio::test]
    async fn a_request_made_by_a_plugins_code_is_signed_and_its_answer_is_read() {
        use axum::{Router, extract::Request, routing::get};
        use sha2::Digest;
        let app = Router::new().route(
            "/rows",
            get(|request: Request| async move {
                // The address the module signed is the one this server was asked on, with its query.
                let host = request
                    .headers()
                    .get("host")
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_string();
                let url = format!("http://{host}{}", request.uri());
                let wanted =
                    crate::sources::encode_hex(&sha2::Sha256::digest(format!("secret:{url}")));
                let signed = request
                    .headers()
                    .get("x-sign")
                    .and_then(|value| value.to_str().ok())
                    == Some(wanted.as_str());
                if signed {
                    r#"{"items":[{"id":"1","name":"Signed"}]}"#
                } else {
                    r#"{"items":[]}"#
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let module = crate::definition::Module(Arc::new(
            include_bytes!("../../tests/fixtures/code-indexer.wasm").to_vec(),
        ));
        let mut asked = request(&format!("http://{address}/rows"));
        asked.query = vec![("page".to_string(), "1".to_string())];
        asked.code = Some(Code {
            module,
            export: "fetch_signed".into(),
            hosts: vec!["127.0.0.1".into()],
        });
        let answer = super::get(
            "coded",
            Kind::Series,
            asked,
            None,
            Duration::from_secs(60),
            "items",
            false,
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(answer["items"][0]["name"], "Signed");
    }
}
