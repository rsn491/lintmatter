---
name: release
description: Prepare and publish a lintmatter release, including changelog notes, version bumps, checks, tagging, and release verification.
---

# Release lintmatter

Use the repository root as the working directory. Follow the release process in
`docs/releasing.md` and the checks in `AGENTS.md`.

1. Inspect the working tree, current version, latest release, and changes since
   that release. Preserve unrelated work. Determine the requested stable
   `X.Y.Z` version; if it is not specified and cannot be inferred, ask for it.
2. Update `CHANGELOG.md` with accurate user-facing notes under a dated version
   heading and leave an empty Unreleased section. Run
   `scripts/bump-version.sh X.Y.Z` and review its changes, including `Cargo.lock`.
3. Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace`, and `cargo run --quiet --bin lintmatter -- --strict .`.
   Fix failures before proceeding.
4. Commit the release changes and get them onto the intended release branch
   through the repository's normal review process. Confirm the release commit
   and version before creating and pushing the `vX.Y.Z` tag. Tagging starts
   the release workflow and publishes artifacts.
5. Check the Release workflow and GitHub Release for the tagged commit, release
   notes, and artifacts. Check the package publishing jobs and the major GitHub
   Action tag update. Report the release URL and any failures; do not claim a
   release succeeded while jobs are pending or failed.
