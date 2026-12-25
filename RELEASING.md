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

Nothing reaches users until step 5 has published. A failed check means no release: if the code has to change, fix it on `main` and start again with a new version; if only GitHub had a problem, re-run the failed job.

1. Set `version` in `engine/Cargo.toml` and `engine/store/Cargo.toml`, run `cargo build` in `engine/`, and move the `[Unreleased]` items of `CHANGELOG.md` into a new section. `python3 engine/tools/test_repo.py` says what does not fit yet.
2. Commit and push `main`: `git commit -am "Release vX.Y.Z" && git push origin main`. Wait until CI is green.
3. Tag and push:
   ```sh
   git tag -s vX.Y.Z -m "vX.Y.Z"
   engine/hyprland/ctl.sh verify vX.Y.Z    # prints the commit when the signature is good
   git push origin vX.Y.Z
   ```
4. Wait for `.github/workflows/release.yml`: it builds and tests the files and makes a draft release, which nobody else can see.
5. Publish: `git checkout vX.Y.Z && engine/tools/publish.sh vX.Y.Z`. It tests the draft on your PC too, signs it and makes it public, or stops at the first problem. It needs `gh`, Docker, Python and the release key.

Only tags like `vX.Y.Z` work; there are no prereleases. Always publish the `.sig`: source installs take the signed programs from it instead of compiling.

Only a big release (`vX.Y.0`) is tested on every system in `engine/tools/systems.json`, and by `publish.sh` on Hyprland, niri and COSMIC, which GitHub cannot run. To test every system before a smaller one, run `gh workflow run release.yml --ref main`: it does everything but the draft.

To test on one more system, add an entry to `engine/tools/systems.json`. `engine/tools/test_systems.py` runs them all on any PC with Docker, and `DYNB_INSTALL_TEST=1 python3 -m unittest discover -v -s engine/tools -p test_install.py` runs the slow install test that CI does.
