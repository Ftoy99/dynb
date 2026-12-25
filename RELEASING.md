# Releasing

Versions are `X.Y.Z`. Fixes bump `Z` (`1.0.1`), features or larger changes bump `Y` (`1.1.0`), breaking changes bump `X`.

## Signing key (once per machine)

Installed apps only accept release tags signed with the release key; its public half is `RELEASE_KEYS` in `engine/hyprland/ctl.sh`. The private key stays off GitHub (not in the repo, not in Actions secrets). Back it up: without it, installed copies refuse every later update and must be reinstalled.

```sh
git config gpg.format ssh
git config user.signingkey ~/.ssh/dynb_release_signing.pub
```

To change the key, add the new public key as a second line in `RELEASE_KEYS`, ship that in a release signed with the old key, then sign with the new one.

## Steps

CI runs an install, remove and update test on every push to `main`. It compiles, so locally it only runs when asked: `DYNB_INSTALL_TEST=1 python3 -m unittest discover -v -s engine/tools -p test_install.py`.

CI also looks for known security holes in the libraries (`cargo audit`) and starts DynB on one system (Ubuntu 24.04 with Sway) and checks that each background and the store show on the screen. Only a big release (`vX.Y.0`) is tested on every system in `engine/tools/systems.json`, each on its own machine, all at the same time. To test every system before a smaller one: `gh workflow run release.yml --ref main`, which makes no release, or `engine/tools/test_systems.py` on any PC with Docker. To add a system, add an entry to that list. GitHub cannot run Hyprland, niri and COSMIC, which need a real graphics card; for a big release `publish.sh` tests them on your PC, with the systems Docker already has. `engine/tools/test_systems.py --gpu --fresh` tests them with today's updates.

Nothing is public until every check has passed. A failed check means no release. If the code has to change, fix it on `main` and start again with a new version; if only GitHub had a problem, re-run the failed job.

1. If not done yet on `main`, bump `version` in `engine/Cargo.toml` (crate `dynb`) and `engine/store/Cargo.toml` (crate `dynb-store`) to the same `X.Y.Z`. Run `cargo build` in `engine/` so `Cargo.lock` follows.
2. In `CHANGELOG.md`, move the `[Unreleased]` items into a new `## [X.Y.Z] - YYYY-MM-DD` section and update the compare links at the bottom.
3. Commit and push `main`: `git commit -am "Release vX.Y.Z" && git push origin main`. Wait until CI is green.
4. Tag and push:
   ```sh
   git tag -s vX.Y.Z -m "vX.Y.Z"
   engine/hyprland/ctl.sh verify vX.Y.Z    # prints the commit when the signature is good
   git push origin vX.Y.Z
   ```
5. `.github/workflows/release.yml` runs on the tag. It checks the tag signature, that CI passed for this commit and that the tag matches the Cargo versions. It builds the Linux and Windows files, starts the packaged Linux programs on every system, or on one if it is not a `vX.Y.0` (each background and the store have to show), and the packaged Windows program as the wallpaper on Windows Server 2022 and 2025. Here and again in `publish.sh`, `engine/tools/test_package.py` also unpacks the Linux download, uses it, and updates the last public release to it with that release's own updater, including downloads it has to refuse. Only then it records where the files were built (a GitHub attestation) and makes a draft release, which nobody else can see. The zip is not signed.
6. Publish: `git checkout vX.Y.Z && engine/tools/publish.sh vX.Y.Z`. It refuses to run with uncommitted changes. It downloads the draft's files, checks that GitHub built them from this tag, for a `vX.Y.0` tests the Linux one on your PC on the desktops GitHub cannot run, signs it, and makes the release public. It stops at the first problem. It needs `gh`, Docker, Python and the release key.

Only tags like `vX.Y.Z` work. There are no prereleases: a draft is only public after `publish.sh`. To try a change to `release.yml` itself, run `gh workflow run release.yml --ref main`: it does everything but the draft.

## How the in-app update check works

- The tray (at most every 6 h, when "Check automatically" is on) and "Check now" in the DynB window run `ctl.sh check`, which calls `https://api.github.com/repos/Ftoy99/dynb/releases/latest`. That endpoint returns only the newest published, non-draft, non-prerelease release.
- If its `tag_name` is newer than the installed tag (`git describe --tags`), the tray shows "Update available (vX.Y.Z)".
- `ctl.sh update` fetches that tag, verifies its signature (refuses and changes nothing if it is bad), checks it out, gets the programs and restarts. It never pulls `main`. A prebuilt install (has `.system` and `VERSION`) downloads the tarball and its `.sig` instead, and keeps the old files unless the signature, the version and a test run are good. Installed backgrounds and `~/.config/dynb/settings` are kept.
- A source install whose checkout is exactly a signed release tag, with nothing changed in `engine/` or `backgrounds/`, takes `dynb` and `dynb-store` from that tag's Linux download (same signature, version and test run checks) instead of compiling. Otherwise, or with `COMPILE=always`, it compiles. So keep the `.sig` published with every release.
- With "Install automatically" (`UPDATE=auto`) the tray runs `ctl.sh update` by itself after such a check.
- So nothing reaches users until a tag is pushed and the Release is published.
