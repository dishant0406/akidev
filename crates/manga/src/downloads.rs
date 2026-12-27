//! Keeping a chapter's images on the device so it reads without a network.

use crate::fetch::{Challenge, Rejected, Unreachable};
use anyhow::Context;
use reqwest::StatusCode;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_IMAGE: usize = 40 * 1024 * 1024;

/// How long to wait before a picture is asked for again, after each time it did not arrive.
const WAITS: [Duration; 2] = [Duration::from_millis(500), Duration::from_secs(2)];

/// A folder name for one part of the path: readable characters kept, never empty or all dots, and a short hash of
/// the original so two different names never share a folder.
fn safe(part: &str) -> String {
    use sha2::{Digest, Sha256};
    let readable: String = part
        .chars()
        .take(40)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let hash: String = Sha256::digest(part.as_bytes())
        .iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{readable}-{hash}")
}

/// Where a chapter's pages are kept: `root/<source>/<series>/<chapter>/`.
pub fn folder(root: &Path, source: &str, series: &str, chapter: &str) -> PathBuf {
    root.join(safe(source))
        .join(safe(series))
        .join(safe(chapter))
}

/// The files of a downloaded chapter, in page order; empty when nothing is kept.
pub fn pages(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext != "txt"))
        .collect();
    files.sort();
    files
}

/// Removes folders left half-written by an interrupted download. A half-written chapter sits beside the finished ones
/// (`root/<source>/<series>/<chapter>.part`), so only those three levels are listed and the pages inside a chapter are
/// never looked at: this runs at every start, and a library of downloads has tens of thousands of pages.
pub fn clear_unfinished(root: &Path) {
    fn walk(dir: &Path, depth: u32) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "part") {
                let _ = std::fs::remove_dir_all(&path);
            } else if depth < 2 && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                walk(&path, depth + 1);
            }
        }
    }
    walk(root, 0);
}

/// The client pictures are fetched with. It says what the source's own requests say: many picture servers (Cloudflare's
/// browser check, on unless a site turns it off) refuse a request that says nothing.
pub fn client(user_agent: &str) -> anyhow::Result<reqwest::Client> {
    crate::http::client_builder()
        .user_agent(user_agent)
        .timeout(Duration::from_secs(60))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .context("cannot make a client for the pictures")
}

/// Asks for one picture, and again when the network or the server stumbled: a chapter has dozens, and one lost picture
/// loses the chapter. A refusal is an answer, so it is not asked again.
async fn image(
    client: &reqwest::Client,
    url: &str,
    headers: &[(String, String)],
) -> anyhow::Result<Vec<u8>> {
    let mut waits = WAITS.into_iter();
    loop {
        let error = match image_once(client, url, headers).await {
            Ok(bytes) => return Ok(bytes),
            Err(error) => error,
        };
        let passing = error.is::<Unreachable>()
            || error
                .downcast_ref::<Rejected>()
                .is_some_and(|rejected| rejected.status.is_server_error());
        match waits.next() {
            Some(wait) if passing => tokio::time::sleep(wait).await,
            _ => return Err(error),
        }
    }
}

