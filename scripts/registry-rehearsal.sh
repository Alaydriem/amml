#!/usr/bin/env bash
# Replays the AMML 26.65.2 release of the sibling ../amml-registry checkout through hold-amml, release-mod and
# promote, and compares the result byte for byte with the registry that really resulted. Release files are
# downloaded from public GitHub releases. Everything stays under target/registry-rehearsal; the registry
# checkout is only read.
set -u
set -o pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
registry="${AMML_REGISTRY_DIR:-$root/../amml-registry}"
base="$root/target/registry-rehearsal"

before_commit=9d8b895
after_commit=fde875e
release=26.65.2
# stratum 26.65.2 is replayed as built against the AMML that was already public
public_amml=26.65.1

fail() {
  echo "registry-rehearsal: $*"
  exit 1
}

if [ ! -e "$registry/.git" ]; then
  fail "no git checkout at $registry (set AMML_REGISTRY_DIR)"
fi

rm -rf "$base"
mkdir -p "$base/before" "$base/after" || fail "cannot make $base"
git -C "$registry" archive "$before_commit" | tar -x -C "$base/before" || fail "git archive $before_commit failed"
git -C "$registry" archive "$after_commit" | tar -x -C "$base/after" || fail "git archive $after_commit failed"

# jq on Windows ends its lines with CRLF
value() {
  jq -er "$1" "$base/after/$2" | tr -d '\r' || fail "no value for $1 in $after_commit:$2"
}

amml_entry=".amml.versions[] | select(.version == \"$release\")"
amml_repo="$(value '.amml.repo' registry.json)" || fail "$amml_repo"
api_version="$(value "$amml_entry | .api_version" registry.json)" || fail "$api_version"
game_versions="$(value "$amml_entry | .game_versions | join(\",\")" registry.json)" || fail "$game_versions"
published="$(value '.published' registry.json)" || fail "$published"

cp "$base/before/mods.hcl" "$base/mods.hcl" || fail "cannot copy mods.hcl"

tool() {
  (cd "$root" && cargo run -q -p amml-registry -- "$@")
}

# both sides go through the same tool, so format changes since these commits are not differences
for side in before after; do
  tool build-tree --tree "$base/$side" --allow "$base/mods.hcl" || fail "build-tree failed on the $side copy"
done
cp -R "$base/before" "$base/start" || fail "cannot copy the start tree"

# prints the public files that differ between two trees under $base
public_diff() {
  (cd "$base" && diff -r -q -x preview "$1" "$2")
}

release_mod() {
  local namespace="$1" name="$2" amml="$3" document repo now
  document="mods/@$namespace/$name.json"
  repo="$(value '.repo' "$document")" || fail "$repo"
  now="$(value ".versions[] | select(.version == \"$release\") | .published" "$document")" || fail "$now"
  tool release-mod --tree "$base/before" --allow "$base/mods.hcl" --repo "$repo" --namespace "$namespace" \
    --name "$name" --version "$release" --amml "$amml" --now "$now" || fail "release-mod @$namespace/$name failed"
}

tool hold-amml --tree "$base/before" --allow "$base/mods.hcl" --repo "$amml_repo" --version "$release" \
  --api-version "$api_version" --game-versions "$game_versions" --now "$published" || fail "hold-amml failed"
release_mod amml modmanager "$release"
release_mod alaydriem peek "$release"
public_diff start before || fail "a hold changed public files"
release_mod alaydriem stratum "$public_amml"

echo "registry-rehearsal: public files changed before the promote:"
public_diff start before
public_mods="$(
  cd "$base/before" &&
    jq -r --arg version "$release" 'select(any(.versions[]; .version == $version)) | .id' mods/*/*.json |
    tr -d '\r'
)" || fail "cannot read the public mod documents"
public_releases="$(
  jq -r --arg version "$release" '[.amml.versions[] | select(.version == $version)] | length' \
    "$base/before/registry.json" | tr -d '\r'
)" || fail "cannot read the public registry.json"
[ "$public_mods" = "@alaydriem/stratum" ] ||
  fail "before the promote, the public mods with $release are not only stratum: ${public_mods//$'\n'/ }"
[ "$public_releases" = "0" ] || fail "before the promote, amml $release is public"
echo "registry-rehearsal: before the promote, only $public_mods $release is public; amml $release is not listed"

tool promote --tree "$base/before" --allow "$base/mods.hcl" --repo "$amml_repo" --version "$release" \
  --now "$published" || fail "promote failed"

result=0

if ! public_diff after before; then
  echo "registry-rehearsal: the public files differ from $after_commit"
  result=1
fi

# the derived files of preview/ (all but the held record and its icons) must be the public ones
mkdir -p "$base/public-derived" || fail "cannot make $base/public-derived"
for path in registry.json names.json index mods icons; do
  cp -R "$base/before/$path" "$base/public-derived/" || fail "no public $path"
done
cp -R "$base/before/preview" "$base/preview-derived" || fail "no preview/ tree"
# a promote leaves nothing held; a release left behind would not show in the comparison of the derived files
jq -e '.amml == [] and .mods == [] and .replaced == {}' "$base/preview-derived/held.json" > /dev/null ||
  fail "preview/held.json still holds a release after the promote"
if [ -d "$base/preview-derived/held-icons" ]; then
  left="$(find "$base/preview-derived/held-icons" -type f)" || fail "cannot read preview/held-icons"
  [ -z "$left" ] || fail "preview/held-icons still has files after the promote: ${left//$'\n'/ }"
fi
rm -rf "$base/preview-derived/held.json" "$base/preview-derived/held-icons"
if ! (cd "$base" && diff -r -q public-derived preview-derived); then
  echo "registry-rehearsal: preview/ differs from the public files"
  result=1
fi

[ "$result" -eq 0 ] || exit 1
echo "registry-rehearsal: identical"
