#!/usr/bin/env bash
# Waits until a registry lists an AMML release: wait-for-amml.sh <registry.json URL> <version> <minutes>
# A failed fetch or a bad answer means "not yet". WAIT_STEP is the seconds between tries. WAIT_MINUTE is the
# seconds in one minute of the limit, for tests.
set -euo pipefail

usage="usage: wait-for-amml.sh <registry.json URL> <version> <minutes>"
url="${1:?$usage}"
version="${2:?$usage}"
minutes="${3:?$usage}"
step="${WAIT_STEP:-15}"

if ! [[ "$minutes" =~ ^[0-9]+$ ]]; then
  echo "::error::the limit '$minutes' is not a number of minutes" >&2
  exit 1
fi

echo "waiting up to $minutes minutes for AMML $version in $url"
deadline=$((SECONDS + 10#$minutes * ${WAIT_MINUTE:-60}))
try=0
reason=
while true; do
  try=$((try + 1))
  # the changing query and the header keep a cached copy from hiding the new version
  if ! body=$(curl -fsSL --max-time 30 -H 'Cache-Control: no-cache' "$url?t=$(date +%s)-$try" 2> /dev/null); then
    now="the fetch failed"
  else
    found=$(printf '%s' "$body" \
      | jq -r --arg version "$version" 'any(.amml.versions[]; .version == $version)' 2> /dev/null \
      | tr -d '\r') || found=
    case "$found" in
      true)
        echo "AMML $version is listed"
        exit 0
        ;;
      false) now="the version is not listed yet" ;;
      *) now="the answer is not a registry" ;;
    esac
  fi
  if [ "$now" != "$reason" ]; then
    reason="$now"
    echo "$reason"
  fi
  if [ "$SECONDS" -ge "$deadline" ]; then
    break
  fi
  sleep "$step"
done

echo "::error::AMML $version was not listed after $minutes minutes ($reason); look at the registry runs: https://github.com/alaydriem/amml-registry/actions" >&2
exit 1
