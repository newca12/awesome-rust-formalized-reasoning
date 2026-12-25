//! README convention linter.

use crate::parser::{Entry, MAX_RENDERED_LENGTH, parse_readme};

/// Lint violation
#[derive(Debug, Clone)]
pub struct LintViolation {
    pub line_number: usize,
    pub rule: LintRule,
    pub message: String,
    pub suggestion: Option<String>,
}

/// Lint rules
#[derive(Debug, Clone, PartialEq)]
pub enum LintRule {
    RenderedLengthExceeded,
    NotAlphabeticallyOrdered,
    DescriptionNotLowercase,
    DescriptionNoPeriod,
    InvalidEntryFormat,
    MissingDescription,
    TrailingWhitespace,
}

impl std::fmt::Display for LintRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LintRule::RenderedLengthExceeded => write!(f, "rendered-length-exceeded"),
            LintRule::NotAlphabeticallyOrdered => write!(f, "not-alphabetically-ordered"),
            LintRule::DescriptionNotLowercase => write!(f, "description-not-lowercase"),
            LintRule::DescriptionNoPeriod => write!(f, "description-no-period"),
            LintRule::InvalidEntryFormat => write!(f, "invalid-entry-format"),
            LintRule::MissingDescription => write!(f, "missing-description"),
            LintRule::TrailingWhitespace => write!(f, "trailing-whitespace"),
        }
    }
}

/// Lint the README content for convention violations
pub fn lint_readme(content: &str) -> Vec<LintViolation> {
    lint_readme_with_max_length(content, MAX_RENDERED_LENGTH)
}

/// Lint the README content for convention violations with a custom max rendered length
pub fn lint_readme_with_max_length(content: &str, max_length: usize) -> Vec<LintViolation> {
    let mut violations = Vec::new();
    let parse_result = parse_readme(content);

    for error in &parse_result.errors {
        violations.push(LintViolation {
            line_number: error.line_number,
            rule: LintRule::InvalidEntryFormat,
            message: error.message.clone(),
            suggestion: None,
        });
    }

    for section in &parse_result.sections {
        if !section.is_project() {
            continue;
        }

        let mut prev_entry: Option<&Entry> = None;

        for entry in &section.entries {
            if let Some(prev) = prev_entry {
                let current_lower = entry.name.to_lowercase();
                let prev_lower = prev.name.to_lowercase();
                if current_lower < prev_lower {
                    violations.push(LintViolation {
                        line_number: entry.line_number,
                        rule: LintRule::NotAlphabeticallyOrdered,
                        message: format!(
                            "'{}' should come before '{}' (alphabetical order)",
                            entry.name, prev.name
                        ),
                        suggestion: Some(format!("Move '{}' before '{}'", entry.name, prev.name)),
                    });
                }
            }
            prev_entry = Some(entry);

            let rendered_len = crate::calculate_rendered_length(&entry.raw_line);
            if rendered_len > max_length {
                violations.push(LintViolation {
                    line_number: entry.line_number,
                    rule: LintRule::RenderedLengthExceeded,
                    message: format!(
                        "Rendered length {} exceeds maximum {} (entry: {})",
                        rendered_len, max_length, entry.name
                    ),
                    suggestion: Some(format!(
                        "Shorten the entry by {} characters",
                        rendered_len - max_length
                    )),
                });
            }

            if let Some(first_char) = entry.description.chars().next()
                && first_char.is_uppercase()
                && !starts_with_acronym(&entry.description)
            {
                violations.push(LintViolation {
                    line_number: entry.line_number,
                    rule: LintRule::DescriptionNotLowercase,
                    message: format!(
                        "Description should start with lowercase: '{}'",
                        entry.description.chars().take(30).collect::<String>()
                    ),
                    suggestion: Some(format!(
                        "Change '{}' to '{}'",
                        first_char,
                        first_char.to_lowercase()
                    )),
                });
            }

            if !entry.description.is_empty() && !entry.description.ends_with('.') {
                violations.push(LintViolation {
                    line_number: entry.line_number,
                    rule: LintRule::DescriptionNoPeriod,
                    message: format!("Description should end with a period: '{}'", entry.name),
                    suggestion: Some("Add a period at the end".to_string()),
                });
            }

            if entry.description.is_empty() {
                violations.push(LintViolation {
                    line_number: entry.line_number,
                    rule: LintRule::MissingDescription,
                    message: format!("Entry '{}' is missing a description", entry.name),
                    suggestion: Some("Add a description after ' - '".to_string()),
                });
            }
        }
    }

    for (line_idx, line) in content.lines().enumerate() {
        if line.ends_with(' ') || line.ends_with('\t') {
            violations.push(LintViolation {
                line_number: line_idx + 1,
                rule: LintRule::TrailingWhitespace,
                message: "Line has trailing whitespace".to_string(),
                suggestion: Some("Remove trailing whitespace".to_string()),
            });
        }
    }

    violations.sort_by_key(|violation| violation.line_number);
    violations
}

fn starts_with_acronym(description: &str) -> bool {
    let first_word = description
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect::<String>();
    let mut alphabetic = first_word.chars().filter(|c| c.is_ascii_alphabetic());
    let has_letters = alphabetic.clone().next().is_some();
    first_word.len() >= 2 && has_letters && alphabetic.all(|c| c.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lint_ignores_resources_section() {
        let content = "## Projects\n\n- [B](https://example.com/b) - b.\n- [A](https://example.com/a) - a.\n\n## Resources\n\n### Community\n\n- [Someone](https://example.com/x) :uk:\n";
        let violations = lint_readme(content);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].rule, LintRule::NotAlphabeticallyOrdered);
        assert_eq!(violations[0].line_number, 4);
    }

    #[test]
    fn test_lint_checks_project_rules() {
        let content = "## Projects\n\n- [A](https://example.com/a) - Uppercase description\n- [B](https://example.com/b):\n- [C](https://example.com/c) - OK acronym.\n";
        let violations = lint_readme(content);
        let rules = violations
            .iter()
            .map(|v| v.rule.clone())
            .collect::<Vec<_>>();
        assert!(rules.contains(&LintRule::DescriptionNotLowercase));
        assert!(rules.contains(&LintRule::DescriptionNoPeriod));
        assert!(rules.contains(&LintRule::MissingDescription));
    }

    #[test]
    fn test_lint_allows_acronyms() {
        let content = "## Projects\n\n- [A](https://example.com/a) - SAT solver.\n- [B](https://example.com/b) - SMT-LIB solver.\n";
        assert!(lint_readme(content).is_empty());
    }

    #[test]
    fn test_lint_trailing_whitespace() {
        let content = "## Projects\n\n- [A](https://example.com/a) - a. \n";
        let violations = lint_readme(content);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].rule, LintRule::TrailingWhitespace);
    }
}
