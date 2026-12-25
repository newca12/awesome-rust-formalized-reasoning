//! README parsing and markdown rendering helpers.

use std::collections::HashSet;

use winnow::combinator::{alt, delimited};
use winnow::prelude::*;
use winnow::token::{literal, take_until, take_while};

/// Known badge emojis used in the README
pub const BADGES: &[&str] = &[
    ":fire:",               // Actively maintained
    ":skull:",              // Archived
    ":watch:",              // Benchmark
    ":diamonds:",           // Best in Class
    ":book:",               // Book implementation
    ":package:",            // Crate(s)
    ":100:",                // Crates keyword fully listed
    ":recycle:",            // Deleted by author
    ":mortar_board:",       // Educational project
    ":ghost:",              // Exhumated
    ":zzz:",                // Inactive
    ":information_source:", // List of resources
    ":factory:",            // Paper with code
    ":star:",               // Popular
    ":lab_coat:",           // Research paper
    ":loudspeaker:",        // Announcement
    ":baby_chick:",         // Toy project
    ":robot:",              // Vibe coding
    ":tv:",                 // Video
    ":eyes:",               // Web demo
    ":construction:",       // WIP
];

/// Maximum allowed rendered line length (based on the shari entry)
pub const MAX_RENDERED_LENGTH: usize = 116;

/// Default inactivity threshold in months for the :zzz: badge
pub const DEFAULT_INACTIVITY_MONTHS: u32 = 24;

/// Represents a parsed entry from the README
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Line number in the source file (1-indexed)
    pub line_number: usize,
    /// The project name (text inside the first link)
    pub name: String,
    /// Whether the name is struck through (~~name~~)
    pub is_deleted: bool,
    /// The main repository URL
    pub repo_url: String,
    /// Crate links (URLs from :package: badges)
    pub crate_urls: Vec<String>,
    /// Other linked badges (e.g., :tv:, :lab_coat: with URLs)
    pub linked_badges: Vec<LinkedBadge>,
    /// Unlinked badges (e.g., :star:, :fire:)
    pub badges: Vec<String>,
    /// The description text after " - "
    pub description: String,
    /// The raw line content
    pub raw_line: String,
}

/// A badge that has an associated URL
#[derive(Debug, Clone, PartialEq)]
pub struct LinkedBadge {
    pub badge: String,
    pub url: String,
}

/// Represents a section in the README
#[derive(Debug, Clone)]
pub struct Section {
    pub level: u8,
    pub title: String,
    /// Full heading path from the top-level heading to this section
    pub path: Vec<String>,
    pub line_number: usize,
    pub entries: Vec<Entry>,
}

impl Section {
    /// Whether this section belongs to the `Resources` part of the list.
    pub fn is_resources(&self) -> bool {
        self.path
            .first()
            .is_some_and(|title| title.eq_ignore_ascii_case("Resources"))
    }

    /// Whether entries in this section follow project-entry conventions.
    pub fn is_project(&self) -> bool {
        let Some(top_level) = self.path.first() else {
            return false;
        };
        !["resources", "contents", "about", "legend"]
            .iter()
            .any(|ignored| top_level.eq_ignore_ascii_case(ignored))
    }
}

/// Result of parsing the README
#[derive(Debug, Default)]
pub struct ParseResult {
    pub sections: Vec<Section>,
    pub entries: Vec<Entry>,
    pub errors: Vec<ParseError>,
}

/// Parsing error
#[derive(Debug, Clone)]
pub struct ParseError {
    pub line_number: usize,
    pub message: String,
    pub raw_line: String,
}

// `- [Name](url)` or `- [~~Name~~](url)`.
fn entry_head<'i>(input: &mut &'i str) -> ModalResult<(&'i str, bool, &'i str)> {
    let _ = literal("- ").parse_next(input)?;

    let (is_deleted, name) = alt((
        delimited(literal("[~~"), take_until(1.., "~~]"), literal("~~]")).map(|name| (true, name)),
        delimited(literal("["), take_until(1.., "]"), literal("]")).map(|name| (false, name)),
    ))
    .parse_next(input)?;

    let repo_url = delimited(literal("("), take_until(0.., ")"), literal(")")).parse_next(input)?;

    Ok((name, is_deleted, repo_url))
}

// `[:badge:](url)`.
fn linked_badge<'i>(input: &mut &'i str) -> ModalResult<(&'i str, &'i str)> {
    let badge = delimited(literal("[:"), take_until(1.., ":]"), literal(":]")).parse_next(input)?;
    let url = delimited(literal("("), take_until(0.., ")"), literal(")")).parse_next(input)?;
    Ok((badge, url))
}

