//! A source: a definition and the means to ask its site the six questions every reader asks.

use crate::date;
use crate::def::{
    AuthDef, Ex, FilterDef, FilterKind, Format, ListDef, LockedAction, Order, Prepare, Request,
    Role, SCHEMA, SourceDef,
};
use crate::eval::{self, Ctx, check_ex, eval, eval_text, eval_texts};
use crate::fetch::{Fetcher, Rejected, Req, Unreachable};
use crate::model::{Card, Chapter, Detail, Page, PageList, Reading, Status};
use crate::template::fill;
use anyhow::{Context, bail, ensure};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::RwLock;

/// The most requests one chapter list may take. A source with more chapters than this in all asks for more
/// per request (`chapters.repeat.size`) rather than reading part of the list and calling it complete.
const MAX_CHAPTER_REQUESTS: u32 = 60;

/// How long a list of titles (popular, new, search) may take to come. Such a page arrives in a second or two; a site that
/// connects and then says nothing held the whole screen for the client's 30 seconds.
const LISTING_WAIT: std::time::Duration = std::time::Duration::from_secs(12);

/// What a request template's holes are filled with.
#[derive(Default, Clone)]
pub struct Holes {
    pub page: u32,
    pub page_size: u32,
    /// Set while a source's chapter list is asked for in several goes.
    pub offset: Option<u32>,
    pub term: Option<String>,
    pub id: Option<String>,
    pub series: Option<String>,
    /// Values read from earlier answers (`prepare` and `vars`).
    pub vars: BTreeMap<String, String>,
    /// The filters the person chose, by filter id.
    pub filters: BTreeMap<String, String>,
    /// The source's settings: the person's choice, or the default.
    pub settings: BTreeMap<String, String>,
    /// What signing in gave (`access`, `refresh`, ...); empty when signed out.
    pub session: BTreeMap<String, String>,
}

impl Holes {
    fn lookup(&self, name: &str) -> Option<String> {
        match name {
            "page" => Some(self.page.max(1).to_string()),
            "page0" => Some(self.page.max(1).saturating_sub(1).to_string()),
            "offset" => Some(
                self.offset
                    .unwrap_or_else(|| self.page.max(1).saturating_sub(1) * self.page_size.max(1))
                    .to_string(),
            ),
            "term" => self.term.clone(),
            "id" => self.id.clone(),
            "series" => self.series.clone(),
            other => self
                .vars
                .get(other)
                .or_else(|| self.filters.get(other))
                .or_else(|| self.settings.get(other))
                .or_else(|| self.session.get(other))
                .cloned(),
        }
    }
}

/// What an app needs to list a source before it asks it anything.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub id: String,
    pub name: String,
    pub languages: Vec<String>,
    pub nsfw: bool,
    pub version: u64,
    pub can_popular: bool,
    pub can_latest: bool,
    pub can_search: bool,
    pub has_settings: bool,
    /// The definition has an `auth` section: the app can offer to sign in.
    pub has_sign_in: bool,
    pub signed_in: bool,
    /// The source's own word for a locked chapter, when it gives one.
    pub locked_label: Option<String>,
    /// A tap on a locked chapter asks to sign in first (and the source has a sign-in).
    pub locked_prompts_sign_in: bool,
}

/// A setting as an app shows it: the choices and what is chosen now.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingState {
    pub id: String,
    pub name: String,
    pub options: Vec<(String, String)>,
    pub value: String,
}

pub struct Source {
    def: SourceDef,
    fetcher: Fetcher,
    now_ms: Option<i64>,
    /// The person's choices, by setting id.
    chosen: RwLock<BTreeMap<String, String>>,
    /// What signing in gave. The app keeps it somewhere safe and puts it back with `restore_session`.
    session: RwLock<BTreeMap<String, String>>,
    /// Held while the session is refreshed, so two refused requests refresh it once.
    refreshing: tokio::sync::Mutex<()>,
    /// Told whenever the session changes (signing in, a refresh, signing out), so the app can keep it safe.
    watcher: RwLock<Option<SessionWatcher>>,
}

/// Called with the new session, or `None` when it is gone.
type SessionWatcher = Box<dyn Fn(Option<BTreeMap<String, String>>) + Send + Sync>;

fn is_http(address: &str) -> bool {
    url::Url::parse(address)
        .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
}

impl Source {
    pub fn new(def: SourceDef, fetcher: Fetcher) -> anyhow::Result<Source> {
        validate(&def)?;
        if let Some(agent) = &def.user_agent {
            fetcher.set_user_agent(agent);
        }
        Ok(Source {
            def,
            fetcher,
            now_ms: None,
            chosen: RwLock::default(),
            session: RwLock::default(),
            refreshing: tokio::sync::Mutex::new(()),
            watcher: RwLock::default(),
        })
    }

    pub fn live(def: SourceDef) -> anyhow::Result<Source> {
        let fetcher = Fetcher::live(def.rate_per_second);
        Source::new(def, fetcher)
    }

    /// A source that asks its site for real and keeps the answers (see `Fetcher::taken`).
    pub fn recording(def: SourceDef) -> anyhow::Result<Source> {
        let fetcher = Fetcher::recording(def.rate_per_second);
        Source::new(def, fetcher)
    }

    /// Fixes "now", for tests of relative dates.
    pub fn at(mut self, now_ms: i64) -> Source {
        self.now_ms = Some(now_ms);
        self
    }

