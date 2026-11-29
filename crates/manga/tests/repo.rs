//! Reading a repository over HTTP: the index, the files it names, and what is refused.

use akidev_manga::repo::{self, build_index, fetch_document, fetch_file, fetch_index, open};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Serves files from a folder, with some paths replaced by given bytes.
async fn serve(dir: PathBuf, overrides: HashMap<String, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let overrides = Arc::new(overrides);
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (dir, overrides) = (dir.clone(), overrides.clone());
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 4096];
                let read = socket.read(&mut buffer).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buffer[..read]).to_string();
                let path = head
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .trim_start_matches('/')
                    .to_string();
                let body = overrides
                    .get(&path)
                    .cloned()
                    .or_else(|| std::fs::read(dir.join(&path)).ok());
                let (status, body) = match body {
                    Some(body) => ("200 OK", body),
                    None => ("404 Not Found", b"no".to_vec()),
                };
                let reply = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(reply.as_bytes()).await;
                let _ = socket.write_all(&body).await;
            });
        }
    });
    base
}

/// A small synthetic repository under `testdata/repo`: one theme and one source. The catalogue of real
/// source definitions lives in its own repository (`github.com/dishant0406/manga-sources`) and is checked
/// there; these tests only need a well-formed repository to read over HTTP.
fn repo_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/repo")
}

/// The files in a folder, or nothing when the folder is not there: a repository may ship no sources at all.
fn files(folder: PathBuf) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
        .unwrap_or_default()
}

/// A copy of the repository's themes and sources in a temp folder, with an index built for it.
fn copy_repo(name: &str, key: Option<String>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("akidev-repo-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for folder in ["themes", "sources"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        for path in files(repo_dir().join(folder)) {
            std::fs::copy(&path, dir.join(folder).join(path.file_name().unwrap())).unwrap();
        }
    }
    std::fs::copy(repo_dir().join("repo.json"), dir.join("repo.json")).unwrap();
    let index = build_index(&dir, key).unwrap();
    std::fs::write(
        dir.join("index.json"),
        serde_json::to_string_pretty(&index).unwrap() + "\n",
    )
    .unwrap();
    dir
}

#[tokio::test]
async fn the_committed_repository_reads_and_its_files_match_their_hashes() {
    let base = serve(repo_dir(), HashMap::new()).await;
    let fetched = fetch_index(&base).await.unwrap();
    assert!(!fetched.signed);
    // Whatever the repository lists (sources come and go), every file it lists reads and matches its hash.
    let theme = &fetched.index.themes[0];
    assert!(
        fetch_file(&base, &theme.path, &theme.sha256)
            .await
            .unwrap()
            .contains("\"theme\": true")
    );
    for source in &fetched.index.sources {
        assert!(
            fetch_file(&base, &source.path, &source.sha256)
                .await
                .is_ok(),
            "{}",
            source.id
        );
    }
}

