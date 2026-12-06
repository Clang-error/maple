---
name: release-maple
description: Cut a Maple desktop release - version bump, CHANGELOG section, release commit, tag, and the draft the release workflow builds. Use when asked to release, cut, tag or ship a Maple version.
---

# Cutting a Maple release

The release workflow (`.github/workflows/release.yml`) builds Windows x64 and macOS arm64 from a
`vX.Y.Z` tag, signs `SHA256SUMS` for the updater and leaves a **draft** release. Publishing the
draft on GitHub is what makes the update reach users, and it stays a manual step.

## Before

- GitHub Actions must be on for the repository, or the tag builds nothing.
- `master` is green locally: in `apps/desktop`, `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`.
- Pick the version by SemVer from `## [Unreleased]` in `apps/desktop/CHANGELOG.md`: anything
  under Added is at least a minor bump; only Fixed is a patch.

## Steps

1. In `apps/desktop/CHANGELOG.md`, rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` (today)
   and put an empty `## [Unreleased]` above it. Read every line as a user would: one short line
   each, no implementation detail; these lines are the release notes and the Discord post.
2. Set `version = "X.Y.Z"` under `[workspace.package]` in `apps/desktop/Cargo.toml`, then
   `cargo update --workspace` so `Cargo.lock` follows.
3. Commit `chore(maple): release vX.Y.Z` (CHANGELOG.md, Cargo.toml, Cargo.lock only), no body,
   no attribution trailer.
4. `git tag vX.Y.Z` on that commit and `git push origin master vX.Y.Z`.
5. The workflow fails fast when CHANGELOG.md has no `## [X.Y.Z]` section. When it finishes,
   check the draft: `maple-vX.Y.Z-macos-arm64.dmg`, `Maple-Setup.exe`,
   `maple-vX.Y.Z-windows-x64.exe`, `SHA256SUMS`, `SHA256SUMS.sig`, and the notes.
6. Tell the owner the draft is ready; they publish it.

A prerelease (`vX.Y.Z-beta.1`) needs no CHANGELOG section and gets notes from the commits.

## Known gaps

- The macOS app is ad-hoc signed and not notarized, so Gatekeeper warns on first open.
- The Windows installer and exe are unsigned, so SmartScreen warns.
- No Linux build is attached; Linux installs come from the Nix flake.
