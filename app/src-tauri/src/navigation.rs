//! Keeps the window on the application's own pages.

use tauri::Url;

/// Returns whether the window may load `url`.
///
/// Packaged builds serve the interface from a custom protocol. The development
/// server is accepted in debug builds only.
#[must_use]
pub fn is_allowed(url: &Url, debug_build: bool) -> bool {
    match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) | ("http" | "https", Some("tauri.localhost"), None) => {
            true
        }
        ("http", Some("localhost"), Some(5173)) => debug_build,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(url: &str, debug_build: bool) -> bool {
        Url::parse(url).is_ok_and(|url| is_allowed(&url, debug_build))
    }

    #[test]
    fn application_pages_are_allowed() {
        assert!(allowed("tauri://localhost/", false));
        assert!(allowed("http://tauri.localhost/index.html", false));
    }

    #[test]
    fn the_development_server_is_allowed_in_debug_builds_only() {
        assert!(allowed("http://localhost:5173/", true));
        assert!(!allowed("http://localhost:5173/", false));
    }

    #[test]
    fn everything_else_is_refused() {
        for url in [
            "https://example.com/",
            "http://tauri.localhost.example.com/",
            "http://localhost:8080/",
            "file:///C:/Windows/win.ini",
            "data:text/html,hello",
        ] {
            assert!(!allowed(url, true), "{url} must be refused");
        }
    }
}
