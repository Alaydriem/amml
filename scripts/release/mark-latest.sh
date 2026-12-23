#!/usr/bin/env bash
# Marks a release as Latest unless the Latest release is the same or higher: mark-latest.sh <owner/repo> <version>
# The launcher updates itself from the Latest release, so only a clear answer changes it.
set -euo pipefail

usage="usage: mark-latest.sh <owner/repo> <version>"
repo="${1:?$usage}"
version="${2:?$usage}"
pattern='^[0-9]+\.[0-9]+\.[0-9]+$'
errors="$(mktemp)"
trap 'rm -f "$errors"' EXIT

refuse() {
  echo "::error::$1" >&2
  exit 1
}

# higher A B; A is a higher version than B, part by part as numbers
higher() {
  local left right i
  IFS=. read -r -a left <<< "$1"
  IFS=. read -r -a right <<< "$2"
  for i in 0 1 2; do
    if ((10#${left[i]} != 10#${right[i]})); then
      ((10#${left[i]} > 10#${right[i]}))
      return
    fi
  done
  return 1
}

[[ "$version" =~ $pattern ]] || refuse "'$version' is not a MAJOR.MINOR.PATCH version"

if answer=$(gh api "repos/$repo/releases/latest" 2> "$errors"); then
  latest=$(printf '%s' "$answer" | jq -r '.tag_name | strings' | tr -d '\r') \
    || refuse "cannot read the Latest release of $repo: the answer is not a release"
  [[ "$latest" =~ $pattern ]] || refuse "the Latest release of $repo has the tag '$latest', which is not a version"
  if ! higher "$version" "$latest"; then
    echo "::notice::$version is not higher than the Latest release $latest, so it is not marked as Latest"
    exit 0
  fi
else
  reason=$(tr '\r\n' '  ' < "$errors")
  [[ "$reason" == *"(HTTP 404)"* ]] || refuse "cannot read the Latest release of $repo: $reason"
fi

gh release edit "$version" --repo "$repo" --latest
echo "$version is now the Latest release of $repo"
