//! GitHub repository metadata fetching and README badge updates.

use std::collections::BTreeMap;
use std::time::Duration;

use chrono::{DateTime, Utc};
use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use serde::Deserialize;

use crate::parser::parse_readme;

/// Thresholds used to decide which status badges an entry should have.
#[derive(Debug, Clone, Copy)]
pub struct UpdateThresholds {
    pub star_threshold: u64,
    pub active_months: u32,
    pub inactive_months: u32,
}

/// Repository metadata needed to maintain status badges.
#[derive(Debug, Clone)]
pub struct RepoMetadata {
    pub owner: String,
    pub name: String,
    pub stars: u64,
    pub is_archived: bool,
    pub last_commit: Option<DateTime<Utc>>,
    pub line_number: usize,
}

/// A single badge addition or removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeAction {
    AddStar,
    RemoveStar,
    AddFire,
    RemoveFire,
    AddZzz,
    RemoveZzz,
    AddSkull,
    RemoveSkull,
}

impl BadgeAction {
    pub fn action_name(self) -> &'static str {
        match self {
            BadgeAction::AddStar => "add_star",
            BadgeAction::RemoveStar => "remove_star",
            BadgeAction::AddFire => "add_fire",
            BadgeAction::RemoveFire => "remove_fire",
            BadgeAction::AddZzz => "add_zzz",
            BadgeAction::RemoveZzz => "remove_zzz",
            BadgeAction::AddSkull => "add_skull",
            BadgeAction::RemoveSkull => "remove_skull",
        }
    }

    pub fn added_badge(self) -> Option<&'static str> {
        match self {
            BadgeAction::AddStar => Some(":star:"),
            BadgeAction::AddFire => Some(":fire:"),
            BadgeAction::AddZzz => Some(":zzz:"),
            BadgeAction::AddSkull => Some(":skull:"),
            _ => None,
        }
    }

    pub fn removed_badge(self) -> Option<&'static str> {
        match self {
            BadgeAction::RemoveStar => Some(":star:"),
            BadgeAction::RemoveFire => Some(":fire:"),
            BadgeAction::RemoveZzz => Some(":zzz:"),
            BadgeAction::RemoveSkull => Some(":skull:"),
            _ => None,
        }
    }
}

/// A badge update report entry.
#[derive(Debug, Clone)]
pub struct BadgeUpdate {
    pub line_number: usize,
    pub repo: String,
    pub action: BadgeAction,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
struct RepoResponse {
    stargazers_count: u64,
    archived: bool,
    pushed_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CommitResponse {
    commit: CommitDetails,
}

#[derive(Debug, Deserialize)]
struct CommitDetails {
    author: Option<GitActor>,
    committer: Option<GitActor>,
}

#[derive(Debug, Deserialize)]
struct GitActor {
    date: Option<String>,
}

/// Create a GitHub REST client, optionally authenticated with a bearer token.
pub fn create_github_client(token: Option<&str>) -> Result<Client, String> {
    let mut headers = HeaderMap::new();
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static("awesome-rust-formalized-reasoning/1.0"),
    );

    if let Some(token) = token.filter(|token| !token.trim().is_empty()) {
        let value = HeaderValue::from_str(&format!("Bearer {}", token.trim()))
            .map_err(|error| format!("invalid GitHub token: {error}"))?;
        headers.insert(AUTHORIZATION, value);
    }

