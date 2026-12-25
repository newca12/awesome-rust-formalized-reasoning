//! Library for parsing, validating, and maintaining
//! awesome-rust-formalized-reasoning.

pub mod links;
pub mod lint;
pub mod metadata;
pub mod parser;
pub mod sort;
pub mod stats;

pub use links::{LinkCheckResult, LinkStatus, check_urls, filter_urls};
pub use lint::{LintRule, LintViolation, lint_readme, lint_readme_with_max_length};
pub use metadata::{
    BadgeAction, BadgeUpdate, RepoMetadata, UpdateThresholds, apply_badge_updates,
    apply_updates_to_content, calculate_updates, create_github_client, extract_github_repos,
    fetch_repo_metadata, parse_github_repo_url,
};
pub use parser::{
    BADGES, DEFAULT_INACTIVITY_MONTHS, Entry, LinkedBadge, MAX_RENDERED_LENGTH, ParseError,
    ParseResult, Section, calculate_rendered_length, extract_urls, parse_entry, parse_readme,
};
pub use sort::sort_readme;
pub use stats::{ReadmeStats, calculate_stats};
