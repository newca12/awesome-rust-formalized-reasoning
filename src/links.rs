//! Concurrent README link checking.

use std::io::IsTerminal;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::Url;
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderValue, USER_AGENT};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkStatus {
    Ok(u16),
    Redirect(String),
    NotFound,
    Error(String),
    Skipped,
}

#[derive(Debug, Clone)]
pub struct LinkCheckResult {
    pub line_number: usize,
    pub name: String,
    pub url: String,
    pub status: LinkStatus,
}

/// Filter URLs according to the link checker options.
pub fn filter_urls(
    urls: Vec<(usize, String, String)>,
    repos_only: bool,
    include_crates: bool,
) -> Vec<(usize, String, String)> {
    urls.into_iter()
        .filter(|(_, _, url)| {
            if repos_only && !is_repo_url(url) {
                return false;
            }
            if !include_crates && is_crates_url(url) {
                return false;
            }
            true
        })
        .collect()
}

fn is_repo_url(url: &str) -> bool {
    let Some(host) = url
        .parse::<Url>()
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_ascii_lowercase))
    else {
        return false;
    };
    ["github.com", "gitlab.com"].iter().any(|domain| {
        host == *domain
            || host
                .strip_suffix(domain)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

fn is_crates_url(url: &str) -> bool {
    url.parse::<Url>()
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|host| {
            host == "crates.io"
                || host
                    .strip_suffix("crates.io")
                    .is_some_and(|prefix| prefix.ends_with('.'))
        })
}

/// Check URLs concurrently while preserving their original order.
pub fn check_urls(
    urls: &[(usize, String, String)],
    timeout: Duration,
    concurrency: usize,
) -> Vec<LinkCheckResult> {
    if urls.is_empty() {
        return Vec::new();
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static("awesome-rust-formalized-reasoning-link-checker/1.0"),
    );

    let client = Client::builder()
        .timeout(timeout)
        .default_headers(headers)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("failed to create HTTP client");

    let worker_count = concurrency.max(1).min(urls.len());
    let results: Vec<Mutex<Option<LinkCheckResult>>> =
        urls.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let completed = AtomicUsize::new(0);
    let show_progress = std::io::stderr().is_terminal();

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= urls.len() {
                        break;
                    }
                    let (line_number, name, url) = &urls[index];
                    let status = check_url(&client, url);
                    *results[index].lock().expect("result mutex poisoned") =
                        Some(LinkCheckResult {
                            line_number: *line_number,
                            name: name.clone(),
                            url: url.clone(),
                            status,
                        });
                    let completed_count = completed.fetch_add(1, Ordering::Relaxed) + 1;
                    if show_progress {
                        eprint!("\r[{completed_count}/{}] Checked {}", urls.len(), name);
                    }
                    // Small delay to avoid hammering hosts and APIs.
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        }
    });

    if show_progress {
        eprintln!();
    }

    results
        .into_iter()
        .map(|result| {
            result
                .into_inner()
                .expect("result mutex poisoned")
                .expect("every URL has a result")
        })
        .collect()
}

fn check_url(client: &Client, url: &str) -> LinkStatus {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return LinkStatus::Skipped;
    }

    if let Ok(response) = client.head(url).send() {
        let status = response.status();
        if status.is_success() {
            return LinkStatus::Ok(status.as_u16());
        }
        if status.is_redirection() {
            return redirect_status(url, response.headers().get("location"));
        }
    }

    // Some servers reject HEAD requests, so fall back to GET.
    match client.get(url).send() {
        Ok(response) => {
            let status = response.status();
            if status.is_success() {
                LinkStatus::Ok(status.as_u16())
            } else if status.is_redirection() {
                redirect_status(url, response.headers().get("location"))
            } else if status == StatusCode::NOT_FOUND {
                LinkStatus::NotFound
            } else {
                LinkStatus::Error(format!("HTTP {status}"))
            }
        }
        Err(error) => LinkStatus::Error(error.to_string()),
    }
}

fn redirect_status(url: &str, location: Option<&HeaderValue>) -> LinkStatus {
    let location = location
        .and_then(|value| value.to_str().ok())
        .unwrap_or("unknown");
    let resolved = Url::parse(url)
        .and_then(|base| base.join(location))
        .map(|target| target.to_string())
        .unwrap_or_else(|_| location.to_string());
    LinkStatus::Redirect(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_urls() {
        let urls = vec![
            (1, "a".to_string(), "https://github.com/o/a".to_string()),
            (2, "b".to_string(), "https://crates.io/crates/b".to_string()),
            (
                3,
                "c".to_string(),
                "https://example.com/project".to_string(),
            ),
        ];
        let repos = filter_urls(urls.clone(), true, false);
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].1, "a");

        let all_non_crates = filter_urls(urls.clone(), false, false);
        assert_eq!(all_non_crates.len(), 2);

        let all = filter_urls(urls, false, true);
        assert_eq!(all.len(), 3);

        let lookalikes = vec![
            (
                1,
                "evil".to_string(),
                "https://notgithub.com/owner/repo".to_string(),
            ),
            (
                2,
                "query".to_string(),
                "https://example.com/?github.com".to_string(),
            ),
            (
                3,
                "subdomain".to_string(),
                "https://www.github.com/owner/repo".to_string(),
            ),
        ];
        let filtered = filter_urls(lookalikes, true, true);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].1, "subdomain");
    }

    #[test]
    fn test_redirect_status_resolves_relative_url() {
        let header = HeaderValue::from_static("/target");
        assert_eq!(
            redirect_status("https://example.com/base/page", Some(&header)),
            LinkStatus::Redirect("https://example.com/target".to_string())
        );
    }
}