    Client::builder()
        .timeout(Duration::from_secs(30))
        .default_headers(headers)
        .build()
        .map_err(|error| format!("failed to create GitHub client: {error}"))
}

/// Fetch repository metadata from the GitHub REST API.
pub fn fetch_repo_metadata(
    client: &Client,
    owner: &str,
    name: &str,
    line_number: usize,
) -> Result<RepoMetadata, String> {
    let url = format!("https://api.github.com/repos/{owner}/{name}");
    let response = client
        .get(&url)
        .send()
        .map_err(|error| format!("request failed: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("GitHub API returned HTTP {status}"));
    }
    let repo: RepoResponse = response
        .json()
        .map_err(|error| format!("invalid repository response: {error}"))?;

    let pushed_at = repo.pushed_at.as_deref().and_then(parse_rfc3339);
    let commits_url = format!("https://api.github.com/repos/{owner}/{name}/commits?per_page=1");
    let last_commit = fetch_last_commit(client, &commits_url)
        .ok()
        .flatten()
        .or(pushed_at);

    Ok(RepoMetadata {
        owner: owner.to_string(),
        name: name.to_string(),
        stars: repo.stargazers_count,
        is_archived: repo.archived,
        last_commit,
        line_number,
    })
}

fn fetch_last_commit(client: &Client, commits_url: &str) -> Result<Option<DateTime<Utc>>, String> {
    let response = client
        .get(commits_url)
        .send()
        .map_err(|error| format!("request failed: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("GitHub API returned HTTP {status}"));
    }
    let commits: Vec<CommitResponse> = response
        .json()
        .map_err(|error| format!("invalid commits response: {error}"))?;

    let Some(first) = commits.first() else {
        return Ok(None);
    };
    let CommitDetails { author, committer } = &first.commit;
    let date = committer
        .as_ref()
        .and_then(|actor| actor.date.as_deref())
        .or_else(|| author.as_ref().and_then(|actor| actor.date.as_deref()));
    Ok(date.and_then(parse_rfc3339))
}

fn parse_rfc3339(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|date| date.with_timezone(&Utc))
}

/// Parse `https://github.com/owner/repo` URLs.
pub fn parse_github_repo_url(url: &str) -> Option<(String, String)> {
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))
        .or_else(|| url.strip_prefix("https://www.github.com/"))?;
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let mut parts = rest.split('/').filter(|part| !part.is_empty());
    let owner = parts.next()?;
    let name = parts.next()?.trim_end_matches(".git");
    if owner.is_empty() || name.is_empty() {
        None
    } else {
        Some((owner.to_string(), name.to_string()))
    }
}

/// Extract GitHub repositories from project entries in the README.
pub fn extract_github_repos(content: &str) -> Vec<(usize, String, String)> {
    let parsed = parse_readme(content);
    let mut repos = Vec::new();

    for section in &parsed.sections {
        if !section.is_project() {
            continue;
        }
        for entry in &section.entries {
            if entry.is_deleted {
                continue;
            }
            if let Some((owner, name)) = parse_github_repo_url(&entry.repo_url) {
                repos.push((entry.line_number, owner, name));
            }
        }
    }

    repos
}

/// Determine which status badges should be added or removed for an entry.
pub fn calculate_updates(
    metadata: &RepoMetadata,
    current_line: &str,
    thresholds: &UpdateThresholds,
    now: DateTime<Utc>,
) -> Vec<BadgeUpdate> {
    let mut updates = Vec::new();
    let repo_name = format!("{}/{}", metadata.owner, metadata.name);

    let existing_badges = crate::parse_entry(current_line, metadata.line_number)
        .map(|entry| entry.badges)
        .unwrap_or_default();
    let has_badge = |badge: &str| existing_badges.iter().any(|existing| existing == badge);

    let mut push = |action: BadgeAction, reason: String| {
        updates.push(BadgeUpdate {
            line_number: metadata.line_number,
            repo: repo_name.clone(),
            action,
            reason,
        });
    };

    let want_star = metadata.stars >= thresholds.star_threshold;
    match (has_badge(":star:"), want_star) {
        (false, true) => push(
            BadgeAction::AddStar,
            format!(
                "{} stars (threshold: {})",
                metadata.stars, thresholds.star_threshold
            ),
        ),
        (true, false) => push(
            BadgeAction::RemoveStar,
            format!(
                "{} stars (below threshold: {})",
                metadata.stars, thresholds.star_threshold
            ),
        ),
        _ => {}
    }

    match (has_badge(":skull:"), metadata.is_archived) {
        (false, true) => push(BadgeAction::AddSkull, "repository is archived".to_string()),
        (true, false) => push(
            BadgeAction::RemoveSkull,
            "repository is no longer archived".to_string(),
        ),
        _ => {}
    }

    if let Some(last_commit) = metadata.last_commit {
        let months_since_commit = now.signed_duration_since(last_commit).num_days() / 30;
        let is_active =
            !metadata.is_archived && months_since_commit <= i64::from(thresholds.active_months);
        let is_inactive = !metadata.is_archived
            && !is_active
            && months_since_commit >= i64::from(thresholds.inactive_months);

        match (has_badge(":fire:"), is_active) {
            (false, true) => push(
                BadgeAction::AddFire,
                format!("active: last commit {} months ago", months_since_commit),
            ),
            (true, false) => push(
                BadgeAction::RemoveFire,
                format!("not active: last commit {} months ago", months_since_commit),
            ),
            _ => {}
        }

        match (has_badge(":zzz:"), is_inactive) {
            (false, true) => push(
                BadgeAction::AddZzz,
                format!("inactive: last commit {} months ago", months_since_commit),
            ),
            (true, false) => push(
                BadgeAction::RemoveZzz,
                format!(
                    "not inactive: last commit {} months ago",
                    months_since_commit
                ),
            ),
            _ => {}
        }
    }

    updates
}

