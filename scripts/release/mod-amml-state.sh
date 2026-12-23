#!/usr/bin/env bash
# Prints state=public|held|unknown, the registry state of the AMML a mod release builds against:
# mod-amml-state.sh <amml ref> <entered: true|false>
# <entered> is true when a person gave amml_ref. Without it, a public ref stops when a newer AMML of its series
# is held, because the mod is then most likely meant for the held one. A release tag that is neither public nor
# held stops too, because the registry refuses the mod after its release is made.
set -euo pipefail

usage="usage: mod-amml-state.sh <amml ref> <entered: true|false>"
ref="${1:?$usage}"
entered="${2:?$usage}"
errors="$(mktemp)"
trap 'rm -f "$errors"' EXIT

refuse() {
  echo "::error::$1" >&2
  exit 1
}

# read_registry PATH; prints the file of the registry repo
read_registry() {
  gh api "repos/alaydriem/amml-registry/contents/$1" -H "Accept: application/vnd.github.raw+json" 2> "$errors" \
    || refuse "cannot read $1 of alaydriem/amml-registry: $(tr '\r\n' '  ' < "$errors")"
}

case "$entered" in
  true | false) ;;
  *) refuse "entered is '$entered', not true or false" ;;
esac

public=$(read_registry registry.json)
held=$(read_registry preview/held.json)

# Each query fails on a file that does not have the expected shape.
public_versions=$(printf '%s' "$public" \
  | jq -ce '[.amml.versions[].version | strings]' | tr -d '\r') \
  || refuse "registry.json of alaydriem/amml-registry has no AMML version list"
held_record=$(printf '%s' "$held" \
  | jq -ce 'if .schema != 1 then error("schema")
      elif (.amml | type) == "array" and (.replaced | type) == "object"
      then {amml: [.amml[].version], replaced: .replaced}
      else error("shape") end' | tr -d '\r') \
  || refuse "preview/held.json of alaydriem/amml-registry is not schema 1 with a held AMML list and a replaced map"

version='^[0-9]+\.[0-9]+\.[0-9]+$'
if ! [[ "$ref" =~ $version ]]; then
  echo "::warning::amml ref '$ref' is not an AMML release tag, so its state is unknown" >&2
  echo "state=unknown"
  exit 0
fi

# line 1 is the state, line 2 the highest held version of the same series that is newer, or empty
answer=$(jq -rn --arg ref "$ref" --argjson public "$public_versions" --argjson held "$held_record" '
  def parts: split(".") | map(tonumber);
  ($held.replaced[$ref] // $ref) as $now
  | ($now | parts) as $mine
  | (if any($public[]; . == $now) then "public"
     elif any($held.amml[]; . == $now) then "held"
     else "unknown" end),
    ([$held.amml[] | select(parts[0:2] == $mine[0:2] and parts > $mine)] | max_by(parts) // "")
' | tr -d '\r') || refuse "preview/held.json of alaydriem/amml-registry has a version that is not a number"

state=$(printf '%s\n' "$answer" | sed -n 1p)
newer=$(printf '%s\n' "$answer" | sed -n 2p)

case "$state" in
  public)
    if [ "$entered" = false ] && [ -n "$newer" ]; then
      refuse "amml $newer is held and this mod would build against public amml $ref. Release amml-modmanager for $newer first, or enter amml_ref and modmanager_ref for a public fix."
    fi
    ;;
  held) ;;
  unknown)
    if [ "$entered" = false ]; then
      refuse "amml $ref is not in the registry: it was removed, or its release run has not reached the registry yet. Wait until the AMML run asks for approval, or enter amml_ref and modmanager_ref to build against another AMML."
    fi
    echo "::warning::amml $ref is not a public or held AMML release, so its state is unknown" >&2
    ;;
  *) refuse "cannot decide the state of amml $ref" ;;
esac
echo "state=$state"