    /// The site's host (`example.com`): where a sign-in goes, for a screen to say.
    pub fn host(&self) -> String {
        url::Url::parse(&self.def.base_url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_string))
            .unwrap_or_default()
    }

    pub fn def(&self) -> &SourceDef {
        &self.def
    }

    pub fn fetcher(&self) -> &Fetcher {
        &self.fetcher
    }

    pub fn info(&self) -> Info {
        let def = &self.def;
        Info {
            id: def.id.clone(),
            name: def.name.clone(),
            languages: def.lang.clone(),
            nsfw: def.nsfw,
            version: def.version,
            can_popular: def.popular.is_some(),
            can_latest: def.latest.is_some(),
            can_search: def.search.is_some(),
            has_settings: !def.settings.is_empty(),
            has_sign_in: def.auth.is_some(),
            signed_in: !self.session.read().unwrap().is_empty(),
            locked_label: def.chapters.locked_label.clone(),
            locked_prompts_sign_in: def.auth.is_some()
                && def.chapters.locked_action == LockedAction::SignIn,
        }
    }

    // --- settings ------------------------------------------------------------------------------

    fn effective_settings(&self) -> BTreeMap<String, String> {
        let chosen = self.chosen.read().unwrap();
        self.def
            .settings
            .iter()
            .map(|setting| {
                (
                    setting.id.clone(),
                    chosen
                        .get(&setting.id)
                        .cloned()
                        .unwrap_or_else(|| setting.default.clone()),
                )
            })
            .collect()
    }

    pub fn settings(&self) -> Vec<SettingState> {
        let value = self.effective_settings();
        self.def
            .settings
            .iter()
            .map(|setting| SettingState {
                id: setting.id.clone(),
                name: setting.name.clone(),
                options: setting
                    .options
                    .iter()
                    .map(|option| (option.value.clone(), option.name.clone()))
                    .collect(),
                value: value[&setting.id].clone(),
            })
            .collect()
    }

    /// Chooses one of a setting's options.
    pub fn choose(&self, id: &str, value: &str) -> anyhow::Result<()> {
        let setting = self
            .def
            .settings
            .iter()
            .find(|setting| setting.id == id)
            .with_context(|| format!("{} has no setting {id}", self.def.name))?;
        ensure!(
            setting.options.iter().any(|option| option.value == value),
            "{value} is not one of the choices for {}",
            setting.name
        );
        self.chosen
            .write()
            .unwrap()
            .insert(id.to_string(), value.to_string());
        Ok(())
    }

    fn holes(&self) -> Holes {
        Holes {
            page_size: self.def.page_size,
            settings: self.effective_settings(),
            session: self.session.read().unwrap().clone(),
            ..Holes::default()
        }
    }

    fn now(&self) -> i64 {
        self.now_ms.unwrap_or_else(akidev_core::calendar::now_ms)
    }

    // --- asking --------------------------------------------------------------------------------

    fn hosts(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.def.base_url.as_str())
            .chain(self.def.mirrors.iter().map(String::as_str))
    }

    /// The request for one host, or `None` when a hole it needs has nothing.
    fn build(&self, request: &Request, host: &str, holes: &Holes) -> Option<Req> {
        let host = host.trim_end_matches('/');
        let lookup = |name: &str| {
            if name == "base" {
                Some(host.to_string())
            } else {
                holes.lookup(name)
            }
        };
        let rest = request.url.strip_prefix("{base}")?;
        let url = format!("{host}{}", fill(rest, &lookup, true)?);
        let text = |value: &str| fill(value, &lookup, false);
        let mut headers: Vec<(String, String)> = Vec::new();
        for (name, value) in self.def.headers.iter().chain(&request.headers) {
            headers.retain(|(have, _)| !have.eq_ignore_ascii_case(name));
            headers.push((name.clone(), text(value)?));
        }
        // The session goes to the source's own address and nowhere else: a mirror is another host.
        if let Some(auth) = &self.def.auth
            && host == self.def.base_url.trim_end_matches('/')
        {
            for (name, value) in &auth.headers {
                // Nothing to fill it while signed out: the header is left off.
                if let Some(value) = text(value) {
                    headers.retain(|(have, _)| !have.eq_ignore_ascii_case(name));
                    headers.push((name.clone(), value));
                }
            }
        }
        let mut form = Vec::new();
        for (name, value) in &request.form {
            // A form field with nothing to fill it is left out, not sent empty.
            if let Some(value) = text(value) {
                form.push((name.clone(), value));
            }
        }
        let json = match &request.json {
            Some(json) => Some(fill_json(json, &lookup)?),
            None => None,
        };
        Some(Req {
            method: request.method.to_uppercase(),
            url,
            headers,
            form,
            json,
        })
    }

    /// Asks the site. A request the site refuses with 401 while signed in is asked again once, with a
    /// refreshed session, when the definition says how to refresh.
    async fn ask(&self, request: &Request, holes: &Holes) -> anyhow::Result<(String, &str)> {
        match self.ask_once(request, holes).await {
            Err(error) if is_unauthorized(&error) && self.can_refresh() => {
                self.refresh_unless_done(&holes.session).await?;
                let holes = Holes {
                    session: self.session(),
                    ..holes.clone()
                };
                self.ask_once(request, &holes).await
            }
            other => other,
        }
    }

    /// Asks the site, trying each mirror when one cannot be reached. A site that answers with an
    /// error or a check is not retried elsewhere.
    async fn ask_once(&self, request: &Request, holes: &Holes) -> anyhow::Result<(String, &str)> {
        let mut last = None;
        for host in self.hosts() {
            let Some(req) = self.build(request, host, holes) else {
                // The definition's own mistake, not the person's: say so, and which part of the address is missing.
                bail!(
                    "this source cannot answer that: its definition asks for a value the app had none of (in {}). That is a mistake in the source's definition, not in your connection.",
                    request.url
                );
            };
            match self.fetcher.send(&req).await {
                Ok(body) => return Ok((body, host)),
                Err(error) if error.is::<Unreachable>() => last = Some(error),
                Err(error) => return Err(error),
            }
        }
        Err(last.unwrap_or_else(|| anyhow::anyhow!("no address to ask")))
    }

    /// Values an answer gives, as `vars` say.
    fn read_vars(
        &self,
        vars: &BTreeMap<String, Ex>,
        format: Format,
        body: &str,
        host: &str,
        holes: &Holes,
    ) -> anyhow::Result<Vec<(String, String)>> {
        if vars.is_empty() {
            return Ok(Vec::new());
        }
        let lookup = |name: &str| {
            if name == "base" {
                Some(host.trim_end_matches('/').to_string())
            } else {
                holes.lookup(name)
            }
        };
        let ctx = Ctx::new(host, &lookup, self.now());
        let root = eval::parse_root(body, format)?;
        let mut found = Vec::new();
        for (name, ex) in vars {
            if let Some(value) = eval_text(ex, format, &root, &ctx)? {
                found.push((name.clone(), value));
            }
        }
        Ok(found)
    }

    /// Makes the requests that come before a section's own, keeping what they say as holes.
    async fn prepare(&self, steps: &[Prepare], holes: &mut Holes) -> anyhow::Result<()> {
        for step in steps {
            let (body, host) = self.ask(&step.request, holes).await?;
            let found = self.read_vars(&step.vars, step.format, &body, host, holes)?;
            holes.vars.extend(found);
        }
        Ok(())
    }

    // --- signing in ----------------------------------------------------------------------------

    /// What signing in gave, for the app to keep somewhere safe (never the password: this does not hold it).
    pub fn session(&self) -> BTreeMap<String, String> {
        self.session.read().unwrap().clone()
    }

    /// Puts back a session the app kept. The watcher is not told: this came from where it keeps them.
    pub fn restore_session(&self, session: BTreeMap<String, String>) {
        *self.session.write().unwrap() = session;
    }

    /// `watcher` is called after every change to the session, so the app keeps its copy up to date.
    pub fn watch_session(
        &self,
        watcher: impl Fn(Option<BTreeMap<String, String>>) + Send + Sync + 'static,
    ) {
        *self.watcher.write().unwrap() = Some(Box::new(watcher));
    }

    fn set_session(&self, session: BTreeMap<String, String>) {
        *self.session.write().unwrap() = session.clone();
        if let Some(watcher) = self.watcher.read().unwrap().as_ref() {
            watcher((!session.is_empty()).then_some(session));
        }
    }

    fn can_refresh(&self) -> bool {
        self.def
            .auth
            .as_ref()
            .is_some_and(|auth| auth.refresh.is_some())
            && !self.session.read().unwrap().is_empty()
    }

    /// An auth request goes to `base_url` only, never to a mirror, because it carries the person's password
    /// or session.
    async fn ask_base(&self, request: &Request, holes: &Holes) -> anyhow::Result<(String, &str)> {
        let host = self.def.base_url.as_str();
        let Some(req) = self.build(request, host, holes) else {
            bail!(
                "this source cannot sign in: its definition asks for a value the app had none of (in {}). That is a mistake in the source's definition.",
                request.url
            );
        };
        Ok((self.fetcher.send(&req).await?, host))
    }

    /// Signs in with what the person typed, by field id. Gives the name the site calls them, when the
    /// definition reads a `user`. A refusal says so in plain words; the password is never in an error.
    pub async fn sign_in(
        &self,
        fields: &BTreeMap<String, String>,
    ) -> anyhow::Result<Option<String>> {
        let auth = self
            .def
            .auth
            .as_ref()
            .with_context(|| format!("{} has no sign-in", self.def.name))?;
        for field in &auth.fields {
            ensure!(
                fields.get(&field.id).is_some_and(|value| !value.is_empty()),
                "{} is needed to sign in",
                field.name
            );
        }
        let session: BTreeMap<String, String> = match &auth.login {
            // No request: what was typed is the session (a token pasted in).
            None => fields
                .iter()
                .filter(|(id, _)| auth.fields.iter().any(|field| &field.id == *id))
                .map(|(id, value)| (id.clone(), value.clone()))
                .collect(),
            Some(login) => {
                let holes = Holes {
                    vars: fields.clone(),
                    session: BTreeMap::new(),
                    ..self.holes()
                };
                let (body, host) = match self.ask_base(&login.request, &holes).await {
                    Ok(answer) => answer,
                    Err(error) if is_refused(&error) => bail!(
                        "{} did not accept that sign-in: is the account right?",
                        self.def.name
                    ),
                    Err(error) => return Err(error.context("could not sign in")),
                };
                let found = self.read_vars(&login.vars, login.format, &body, host, &holes)?;
                ensure!(
                    !found.is_empty(),
                    "{} answered, but its answer holds no session: is the account right, or has the site changed?",
                    self.def.name
                );
                found.into_iter().collect()
            }
        };
        let user = session.get("user").cloned();
        self.set_session(session);
        Ok(user)
    }

    /// Tells the site, when the definition says how, and forgets the session either way.
    pub async fn sign_out(&self) {
        if let Some(logout) = self.def.auth.as_ref().and_then(|auth| auth.logout.as_ref()) {
            let _ = self.ask_base(logout, &self.holes()).await;
        }
        self.set_session(BTreeMap::new());
    }

    /// Asks for a new session, unless someone already did since `used` was current.
    async fn refresh_unless_done(&self, used: &BTreeMap<String, String>) -> anyhow::Result<()> {
        let _turn = self.refreshing.lock().await;
        if self.session() != *used {
            return Ok(());
        }
        let refresh = self
            .def
            .auth
            .as_ref()
            .and_then(|auth| auth.refresh.as_ref())
            .context("this source has no way to refresh a session")?;
        let holes = self.holes();
        let renewed = match self.ask_base(&refresh.request, &holes).await {
            Ok((body, host)) => self.read_vars(&refresh.vars, refresh.format, &body, host, &holes),
            Err(error) => Err(error),
        };
        match renewed {
            Ok(found) if !found.is_empty() => {
                let mut session = self.session();
                session.extend(found);
                self.set_session(session);
                Ok(())
            }
            _ => {
                self.set_session(BTreeMap::new());
                bail!("{}: the session ended, sign in again", self.def.name)
            }
        }
    }

    // --- lists ---------------------------------------------------------------------------------

    async fn list(
        &self,
        list: Option<&ListDef>,
        what: &str,
        mut holes: Holes,
    ) -> anyhow::Result<Page<Card>> {
        let list = list.with_context(|| format!("{} has no {what}", self.def.name))?;
        self.prepare(&list.prepare, &mut holes).await?;
        let (body, host) = tokio::time::timeout(LISTING_WAIT, self.ask(&list.request, &holes))
            .await
            .map_err(|_| Unreachable {
                url: self.def.base_url.clone(),
                reason: format!("no answer in {} seconds", LISTING_WAIT.as_secs()),
            })??;
        self.read_list(list, &body, host, holes)
    }

    fn read_list(
        &self,
        list: &ListDef,
        body: &str,
        host: &str,
        mut holes: Holes,
    ) -> anyhow::Result<Page<Card>> {
        let found = self.read_vars(&list.vars, list.format, body, host, &holes)?;
        holes.vars.extend(found);
        let lookup = |name: &str| {
            if name == "base" {
                Some(host.trim_end_matches('/').to_string())
            } else {
                holes.lookup(name)
            }
        };
        let ctx = Ctx::new(host, &lookup, self.now());
        let root = eval::parse_root(body, list.format)?;
        let rows = eval(&list.rows, Role::Rows, list.format, &root, &ctx)?;
        let mut items = Vec::new();
        for row in &rows {
            let id = eval_text(&list.card.id, list.format, row, &ctx)?;
            let title = eval_text(&list.card.title, list.format, row, &ctx)?;
            let (Some(id), Some(title)) = (id, title) else {
                continue;
            };
            let cover = match &list.card.cover {
                Some(cover) => {
                    eval_text(cover, list.format, row, &ctx)?.and_then(|link| absolute(host, &link))
                }
                None => None,
            };
            let chapters = match &list.card.chapters {
                Some(chapters) => eval_text(chapters, list.format, row, &ctx)?
                    .as_deref()
                    .and_then(first_number),
                None => None,
            };
            if !items.iter().any(|have: &Card| have.id == id) {
                items.push(Card {
                    id,
                    title,
                    cover,
                    chapters,
                });
            }
        }
        let has_next = if let Some(total) = &list.total {
            let total = eval_text(total, list.format, &root, &ctx)?
                .and_then(|text| text.parse::<f64>().ok())
                .unwrap_or(0.0);
            let size = holes.page_size.max(1);
            f64::from(holes.page.max(1) * size) < total
        } else if let Some(next) = &list.next {
            !eval(next, Role::Field, list.format, &root, &ctx)?.is_empty()
        } else {
            !rows.is_empty()
        };
        Ok(Page { items, has_next })
    }

    pub async fn popular(&self, page: u32) -> anyhow::Result<Page<Card>> {
        self.list(
            self.def.popular.as_ref(),
            "popular list",
            Holes {
                page,
                ..self.holes()
            },
        )
        .await
    }

    pub async fn latest(&self, page: u32) -> anyhow::Result<Page<Card>> {
        self.list(
            self.def.latest.as_ref(),
            "latest list",
            Holes {
                page,
                ..self.holes()
            },
        )
        .await
    }

    /// The ways a search can be narrowed.
    pub fn filters(&self) -> &[FilterDef] {
        &self.def.filters
    }

    pub async fn search(
        &self,
        term: &str,
        page: u32,
        chosen: &BTreeMap<String, String>,
    ) -> anyhow::Result<Page<Card>> {
        // Each filter has the person's choice, or its default.
        let filters = self.def.filters.iter().filter_map(|filter| {
            let value = chosen.get(&filter.id).or(filter.default.as_ref())?;
            Some((filter.id.clone(), value.clone()))
        });
        let holes = Holes {
            page,
            term: Some(term.to_string()),
            filters: filters.collect(),
            ..self.holes()
        };
        self.list(self.def.search.as_ref(), "search", holes).await
    }

    // --- one series ----------------------------------------------------------------------------

    pub async fn details(&self, id: &str) -> anyhow::Result<Detail> {
        let def = &self.def.detail;
        let mut holes = Holes {
            id: Some(id.to_string()),
            ..self.holes()
        };
        self.prepare(&def.prepare, &mut holes).await?;
        let (body, host) = self.ask(&def.request, &holes).await?;
        let found = self.read_vars(&def.vars, def.format, &body, host, &holes)?;
        holes.vars.extend(found);
        let lookup = |name: &str| {
            if name == "base" {
                Some(host.trim_end_matches('/').to_string())
            } else {
                holes.lookup(name)
            }
        };
        let ctx = Ctx::new(host, &lookup, self.now());
        let root = eval::parse_root(&body, def.format)?;
        let one = |ex: &Option<Ex>| -> anyhow::Result<Option<String>> {
            match ex {
                Some(ex) => eval_text(ex, def.format, &root, &ctx),
                None => Ok(None),
            }
        };
        let many = |ex: &Option<Ex>| -> anyhow::Result<Vec<String>> {
            match ex {
                Some(ex) => eval_texts(ex, def.format, &root, &ctx),
                None => Ok(Vec::new()),
            }
        };
        let title = eval_text(&def.title, def.format, &root, &ctx)?
            .context("the page has no title: has the site changed?")?;
        let status = one(&def.status)?.map_or(Status::Unknown, |text| Status::parse(&text));
        Ok(Detail {
            title,
            cover: one(&def.cover)?.and_then(|link| absolute(host, &link)),
            description: one(&def.description)?,
            authors: many(&def.authors)?,
            tags: many(&def.tags)?,
            status,
        })
    }

    /// Every chapter, newest first whatever order the site lists them in.
    pub async fn chapters(&self, id: &str) -> anyhow::Result<Vec<Chapter>> {
        let def = &self.def.chapters;
        let mut holes = Holes {
            id: Some(id.to_string()),
            series: Some(id.to_string()),
            ..self.holes()
        };
        self.prepare(&def.prepare, &mut holes).await?;
        let mut chapters: Vec<Chapter> = Vec::new();
        let mut offset = 0u32;
        // A buggy `repeat` could ask for ever, so the asking is bounded; running out is reported rather than
        // returned as a shorter list that looks complete.
        let mut asked = 0u32;
        loop {
            ensure!(
                asked < MAX_CHAPTER_REQUESTS,
                "{} gave chapters for {MAX_CHAPTER_REQUESTS} requests without ending: raise chapters.repeat.size",
                self.def.name
            );
            asked += 1;
            let repeat = def.repeat.as_ref();
            holes.offset = repeat.map(|_| offset);
            // The page the list is on, for a site that numbers its pages (`?t={page}`) instead of counting
            // rows. A site that gives a `total` still stops on it; one that does not stops when a page
            // brings nothing new.
            holes.page = repeat.map_or(1, |repeat| offset / repeat.size.max(1) + 1);
            let (body, host) = self.ask(&def.request, &holes).await?;
            let before = chapters.len();
            let (rows, total) = self.read_chapters(&body, host, holes.clone(), &mut chapters)?;
            let Some(repeat) = repeat else { break };
            offset += repeat.size;
            if rows == 0
                || chapters.len() == before
                || total.is_some_and(|total| u64::from(offset) >= total)
            {
                break;
            }
        }
        if def.order == Order::OldestFirst {
            chapters.reverse();
        }
        Ok(chapters)
    }

    /// Adds the chapters in one answer; says how many rows it had and the total, if the source gives one.
    fn read_chapters(
        &self,
        body: &str,
        host: &str,
        mut holes: Holes,
        chapters: &mut Vec<Chapter>,
    ) -> anyhow::Result<(usize, Option<u64>)> {
        let def = &self.def.chapters;
        let found = self.read_vars(&def.vars, def.format, body, host, &holes)?;
        holes.vars.extend(found);
        let lookup = |name: &str| {
            if name == "base" {
                Some(host.trim_end_matches('/').to_string())
            } else {
                holes.lookup(name)
            }
        };
        let ctx = Ctx::new(host, &lookup, self.now());
        let root = eval::parse_root(body, def.format)?;
        let rows = eval(&def.rows, Role::Rows, def.format, &root, &ctx)?;
        let total = match &def.repeat {
            Some(repeat) => match &repeat.total {
                Some(ex) => eval_text(ex, def.format, &root, &ctx)?
                    .and_then(|text| text.parse::<u64>().ok()),
                None => None,
            },
            None => None,
        };
        for row in &rows {
            let Some(chapter_id) = eval_text(&def.chapter.id, def.format, row, &ctx)? else {
                continue;
            };
            let title = match &def.chapter.title {
                Some(ex) => eval_text(ex, def.format, row, &ctx)?,
                None => None,
            };
            let number = match &def.chapter.number {
                Some(ex) => eval_text(ex, def.format, row, &ctx)?.and_then(|text| {
                    text.parse::<f64>()
                        .ok()
                        .or_else(|| date::chapter_number(&text))
                }),
                None => None,
            }
            .or_else(|| title.as_deref().and_then(date::chapter_number));
            let date_ms = match &def.chapter.date {
                Some(ex) => {
                    eval_text(ex, def.format, row, &ctx)?.and_then(|text| text.parse::<i64>().ok())
                }
                None => None,
            };
            let scanlator = match &def.chapter.scanlator {
                Some(ex) => eval_text(ex, def.format, row, &ctx)?,
                None => None,
            };
            let locked = match &def.chapter.locked {
                Some(ex) => eval_text(ex, def.format, row, &ctx)?.is_some_and(|text| {
                    !matches!(text.to_lowercase().as_str(), "false" | "0" | "no" | "null")
                }),
                None => false,
            };
            if !chapters.iter().any(|have| have.id == chapter_id) {
                chapters.push(Chapter {
                    id: chapter_id,
                    number,
                    title,
                    date_ms,
                    scanlator,
                    locked,
                });
            }
        }
        Ok((rows.len(), total))
    }

    pub async fn pages(&self, series: &str, chapter: &str) -> anyhow::Result<PageList> {
        let def = &self.def.pages;
        let mut holes = Holes {
            id: Some(chapter.to_string()),
            series: Some(series.to_string()),
            ..self.holes()
        };
        self.prepare(&def.prepare, &mut holes).await?;
        let (body, host) = self.ask(&def.request, &holes).await?;
        let found = self.read_vars(&def.vars, def.format, &body, host, &holes)?;
        holes.vars.extend(found);
        let lookup = |name: &str| {
            if name == "base" {
                Some(host.trim_end_matches('/').to_string())
            } else {
                holes.lookup(name)
            }
        };
        let ctx = Ctx::new(host, &lookup, self.now());
        let root = eval::parse_root(&body, def.format)?;
        let images: Vec<String> = eval_texts(&def.images, def.format, &root, &ctx)?
            .iter()
            .filter_map(|link| absolute(host, link))
            .collect();
        ensure!(
            !images.is_empty(),
            "the chapter has no pages: has the site changed?"
        );
        let reading = match def.reading.as_deref() {
            Some("longstrip") => Reading::LongStrip,
            Some("paged") => Reading::Paged,
            Some("paged_rtl") => Reading::PagedRtl,
            _ => Reading::Unknown,
        };
        let mut headers = BTreeMap::new();
        let base = host.trim_end_matches('/').to_string();
        let image_lookup = |name: &str| {
            if name == "base" {
                Some(base.clone())
            } else {
                holes.lookup(name)
            }
        };
        headers.insert("referer".to_string(), format!("{base}/"));
        for (name, value) in &def.image_headers {
            match fill(value, &image_lookup, false) {
                Some(value) if !value.is_empty() => {
                    headers.insert(name.to_lowercase(), value);
                }
                // An empty header is how a definition says "none": a referer some image servers refuse.
                _ => {
                    headers.remove(&name.to_lowercase());
                }
            }
        }
        Ok(PageList {
            images,
            reading,
            headers,
        })
    }
}