/// Apply badge actions to one README line.
pub fn apply_badge_updates(line: &str, actions: &[BadgeAction]) -> String {
    if actions.is_empty() {
        return line.to_string();
    }
    let Some(separator) = description_separator_index(line) else {
        return line.to_string();
    };

    let mut prefix = line[..separator].to_string();
    let suffix = &line[separator..];

    for action in actions {
        if let Some(token) = action.removed_badge()
            && let Some(position) = prefix.find(token)
        {
            prefix.replace_range(position..position + token.len(), "");
        }
    }

    let mut added = String::new();
    for token in [":star:", ":fire:", ":zzz:", ":skull:"] {
        if actions
            .iter()
            .any(|action| action.added_badge() == Some(token))
        {
            added.push_str(token);
        }
    }

    let trimmed = prefix.trim_end();
    let has_linked_or_crate = crate::parse_entry(line, 0)
        .is_ok_and(|entry| !entry.crate_urls.is_empty() || !entry.linked_badges.is_empty());
    let spacer = if !added.is_empty() && !trimmed.ends_with(':') && !has_linked_or_crate {
        " "
    } else {
        ""
    };

    format!("{trimmed}{spacer}{added}{suffix}")
}

fn description_separator_index(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut bracket_depth = 0usize;
    let mut paren_depth = 0usize;

    for index in 0..bytes.len() {
        match bytes[index] {
            b'[' => bracket_depth += 1,
            b']' => bracket_depth = bracket_depth.saturating_sub(1),
            b'(' => paren_depth += 1,
            b')' => paren_depth = paren_depth.saturating_sub(1),
            b' ' if bracket_depth == 0
                && paren_depth == 0
                && bytes[index..].starts_with(b" - ") =>
            {
                return Some(index);
            }
            _ => {}
        }
    }

    None
}

