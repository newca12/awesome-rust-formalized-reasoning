# Contributing to awesome-rust-formalized-reasoning

Thank you for your interest in contributing to this curated list of Rust resources for formalized reasoning!

## Entry Format

All entries must follow this format:

```markdown
- [Project Name](https://github.com/owner/repo) [:package:](https://crates.io/crates/name):badges: - lowercase description ending with period.
```

### Format Rules

1. **List prefix**: Start with `- ` (dash and space)
2. **Project name**: `[Name](URL)` - the main repository link
3. **Crate links**: Optional `[:package:](crates.io URL)` immediately after project name (no space)
4. **Multiple crates**: Concatenate without spaces: `[:package:](url1)[:package:](url2)`
5. **Badges**: Place emoji codes after crate links, before the dash separator
6. **Description separator**: ` - ` (space, dash, space)
7. **Description**: Start with **lowercase** letter (an all-uppercase leading acronym such as `SAT`, `SMT`, or `BDD` is also allowed)
8. **Period**: End description with a period `.`
9. **No trailing whitespace**

### Rendered Line Length Limit

**Maximum rendered length: 116 characters**

The rendered length is calculated as:
- `[text](url)` → count only `text` length (URL is hidden when rendered)
- `:emoji_name:` → count as **1 character** (renders as single emoji glyph)
- `[:emoji:](url)` → count as **1 character** (emoji with hidden URL)
- `- ` → count as **2 characters**
- Plain text → count as-is

Example (the reference entry - shari):
```
- [shari](https://github.com/nyuichi/shari) - proof assistant based on the internal language of topos with NNO (intuitionistic higher-order arithmetic).
```
Rendered: `- shari - proof assistant based on...` = 116 characters

### Available Badges

| Badge | Emoji Code | Meaning |
|-------|------------|---------|
| 🔥 | `:fire:` | Actively maintained (commits in last 6 months) |
| 💀 | `:skull:` | Archived repository |
| ⏱️ | `:watch:` | Benchmark |
| 💎 | `:diamonds:` | Best in Class |
| 📖 | `:book:` | Book implementation |
| 📦 | `:package:` | Published on crates.io (use as link) |
| 💯 | `:100:` | Crates keyword fully listed |
| ♻️ | `:recycle:` | Deleted by author |
| 🎓 | `:mortar_board:` | Educational project |
| 👻 | `:ghost:` | Exhumated (restored from deletion, use as link) |
| 💤 | `:zzz:` | Inactive (no commits in 24+ months) |
| ℹ️ | `:information_source:` | List of resources |
| 🏭 | `:factory:` | Paper with code |
| ⭐ | `:star:` | Popular (100+ GitHub stars) |
| 🥼 | `:lab_coat:` | Research paper (use as link to paper) |
| 📢 | `:loudspeaker:` | Announcement (use as link) |
| 🐤 | `:baby_chick:` | Toy project |
| 🤖 | `:robot:` | Vibe coding |
| 📺 | `:tv:` | Video (use as link to video) |
| 👀 | `:eyes:` | Web demo (use as link to demo) |
| 🚧 | `:construction:` | Work in Progress |

### Badge Order Convention

Recommended order: `:package:` links first, then other linked badges (`:tv:`, `:lab_coat:`, `:eyes:`, `:ghost:`), then status badges (`:star:`, `:fire:`, `:zzz:`, `:skull:`, etc.)

## Examples

### Simple entry
```markdown
- [shari](https://github.com/nyuichi/shari) - proof assistant based on the internal language of topos with NNO.
```

### Entry with crate and badges
```markdown
- [BatSat](https://github.com/c-cube/batsat) [:package:](https://crates.io/crates/batsat):star: - solver forked from ratsat.
```

### Entry with multiple crates
```markdown
- [Varisat](https://github.com/jix/varisat)[:package:](https://crates.io/crates/varisat)[:package:](https://crates.io/crates/varisat-cli):star: - CDCL based SAT solver.
```

### Entry with paper and video
```markdown
- [Kontroli](https://github.com/01mf02/kontroli-rs) [:package:](https://crates.io/crates/kontroli)[:tv:](https://youtube.com/...)[:lab_coat:](https://arxiv.org/...) - alternative implementation of Dedukti.
```

### Deleted/deprecated entry
```markdown
- [~~cobalt~~](https://github.com/lcnr/cobalt) :recycle:[:ghost:](https://github.com/fork/cobalt) - a wip minimal proof assistant.
```

## Alphabetical Ordering

Entries within each project section must be sorted **alphabetically by name**
(case-insensitive). `Resources` sections use their own conventions and are not
sorted by the tooling.

## Validation

A Nix flake provides a reproducible development shell with the Rust toolchain and native dependencies. Run `nix develop` (or `direnv allow` to use `.envrc` automatically) to enter it.