/// The site refused a request as not signed in.
fn is_unauthorized(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<Rejected>()
        .is_some_and(|rejected| rejected.status == reqwest::StatusCode::UNAUTHORIZED)
}

/// The site refused a sign-in: wrong account, or no account allowed.
fn is_refused(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<Rejected>()
        .is_some_and(|rejected| matches!(rejected.status.as_u16(), 400 | 401 | 403 | 404 | 422))
}

fn absolute(base: &str, link: &str) -> Option<String> {
    let link = link.trim();
    if link.is_empty() || link.starts_with("data:") {
        return None;
    }
    url::Url::parse(base)
        .ok()?
        .join(link)
        .ok()
        .map(|joined| joined.to_string())
}

fn fill_json(value: &Value, lookup: &dyn Fn(&str) -> Option<String>) -> Option<Value> {
    Some(match value {
        Value::String(text) => Value::String(fill(text, lookup, false)?),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| fill_json(item, lookup))
                .collect::<Option<_>>()?,
        ),
        Value::Object(map) => Value::Object(
            map.iter()
                .filter_map(|(key, value)| Some((key.clone(), fill_json(value, lookup)?)))
                .collect(),
        ),
        other => other.clone(),
    })
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn check_vars(vars: &BTreeMap<String, Ex>, format: Format, what: &str) -> anyhow::Result<()> {
    for (name, ex) in vars {
        ensure!(
            plain(name),
            "{what}: a var's name is lowercase letters, digits, dashes and underscores"
        );
        check_ex(ex, Role::Field, format).with_context(|| format!("{what}.vars.{name}"))?;
    }
    Ok(())
}

