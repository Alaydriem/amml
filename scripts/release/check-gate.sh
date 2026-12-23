#!/usr/bin/env bash
# Exits 0 only when the environment amml-release of a repo waits for a reviewer: check-gate.sh <owner/repo>
# A job that names a missing environment runs without a pause, so anything but a clear yes is a refusal.
set -euo pipefail

repo="${1:?usage: check-gate.sh <owner/repo>}"
where="add a required reviewer in Settings > Environments > amml-release (https://github.com/$repo/settings/environments)"
errors="$(mktemp)"
trap 'rm -f "$errors"' EXIT

refuse() {
  echo "::error::$1" >&2
  exit 1
}

if ! answer=$(gh api "repos/$repo/environments/amml-release" 2> "$errors"); then
  reason=$(tr '\r\n' '  ' < "$errors")
  case "$reason" in
    *"(HTTP 404)"*) refuse "environment amml-release of $repo does not exist; create it and $where" ;;
    *) refuse "cannot read environment amml-release of $repo: $reason" ;;
  esac
fi

reviewed=$(printf '%s' "$answer" | jq -r '.protection_rules
  | if type != "array" then error("no protection_rules") else . end
  | any(.[]; .type == "required_reviewers" and (.reviewers | length) > 0)' | tr -d '\r') \
  || refuse "cannot read environment amml-release of $repo: the answer is not an environment"

case "$reviewed" in
  true) echo "environment amml-release of $repo has a required reviewer" ;;
  false) refuse "environment amml-release of $repo has no required reviewer; $where" ;;
  *) refuse "cannot read environment amml-release of $repo: the answer is empty" ;;
esac