async fn image_once(
    client: &reqwest::Client,
    url: &str,
    headers: &[(String, String)],
) -> anyhow::Result<Vec<u8>> {
    let lost = |error: reqwest::Error| Unreachable {
        url: url.to_string(),
        reason: format!("{:#}", anyhow::Error::new(error.without_url())),
    };
    let mut request = client.get(url);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let mut response = request.send().await.map_err(lost)?;
    let (url, status) = (url.to_string(), response.status());
    if matches!(
        status,
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
    ) {
        let status = status.as_u16();
        return Err(Challenge { url, status }.into());
    }
    if !status.is_success() {
        return Err(Rejected { url, status }.into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(lost)? {
        anyhow::ensure!(
            bytes.len() + chunk.len() <= MAX_IMAGE,
            "{url} is larger than a page should be"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Fetches every image (http or https only, each capped in size) with the headers the source needs and writes
/// them as `0000.ext`, `0001.ext`… into a `.part` folder that replaces `folder` only when all are in, so a stop
/// half way leaves nothing readable and a failed redownload leaves the old copy. Calls `progress(done)` after
/// each image and returns the bytes written.
pub async fn fetch(
    client: &reqwest::Client,
    images: &[String],
    headers: &[(String, String)],
    folder: &Path,
    mut progress: impl FnMut(u32),
) -> anyhow::Result<u64> {
    let staging = folder.with_extension("part");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let result = async {
        let mut total = 0;
        for (index, url) in images.iter().enumerate() {
            anyhow::ensure!(
                url.starts_with("http://") || url.starts_with("https://"),
                "{url} is not a web address"
            );
            let bytes = image(client, url, headers).await?;
            let ext = Path::new(url.split('?').next().unwrap_or(url))
                .extension()
                .and_then(|ext| ext.to_str())
                .filter(|ext| ext.len() <= 4 && ext.bytes().all(|b| b.is_ascii_alphanumeric()))
                .unwrap_or("jpg");
            std::fs::write(staging.join(format!("{index:04}.{ext}")), &bytes)?;
            total += bytes.len() as u64;
            progress(index as u32 + 1);
        }
        let _ = std::fs::remove_dir_all(folder);
        std::fs::rename(&staging, folder)?;
        anyhow::Ok(total)
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Answers each request with the page's path as its body, 404 for `/missing`, 403 for `/refused`, and 503 the first time
    /// for `/busy`.
    async fn serve() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let busy = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let busy = busy.clone();
                tokio::spawn(async move {
                    let mut buffer = [0; 1024];
                    let read = socket.read(&mut buffer).await.unwrap();
                    let request = String::from_utf8_lossy(&buffer[..read]).to_string();
                    let path = request.split_whitespace().nth(1).unwrap_or("/").to_string();
                    let (status, body) = if path == "/missing" {
                        ("404 Not Found", String::new())
                    } else if path == "/refused" {
                        ("403 Forbidden", String::new())
                    } else if path == "/busy"
                        && busy.swap(false, std::sync::atomic::Ordering::SeqCst)
                    {
                        ("503 Service Unavailable", String::new())
                    } else {
                        ("200 OK", path)
                    };
                    let _ = socket.write_all(format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
                });
            }
        });
        format!("http://{address}")
    }

    #[test]
    fn start_up_clean_up_removes_half_written_chapters_and_keeps_finished_ones() {
        let root = std::env::temp_dir().join(format!("aki-dl-clean-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let series = root.join("mangadex").join("series");
        let kept = series.join("c1");
        let half = series.join("c2.part");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::create_dir_all(&half).unwrap();
        std::fs::write(kept.join("0000.jpg"), b"page").unwrap();
        std::fs::write(half.join("0000.jpg"), b"half").unwrap();
        clear_unfinished(&root);
        assert!(
            kept.join("0000.jpg").exists(),
            "a finished chapter keeps its pages"
        );
        assert!(!half.exists(), "a half-written chapter is removed");
        // A folder that is not there is no reason to fail.
        clear_unfinished(&root.join("missing"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_picture_is_asked_for_again_when_the_server_stumbles_and_not_when_it_refuses() {
        let base = serve().await;
        let client = client("Test/1").unwrap();
        let ask = async |path: &str| image(&client, &format!("{base}{path}"), &[]).await;
        assert_eq!(ask("/busy").await.unwrap(), b"/busy");
        let started = std::time::Instant::now();
        assert!(ask("/refused").await.unwrap_err().is::<Challenge>());
        assert!(ask("/missing").await.unwrap_err().is::<Rejected>());
        assert!(started.elapsed() < WAITS[0], "a refusal is not waited on");
    }

    #[tokio::test]
    async fn a_chapter_is_kept_page_by_page_and_a_failure_leaves_nothing() {
        let base = serve().await;
        let root = std::env::temp_dir().join(format!("aki-dl-{}", std::process::id()));
        let client = client("Test/1").unwrap();
        let folder = folder(&root, "mangadex", "a/b", "c1");
        assert_ne!(
            self::folder(&root, "m", "a/b", "c"),
            self::folder(&root, "m", "a_b", "c")
        );
        assert!(self::folder(&root, "..", "", ".").starts_with(&root));
        let mut seen = Vec::new();
        let images = vec![format!("{base}/1.jpg"), format!("{base}/2.png?token=x")];
        let bytes = fetch(&client, &images, &[], &folder, |done| seen.push(done))
            .await
            .unwrap();
        assert_eq!(
            (bytes, seen),
            (("/1.jpg".len() + "/2.png?token=x".len()) as u64, vec![1, 2])
        );
        let names: Vec<String> = pages(&folder)
            .iter()
            .map(|page| page.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["0000.jpg", "0001.png"]);

        let broken = self::folder(&root, "mangadex", "a/b", "c2");
        assert!(
            fetch(
                &client,
                &[format!("{base}/1.jpg"), format!("{base}/missing")],
                &[],
                &broken,
                |_| {}
            )
            .await
            .is_err()
        );
        assert!(!broken.exists() && !broken.with_extension("part").exists());
        assert!(
            fetch(
                &client,
                &["file:///etc/passwd".to_string()],
                &[],
                &broken,
                |_| {}
            )
            .await
            .unwrap_err()
            .to_string()
            .contains("not a web address")
        );
        // A failed redownload leaves the good copy.
        assert!(
            fetch(&client, &[format!("{base}/missing")], &[], &folder, |_| {})
                .await
                .is_err()
        );
        assert_eq!(pages(&folder).len(), 2);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