fn check_prepare(steps: &[Prepare], what: &str) -> anyhow::Result<()> {
    for (index, step) in steps.iter().enumerate() {
        ensure!(
            step.request.url.starts_with("{base}"),
            "{what}.prepare[{index}]: a request's url must start with {{base}}"
        );
        ensure!(
            matches!(step.request.method.to_uppercase().as_str(), "GET" | "POST"),
            "{what}.prepare[{index}]: the method must be GET or POST"
        );
        check_vars(&step.vars, step.format, &format!("{what}.prepare[{index}]"))?;
    }
    Ok(())
}

fn validate_auth(auth: &AuthDef) -> anyhow::Result<()> {
    ensure!(!auth.fields.is_empty(), "auth needs at least one field");
    const TAKEN: [&str; 7] = ["base", "page", "page0", "offset", "term", "id", "series"];
    let mut seen = std::collections::HashSet::new();
    for field in &auth.fields {
        ensure!(
            plain(&field.id) && !TAKEN.contains(&field.id.as_str()),
            "auth field {:?}: an id is lowercase letters, digits, dashes and underscores, and not a name the engine uses",
            field.id
        );
        ensure!(
            seen.insert(&field.id),
            "auth field {} is listed twice",
            field.id
        );
    }
    for (name, call) in [("login", &auth.login), ("refresh", &auth.refresh)] {
        if let Some(call) = call {
            check_prepare(std::slice::from_ref(call), &format!("auth.{name}"))?;
            ensure!(
                !call.vars.is_empty(),
                "auth.{name}: vars say which values of the answer are the session"
            );
        }
    }
    if let Some(logout) = &auth.logout {
        ensure!(
            logout.url.starts_with("{base}"),
            "auth.logout: a request's url must start with {{base}}"
        );
        ensure!(
            matches!(logout.method.to_uppercase().as_str(), "GET" | "POST"),
            "auth.logout: the method must be GET or POST"
        );
    }
    ensure!(
        auth.refresh.is_none() || auth.login.is_some(),
        "auth.refresh needs auth.login: a session that is typed in cannot be refreshed"
    );
    Ok(())
}

