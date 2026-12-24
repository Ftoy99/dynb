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

CI also starts DynB on every system in `engine/tools/systems.json` and checks that each background shows on the screen. The same command runs on any PC with Docker: `engine/tools/test_systems.py`. To add a system, add an entry to that list. CI skips Hyprland, which needs a real graphics device. Before a release, wait for a green CI and run the command once on a PC.

1. If not done yet on `main`, bump `version` in `engine/Cargo.toml` (crate `dynb`) and `engine/store/Cargo.toml` (crate `dynb-store`) to the same `X.Y.Z`. Run `cargo build` in `engine/` so `Cargo.lock` follows.
2. In `CHANGELOG.md`, move the `[Unreleased]` items into a new `## [X.Y.Z] - YYYY-MM-DD` section and update the compare links at the bottom.
3. Commit on `main`: `git commit -am "Release vX.Y.Z"`.
4. Tag and push:
   ```sh
   git tag -s vX.Y.Z -m "vX.Y.Z"
   engine/hyprland/ctl.sh verify vX.Y.Z    # prints the commit when the signature is good
   git push origin main vX.Y.Z
   ```
5. `.github/workflows/release.yml` runs on the tag: checks the tag signature and that the tag matches the Cargo versions, builds, packages `dynb-vX.Y.Z-linux-x86_64.tar.gz` and publishes the GitHub Release with the notes from that CHANGELOG section. A second job then builds on Windows and attaches `dynb-vX.Y.Z-windows-x86_64.zip` (packed by `packaging/windows/pack.py`); if it fails, the release is out without the zip until you re-run that job. The zip is not signed.

6. Sign the tarball. Prebuilt installs are not offered the release until its `.sig` is there:
   ```sh
   f=dynb-vX.Y.Z-linux-x86_64.tar.gz
   curl -fLO https://github.com/Ftoy99/dynb/releases/download/vX.Y.Z/$f
   ssh-keygen -Y sign -n dynb-release -f ~/.ssh/dynb_release_signing $f
   gh release upload vX.Y.Z $f.sig    # or attach it on the release page
   ```

A tag with a suffix (`v1.1.0-rc.1`) is published as a prerelease; installed apps ignore it.

## How the in-app update check works

- The tray (at most every 6 h, when "Check automatically" is on) and "Check now" in the DynB window run `ctl.sh check`, which calls `https://api.github.com/repos/Ftoy99/dynb/releases/latest`. That endpoint returns only the newest published, non-draft, non-prerelease release.
- If its `tag_name` is newer than the installed tag (`git describe --tags`), the tray shows "Update available (vX.Y.Z)".
- `ctl.sh update` fetches that tag, verifies its signature (refuses and changes nothing if it is bad), checks it out, rebuilds in `engine/` and restarts. It never pulls `main`. A prebuilt install (has `.system` and `VERSION`) downloads the tarball and its `.sig` instead, and keeps the old files unless the signature, the version and a test run are good. Installed backgrounds and `~/.config/dynb/settings` are kept.
- With "Install automatically" (`UPDATE=auto`) the tray runs `ctl.sh update` by itself after such a check.
- So nothing reaches users until a tag is pushed and the Release is published.