// `:badge:`.
fn unlinked_badge<'i>(input: &mut &'i str) -> ModalResult<&'i str> {
    delimited(
        literal(":"),
        take_while(1.., |c: char| {
            c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-')
        }),
        literal(":"),
    )
    .parse_next(input)
}

/// Parse a single entry line into an Entry struct
pub fn parse_entry(line: &str, line_number: usize) -> Result<Entry, ParseError> {
    let raw_line = line.to_string();
    let trimmed = line.trim();

    if !trimmed.starts_with("- ") {
        return Err(ParseError {
            line_number,
            message: "Entry must start with '- '".to_string(),
            raw_line,
        });
    }

    let mut input = trimmed;
    let (name, is_deleted, repo_url) =
        entry_head.parse_next(&mut input).map_err(|_| ParseError {
            line_number,
            message: "Entry must have a linked name [Name](url)".to_string(),
            raw_line: raw_line.clone(),
        })?;

    let mut crate_urls = Vec::new();
    let mut linked_badges = Vec::new();
    let mut badges = Vec::new();
    let mut description = String::new();

    let mut pos = input;
    while !pos.is_empty() {
        if let Some(after_separator) = pos.strip_prefix(" - ") {
            description = after_separator.trim().to_string();
            break;
        }

        let mut probe = pos;
        if let Ok((badge_name, url)) = linked_badge.parse_next(&mut probe) {
            let badge = format!(":{badge_name}:");
            if badge == ":package:" {
                crate_urls.push(url.to_string());
            } else {
                linked_badges.push(LinkedBadge {
                    badge,
                    url: url.to_string(),
                });
            }
            pos = probe;
            continue;
        }

        let mut probe = pos;
        if let Ok(badge_name) = unlinked_badge.parse_next(&mut probe) {
            let badge = format!(":{badge_name}:");
            if BADGES.contains(&badge.as_str()) {
                badges.push(badge);
                pos = probe;
                continue;
            }
        }

        // Advance by the byte length of the current character (handles multi-byte UTF-8)
        let ch = pos.chars().next().expect("non-empty slice has a character");
        pos = &pos[ch.len_utf8()..];
    }

    Ok(Entry {
        line_number,
        name: name.to_string(),
        is_deleted,
        repo_url: repo_url.to_string(),
        crate_urls,
        linked_badges,
        badges,
        description,
        raw_line,
    })
}

/// Calculate the rendered length of a markdown line.
///
/// Rules:
/// 1. Link syntax `[text](url)` -> count only `text` length (URL is hidden)
/// 2. Badge emojis `:emoji_name:` -> count as 1 character (renders as a single emoji glyph)
/// 3. Linked badges `[:emoji:](url)` -> count as 1 character (emoji with hidden URL)
/// 4. List prefix `- ` -> count as 2 characters
/// 5. Plain text -> count as-is
pub fn calculate_rendered_length(line: &str) -> usize {
    let mut length = 0;
    let mut pos = 0;
    let chars: Vec<char> = line.chars().collect();

    while pos < chars.len() {
        // Linked badge [:emoji:](url) counts as one rendered glyph.
        if pos + 1 < chars.len()
            && chars[pos] == '['
            && chars[pos + 1] == ':'
            && let Some(badge_end) = find_pattern(&chars, pos + 2, ":]")
        {
            let after_badge = badge_end + 2;
            if after_badge < chars.len()
                && chars[after_badge] == '('
                && let Some(url_end) = find_char(&chars, after_badge + 1, ')')
            {
                length += 1;
                pos = url_end + 1;
                continue;
            }
        }

        // Regular link [text](url) counts only its text.
        if chars[pos] == '['
            && let Some(text_end) = find_char(&chars, pos + 1, ']')
            && text_end + 1 < chars.len()
            && chars[text_end + 1] == '('
            && let Some(url_end) = find_char(&chars, text_end + 2, ')')
        {
            let text: String = chars[pos + 1..text_end].iter().collect();
            let clean_text = text.trim_start_matches("~~").trim_end_matches("~~");
            length += clean_text.chars().count();
            pos = url_end + 1;
            continue;
        }

        // Unlinked emoji :name: counts as one rendered glyph.
        if chars[pos] == ':'
            && let Some(emoji_end) = find_char(&chars, pos + 1, ':')
        {
            let potential_badge: String = chars[pos..=emoji_end].iter().collect();
            if BADGES.contains(&potential_badge.as_str()) {
                length += 1;
                pos = emoji_end + 1;
                continue;
            }
        }

        length += 1;
        pos += 1;
    }

    length
}

fn find_char(chars: &[char], start: usize, target: char) -> Option<usize> {
    for (i, &c) in chars[start..].iter().enumerate() {
        if c == target {
            return Some(start + i);
        }
    }
    None
}

