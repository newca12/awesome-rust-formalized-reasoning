//! Alphabetical sorting of project sections.

use crate::parser::parse_entry;

/// Sort entry lines alphabetically (case-insensitively) within every project
/// section, leaving headings, prose, and Resources sections untouched.
pub fn sort_readme(content: &str) -> String {
    let had_trailing_newline = content.ends_with('\n');
    let mut lines = content.lines().map(str::to_owned).collect::<Vec<_>>();
    let mut heading_stack: Vec<(u8, String)> = Vec::new();
    let mut in_project_section = false;
    let mut entry_indices: Vec<usize> = Vec::new();

    for index in 0..lines.len() {
        let line = lines[index].clone();
        if line.starts_with('#') {
            sort_entries(&mut lines, &entry_indices);
            entry_indices.clear();

            let level = line
                .chars()
                .take_while(|&character| character == '#')
                .count() as u8;
            let title = line.trim_start_matches('#').trim().to_string();
            while heading_stack
                .last()
                .is_some_and(|(stack_level, _)| *stack_level >= level)
            {
                heading_stack.pop();
            }
            heading_stack.push((level, title));
            in_project_section = heading_stack.first().is_some_and(|(_, top_level)| {
                !["resources", "contents", "about", "legend"]
                    .iter()
                    .any(|ignored| top_level.eq_ignore_ascii_case(ignored))
            });
        } else if in_project_section
            && line.trim().starts_with("- [")
            && parse_entry(&line, index + 1).is_ok()
        {
            entry_indices.push(index);
        }
    }

    sort_entries(&mut lines, &entry_indices);

    let mut sorted = lines.join("\n");
    if had_trailing_newline {
        sorted.push('\n');
    }
    sorted
}

fn sort_entries(lines: &mut [String], indices: &[usize]) {
    if indices.len() < 2 {
        return;
    }

    let mut entries = indices
        .iter()
        .map(|&index| (lines[index].clone(), entry_sort_key(&lines[index])))
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.1.cmp(&right.1));

    for (&index, (line, _)) in indices.iter().zip(entries) {
        lines[index] = line;
    }
}

fn entry_sort_key(line: &str) -> String {
    parse_entry(line, 0)
        .map(|entry| entry.name.to_lowercase())
        .unwrap_or_else(|_| line.trim().to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sort_readme_sorts_project_entries_only() {
        let content = "## Projects\n\n- [B](https://example.com/b) - b.\n- [a](https://example.com/a) - a.\n\n## Resources\n\n### Community\n\n- [Z](https://example.com/z) - z.\n- [A](https://example.com/a) - a.\n";
        let sorted = sort_readme(content);
        assert_eq!(
            sorted,
            "## Projects\n\n- [a](https://example.com/a) - a.\n- [B](https://example.com/b) - b.\n\n## Resources\n\n### Community\n\n- [Z](https://example.com/z) - z.\n- [A](https://example.com/a) - a.\n"
        );
    }

    #[test]
    fn test_sort_readme_preserves_non_entry_lines() {
        let content = "## Projects\n\n- [B](https://example.com/b) - b.\n\n- [A](https://example.com/a) - a.\n";
        let sorted = sort_readme(content);
        assert_eq!(
            sorted,
            "## Projects\n\n- [A](https://example.com/a) - a.\n\n- [B](https://example.com/b) - b.\n"
        );
    }
}
