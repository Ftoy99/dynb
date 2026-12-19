# Releasing

Versions are `X.Y.Z`. Fixes bump `Z` (`1.0.1`), features or larger changes bump `Y` (`1.1.0`), breaking changes bump `X`.

## Steps

1. Bump `version` in `engine/Cargo.toml` (crate `dynb`) and `engine/store/Cargo.toml` (crate `dynb-store`) to the same `X.Y.Z`. Run `cargo build` in `engine/` so `Cargo.lock` follows.
2. In `CHANGELOG.md`, move the `[Unreleased]` items into a new `## [X.Y.Z] - YYYY-MM-DD` section and update the compare links at the bottom.
3. Commit on `main`: `git commit -am "Release vX.Y.Z"`.
4. Tag and push:
   ```sh
   git tag -a vX.Y.Z -m "vX.Y.Z"
   git push origin main vX.Y.Z
   ```
5. `.github/workflows/release.yml` runs on the tag: checks the tag matches the Cargo versions, builds, packages `dynb-vX.Y.Z-linux-x86_64.tar.gz` and publishes the GitHub Release with the notes from that CHANGELOG section.

A tag with a suffix (`v1.1.0-rc.1`) is published as a prerelease; installed apps ignore it.

## How the in-app update check works

- The tray (at most every 6 h, when "Auto-check for updates" is on) and the store's "Check now" run `ctl.sh check`, which calls `https://api.github.com/repos/Ftoy99/dynb/releases/latest`. That endpoint returns only the newest published, non-draft, non-prerelease release.
- If its `tag_name` is newer than the installed tag (`git describe --tags`), the tray shows "Update available (vX.Y.Z)".
- `ctl.sh update` fetches that tag, checks it out, rebuilds in `engine/` and restarts. It never pulls `main`. Installed backgrounds and `~/.config/dynb/settings` are kept.
- So nothing reaches users until a tag is pushed and the Release is published.