/// Rejects a definition that can be known to be wrong without asking its site.
pub fn validate(def: &SourceDef) -> anyhow::Result<()> {
    ensure!(
        def.schema == SCHEMA,
        "schema {} is not one this app reads (it reads {SCHEMA})",
        def.schema
    );
    ensure!(
        !def.id.is_empty()
            && def
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
        "the id must be lowercase letters, digits and dashes"
    );
    ensure!(
        is_http(&def.base_url),
        "base_url must be an http(s) address"
    );
    for mirror in &def.mirrors {
        ensure!(
            is_http(mirror),
            "mirror {mirror} must be an http(s) address"
        );
    }
    if let Some(rate) = def.rate_per_second {
        ensure!(
            rate > 0.0 && rate <= 20.0,
            "rate_per_second must be above 0 and at most 20"
        );
    }
    ensure!(
        (1..=500).contains(&def.page_size),
        "page_size must be from 1 to 500"
    );
    for setting in &def.settings {
        ensure!(
            plain(&setting.id),
            "a setting's id is lowercase letters, digits, dashes and underscores"
        );
        ensure!(
            setting
                .options
                .iter()
                .any(|option| option.value == setting.default),
            "setting {}: the default is not one of its options",
            setting.id
        );
    }
    for filter in &def.filters {
        ensure!(
            plain(&filter.id),
            "a filter's id is lowercase letters, digits, dashes and underscores"
        );
        match filter.kind {
            FilterKind::Select => {
                ensure!(
                    !filter.options.is_empty(),
                    "filter {}: a select needs options",
                    filter.id
                );
                if let Some(default) = &filter.default {
                    ensure!(
                        filter.options.iter().any(|option| &option.value == default),
                        "filter {}: the default is not one of its options",
                        filter.id
                    );
                }
            }
            FilterKind::Text => ensure!(
                filter.options.is_empty(),
                "filter {}: a text filter has no options",
                filter.id
            ),
        }
    }
    if let Some(auth) = &def.auth {
        validate_auth(auth)?;
    }
    let mut requests: Vec<(&str, &Request)> = vec![
        ("detail", &def.detail.request),
        ("chapters", &def.chapters.request),
        ("pages", &def.pages.request),
    ];
    let mut lists: Vec<(&str, &ListDef)> = Vec::new();
    for (name, list) in [
        ("popular", &def.popular),
        ("latest", &def.latest),
        ("search", &def.search),
    ] {
        if let Some(list) = list {
            lists.push((name, list));
        }
    }
    for (name, list) in &lists {
        requests.push((name, &list.request));
    }
    ensure!(
        !lists.is_empty(),
        "a source needs at least one of popular, latest and search"
    );
    for (name, request) in requests {
        ensure!(
            request.url.starts_with("{base}"),
            "{name}: a request's url must start with {{base}} (a source can only ask its own address)"
        );
        ensure!(
            matches!(request.method.to_uppercase().as_str(), "GET" | "POST"),
            "{name}: the method must be GET or POST"
        );
    }
    for (name, list) in lists {
        let format = list.format;
        check_ex(&list.rows, Role::Rows, format).with_context(|| format!("{name}.rows"))?;
        check_ex(&list.card.id, Role::Field, format).with_context(|| format!("{name}.card.id"))?;
        check_ex(&list.card.title, Role::Field, format)
            .with_context(|| format!("{name}.card.title"))?;
        if let Some(cover) = &list.card.cover {
            check_ex(cover, Role::Field, format).with_context(|| format!("{name}.card.cover"))?;
        }
        if let Some(next) = &list.next {
            check_ex(next, Role::Field, format).with_context(|| format!("{name}.next"))?;
        }
        if let Some(total) = &list.total {
            check_ex(total, Role::Field, format).with_context(|| format!("{name}.total"))?;
        }
        check_prepare(&list.prepare, name)?;
        check_vars(&list.vars, format, name)?;
    }
    let detail = &def.detail;
    for (name, ex) in [
        ("title", Some(&detail.title)),
        ("cover", detail.cover.as_ref()),
        ("description", detail.description.as_ref()),
        ("authors", detail.authors.as_ref()),
        ("tags", detail.tags.as_ref()),
        ("status", detail.status.as_ref()),
    ] {
        if let Some(ex) = ex {
            check_ex(ex, Role::Field, detail.format).with_context(|| format!("detail.{name}"))?;
        }
    }
    check_prepare(&detail.prepare, "detail")?;
    check_vars(&detail.vars, detail.format, "detail")?;
    let chapters = &def.chapters;
    check_ex(&chapters.rows, Role::Rows, chapters.format).context("chapters.rows")?;
    check_ex(&chapters.chapter.id, Role::Field, chapters.format).context("chapters.chapter.id")?;
    for (name, ex) in [
        ("number", &chapters.chapter.number),
        ("title", &chapters.chapter.title),
        ("date", &chapters.chapter.date),
        ("scanlator", &chapters.chapter.scanlator),
        ("locked", &chapters.chapter.locked),
    ] {
        if let Some(ex) = ex {
            check_ex(ex, Role::Field, chapters.format)
                .with_context(|| format!("chapters.chapter.{name}"))?;
        }
    }
    if let Some(repeat) = &chapters.repeat {
        ensure!(
            (1..=1000).contains(&repeat.size),
            "chapters.repeat.size must be from 1 to 1000"
        );
        if let Some(total) = &repeat.total {
            check_ex(total, Role::Field, chapters.format).context("chapters.repeat.total")?;
        }
    }
    check_prepare(&chapters.prepare, "chapters")?;
    check_vars(&chapters.vars, chapters.format, "chapters")?;
    check_ex(&def.pages.images, Role::Field, def.pages.format).context("pages.images")?;
    check_prepare(&def.pages.prepare, "pages")?;
    check_vars(&def.pages.vars, def.pages.format, "pages")?;
    if let Some(reading) = &def.pages.reading {
        ensure!(
            matches!(reading.as_str(), "longstrip" | "paged" | "paged_rtl"),
            "pages.reading must be longstrip, paged or paged_rtl"
        );
    }
    Ok(())
}

