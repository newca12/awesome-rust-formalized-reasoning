//! Single maintenance CLI for awesome-rust-formalized-reasoning.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::IsTerminal;
use std::process::ExitCode;
use std::time::Duration;

use awesome_rust_formalized_reasoning::{
    BadgeAction, DEFAULT_INACTIVITY_MONTHS, LinkCheckResult, LinkStatus, LintRule, LintViolation,
    MAX_RENDERED_LENGTH, ParseResult, ReadmeStats, UpdateThresholds, apply_updates_to_content,
    calculate_stats, check_urls, create_github_client, extract_github_repos, extract_urls,
    fetch_repo_metadata, filter_urls, lint_readme_with_max_length, parse_github_repo_url,
    parse_readme, sort_readme,
};
use chrono::Utc;
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    name = "awesome",
    version,
    about = "Maintain the awesome-rust-formalized-reasoning README"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Lint README.md entries for formatting and ordering conventions
    Lint(LintArgs),
    /// Check links in README.md
    CheckLinks(CheckLinksArgs),
    /// Sort project entries alphabetically in README.md
    Sort(SortArgs),
    /// Print statistics about README.md
    Stats(StatsArgs),
    /// Update status badges from GitHub repository metadata
    UpdateMetadata(UpdateMetadataArgs),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum TextJsonFormat {
    Text,
    Json,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum StatsFormat {
    Text,
    Json,
    Markdown,
}

#[derive(Parser)]
struct LintArgs {
    /// Path to the README.md file
    #[arg(default_value = "README.md")]
    file: String,

    /// Output format
    #[arg(short, long, value_enum, default_value = "text")]
    format: TextJsonFormat,

    /// Lint rules to ignore (comma-separated: rendered-length-exceeded, not-alphabetically-ordered, description-not-lowercase, description-no-period, invalid-entry-format, missing-description, trailing-whitespace)
    #[arg(long, value_delimiter = ',')]
    ignore: Vec<String>,

    /// Maximum rendered line length
    #[arg(long, default_value_t = MAX_RENDERED_LENGTH)]
    max_length: usize,
}

#[derive(Parser)]
struct CheckLinksArgs {
    /// Path to the README.md file
    #[arg(default_value = "README.md")]
    file: String,

    /// Timeout in seconds for each request
    #[arg(short, long, default_value_t = 10)]
    timeout: u64,

    /// Only check GitHub/GitLab links
    #[arg(long)]
    repos_only: bool,

    /// Output format
    #[arg(short, long, value_enum, default_value = "text")]
    format: TextJsonFormat,

    /// Number of concurrent requests
    #[arg(short, long, default_value_t = 5)]
    concurrency: usize,

    /// Only list URLs without checking them
    #[arg(long)]
    dry_run: bool,

    /// Include crates.io links (crate links and keyword links)
    #[arg(long)]
    cargo: bool,
}

#[derive(Parser)]
struct SortArgs {
    /// Path to the README.md file
    #[arg(default_value = "README.md")]
    file: String,

    /// Check whether the file is sorted without modifying it
    #[arg(long)]
    check: bool,
}

#[derive(Parser)]
struct StatsArgs {
    /// Path to the README.md file
    #[arg(default_value = "README.md")]
    file: String,

    /// Output format
    #[arg(short, long, value_enum, default_value = "text")]
    format: StatsFormat,

    /// Show entries by section
    #[arg(short, long)]
    detailed: bool,
}

#[derive(Parser)]
struct UpdateMetadataArgs {
    /// Path to the README.md file
    #[arg(default_value = "README.md")]
    file: String,

    /// GitHub API token (or set GITHUB_TOKEN env var)
    #[arg(long, env = "GITHUB_TOKEN")]
    token: Option<String>,

    /// Star threshold for the :star: badge
    #[arg(long, default_value_t = 100)]
    star_threshold: u64,

    /// Months of inactivity for the :zzz: badge
    #[arg(long, default_value_t = DEFAULT_INACTIVITY_MONTHS)]
    inactive_months: u32,

    /// Months of activity for the :fire: badge
    #[arg(long, default_value_t = 6)]
    active_months: u32,

    /// Report changes without modifying the file
    #[arg(long)]
    dry_run: bool,

    /// Output format
    #[arg(short, long, value_enum, default_value = "text")]
    format: TextJsonFormat,

    /// Only check one repository (owner/name or GitHub URL)
    #[arg(long)]
    repo: Option<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Lint(args) => run_lint(args),
        Command::CheckLinks(args) => run_check_links(args),
        Command::Sort(args) => run_sort(args),
        Command::Stats(args) => run_stats(args),
        Command::UpdateMetadata(args) => run_update_metadata(args),
    }
}

