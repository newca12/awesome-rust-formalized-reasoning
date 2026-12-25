# CLI Usage Guide

The repository provides a single maintenance CLI, `awesome`, for maintaining
`README.md`. With the single binary in place, every command can be run through
Cargo:

```bash
cargo run -- <COMMAND> [OPTIONS] [FILE]
```

After `cargo build --release`, the binary is available at
`./target/release/awesome`.

## Table of Contents

- [lint](#lint)
- [sort](#sort)
- [check-links](#check-links)
- [stats](#stats)
- [update-metadata](#update-metadata)
- [Exit Codes](#exit-codes)

---

## lint

**Purpose:** Validates project entries against the list's formatting and
ordering conventions.

### Features

- Validates entry format and reports malformed entries
- Checks alphabetical ordering within project sections
- Verifies descriptions start with lowercase and end with a period
- Allows descriptions to start with an uppercase acronym (e.g. `SAT`, `SMT`, `BDD`)
- Ensures rendered line length is at most 116 characters by default
- Reports missing descriptions and trailing whitespace
- Skips project-entry description, ordering, and length rules in `Resources`

### Usage

```bash
cargo run -- lint [OPTIONS] [FILE]
```

### Arguments

| Argument | Default | Description |
|----------|---------|-------------|
| `FILE` | `README.md` | Path to the README file to lint |

### Options

| Option | Short | Default | Description |
|--------|-------|---------|-------------|
| `--format` | `-f` | `text` | Output format: `text` or `json` |
| `--ignore` | | | Comma-separated list of rule names to ignore |
| `--max-length` | | `116` | Maximum rendered line length |

### Lint Rules

| Rule | Description |
|------|-------------|
| `rendered-length-exceeded` | Line exceeds the maximum length when rendered |
| `not-alphabetically-ordered` | Entry is out of alphabetical order within its section |
| `description-not-lowercase` | Description starts with an uppercase letter that is not an acronym |
| `description-no-period` | Description does not end with a period |
| `invalid-entry-format` | Entry does not match the expected `- [Name](url)` format |
| `missing-description` | Entry is missing a description after ` - ` |
| `trailing-whitespace` | Line ends with spaces or tabs |

### Examples

```bash
# Lint README.md with default settings
cargo run -- lint

# Output violations as JSON
cargo run -- lint --format json

# Ignore specific rules
cargo run -- lint --ignore rendered-length-exceeded,trailing-whitespace

# Use a custom maximum rendered length
cargo run -- lint --max-length 120
```

---

## sort

**Purpose:** Sorts project entries alphabetically (case-insensitively) within
each project section. Headings, prose, and `Resources` sections are left
untouched.

### Usage

```bash
cargo run -- sort [OPTIONS] [FILE]
```

### Arguments

| Argument | Default | Description |
|----------|---------|-------------|
| `FILE` | `README.md` | Path to the README file to sort |

### Options

| Option | Description |
|--------|-------------|
| `--check` | Check whether the file is sorted without modifying it |

### Examples

```bash
# Sort project sections in place
cargo run -- sort

# Verify sorting without writing changes (exits nonzero if unsorted)
cargo run -- sort --check
```

---

## check-links

**Purpose:** Checks HTTP(S) markdown links in `README.md`.

### Features

- Checks all HTTP(S) markdown links, including links in descriptions and prose
- Checks links concurrently while preserving README order in the results
- Falls back to `GET` when a `HEAD` request fails or returns a non-success status
- Reports redirects without following them and resolves relative locations
- Reports broken links and request errors
- Prints progress to stderr when stderr is a terminal
- Exits nonzero when links are broken or redirecting

### Usage

```bash
cargo run -- check-links [OPTIONS] [FILE]
```

### Arguments

| Argument | Default | Description |
|----------|---------|-------------|
| `FILE` | `README.md` | Path to the README file to check |

### Options

| Option | Short | Default | Description |
|--------|-------|---------|-------------|
| `--timeout` | `-t` | `10` | Timeout in seconds for each request |
| `--repos-only` | | | Only check GitHub and GitLab links |
| `--format` | `-f` | `text` | Output format: `text` or `json` |
| `--concurrency` | `-c` | `5` | Number of concurrent requests |
| `--dry-run` | | | List URLs without checking them |
| `--cargo` | | | Include crates.io links (crate and keyword links) |

### Examples

```bash
# Check all non-crates.io links with default settings
cargo run -- check-links

# Check only repository links with JSON output
cargo run -- check-links --repos-only --format json

# Include crates.io links
cargo run -- check-links --cargo

# List the URLs that would be checked
cargo run -- check-links --dry-run
```

---

## stats

**Purpose:** Reports statistics about the entries in `README.md`.

### Features

- Total entries, entries with crates, and deleted entries
- Repository hosting breakdown (GitHub, GitLab, other)
- Average description length and longest rendered line
- Badge distribution
- Optional per-section entry counts

### Usage

```bash
cargo run -- stats [OPTIONS] [FILE]
```

### Arguments

| Argument | Default | Description |
|----------|---------|-------------|
| `FILE` | `README.md` | Path to the README file to analyze |

### Options

| Option | Short | Default | Description |
|--------|-------|---------|-------------|
| `--format` | `-f` | `text` | Output format: `text`, `json`, or `markdown` |
| `--detailed` | `-d` | | Show entries by section |

### Examples

```bash
# Show statistics
cargo run -- stats

# Include per-section counts
cargo run -- stats --detailed

# Output as JSON
cargo run -- stats --format json

# Output as Markdown
cargo run -- stats --format markdown
```

---

## update-metadata

**Purpose:** Updates status badges in `README.md` from GitHub repository
metadata using the GitHub REST API.

### Features

- Fetches star count, archived state, and last commit date for project entries
- Updates `:star:` against a star threshold
- Adds or removes `:skull:` based on archived state
- Adds or removes `:fire:` and `:zzz:` based on the last commit date and archived
  state (activity badges are left unchanged when no commit date is available)
- Skips deleted entries and `Resources` entries
- Supports `--dry-run`, single-repository checks, and JSON output
- Uses `GITHUB_TOKEN` (or `--token`) for authentication; unauthenticated requests
  are rate-limited

### Usage

```bash
cargo run -- update-metadata [OPTIONS] [FILE]
```

### Arguments

| Argument | Default | Description |
|----------|---------|-------------|
| `FILE` | `README.md` | Path to the README file to update |

### Options

| Option | Short | Default | Description |
|--------|-------|---------|-------------|
| `--token` | | (env: `GITHUB_TOKEN`) | GitHub API token |
| `--star-threshold` | | `100` | Minimum stars for the `:star:` badge |
| `--inactive-months` | | `24` | Months without commits for the `:zzz:` badge |
| `--active-months` | | `6` | Recent activity threshold for the `:fire:` badge |
| `--dry-run` | | | Report changes without modifying the file |
| `--format` | `-f` | `text` | Output format: `text` or `json` |
| `--repo` | | | Only check one repository (`owner/name` or GitHub URL) |

`--active-months` must be less than `--inactive-months`.

### Environment Variables

| Variable | Description |
|----------|-------------|
| `GITHUB_TOKEN` | GitHub personal access token for API authentication |

### Badge Actions

| Badge | Add Condition | Remove Condition |
|-------|---------------|------------------|
| `:star:` | Stars ≥ threshold | Stars < threshold |
| `:skull:` | Repository is archived | Repository is not archived |
| `:fire:` | Not archived and last commit within `active-months` | Otherwise, when commit date is known |
| `:zzz:` | Not archived and last commit at least `inactive-months` old | Otherwise, when commit date is known |

### Examples

```bash
# Preview changes without writing README.md
cargo run -- update-metadata --dry-run

# Authenticate through the environment
GITHUB_TOKEN=... cargo run -- update-metadata

# Update with custom thresholds
cargo run -- update-metadata --star-threshold 50 --active-months 3

# Check a specific repository
cargo run -- update-metadata --repo "owner/repo-name" --dry-run

# Output as JSON
cargo run -- update-metadata --format json --dry-run
```

---

## Exit Codes

| Code | Meaning |
|------|---------|
| `0` | Success |
| `1` | Issues found: lint violations, broken or redirecting links, unsorted `--check`, or metadata fetch failures |
| `2` | Usage, configuration, or file I/O error |