/// Apply updates to README content, modifying only the affected lines.
pub fn apply_updates_to_content(content: &str, updates: &[BadgeUpdate]) -> String {
    if updates.is_empty() {
        return content.to_string();
    }

    let mut by_line: BTreeMap<usize, Vec<BadgeAction>> = BTreeMap::new();
    for update in updates {
        by_line
            .entry(update.line_number)
            .or_default()
            .push(update.action);
    }

    let had_trailing_newline = content.ends_with('\n');
    let mut lines = content.lines().map(str::to_owned).collect::<Vec<_>>();
    for (line_number, actions) in by_line {
        if let Some(line) = lines.get_mut(line_number.saturating_sub(1)) {
            *line = apply_badge_updates(line, &actions);
        }
    }

    let mut updated = lines.join("\n");
    if had_trailing_newline {
        updated.push('\n');
    }
    updated
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(stars: u64, archived: bool, last_commit: Option<DateTime<Utc>>) -> RepoMetadata {
        RepoMetadata {
            owner: "owner".to_string(),
            name: "repo".to_string(),
            stars,
            is_archived: archived,
            last_commit,
            line_number: 1,
        }
    }

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn test_parse_github_repo_url() {
        assert_eq!(
            parse_github_repo_url("https://github.com/owner/repo"),
            Some(("owner".to_string(), "repo".to_string()))
        );
        assert_eq!(
            parse_github_repo_url("https://github.com/owner/repo.git?x=1"),
            Some(("owner".to_string(), "repo".to_string()))
        );
        assert_eq!(parse_github_repo_url("https://gitlab.com/owner/repo"), None);
    }

    #[test]
    fn test_calculate_updates_adds_and_removes_status_badges() {
        let line = "- [x](https://github.com/owner/repo) :fire: - description.";
        let recent = DateTime::parse_from_rfc3339("2025-12-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let thresholds = UpdateThresholds {
            star_threshold: 100,
            active_months: 6,
            inactive_months: 24,
        };
        let updates = calculate_updates(
            &metadata(150, false, Some(recent)),
            line,
            &thresholds,
            now(),
        );
        let actions = updates.iter().map(|u| u.action).collect::<Vec<_>>();
        assert_eq!(actions, vec![BadgeAction::AddStar]);
    }

    #[test]
    fn test_calculate_updates_inactive_and_archived() {
        let line = "- [x](https://github.com/owner/repo) :star::fire: - description.";
        let old = DateTime::parse_from_rfc3339("2020-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let thresholds = UpdateThresholds {
            star_threshold: 100,
            active_months: 6,
            inactive_months: 24,
        };
        let updates = calculate_updates(&metadata(150, true, Some(old)), line, &thresholds, now());
        let actions = updates.iter().map(|u| u.action).collect::<Vec<_>>();
        assert_eq!(
            actions,
            vec![BadgeAction::AddSkull, BadgeAction::RemoveFire]
        );
    }

    #[test]
    fn test_apply_badge_updates_handles_hyphenated_name_and_separator() {
        let line = "- [Hashi - Bridges Puzzle](https://github.com/o/r) :zzz: - a solver.";
        let updated = apply_badge_updates(
            line,
            &[
                BadgeAction::RemoveZzz,
                BadgeAction::AddStar,
                BadgeAction::AddFire,
            ],
        );
        assert_eq!(
            updated,
            "- [Hashi - Bridges Puzzle](https://github.com/o/r) :star::fire: - a solver."
        );
    }

    #[test]
    fn test_apply_updates_to_content() {
        let content = "## Projects\n\n- [A](https://github.com/o/a) :star: - a.\n- [B](https://github.com/o/b) - b.\n";
        let updates = vec![
            BadgeUpdate {
                line_number: 3,
                repo: "o/a".to_string(),
                action: BadgeAction::RemoveStar,
                reason: String::new(),
            },
            BadgeUpdate {
                line_number: 4,
                repo: "o/b".to_string(),
                action: BadgeAction::AddSkull,
                reason: String::new(),
            },
        ];
        let updated = apply_updates_to_content(content, &updates);
        assert_eq!(
            updated,
            "## Projects\n\n- [A](https://github.com/o/a) - a.\n- [B](https://github.com/o/b) :skull: - b.\n"
        );
    }

    #[test]
    fn test_extract_github_repos_skips_resources_and_deleted_entries() {
        let content = "## Projects\n\n- [A](https://github.com/o/a) - a.\n- [~~B~~](https://github.com/o/b) :recycle: - b.\n\n## Resources\n\n### Demos\n\n- [Demo](https://github.com/o/demo) - demo.\n";
        let repos = extract_github_repos(content);
        assert_eq!(repos, vec![(3, "o".to_string(), "a".to_string())]);
    }
}
