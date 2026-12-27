//! Keeping a chapter on the device, against a local site: what a download asks for, and what is left when one is
//! abandoned half way or asked for twice.

use akimanga::{Engine, MangaError};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const THEME: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../manga/testdata/themes/madara.json"
);

/// A site with a two-page chapter. Like a site behind Cloudflare's browser check, it refuses a picture asked for without
/// a user agent.
struct Site {
    address: String,
    /// How long a picture takes.
    slow: Arc<Mutex<Duration>>,
    pictures: Arc<AtomicUsize>,
    agents: Arc<Mutex<Vec<String>>>,
}

async fn site() -> Site {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let site = Site {
        address: format!("http://{}", listener.local_addr().unwrap()),
        slow: Arc::default(),
        pictures: Arc::default(),
        agents: Arc::default(),
    };
    let (slow, pictures, agents) = (
        site.slow.clone(),
        site.pictures.clone(),
        site.agents.clone(),
    );
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (slow, pictures, agents) = (slow.clone(), pictures.clone(), agents.clone());
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 8192];
                let read = socket.read(&mut buffer).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buffer[..read]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                let agent = head
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("user-agent")
                            .then(|| value.trim().to_string())
                    })
                    .unwrap_or_default();
                let (status, body) = if path.starts_with("/manga/") {
                    (
                        "200 OK",
                        "<div class=\"page-break\"><img src=\"/1.jpg\"></div><div class=\"page-break\"><img src=\"/2.jpg\"></div>",
                    )
                } else if agent.is_empty() {
                    ("403 Forbidden", "error code: 1010")
                } else {
                    let wait = *slow.lock().unwrap();
                    tokio::time::sleep(wait).await;
                    pictures.fetch_add(1, Ordering::SeqCst);
                    agents.lock().unwrap().push(agent);
                    ("200 OK", "picture")
                };
                let reply = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(reply.as_bytes()).await;
            });
        }
    });
    site
}

fn engine(name: &str, site: &Site, more: &str) -> (Arc<Engine>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("akimanga-dl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    std::fs::create_dir_all(dir.join("sources")).unwrap();
    std::fs::copy(THEME, dir.join("themes/madara.json")).unwrap();
    std::fs::write(
        dir.join("sources/local.json"),
        format!(
            r#"{{"extends":"madara","id":"local","name":"Local","version":1,"lang":["en"],"base_url":"{}"{more}}}"#,
            site.address
        ),
    )
    .unwrap();
    (Engine::new(dir.to_string_lossy().to_string()).unwrap(), dir)
}

async fn download(engine: &Engine, chapter: &str) -> Result<(), MangaError> {
    engine
        .download_chapter("local".into(), "series".into(), chapter.into())
        .await
}

/// What the reader is given for a chapter: only a kept one is files.
async fn is_kept(engine: &Engine, chapter: &str) -> bool {
    let list = engine
        .pages("local".into(), "series".into(), chapter.into())
        .await
        .unwrap();
    list.images.len() == 2 && list.images.iter().all(|page| page.starts_with("file:"))
}

#[tokio::test(flavor = "multi_thread")]
async fn pictures_are_asked_for_with_the_sources_own_user_agent() {
    let site = site().await;
    let (plain, plain_dir) = engine("agent", &site, "");
    download(&plain, "c1").await.unwrap();
    assert!(is_kept(&plain, "c1").await);
    let (named, named_dir) = engine("named", &site, r#","user_agent":"Akidev/1""#);
    download(&named, "c1").await.unwrap();
    let agents = site.agents.lock().unwrap().clone();
    assert!(agents[0].starts_with("Mozilla/5.0"), "{agents:?}");
    assert_eq!(agents[2..], ["Akidev/1", "Akidev/1"]);
    let _ = std::fs::remove_dir_all(plain_dir);
    let _ = std::fs::remove_dir_all(named_dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_abandoned_half_way_can_be_asked_for_again() {
    let site = site().await;
    let (engine, dir) = engine("abandoned", &site, "");
    *site.slow.lock().unwrap() = Duration::from_secs(30);
    // The person leaves the page: the call is dropped while the first picture is on its way.
    assert!(
        tokio::time::timeout(Duration::from_millis(500), download(&engine, "c1"))
            .await
            .is_err()
    );
    *site.slow.lock().unwrap() = Duration::ZERO;
    download(&engine, "c1").await.unwrap();
    assert!(
        is_kept(&engine, "c1").await,
        "it said the chapter was kept, and it is not"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_ask_waits_for_the_first_and_fetches_nothing_more() {
    let site = site().await;
    let (engine, dir) = engine("twice", &site, "");
    *site.slow.lock().unwrap() = Duration::from_millis(200);
    let second = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        download(&engine, "c1").await.unwrap();
        assert!(
            is_kept(&engine, "c1").await,
            "the second ask was answered before the chapter was kept"
        );
    };
    let (first, ()) = tokio::join!(download(&engine, "c1"), second);
    first.unwrap();
    assert_eq!(site.pictures.load(Ordering::SeqCst), 2);
    let _ = std::fs::remove_dir_all(dir);
}