fn find_pattern(chars: &[char], start: usize, pattern: &str) -> Option<usize> {
    let pattern_chars: Vec<char> = pattern.chars().collect();
    let pattern_len = pattern_chars.len();

    if start + pattern_len > chars.len() {
        return None;
    }

    for i in start..=chars.len() - pattern_len {
        if chars[i..i + pattern_len] == pattern_chars[..] {
            return Some(i);
        }
    }
    None
}

/// Parse the entire README file
pub fn parse_readme(content: &str) -> ParseResult {
    let mut sections = Vec::new();
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    let mut current_section: Option<Section> = None;
    let mut heading_stack: Vec<(u8, String)> = Vec::new();
    let mut ignored_section = false;

    for (line_idx, line) in content.lines().enumerate() {
        let line_number = line_idx + 1;

        if line.starts_with('#') {
            if let Some(section) = current_section.take() {
                sections.push(section);
            }

            let level = line.chars().take_while(|&c| c == '#').count() as u8;
            let title = line.trim_start_matches('#').trim().to_string();

            while heading_stack
                .last()
                .is_some_and(|(stack_level, _)| *stack_level >= level)
            {
                heading_stack.pop();
            }
            heading_stack.push((level, title.clone()));
            let path = heading_stack
                .iter()
                .map(|(_, heading)| heading.clone())
                .collect::<Vec<_>>();

            ignored_section = path.first().is_some_and(|top_level| {
                ["contents", "legend", "about"]
                    .iter()
                    .any(|ignored| top_level.eq_ignore_ascii_case(ignored))
            });

            current_section = Some(Section {
                level,
                title,
                path,
                line_number,
                entries: Vec::new(),
            });
        } else if line.trim().starts_with("- [") && !ignored_section {
            match parse_entry(line, line_number) {
                Ok(entry) => {
                    entries.push(entry.clone());
                    if let Some(ref mut section) = current_section {
                        section.entries.push(entry);
                    }
                }
                Err(error) => errors.push(error),
            }
        }
    }

    if let Some(section) = current_section {
        sections.push(section);
    }

    ParseResult {
        sections,
        entries,
        errors,
    }
}

/// Extract all HTTP(S) URLs from markdown links in the README for link checking.
///
/// Returns `(line_number, label, url)` tuples in line order, without duplicate
/// `(line, url)` pairs.
pub fn extract_urls(content: &str) -> Vec<(usize, String, String)> {
    let parse_result = parse_readme(content);
    let entries_by_line = parse_result
        .entries
        .iter()
        .map(|entry| (entry.line_number, entry))
        .collect::<std::collections::HashMap<_, _>>();

    let mut urls = Vec::new();
    let mut seen = HashSet::new();

    for (line_idx, line) in content.lines().enumerate() {
        let line_number = line_idx + 1;
        let entry = entries_by_line.get(&line_number).copied();

        if let Some(entry) = entry {
            push_url(
                &mut urls,
                &mut seen,
                line_number,
                entry.name.clone(),
                entry.repo_url.clone(),
            );
            for url in &entry.crate_urls {
                push_url(
                    &mut urls,
                    &mut seen,
                    line_number,
                    format!("{} (crate)", entry.name),
                    url.clone(),
                );
            }
            for badge in &entry.linked_badges {
                push_url(
                    &mut urls,
                    &mut seen,
                    line_number,
                    format!("{} ({})", entry.name, badge.badge),
                    badge.url.clone(),
                );
            }
        }

        for url in find_markdown_urls(line) {
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                continue;
            }
            let label = entry
                .map(|entry| entry.name.clone())
                .unwrap_or_else(|| format!("line {}", line_number));
            push_url(&mut urls, &mut seen, line_number, label, url.to_string());
        }
    }

    urls
}

fn push_url(
    urls: &mut Vec<(usize, String, String)>,
    seen: &mut HashSet<(usize, String)>,
    line_number: usize,
    label: String,
    url: String,
) {
    if !url.is_empty() && seen.insert((line_number, url.clone())) {
        urls.push((line_number, label, url));
    }
}