Before submitting a PR, validate your changes with the single `awesome`
maintenance CLI (see [doc/usage.md](doc/usage.md) for all commands and options):

```bash
cargo run -- lint
cargo run -- sort --check
cargo test
```

`cargo run -- lint` checks:
- Entry format correctness
- Alphabetical ordering within project sections
- Description conventions (lowercase or leading acronym start, period end)
- Rendered line length (≤ 116 characters)
- Missing descriptions and trailing whitespace

Use `cargo run -- sort` to fix alphabetical ordering in project sections.

## Scope and Eligibility

`awesome-rust-formalized-reasoning` lists Rust resources for automated and semi-automated formal reasoning, mathematical logic, and program verification. A resource may be implemented in Rust, provide Rust bindings, target or verify Rust code, or use Rust's type system to encode formal, logical, or safety invariants.

### In scope

Projects with a substantive connection to one or more of the following are in scope:

- **Automated reasoning and theorem proving**: automated theorem provers, proof assistants, proof checkers, proof-producing systems, tactics and automation, and formalization efforts in first-order, higher-order, constructive, or type-theoretic settings.
- **Logic and constraint solvers**: SAT, MaxSAT, SMT, QBF, answer set programming, constraint and logic programming, unification, term rewriting, equality saturation/e-graphs, and mathematical optimization solvers (LP/MIP/MPS, conic, etc.) that implement a recognized solver method.
- **Type theory, constructive mathematics, and formal languages**: dependent types, type checkers and kernels, homotopy type theory, lambda calculus, combinatory logic, concatenative and other formal calculi, category-theoretic/logical formalisms, proof languages, and programming languages intended for formalization, verification, proof checking, or logical/relational computation.
- **Type-level and typestate Rust projects**: projects that use Rust's type system to encode logic, mathematics, proofs, formal semantics, or safety/correctness invariants, including exploratory and toy projects.
- **Program verification and static analysis**: deductive verification, model checking, abstract interpretation, refinement/liquid types, contracts, separation logic, runtime verification, and static analysis for correctness, safety, undefined behavior, or concurrency properties — for Rust or implemented in Rust.
- **Supporting infrastructure and ecosystem tools**: parsers, printers, IRs, translators, format converters, bindings, proof-checking utilities, benchmark suites, solver analyzers and tracers, proof-assistant UIs and clients, and build/project tools that specifically support formal-methods systems (e.g. TLA+ project management, Lean 4 infoview, TPTP/SMT-LIB/DIMACS tooling, Metamath utilities).
- **Educational and applied material**: books, papers, demos, reference implementations, and applications whose core uses formal systems or solvers (e.g. SAT/SMT encodings, theorem provers, constraint solvers).

### Out of scope

The following are not eligible, even if written in Rust or described using formal-methods terminology:

- **Empirical testing without formal verification**: differential testing, fuzzing, property-based testing, mutation testing, stress tests, and ordinary test harnesses, unless they implement systematic model checking or directly serve a formal verification/proof workflow.
- **Generic security and reverse-engineering tools**: malware analysis, binary disassembly, and general-purpose vulnerability/CWE scanners that are not formal verification tools and do not verify Rust correctness properties.
- **AI/ML/neuro-symbolic and heuristic prototypes**: neural-symbolic wrappers, runtime threshold/bounds checks, ad-hoc or toy optimization heuristics, and projects claiming safety or verification without an underlying proof, solver, or verification technique. AI-assisted tools are eligible only when their core is a genuine formal-reasoning or verification system.
- **Unrelated general-purpose libraries**: generic data structures, trivial utility crates, engineering fuzzy-control libraries, and application libraries without direct formal-reasoning or type-theoretic content.
- **Proof of computation and cryptographic projects** (out of scope since May 29, 2022).

### Borderline projects and existing entries

- Adjacent projects that clearly gravitate around the list's subject are welcome, even if they are not provers or verifiers themselves (e.g. a TLA+ project manager, proof-assistant UI tooling, solver benchmarks and tracers, or type-level/typestate Rust projects).
- Maintainers judge borderline submissions case-by-case based on relevance, substance, and usefulness to the formal-reasoning community.
- Existing entries are re-evaluated conservatively when this policy is refined. Borderline legacy entries may remain at maintainer discretion, while entries that are clearly out of scope may be removed.

### Submission expectations

- Link to the project's primary public source repository.
- The project should contain substantive source code, documentation, and a clear license; pure landing pages, marketing sites, and commercial funnels are not eligible.
- Use a factual, neutral description without marketing buzzwords.
- If you are unsure whether a project fits the scope, open an issue before submitting a PR.

## Questions?

If you're unsure whether a project fits or how to format an entry, please open an issue first!