/// The first run of digits in some text ("120 Chapters", "Ch. 45"), when there is one.
fn first_number(text: &str) -> Option<u32> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    /// 2026-11-22, for a test of a date that is ahead and one that has passed.
    const NOW_MS: i64 = 1795305600000;

    fn source(extra: Value, answers: &[(&str, &str)]) -> Source {
        let mut def = json!({
            "schema": 1, "id": "t", "name": "T", "version": 1, "base_url": "https://t.test",
            "settings": [{"id": "lang", "name": "Language", "default": "en", "options": [{"value": "en", "name": "English"}, {"value": "fr", "name": "French"}]}],
            "popular": {"request": {"url": "{base}/list?l={lang}"}, "format": "json", "rows": "items", "card": {"id": "id", "title": "name"}},
            "detail": {"request": {"url": "{base}/d/{id}"}, "format": "json", "title": "t"},
            "chapters": {"request": {"url": "{base}/c/{id}"}, "format": "json", "rows": "rows", "chapter": {"id": "id"}},
            "pages": {"request": {"url": "{base}/p/{id}"}, "format": "json", "images": "images"}
        });
        for (key, value) in extra.as_object().unwrap() {
            def[key] = value.clone();
        }
        let answers: HashMap<String, String> = answers
            .iter()
            .map(|(url, body)| (format!("GET https://t.test{url}"), body.to_string()))
            .collect();
        Source::new(
            serde_json::from_value(def).unwrap(),
            Fetcher::recorded(answers),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn a_chapter_says_whether_it_needs_an_account() {
        let chapters = json!({
            "request": {"url": "{base}/c/{id}"}, "format": "json", "rows": "rows",
            "chapter": {"id": "id", "locked": "premium"}
        });
        let source = source(
            json!({"chapters": chapters}),
            &[(
                "/c/s",
                r#"{"rows":[{"id":"a","premium":true},{"id":"b","premium":false},{"id":"c"},{"id":"d","premium":"yes"},{"id":"e","premium":0}]}"#,
            )],
        );
        let list = source.chapters("s").await.unwrap();
        assert_eq!(
            list.iter()
                .map(|c| (c.id.as_str(), c.locked))
                .collect::<Vec<_>>(),
            [
                ("a", true),
                ("b", false),
                ("c", false),
                ("d", true),
                ("e", false)
            ]
        );
    }

    #[tokio::test]
    async fn early_access_locks_a_chapter_only_until_its_date() {
        let chapters = json!({
            "request": {"url": "{base}/c/{id}"}, "format": "json", "rows": "rows",
            "chapter": {"id": "id", "locked": [{"path": "until"}, {"date": ["iso"]}, "in_future"]},
            "locked_label": "Early access", "locked_action": "none"
        });
        let source = source(
            json!({"chapters": chapters}),
            &[(
                "/c/s",
                r#"{"rows":[{"id":"soon","until":"2026-12-01T10:00:00Z"},{"id":"over","until":"2026-11-01T10:00:00Z"},{"id":"never"}]}"#,
            )],
        )
        .at(NOW_MS);
        let list = source.chapters("s").await.unwrap();
        assert_eq!(
            list.iter()
                .map(|c| (c.id.as_str(), c.locked))
                .collect::<Vec<_>>(),
            [("soon", true), ("over", false), ("never", false)]
        );
        let info = source.info();
        assert_eq!(info.locked_label.as_deref(), Some("Early access"));
        assert!(!info.locked_prompts_sign_in);
    }

    #[tokio::test]
    async fn a_paged_chapter_list_is_asked_again_until_the_total_is_reached() {
        let chapters = json!({
            "request": {"url": "{base}/c/{id}?o={offset}"}, "format": "json", "rows": "rows", "chapter": {"id": "id", "number": "n"},
            "repeat": {"size": 2, "total": "total"}
        });
        let source = source(
            json!({"chapters": chapters}),
            &[
                (
                    "/c/s?o=0",
                    r#"{"total":3,"rows":[{"id":"a","n":3},{"id":"b","n":2}]}"#,
                ),
                ("/c/s?o=2", r#"{"total":3,"rows":[{"id":"c","n":1}]}"#),
            ],
        );
        let list = source.chapters("s").await.unwrap();
        assert_eq!(
            list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(
            source.fetcher().seen(),
            ["GET https://t.test/c/s?o=0", "GET https://t.test/c/s?o=2"]
        );
    }

    #[tokio::test]
    async fn a_chapter_list_numbered_by_page_is_asked_again_until_a_page_is_empty() {
        let chapters = json!({
            "request": {"url": "{base}/c/{id}?t={page}"}, "format": "json", "rows": "rows", "chapter": {"id": "id", "number": "n"},
            "repeat": {"size": 2}
        });
        let source = source(
            json!({"chapters": chapters}),
            &[
                (
                    "/c/s?t=1",
                    r#"{"rows":[{"id":"a","n":3},{"id":"b","n":2}]}"#,
                ),
                ("/c/s?t=2", r#"{"rows":[{"id":"c","n":1}]}"#),
                ("/c/s?t=3", r#"{"rows":[]}"#),
            ],
        );
        let list = source.chapters("s").await.unwrap();
        assert_eq!(
            list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(
            source.fetcher().seen(),
            [
                "GET https://t.test/c/s?t=1",
                "GET https://t.test/c/s?t=2",
                "GET https://t.test/c/s?t=3"
            ]
        );
    }

    #[tokio::test]
    async fn a_chapter_list_that_never_says_it_has_ended_stops_when_a_page_repeats() {
        let chapters = json!({
            "request": {"url": "{base}/c/{id}?t={page}"}, "format": "json", "rows": "rows", "chapter": {"id": "id", "number": "n"},
            "repeat": {"size": 1}
        });
        let source = source(
            json!({"chapters": chapters}),
            &[
                ("/c/s?t=1", r#"{"rows":[{"id":"a","n":3}]}"#),
                ("/c/s?t=2", r#"{"rows":[{"id":"a","n":3}]}"#),
            ],
        );
        let list = source.chapters("s").await.unwrap();
        assert_eq!(
            list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["a"]
        );
        assert_eq!(
            source.fetcher().seen().len(),
            2,
            "it must not keep asking once a page brings nothing new"
        );
    }

    #[tokio::test]
    async fn a_chapter_list_never_ending_is_reported_and_not_silently_cut_short() {
        // A `repeat` that keeps bringing chapters without ever ending would ask for ever; the bound is
        // reported, never returned as a short list that looks complete.
        let urls: Vec<String> = (1..=MAX_CHAPTER_REQUESTS)
            .map(|page| format!("/c/s?t={page}"))
            .collect();
        let bodies: Vec<String> = (1..=MAX_CHAPTER_REQUESTS)
            .map(|page| format!(r#"{{"rows":[{{"id":"c{page}","n":{page}}}]}}"#))
            .collect();
        let pairs: Vec<(&str, &str)> = urls
            .iter()
            .map(|u| u.as_str())
            .zip(bodies.iter().map(|b| b.as_str()))
            .collect();
        let chapters = json!({
            "request": {"url": "{base}/c/{id}?t={page}"}, "format": "json", "rows": "rows", "chapter": {"id": "id", "number": "n"},
            "repeat": {"size": 1}
        });
        let source = source(json!({"chapters": chapters}), &pairs);
        let error = source.chapters("s").await.unwrap_err();
        assert!(
            format!("{error:#}").contains("without ending"),
            "got: {error:#}"
        );
    }

    #[tokio::test]
    async fn a_prepare_request_gives_values_the_next_request_uses() {
        let pages = json!({
            "prepare": [{"request": {"url": "{base}/token"}, "format": "json", "vars": {"token": "t"}}],
            "request": {"url": "{base}/p/{id}?k={token}"}, "format": "json",
            "vars": {"cdn": "cdn"},
            "images": [{"path": "images"}, {"template": "{cdn}/{value}"}]
        });
        let source = source(
            json!({"pages": pages}),
            &[
                ("/token", r#"{"t":"abc"}"#),
                (
                    "/p/c1?k=abc",
                    r#"{"cdn":"https://img.test","images":["1.png","2.png"]}"#,
                ),
            ],
        );
        let list = source.pages("s", "c1").await.unwrap();
        assert_eq!(
            list.images,
            ["https://img.test/1.png", "https://img.test/2.png"]
        );
    }

    #[tokio::test]
    async fn settings_fill_holes_and_only_take_their_own_options() {
        let source = source(
            json!({}),
            &[
                ("/list?l=en", r#"{"items":[{"id":"1","name":"English"}]}"#),
                ("/list?l=fr", r#"{"items":[{"id":"2","name":"Francais"}]}"#),
            ],
        );
        assert_eq!(source.popular(1).await.unwrap().items[0].title, "English");
        source.choose("lang", "fr").unwrap();
        assert_eq!(source.popular(1).await.unwrap().items[0].title, "Francais");
        assert!(source.choose("lang", "xx").is_err());
        assert!(source.choose("nope", "en").is_err());
        assert_eq!(source.settings()[0].value, "fr");
    }

    #[tokio::test]
    async fn the_total_decides_whether_another_page_follows() {
        let list = json!({"request": {"url": "{base}/list?o={offset}"}, "format": "json", "rows": "items", "total": "total", "card": {"id": "id", "title": "name"}});
        let source = source(
            json!({"popular": list, "page_size": 2}),
            &[
                (
                    "/list?o=0",
                    r#"{"total":3,"items":[{"id":"1","name":"a"},{"id":"2","name":"b"}]}"#,
                ),
                (
                    "/list?o=2",
                    r#"{"total":3,"items":[{"id":"3","name":"c"}]}"#,
                ),
            ],
        );
        assert!(source.popular(1).await.unwrap().has_next);
        assert!(!source.popular(2).await.unwrap().has_next);
    }

    #[tokio::test]
    async fn a_card_carries_the_chapter_count_when_the_list_gives_one() {
        // A number is read out of whatever text the list has ("120 Chapters"); no number, or no field, is no count.
        let list = json!({"request": {"url": "{base}/list"}, "format": "json", "rows": "items", "card": {"id": "id", "title": "name", "chapters": "n"}});
        let source = source(
            json!({"popular": list}),
            &[(
                "/list",
                r#"{"items":[{"id":"1","name":"a","n":42},{"id":"2","name":"b","n":"120 Chapters"},{"id":"3","name":"c","n":"new"},{"id":"4","name":"d"}]}"#,
            )],
        );
        let counts: Vec<_> = source
            .popular(1)
            .await
            .unwrap()
            .items
            .iter()
            .map(|card| card.chapters)
            .collect();
        assert_eq!(counts, [Some(42), Some(120), None, None]);
    }

    #[tokio::test]
    async fn a_next_built_from_the_page_number_would_say_every_page_follows() {
        // A list with no `next` and no `total` ends when an answer brings no rows.
        let list = json!({"request": {"url": "{base}/list?p={page}"}, "format": "json", "rows": "items", "card": {"id": "id", "title": "name"}});
        let paging = source(
            json!({"popular": list}),
            &[
                ("/list?p=1", r#"{"items":[{"id":"1","name":"a"}]}"#),
                ("/list?p=2", r#"{"items":[]}"#),
            ],
        );
        assert!(paging.popular(1).await.unwrap().has_next);
        assert!(!paging.popular(2).await.unwrap().has_next);

        // {page} is a hole in expressions too, so a `next` that only names it is always filled and says
        // every page follows for ever. That is why a list that cannot tell ends by having no `next`.
        let always = json!({"request": {"url": "{base}/list?p={page}"}, "format": "json", "rows": "items", "next": [{"template": "{page}"}], "card": {"id": "id", "title": "name"}});
        let looping = source(
            json!({"popular": always}),
            &[("/list?p=1", r#"{"items":[]}"#)],
        );
        assert!(looping.popular(1).await.unwrap().has_next);
    }

    #[tokio::test]
    async fn filters_fall_back_to_their_defaults_and_take_the_persons_choice() {
        let search = json!({"request": {"url": "{base}/s?q={term}&o={order}"}, "format": "json", "rows": "items", "card": {"id": "id", "title": "name"}});
        let filters = json!([{"id": "order", "name": "Order", "kind": "select", "default": "new", "options": [{"value": "new", "name": "Newest"}, {"value": "top", "name": "Top"}]}]);
        let source = source(
            json!({"search": search, "filters": filters}),
            &[
                ("/s?q=a&o=new", r#"{"items":[{"id":"1","name":"newest"}]}"#),
                ("/s?q=a&o=top", r#"{"items":[{"id":"2","name":"top"}]}"#),
            ],
        );
        assert_eq!(source.filters().len(), 1);
        assert_eq!(
            source.search("a", 1, &BTreeMap::new()).await.unwrap().items[0].title,
            "newest"
        );
        let chosen = BTreeMap::from([("order".to_string(), "top".to_string())]);
        assert_eq!(
            source.search("a", 1, &chosen).await.unwrap().items[0].title,
            "top"
        );
    }

    #[test]
    fn a_filter_default_must_be_one_of_its_options() {
        let mut def = json!({
            "schema": 1, "id": "t", "name": "T", "version": 1, "base_url": "https://t.test",
            "popular": {"request": {"url": "{base}/x"}, "rows": "r", "card": {"id": "i", "title": "t"}},
            "detail": {"request": {"url": "{base}/d"}, "title": "t"}, "chapters": {"request": {"url": "{base}/c"}, "rows": "r", "chapter": {"id": "i"}},
            "pages": {"request": {"url": "{base}/p"}, "images": "i"},
            "filters": [{"id": "order", "name": "Order", "kind": "select", "default": "zzz", "options": [{"value": "a", "name": "A"}]}]
        });
        assert!(validate(&serde_json::from_value(def.clone()).unwrap()).is_err());
        def["filters"][0]["default"] = json!("a");
        assert!(validate(&serde_json::from_value(def).unwrap()).is_ok());
    }

    #[tokio::test]
    async fn a_site_that_cannot_be_reached_is_a_typed_error() {
        let def = json!({
            "schema": 1, "id": "t", "name": "T", "version": 1, "base_url": "http://127.0.0.1:1",
            "popular": {"request": {"url": "{base}/x"}, "rows": "r", "card": {"id": "i", "title": "t"}},
            "detail": {"request": {"url": "{base}/d"}, "title": "t"}, "chapters": {"request": {"url": "{base}/c"}, "rows": "r", "chapter": {"id": "i"}},
            "pages": {"request": {"url": "{base}/p"}, "images": "i"}
        });
        let source = Source::live(serde_json::from_value(def).unwrap()).unwrap();
        let error = source.popular(1).await.unwrap_err();
        assert!(error.is::<Unreachable>(), "{error:#}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_listing_from_a_site_that_never_answers_gives_up_after_twelve_seconds() {
        // A server that takes the connection and says nothing.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((socket, _)) = listener.accept().await {
                held.push(socket);
            }
        });
        let def = json!({
            "schema": 1, "id": "t", "name": "T", "version": 1, "base_url": base,
            "popular": {"request": {"url": "{base}/x"}, "rows": "r", "card": {"id": "i", "title": "t"}},
            "detail": {"request": {"url": "{base}/d"}, "title": "t"}, "chapters": {"request": {"url": "{base}/c"}, "rows": "r", "chapter": {"id": "i"}},
            "pages": {"request": {"url": "{base}/p"}, "images": "i"}
        });
        let source = Source::live(serde_json::from_value(def).unwrap()).unwrap();
        let start = tokio::time::Instant::now();
        let error = source.popular(1).await.unwrap_err();
        assert!(error.is::<Unreachable>(), "{error:#}");
        let waited = start.elapsed();
        assert!(
            waited >= std::time::Duration::from_secs(12)
                && waited < std::time::Duration::from_secs(13),
            "{waited:?}"
        );
    }

    /// Answers every request with a Cloudflare interstitial, served as a plain 200, the way Cloudflare often does.
    async fn interstitial() -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut buffer = [0; 1024];
                    let _ = socket.read(&mut buffer).await;
                    let body = "<html><head><title>Just a moment...</title></head><body><div id=\"cf-chl-widget\"></div></body></html>";
                    let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
                });
            }
        });
        format!("http://{address}")
    }

    /// A site that answers with a check is a typed `Challenge` the app can explain, never "the page has no title:
    /// has the site changed?" — which would blame the definition for the site refusing to answer.
    #[tokio::test]
    async fn a_check_page_becomes_a_challenge_and_not_a_broken_definition() {
        let base = interstitial().await;
        let def = json!({
            "schema": 1, "id": "t", "name": "T", "version": 1, "base_url": base,
            "popular": {"request": {"url": "{base}/x"}, "rows": "r", "card": {"id": "i", "title": "t"}},
            "detail": {"request": {"url": "{base}/d"}, "title": "h1"}, "chapters": {"request": {"url": "{base}/c"}, "rows": "r", "chapter": {"id": "i"}},
            "pages": {"request": {"url": "{base}/p"}, "images": "i"}
        });
        let source = Source::live(serde_json::from_value(def).unwrap()).unwrap();
        let error = source.details("x").await.unwrap_err();
        let challenge = error
            .downcast_ref::<crate::fetch::Challenge>()
            .unwrap_or_else(|| panic!("{error:#}"));
        assert_eq!(challenge.status, 200);
        assert!(challenge.url.ends_with("/d"), "{}", challenge.url);
    }

    #[test]
    fn a_request_to_anywhere_but_the_source_is_refused() {
        let bad = json!({"request": {"url": "https://evil.test/x"}, "format": "json", "rows": "items", "card": {"id": "id", "title": "name"}});
        let mut def = json!({
            "schema": 1, "id": "t", "name": "T", "version": 1, "base_url": "https://t.test", "popular": bad,
            "detail": {"request": {"url": "{base}/d"}, "title": "t"}, "chapters": {"request": {"url": "{base}/c"}, "rows": "r", "chapter": {"id": "i"}},
            "pages": {"request": {"url": "{base}/p"}, "images": "i"}
        });
        assert!(validate(&serde_json::from_value(def.clone()).unwrap()).is_err());
        def["popular"]["request"]["url"] = json!("{base}/x");
        def["pages"]["prepare"] =
            json!([{"request": {"url": "https://evil.test/t"}, "vars": {"a": "b"}}]);
        assert!(validate(&serde_json::from_value(def).unwrap()).is_err());
    }
}