fn find_markdown_urls(line: &str) -> Vec<&str> {
    let bytes = line.as_bytes();
    let mut urls = Vec::new();
    let mut i = 0;

    while i + 1 < bytes.len() {
        if bytes[i] == b']' && bytes[i + 1] == b'(' {
            let start = i + 2;
            if let Some(rel_end) = line[start..].find(')') {
                let end = start + rel_end;
                if end > start {
                    urls.push(&line[start..end]);
                }
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }

    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_rendered_length_simple() {
        let line = "- [shari](https://github.com/nyuichi/shari) - proof assistant based on the internal language of topos with NNO (intuitionistic higher-order arithmetic).";
        assert_eq!(calculate_rendered_length(line), 116);
    }

    #[test]
    fn test_calculate_rendered_length_with_badges() {
        let line = "- [BatSat](https://github.com/c-cube/batsat) [:package:](https://crates.io/crates/batsat):star: - solver forked from ratsat.";
        let len = calculate_rendered_length(line);
        assert!(len < 100);
    }

    #[test]
    fn test_calculate_rendered_length_counts_known_badges_as_one() {
        let line = "- [x](https://example.com) :loudspeaker::robot: - desc.";
        assert_eq!(calculate_rendered_length(line), 2 + 1 + 1 + 1 + 1 + 3 + 5);
    }

    #[test]
    fn test_parse_entry_simple() {
        let line = "- [shari](https://github.com/nyuichi/shari) - proof assistant.";
        let entry = parse_entry(line, 1).unwrap();
        assert_eq!(entry.name, "shari");
        assert_eq!(entry.repo_url, "https://github.com/nyuichi/shari");
        assert_eq!(entry.description, "proof assistant.");
        assert!(!entry.is_deleted);
    }

    #[test]
    fn test_parse_entry_with_badges() {
        let line = "- [BatSat](https://github.com/c-cube/batsat) [:package:](https://crates.io/crates/batsat):star: - solver.";
        let entry = parse_entry(line, 1).unwrap();
        assert_eq!(entry.name, "BatSat");
        assert_eq!(entry.crate_urls, vec!["https://crates.io/crates/batsat"]);
        assert_eq!(entry.badges, vec![":star:"]);
        assert_eq!(entry.description, "solver.");
    }

    #[test]
    fn test_parse_entry_deleted() {
        let line = "- [~~cobalt~~](https://github.com/lcnr/cobalt) :recycle: - a wip minimal proof assistant.";
        let entry = parse_entry(line, 1).unwrap();
        assert_eq!(entry.name, "cobalt");
        assert!(entry.is_deleted);
    }

    #[test]
    fn test_parse_entry_with_linked_badges_and_links_in_description() {
        let line = "- [OxiZ](https://github.com/cool-japan/oxiz) [:package:](https://crates.io/crates/oxiz-core)[:loudspeaker:](https://example.com/post):diamonds: - reimplements [Z3](https://www.microsoft.com/z3).";
        let entry = parse_entry(line, 1).unwrap();
        assert_eq!(entry.crate_urls, vec!["https://crates.io/crates/oxiz-core"]);
        assert_eq!(
            entry.linked_badges,
            vec![LinkedBadge {
                badge: ":loudspeaker:".to_string(),
                url: "https://example.com/post".to_string(),
            }]
        );
        assert_eq!(entry.badges, vec![":diamonds:"]);
        assert_eq!(
            entry.description,
            "reimplements [Z3](https://www.microsoft.com/z3)."
        );
    }

    #[test]
    fn test_parse_readme_tracks_section_paths_and_resources() {
        let content = "## Projects\n\n### Provers\n\n- [A](https://example.com/a) - a.\n\n## Resources\n\n### Books\n\n- [Book](https://example.com/book) - a book.\n";
        let parsed = parse_readme(content);
        assert_eq!(parsed.entries.len(), 2);
        let projects = parsed
            .sections
            .iter()
            .find(|section| section.title == "Provers")
            .unwrap();
        assert!(projects.is_project());
        assert_eq!(projects.path, vec!["Projects", "Provers"]);
        let books = parsed
            .sections
            .iter()
            .find(|section| section.title == "Books")
            .unwrap();
        assert!(books.is_resources());
        assert!(!books.is_project());
        assert_eq!(books.path, vec!["Resources", "Books"]);
    }

    #[test]
    fn test_parse_readme_skips_contents_and_records_errors() {
        let content = "## Contents\n\n- [Projects](#projects)\n\n## Projects\n\n- [broken\n";
        let parsed = parse_readme(content);
        assert!(parsed.entries.is_empty());
        assert_eq!(parsed.errors.len(), 1);
        assert_eq!(parsed.errors[0].line_number, 7);
    }

    #[test]
    fn test_extract_urls_includes_entry_and_description_links() {
        let content = "## Projects\n\n- [A](https://example.com/a) - uses [B](https://example.com/b).\n\nProse [link](https://example.com/prose).\n";
        let urls = extract_urls(content);
        let values = urls
            .iter()
            .map(|(_, _, url)| url.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            values,
            vec![
                "https://example.com/a",
                "https://example.com/b",
                "https://example.com/prose"
            ]
        );
    }
}
