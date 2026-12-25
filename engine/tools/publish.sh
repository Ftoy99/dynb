#!/usr/bin/env bash
# Make a draft release public: engine/tools/publish.sh vX.Y.Z
# release.yml built and tested the files. For a vX.Y.0 this tests the same Linux file here on
# the desktops that GitHub cannot run (they need a real graphics card). Then it signs and publishes.
# Run it with the tag checked out and nothing changed.
# Stops at the first problem; the draft then stays private. Needs gh, Docker, python3 and the release key.
set -euo pipefail
tag=${1:?usage: publish.sh vX.Y.Z}
repo=Ftoy99/dynb key=${DYNB_RELEASE_KEY:-$HOME/.ssh/dynb_release_signing}
root=$(cd "$(dirname "$0")/../.." && pwd)
f=dynb-$tag-linux-x86_64.tar.gz zip=dynb-$tag-windows-x86_64.zip
[ "$(gh release view "$tag" -R "$repo" --json isDraft -q .isDraft)" = true ] || { echo "$tag is not a draft release"; exit 1; }
[ "$(git -C "$root" rev-parse HEAD)" = "$("$root/engine/hyprland/ctl.sh" verify "$tag")" ] || { echo "check out $tag first"; exit 1; }
[ -z "$(git -C "$root" status --porcelain)" ] || { echo "there are uncommitted changes"; exit 1; }
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
gh release download "$tag" -R "$repo" -D "$tmp"
cd "$tmp"
sha256sum -c "$f.sha256" "$zip.sha256"
for file in "$f" "$zip"; do  # built by our release workflow, from this tag and commit
  gh attestation verify "$file" -R "$repo" --signer-workflow "$repo/.github/workflows/release.yml" \
    --source-ref "refs/tags/$tag" --source-digest "$(git -C "$root" rev-parse HEAD)" >/dev/null
done
tar -xzf "$f"
[ "$(cat dynb/VERSION)" = "$tag" ]
DYNB_PACKAGE=$f python3 -B "$root/engine/tools/test_package.py"  # unpack, use, update to it
if [[ $tag == *.0 ]]; then DYNB_BIN=dynb/engine/target/release/dynb "$root/engine/tools/test_systems.py" --gpu; fi
ssh-keygen -q -Y sign -n dynb-release -f "$key" "$f"
# installed copies accept only the keys in the release they have now
last=$(gh release view -R "$repo" --json tagName -q .tagName)
git -C "$root" show "$last:engine/hyprland/ctl.sh" | python3 -c '
import re, sys
for key in re.search(r"^RELEASE_KEYS=\"([^\"]*)\"", sys.stdin.read(), re.M)[1].splitlines(): print("dynb-release", key)' > keys
ssh-keygen -Y verify -f keys -I dynb-release -n dynb-release -s "$f.sig" < "$f"
gh release upload "$tag" "$f.sig" -R "$repo" --clobber
gh release edit "$tag" -R "$repo" --draft=false
echo "$tag is public"
