# Changelog

Notable user-facing changes are recorded here. Release notes are grouped by
version; changes awaiting a release appear under Unreleased.

## Unreleased

## [0.2.3] - 2026-12-15

### Changed

- Recognize Claude Code's documented skill frontmatter fields when checking
  for unknown keys.

## [0.2.2] - 2026-11-28

### Changed

- Count a skill's `when_to_use` field alongside its description for the
  description token budget.
- Document the sources for the default token budgets.

## [0.2.1] - 2026-11-15

### Changed

- Disable `frontmatter.unknown-key` by default. It can still be enabled in
  `.lintmatter.yaml`.

## [0.2.0] - 2026-11-07

### Changed

- Wrap findings to the terminal width and improve the text report's symbols
  and scorecard layout.
- Skip unreadable or excessively deep directories with a diagnostic instead of
  stopping discovery. Escape control characters in displayed paths and report
  the discovered configuration file unless `--quiet` is set.
- Skip symlinks during discovery, restrict reads to regular files, and limit
  file and YAML input sizes and nesting. Reference checks cannot probe outside
  the tree through a symlink.
- Limit exclude patterns to 64 patterns of at most 256 characters each.

## [0.1.1] - 2026-11-05

### Added

- Publish lintmatter through crates.io, npm, Homebrew, and the GitHub
  Marketplace Action.

### Changed

- Send requested help to stdout and continue linting after reporting an
  unreadable file.

### Fixed

- Report misplaced frontmatter at its fence and exclude an unterminated
  frontmatter opening fence from the body token count.

## [0.1.0] - 2026-09-13

### Added

- Release lintmatter, formerly ctxlint, for checking `AGENTS.md` and `SKILL.md`
  files, including frontmatter, references, and token budgets.
- Provide configurable rules and budgets, text and JSON reports, and per-file
  and overall scores.
- Provide a web interface for linting GitHub repositories and prebuilt CLI
  binaries for macOS, Linux, and Windows.
