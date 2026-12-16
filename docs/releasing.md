# Releasing

Keep user-facing changes in `CHANGELOG.md` under `Unreleased`. Before a release,
move those notes into a `## [X.Y.Z] - YYYY-MM-DD` section, leave an empty
`Unreleased` section for future changes, and run `scripts/bump-version.sh X.Y.Z`.
Commit the changelog and version bump before tagging; cargo-dist uses the matching
version section for the GitHub Release notes.

The version lives in `Cargo.toml`, `web/Cargo.toml` and `action.yml`'s `version`
default. CI (`.github/action/test.sh`) fails if they drift apart.
