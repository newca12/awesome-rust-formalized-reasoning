//! README statistics.

use std::collections::HashMap;

use crate::parser::{calculate_rendered_length, parse_readme};

/// Statistics about the README
#[derive(Debug, Default)]
pub struct ReadmeStats {
    pub total_entries: usize,
    pub entries_by_section: HashMap<String, usize>,
    pub badge_counts: HashMap<String, usize>,
    pub entries_with_crates: usize,
    pub deleted_entries: usize,
    pub github_links: usize,
    pub gitlab_links: usize,
    pub average_description_length: f64,
    pub longest_rendered_line: (usize, usize, String), // (line_number, length, name)
}

/// Calculate statistics for the README
pub fn calculate_stats(content: &str) -> ReadmeStats {
    let parse_result = parse_readme(content);
    let mut stats = ReadmeStats {
        total_entries: parse_result.entries.len(),
        ..Default::default()
    };

    let mut total_desc_len = 0;
    let mut longest_rendered = 0;

    for section in &parse_result.sections {
        if !section.entries.is_empty() {
            let key = section.path.join(" / ");
            stats.entries_by_section.insert(key, section.entries.len());
        }
    }

    for entry in &parse_result.entries {
        for badge in &entry.badges {
            *stats.badge_counts.entry(badge.clone()).or_insert(0) += 1;
        }
        for linked in &entry.linked_badges {
            *stats.badge_counts.entry(linked.badge.clone()).or_insert(0) += 1;
        }

        if !entry.crate_urls.is_empty() {
            stats.entries_with_crates += 1;
            *stats
                .badge_counts
                .entry(":package:".to_string())
                .or_insert(0) += entry.crate_urls.len();
        }

        if entry.is_deleted {
            stats.deleted_entries += 1;
        }

        if entry.repo_url.contains("github.com") {
            stats.github_links += 1;
        } else if entry.repo_url.contains("gitlab") {
            stats.gitlab_links += 1;
        }

        total_desc_len += entry.description.chars().count();

        let rendered_len = calculate_rendered_length(&entry.raw_line);
        if rendered_len > longest_rendered {
            longest_rendered = rendered_len;
            stats.longest_rendered_line = (entry.line_number, rendered_len, entry.name.clone());
        }
    }

    if stats.total_entries > 0 {
        stats.average_description_length = total_desc_len as f64 / stats.total_entries as f64;
    }

    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_stats() {
        let content = "## Projects\n\n### Provers\n\n- [A](https://github.com/o/a) [:package:](https://crates.io/crates/a):star: - does things.\n- [~~B~~](https://gitlab.com/o/b) :recycle: - gone.\n";
        let stats = calculate_stats(content);
        assert_eq!(stats.total_entries, 2);
        assert_eq!(stats.entries_with_crates, 1);
        assert_eq!(stats.deleted_entries, 1);
        assert_eq!(stats.github_links, 1);
        assert_eq!(stats.gitlab_links, 1);
        assert_eq!(stats.badge_counts[":star:"], 1);
        assert_eq!(stats.badge_counts[":package:"], 1);
        assert_eq!(stats.entries_by_section["Projects / Provers"], 2);
    }

    #[test]
    fn test_calculate_stats_empty() {
        let stats = calculate_stats("");
        assert_eq!(stats.total_entries, 0);
        assert_eq!(stats.average_description_length, 0.0);
    }
}