#[tokio::test]
async fn a_file_that_is_not_what_the_index_says_is_refused() {
    let dir = copy_repo("tamper", None);
    let tampered = HashMap::from([(
        "themes/madara.json".to_string(),
        b"{\"theme\":true}".to_vec(),
    )]);
    let base = serve(dir.clone(), tampered).await;
    let fetched = fetch_index(&base).await.unwrap();
    let theme = &fetched.index.themes[0];
    let error = fetch_file(&base, &theme.path, &theme.sha256)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("hash differs"), "{error}");
    assert!(
        fetch_file(&base, "../etc/passwd", &theme.sha256)
            .await
            .is_err()
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_signed_repository_must_carry_a_matching_signature() {
    let (secret, public) = repo::generate_key().unwrap();
    let dir = copy_repo("signed", Some(public.clone()));
    let text = std::fs::read(dir.join("index.json")).unwrap();
    std::fs::write(
        dir.join("index.json.sig"),
        repo::sign(&text, &secret).unwrap(),
    )
    .unwrap();

    let base = serve(dir.clone(), HashMap::new()).await;
    let fetched = fetch_index(&base).await.unwrap();
    assert!(fetched.signed);
    assert_eq!(fetched.index.key.as_deref(), Some(public.as_str()));

    // The index changed after it was signed.
    let mut changed = String::from_utf8(text.clone()).unwrap();
    changed = changed.replace("Test repo", "Somebody else");
    let base = serve(
        dir.clone(),
        HashMap::from([("index.json".to_string(), changed.into_bytes())]),
    )
    .await;
    let error = fetch_index(&base).await.err().unwrap().to_string();
    assert!(error.contains("signature does not match"), "{error}");

    // It names a key but the signature is missing.
    let base = serve(
        dir.clone(),
        HashMap::from([("index.json.sig".to_string(), Vec::new())]),
    )
    .await;
    assert!(fetch_index(&base).await.is_err());
    let _ = std::fs::remove_file(dir.join("index.json.sig"));
    let base = serve(dir.clone(), HashMap::new()).await;
    assert!(
        fetch_index(&base)
            .await
            .err()
            .unwrap()
            .to_string()
            .contains("no index.json.sig")
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_folder_without_an_index_says_so() {
    let base = serve(std::env::temp_dir(), HashMap::new()).await;
    let error = fetch_index(&format!("{base}nothing-here/"))
        .await
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("source list"), "{error}");
}

#[tokio::test]
async fn any_address_that_returns_the_index_opens() {
    let dir = copy_repo("any", None);
    let index = std::fs::read(dir.join("index.json")).unwrap();
    let served = |paths: &[&str]| {
        paths
            .iter()
            .map(|path| (path.to_string(), index.clone()))
            .collect::<HashMap<_, _>>()
    };
    let base = serve(
        dir.clone(),
        served(&["repo.json", "repo", "api?id=3", "sub/index.json"]),
    )
    .await;

    // A folder, with and without the slash; the index file; a named file; no extension; a query.
    for (link, kept) in [
        (base.clone(), base.clone()),
        (format!("{base}index.json"), base.clone()),
        (format!("{base}sub"), format!("{base}sub/")),
        (format!("{base}repo.json"), format!("{base}repo.json")),
        (format!("{base}repo"), format!("{base}repo")),
        (format!("{base}api?id=3#top"), format!("{base}api?id=3")),
    ] {
        let (found, fetched) = open(&link)
            .await
            .unwrap_or_else(|error| panic!("{link}: {error}"));
        assert_eq!(found, kept, "{link}");
        // What was kept reads again later, and its files are found next to the index.
        assert_eq!(fetch_index(&found).await.unwrap().index, fetched.index);
        if !found.ends_with("sub/") {
            let theme = &fetched.index.themes[0];
            assert!(
                fetch_file(&found, &theme.path, &theme.sha256).await.is_ok(),
                "{link}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_address_that_is_not_a_repository_says_so() {
    let base = serve(
        std::env::temp_dir(),
        HashMap::from([("page".to_string(), b"<html>hello</html>".to_vec())]),
    )
    .await;
    for link in [
        format!("{base}page"),
        format!("{base}missing.json"),
        format!("{base}nothing/"),
    ] {
        let error = open(&link).await.err().unwrap().to_string();
        assert!(error.contains("source list"), "{link}: {error}");
    }
}

#[tokio::test]
async fn a_signed_index_at_a_named_file_has_its_signature_beside_it() {
    let (secret, public) = repo::generate_key().unwrap();
    let dir = copy_repo("named-signed", Some(public));
    let index = std::fs::read(dir.join("index.json")).unwrap();
    let signature = repo::sign(&index, &secret).unwrap().into_bytes();
    let base = serve(
        dir.clone(),
        HashMap::from([
            ("repo.json".to_string(), index.clone()),
            ("repo.json.sig".to_string(), signature),
            ("api?id=3".to_string(), index),
        ]),
    )
    .await;
    assert!(open(&format!("{base}repo.json")).await.unwrap().1.signed);
    // An address with a query cannot say where its signature is, unless the index says.
    let error = open(&format!("{base}api?id=3"))
        .await
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("sig_url"), "{error}");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_source_definition_is_read_from_an_address() {
    let base = serve(
        std::env::temp_dir(),
        HashMap::from([("one.json".to_string(), b"{\"id\":\"one\"}".to_vec())]),
    )
    .await;
    assert_eq!(
        fetch_document(&format!("{base}one.json")).await.unwrap(),
        "{\"id\":\"one\"}"
    );
    assert!(fetch_document(&format!("{base}two.json")).await.is_err());
    assert!(fetch_document("http://example.org/one.json").await.is_err());
    assert!(fetch_document("not a link").await.is_err());
}