fn read_readme(path: &str) -> Result<String, ExitCode> {
    fs::read_to_string(path).map_err(|error| {
        eprintln!("Error reading {path}: {error}");
        ExitCode::from(2)
    })
}

fn run_lint(args: LintArgs) -> ExitCode {
    let content = match read_readme(&args.file) {
        Ok(content) => content,
        Err(code) => return code,
    };

    let known_rules = all_lint_rules()
        .iter()
        .map(|rule| rule.to_string())
        .collect::<Vec<_>>();
    let mut ignored = HashSet::new();
    for raw in args.ignore.iter().filter(|rule| !rule.trim().is_empty()) {
        let normalized = normalize_rule_name(raw);
        if let Some(known) = known_rules
            .iter()
            .find(|known| normalize_rule_name(known) == normalized)
        {
            ignored.insert(known.clone());
        } else {
            eprintln!("Unknown lint rule '{}'.", raw.trim());
            eprintln!("Available rules: {}", known_rules.join(", "));
            return ExitCode::from(2);
        }
    }

    let violations = lint_readme_with_max_length(&content, args.max_length)
        .into_iter()
        .filter(|violation| !ignored.contains(&violation.rule.to_string()))
        .collect::<Vec<_>>();

    match args.format {
        TextJsonFormat::Json => print_lint_json(&violations),
        TextJsonFormat::Text => print_lint_text(&violations, &args.file),
    }

    if violations.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn all_lint_rules() -> [LintRule; 7] {
    [
        LintRule::RenderedLengthExceeded,
        LintRule::NotAlphabeticallyOrdered,
        LintRule::DescriptionNotLowercase,
        LintRule::DescriptionNoPeriod,
        LintRule::InvalidEntryFormat,
        LintRule::MissingDescription,
        LintRule::TrailingWhitespace,
    ]
}

fn normalize_rule_name(name: &str) -> String {
    name.chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

fn print_lint_text(violations: &[LintViolation], file: &str) {
    if violations.is_empty() {
        println!("✅ No lint violations found!");
        return;
    }

    println!("🔍 Found {} lint violation(s):\n", violations.len());

    for violation in violations {
        let icon = match violation.rule {
            LintRule::RenderedLengthExceeded => "📏",
            LintRule::NotAlphabeticallyOrdered => "🔤",
            LintRule::DescriptionNotLowercase => "🔡",
            LintRule::DescriptionNoPeriod => "⏹️",
            LintRule::InvalidEntryFormat => "❌",
            LintRule::MissingDescription => "📝",
            LintRule::TrailingWhitespace => "⬜",
        };
        println!(
            "{} {}:{}  [{}]",
            icon, file, violation.line_number, violation.rule
        );
        println!("   {}", violation.message);
        if let Some(suggestion) = &violation.suggestion {
            println!("   💡 {suggestion}");
        }
        println!();
    }

    println!("Summary:");
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for violation in violations {
        *counts.entry(violation.rule.to_string()).or_insert(0) += 1;
    }
    for (rule, count) in counts {
        println!("  - {rule}: {count}");
    }
}

fn print_lint_json(violations: &[LintViolation]) {
    let json = violations
        .iter()
        .map(|violation| {
            serde_json::json!({
                "line": violation.line_number,
                "rule": violation.rule.to_string(),
                "message": violation.message,
                "suggestion": violation.suggestion,
            })
        })
        .collect::<Vec<_>>();
    println!(
        "{}",
        serde_json::to_string_pretty(&json).expect("JSON serialization cannot fail")
    );
}

fn run_check_links(args: CheckLinksArgs) -> ExitCode {
    if args.timeout == 0 {
        eprintln!("--timeout must be at least 1 second");
        return ExitCode::from(2);
    }
    if args.concurrency == 0 {
        eprintln!("--concurrency must be at least 1");
        return ExitCode::from(2);
    }

    let content = match read_readme(&args.file) {
        Ok(content) => content,
        Err(code) => return code,
    };

    let urls = filter_urls(extract_urls(&content), args.repos_only, args.cargo);

    if args.dry_run {
        match args.format {
            TextJsonFormat::Json => {
                let json = urls
                    .iter()
                    .map(|(line, name, url)| {
                        serde_json::json!({
                            "line": line,
                            "name": name,
                            "url": url,
                        })
                    })
                    .collect::<Vec<_>>();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json).expect("JSON serialization cannot fail")
                );
            }
            TextJsonFormat::Text => {
                println!("URLs to check ({}):", urls.len());
                for (line, name, url) in &urls {
                    println!("  L{line}: {name} - {url}");
                }
            }
        }
        return ExitCode::SUCCESS;
    }

    let results = check_urls(&urls, Duration::from_secs(args.timeout), args.concurrency);

    match args.format {
        TextJsonFormat::Json => print_links_json(&results),
        TextJsonFormat::Text => print_links_text(&results),
    }

    let has_issues = results.iter().any(|result| {
        matches!(
            result.status,
            LinkStatus::Redirect(_) | LinkStatus::NotFound | LinkStatus::Error(_)
        )
    });
    if has_issues {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn print_links_text(results: &[LinkCheckResult]) {
    let mut ok_count = 0;
    let mut redirect_count = 0;
    let mut not_found_count = 0;
    let mut error_count = 0;
    let mut skipped_count = 0;

    println!("📋 Link Check Results:\n");

    for result in results {
        match &result.status {
            LinkStatus::Ok(_) => ok_count += 1,
            LinkStatus::Redirect(location) => {
                redirect_count += 1;
                println!(
                    "↪️  L{}: {} - REDIRECT to {}",
                    result.line_number, result.name, location
                );
                println!("   {}", result.url);
            }
            LinkStatus::NotFound => {
                not_found_count += 1;
                println!("❌ L{}: {} - NOT FOUND", result.line_number, result.name);
                println!("   {}", result.url);
            }
            LinkStatus::Error(error) => {
                error_count += 1;
                println!(
                    "⚠️  L{}: {} - ERROR: {}",
                    result.line_number, result.name, error
                );
                println!("   {}", result.url);
            }
            LinkStatus::Skipped => skipped_count += 1,
        }
    }

    println!("\n📊 Summary:");
    println!("   ✅ OK: {ok_count}");
    println!("   ↪️  Redirects: {redirect_count}");
    println!("   ❌ Not found: {not_found_count}");
    println!("   ⚠️  Errors: {error_count}");
    if skipped_count > 0 {
        println!("   ⏭️  Skipped: {skipped_count}");
    }
}

fn print_links_json(results: &[LinkCheckResult]) {
    let json = results
        .iter()
        .map(|result| {
            let (status, detail) = match &result.status {
                LinkStatus::Ok(code) => ("ok", Some(code.to_string())),
                LinkStatus::Redirect(location) => ("redirect", Some(location.clone())),
                LinkStatus::NotFound => ("not_found", None),
                LinkStatus::Error(error) => ("error", Some(error.clone())),
                LinkStatus::Skipped => ("skipped", None),
            };
            serde_json::json!({
                "line": result.line_number,
                "name": result.name,
                "url": result.url,
                "status": status,
                "detail": detail,
            })
        })
        .collect::<Vec<_>>();
    println!(
        "{}",
        serde_json::to_string_pretty(&json).expect("JSON serialization cannot fail")
    );
}

fn run_sort(args: SortArgs) -> ExitCode {
    let content = match read_readme(&args.file) {
        Ok(content) => content,
        Err(code) => return code,
    };

    let sorted = sort_readme(&content);
    if args.check {
        if sorted == content {
            println!("✅ {} is alphabetically sorted.", args.file);
            ExitCode::SUCCESS
        } else {
            eprintln!(
                "❌ {} is not alphabetically sorted (run `awesome sort` to fix).",
                args.file
            );
            ExitCode::from(1)
        }
    } else if sorted == content {
        println!("✅ {} is already sorted.", args.file);
        ExitCode::SUCCESS
    } else if let Err(error) = fs::write(&args.file, sorted) {
        eprintln!("Error writing {}: {error}", args.file);
        ExitCode::from(2)
    } else {
        println!("✅ Sorted {}.", args.file);
        ExitCode::SUCCESS
    }
}

fn run_stats(args: StatsArgs) -> ExitCode {
    let content = match read_readme(&args.file) {
        Ok(content) => content,
        Err(code) => return code,
    };

    let stats = calculate_stats(&content);
    let parsed = parse_readme(&content);

    match args.format {
        StatsFormat::Text => print_stats_text(&stats, &parsed, args.detailed),
        StatsFormat::Json => print_stats_json(&stats, &parsed),
        StatsFormat::Markdown => print_stats_markdown(&stats, &parsed, args.detailed),
    }

    ExitCode::SUCCESS
}

fn percentage(part: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64 * 100.0
    }
}

fn badge_meaning(badge: &str) -> &str {
    match badge {
        ":fire:" => "Actively maintained",
        ":skull:" => "Archived",
        ":watch:" => "Benchmark",
        ":diamonds:" => "Best in Class",
        ":book:" => "Book implementation",
        ":package:" => "Crate(s)",
        ":100:" => "Crates keyword fully listed",
        ":recycle:" => "Deleted by author",
        ":mortar_board:" => "Educational project",
        ":ghost:" => "Exhumated",
        ":zzz:" => "Inactive",
        ":information_source:" => "List of resources",
        ":factory:" => "Paper with code",
        ":star:" => "Popular",
        ":lab_coat:" => "Research paper",
        ":loudspeaker:" => "Announcement",
        ":baby_chick:" => "Toy project",
        ":robot:" => "Vibe coding",
        ":tv:" => "Video",
        ":eyes:" => "Web demo",
        ":construction:" => "Work in progress",
        _ => badge,
    }
}

fn sorted_badges(stats: &ReadmeStats) -> Vec<(&String, &usize)> {
    let mut badges = stats.badge_counts.iter().collect::<Vec<_>>();
    badges.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    badges
}

fn sorted_sections(stats: &ReadmeStats) -> Vec<(&String, &usize)> {
    let mut sections = stats.entries_by_section.iter().collect::<Vec<_>>();
    sections.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    sections
}

fn print_stats_text(stats: &ReadmeStats, parsed: &ParseResult, detailed: bool) {
    let total = stats.total_entries;
    let other = total.saturating_sub(stats.github_links + stats.gitlab_links);

    println!("📊 README Statistics\n");
    println!("📋 Overview");
    println!("  Total entries:         {total}");
    println!(
        "  Entries with crates:   {} ({:.1}%)",
        stats.entries_with_crates,
        percentage(stats.entries_with_crates, total)
    );
    println!("  Deleted entries:       {}", stats.deleted_entries);
    println!(
        "  Avg description len:   {:.1} chars",
        stats.average_description_length
    );
    println!();

    println!("🏠 Repository Hosting");
    println!(
        "  GitHub:   {} ({:.1}%)",
        stats.github_links,
        percentage(stats.github_links, total)
    );
    println!(
        "  GitLab:   {} ({:.1}%)",
        stats.gitlab_links,
        percentage(stats.gitlab_links, total)
    );
    println!("  Other:    {} ({:.1}%)", other, percentage(other, total));
    println!();

    println!("📏 Longest Rendered Line");
    println!(
        "  Entry:  {} (line {})",
        stats.longest_rendered_line.2, stats.longest_rendered_line.0
    );
    println!("  Length: {} characters", stats.longest_rendered_line.1);
    println!();

    println!("🏷️  Badge Distribution");
    for (badge, count) in sorted_badges(stats) {
        println!("  {badge} {:20} {count}", badge_meaning(badge));
    }
    println!();

    if detailed {
        println!("📁 Entries by Section");
        for (section, count) in sorted_sections(stats) {
            println!("  {section:40} {count:>4}");
        }
        println!();
    }

    if !parsed.errors.is_empty() {
        println!("⚠️  Parse Errors");
        for error in &parsed.errors {
            println!("  L{}: {}", error.line_number, error.message);
        }
    }
}

fn print_stats_json(stats: &ReadmeStats, parsed: &ParseResult) {
    let json = serde_json::json!({
        "total_entries": stats.total_entries,
        "entries_with_crates": stats.entries_with_crates,
        "deleted_entries": stats.deleted_entries,
        "average_description_length": stats.average_description_length,
        "github_links": stats.github_links,
        "gitlab_links": stats.gitlab_links,
        "longest_rendered_line": {
            "line_number": stats.longest_rendered_line.0,
            "length": stats.longest_rendered_line.1,
            "entry": stats.longest_rendered_line.2,
        },
        "badge_counts": stats.badge_counts,
        "entries_by_section": stats.entries_by_section,
        "parse_errors": parsed.errors.len(),
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&json).expect("JSON serialization cannot fail")
    );
}

fn print_stats_markdown(stats: &ReadmeStats, parsed: &ParseResult, detailed: bool) {
    let total = stats.total_entries;
    println!("# README Statistics\n");
    println!("## Overview\n");
    println!("| Metric | Value |");
    println!("|--------|-------|");
    println!("| Total entries | {total} |");
    println!(
        "| Entries with crates | {} ({:.1}%) |",
        stats.entries_with_crates,
        percentage(stats.entries_with_crates, total)
    );
    println!("| Deleted entries | {} |", stats.deleted_entries);
    println!(
        "| Avg description length | {:.1} chars |",
        stats.average_description_length
    );
    println!(
        "| Longest rendered line | {} chars (line {}, {}) |",
        stats.longest_rendered_line.1, stats.longest_rendered_line.0, stats.longest_rendered_line.2
    );
    println!();

    println!("## Repository Hosting\n");
    println!("| Platform | Count | Percentage |");
    println!("|----------|-------|------------|");
    println!(
        "| GitHub | {} | {:.1}% |",
        stats.github_links,
        percentage(stats.github_links, total)
    );
    println!(
        "| GitLab | {} | {:.1}% |",
        stats.gitlab_links,
        percentage(stats.gitlab_links, total)
    );
    println!();

    println!("## Badge Distribution\n");
    println!("| Badge | Meaning | Count |");
    println!("|-------|---------|-------|");
    for (badge, count) in sorted_badges(stats) {
        println!("| {badge} | {} | {count} |", badge_meaning(badge));
    }
    println!();

    if detailed {
        println!("## Entries by Section\n");
        println!("| Section | Count |");
        println!("|---------|-------|");
        for (section, count) in sorted_sections(stats) {
            println!("| {section} | {count} |");
        }
        println!();
    }

    if !parsed.errors.is_empty() {
        println!("## Parse Errors\n");
        for error in &parsed.errors {
            println!("- L{}: {}", error.line_number, error.message);
        }
    }
}

fn run_update_metadata(args: UpdateMetadataArgs) -> ExitCode {
    if args.active_months >= args.inactive_months {
        eprintln!("--active-months must be less than --inactive-months");
        return ExitCode::from(2);
    }

    let content = match read_readme(&args.file) {
        Ok(content) => content,
        Err(code) => return code,
    };

    let mut repos = extract_github_repos(&content);
    if let Some(target) = &args.repo {
        let target = parse_github_repo_url(target)
            .map(|(owner, name)| format!("{owner}/{name}"))
            .unwrap_or_else(|| target.trim().to_string());
        repos.retain(|(_, owner, name)| format!("{owner}/{name}") == target);
        if repos.is_empty() {
            eprintln!(
                "No matching GitHub repository '{target}' found in {}",
                args.file
            );
            return ExitCode::from(1);
        }
    }

    if repos.is_empty() {
        println!("No GitHub repositories found in {}", args.file);
        return ExitCode::SUCCESS;
    }

    if args
        .token
        .as_deref()
        .is_none_or(|token| token.trim().is_empty())
    {
        eprintln!(
            "warning: no GitHub token provided; unauthenticated API requests are rate-limited"
        );
    }

    let client = match create_github_client(args.token.as_deref()) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("Error: {error}");
            return ExitCode::from(2);
        }
    };

    let thresholds = UpdateThresholds {
        star_threshold: args.star_threshold,
        active_months: args.active_months,
        inactive_months: args.inactive_months,
    };
    let show_progress = std::io::stderr().is_terminal();
    let mut updates = Vec::new();
    let mut failures = 0usize;

    for (index, (line_number, owner, name)) in repos.iter().enumerate() {
        if show_progress {
            eprint!(
                "\r[{}/{}] Checking {}/{}...",
                index + 1,
                repos.len(),
                owner,
                name
            );
        }
        match fetch_repo_metadata(&client, owner, name, *line_number) {
            Ok(metadata) => {
                let current_line = content
                    .lines()
                    .nth(line_number.saturating_sub(1))
                    .unwrap_or("");
                updates.extend(awesome_rust_formalized_reasoning::calculate_updates(
                    &metadata,
                    current_line,
                    &thresholds,
                    Utc::now(),
                ));
            }
            Err(error) => {
                failures += 1;
                if show_progress {
                    eprintln!();
                }
                eprintln!("warning: failed to fetch {owner}/{name}: {error}");
            }
        }
    }
    if show_progress {
        eprintln!();
    }

    if !args.dry_run && !updates.is_empty() {
        let updated = apply_updates_to_content(&content, &updates);
        if let Err(error) = fs::write(&args.file, updated) {
            eprintln!("Error writing {}: {error}", args.file);
            return ExitCode::from(2);
        }
    }

    match args.format {
        TextJsonFormat::Json => print_updates_json(&updates),
        TextJsonFormat::Text => {
            print_updates_text(&updates, &args.file, args.dry_run);
        }
    }

    if failures > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn print_updates_text(
    updates: &[awesome_rust_formalized_reasoning::BadgeUpdate],
    file: &str,
    dry_run: bool,
) {
    if updates.is_empty() {
        println!("✅ No badge updates needed!");
        return;
    }

    println!("📊 Badge updates for {file}:\n");
    for update in updates {
        let (icon, badge) = match update.action {
            BadgeAction::AddStar => ("➕", ":star:"),
            BadgeAction::RemoveStar => ("➖", ":star:"),
            BadgeAction::AddFire => ("➕", ":fire:"),
            BadgeAction::RemoveFire => ("➖", ":fire:"),
            BadgeAction::AddZzz => ("➕", ":zzz:"),
            BadgeAction::RemoveZzz => ("➖", ":zzz:"),
            BadgeAction::AddSkull => ("➕", ":skull:"),
            BadgeAction::RemoveSkull => ("➖", ":skull:"),
        };
        println!(
            "  {icon} L{}: {} {badge} ({})",
            update.line_number, update.repo, update.reason
        );
    }
    println!("\n📈 Total updates: {}", updates.len());
    if dry_run {
        println!("   (dry run - no changes written)");
    } else {
        println!("   Changes written to {file}.");
    }
}

fn print_updates_json(updates: &[awesome_rust_formalized_reasoning::BadgeUpdate]) {
    let json = updates
        .iter()
        .map(|update| {
            serde_json::json!({
                "line": update.line_number,
                "repo": update.repo,
                "action": update.action.action_name(),
                "reason": update.reason,
            })
        })
        .collect::<Vec<_>>();
    println!(
        "{}",
        serde_json::to_string_pretty(&json).expect("JSON serialization cannot fail")
    );
}
