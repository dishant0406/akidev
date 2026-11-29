//! The links that open the app: what they ask for and the address they carry.
//!
//! ```text
//! https://app.akidev.live/add?url=<repository>[&source=<id>]   add a repository (and show one of its sources)
//! https://app.akidev.live/add-source?url=<source file>          add one source from its file
//! akimanga://add-repo?url=<repository>[&source=<id>]            the same, for a phone that has the app
//! akimanga://add-source?url=<source file>
//! ```
//!
//! A link only asks the question; the person answers it in the app. Anything that is not one of these is
//! taken as a repository address typed or pasted by hand.

use url::Url;

/// The site's host for the phone app. The same name is in the web app and in both phone apps' settings.
pub const LINK_HOST: &str = "app.akidev.live";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppLink {
    /// Add a repository; `source` is one of its sources to offer first.
    Repository {
        address: String,
        source: Option<String>,
    },
    /// Add one source from its definition file.
    Source { address: String },
}

/// What a link or a pasted text asks for. `None`: nothing to ask (an empty text, or a link without `url`).
pub fn read_link(text: &str) -> Option<AppLink> {
    let text = text.trim();
    let Some(link) = Url::parse(text).ok().filter(is_ours) else {
        return (!text.is_empty()).then(|| AppLink::Repository {
            address: text.to_string(),
            source: None,
        });
    };
    let query = |name: &str| {
        link.query_pairs()
            .find(|(key, value)| key == name && !value.trim().is_empty())
            .map(|(_, value)| value.trim().to_string())
    };
    let address = query("url")?;
    // `akimanga://add-repo` has the action as its host; `https://app.akidev.live/add` has it as its path.
    let action = if link.scheme() == "akimanga" {
        link.host_str().unwrap_or("")
    } else {
        link.path().trim_matches('/')
    };
    match action {
        "add" | "add-repo" => Some(AppLink::Repository {
            address,
            source: query("source"),
        }),
        "add-source" => Some(AppLink::Source { address }),
        _ => None,
    }
}

/// A link of ours: the app's own scheme, or `https` on its host.
fn is_ours(url: &Url) -> bool {
    url.scheme() == "akimanga" || (url.scheme() == "https" && url.host_str() == Some(LINK_HOST))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(address: &str, source: Option<&str>) -> Option<AppLink> {
        Some(AppLink::Repository {
            address: address.into(),
            source: source.map(str::to_string),
        })
    }

    #[test]
    fn the_web_link_and_the_app_link_ask_the_same_thing() {
        let want = repository("https://example.org/repo.json?a=1&b=2", Some("manhwa-x"));
        assert_eq!(
            read_link(
                "https://app.akidev.live/add?url=https%3A%2F%2Fexample.org%2Frepo.json%3Fa%3D1%26b%3D2&source=manhwa-x"
            ),
            want
        );
        assert_eq!(
            read_link(
                "akimanga://add-repo?url=https%3A%2F%2Fexample.org%2Frepo.json%3Fa%3D1%26b%3D2&source=manhwa-x"
            ),
            want
        );
    }

    #[test]
    fn a_source_link_asks_for_one_source() {
        let want = Some(AppLink::Source {
            address: "https://example.org/one.json".into(),
        });
        assert_eq!(
            read_link(
                "https://app.akidev.live/add-source?url=https%3A%2F%2Fexample.org%2Fone.json"
            ),
            want
        );
        assert_eq!(
            read_link("akimanga://add-source?url=https://example.org/one.json"),
            want
        );
    }

    #[test]
    fn a_pasted_address_is_a_repository_and_odd_links_ask_nothing() {
        assert_eq!(
            read_link("  github.com/o/r  "),
            repository("github.com/o/r", None)
        );
        assert_eq!(
            read_link("https://example.org/index.json"),
            repository("https://example.org/index.json", None)
        );
        assert_eq!(read_link("   "), None);
        assert_eq!(read_link("akimanga://add-repo"), None);
        assert_eq!(read_link("akimanga://add-repo?url="), None);
        assert_eq!(read_link("akimanga://settings?url=https://x.test"), None);
        assert_eq!(
            read_link("https://app.akidev.live/other?url=https://x.test"),
            None
        );
        // Another site's `/add` link is only an address, not ours to read.
        assert_eq!(
            read_link("https://evil.test/add?url=https://x.test"),
            repository("https://evil.test/add?url=https://x.test", None)
        );
    }
}
