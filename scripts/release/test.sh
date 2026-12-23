#!/usr/bin/env bash
# Tests the release scripts with stub gh and curl commands. No network and no real gh.
set -u

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failed=0
total=0

bin="$work/bin"
mkdir -p "$bin" "$work/crbin" "$work/curl"

# Each answer variable is a file, or the HTTP status of a failed call.
cat > "$bin/gh" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$STUB_DIR/gh-calls"
answer() {
  case "$1" in
    404) echo '{"message":"Not Found","status":"404"}'; echo 'gh: Not Found (HTTP 404)' >&2; exit 1 ;;
    500) echo 'gh: Server Error (HTTP 500)' >&2; exit 1 ;;
    *) sed 's/$/\r\r/' "$1"; exit 0 ;;
  esac
}
raw='-H Accept: application/vnd.github.raw+json'
contents=repos/alaydriem/amml-registry/contents
case "$*" in
  "api repos/o/r/environments/amml-release") answer "$ENVIRONMENT" ;;
  "api repos/o/r/releases/latest") answer "$LATEST" ;;
  "api $contents/registry.json $raw") answer "$REGISTRY" ;;
  "api $contents/preview/held.json $raw") answer "$HELD" ;;
  "release edit "*" --repo o/r --latest") exit "${EDIT_CODE:-0}" ;;
  *) echo "unexpected gh call: $*" >&2; exit 97 ;;
esac
STUB

# The answer of call N is the file $STUB_DIR/curl/N, or the highest one below N. "FAIL" is a failed fetch.
cat > "$bin/curl" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$STUB_DIR/curl-calls"
n=$(wc -l < "$STUB_DIR/curl-calls")
n=$((n))
while [ "$n" -gt 1 ] && [ ! -f "$STUB_DIR/curl/$n" ]; do n=$((n - 1)); done
if [ "$(cat "$STUB_DIR/curl/$n")" = FAIL ]; then
  echo 'curl: (22) The requested URL returned error: 503' >&2
  exit 22
fi
sed 's/$/\r\r/' "$STUB_DIR/curl/$n"
STUB

# jq as on a Windows runner: every output line ends in CR. Git Bash itself drops some CRs ($(...) before a LF,
# and sed again), which would hide a script that does not strip them, so the stubs write more than one.
real_jq="$(command -v jq)" || { echo "FAIL: jq is not in PATH"; exit 1; }
cat > "$work/crbin/jq" <<'STUB'
#!/usr/bin/env bash
"$REAL_JQ" "$@" | sed 's/$/\r\r\r/'
exit "${PIPESTATUS[0]}"
STUB
chmod +x "$bin/gh" "$bin/curl" "$work/crbin/jq"

pass() { total=$((total + 1)); echo "ok: $1"; }
fail() {
  total=$((total + 1))
  failed=$((failed + 1))
  echo "FAIL: $1"
  shift
  printf '  %s\n' "$@"
}

# json NAME TEXT; writes a fixture and prints its path
json() {
  printf '%s\n' "$2" > "$work/$1"
  printf '%s' "$work/$1"
}

# run SCRIPT [VAR=value]... -- [argument]...; sets code, out, err, gh_calls and curl_calls
run() {
  local script="$1" env_args=()
  shift
  while [ "$1" != -- ]; do
    env_args+=("$1")
    shift
  done
  shift
  : > "$work/gh-calls"
  : > "$work/curl-calls"
  out=$(env PATH="$bin:$PATH" STUB_DIR="$work" WAIT_STEP=0 ${env_args[@]+"${env_args[@]}"} \
    bash "$here/$script" "$@" 2> "$work/err")
  code=$?
  err=$(cat "$work/err")
  gh_calls=$(cat "$work/gh-calls")
  curl_calls=$(cat "$work/curl-calls")
}

details() {
  printf 'exit %s\n  out: %s\n  err: %s\n  gh: %s\n  curl: %s' "$code" "$out" "$err" "$gh_calls" "$curl_calls"
}

cr_jq=(PATH="$work/crbin:$bin:$PATH" REAL_JQ="$real_jq")

# check-gate.sh

reviewers='{"id":1,"type":"required_reviewers","reviewers":[{"type":"User","reviewer":{"login":"a"}}]}'
timer='{"id":2,"type":"wait_timer","wait_timer":30}'
settings=https://github.com/o/r/settings/environments

# gate_refuses NAME ANSWER "text in the message"
gate_refuses() {
  run check-gate.sh ENVIRONMENT="$2" -- o/r
  if [ "$code" = 1 ] && [[ "$err" == *"::error::"*"$3"* ]]; then
    pass "gate: $1"
  else
    fail "gate: $1" "$(details)"
  fi
}

# gate_missing NAME ANSWER; the message says what to do
gate_missing() {
  run check-gate.sh ENVIRONMENT="$2" -- o/r
  if [ "$code" = 1 ] && [[ "$err" == *"::error::"*amml-release*"required reviewer"* ]] && [[ "$err" == *"$settings"* ]]; then
    pass "gate: $1"
  else
    fail "gate: $1" "$(details)"
  fi
}

gate_missing "missing environment" 404
gate_missing "no rules" "$(json env '{"name":"amml-release","protection_rules":[]}')"
gate_missing "only a wait timer" "$(json env "{\"protection_rules\":[$timer]}")"
gate_missing "empty reviewer list" "$(json env '{"protection_rules":[{"type":"required_reviewers","reviewers":[]}]}')"
gate_refuses "API error is not called missing" 500 "cannot read"
gate_refuses "answer that is not JSON" "$(json env '<html>')" "cannot read"
gate_refuses "empty answer" "$(json env '')" "cannot read"
gate_refuses "answer without rules" "$(json env '{"name":"amml-release"}')" "cannot read"

one="$(json env "{\"protection_rules\":[$timer,$reviewers]}")"
run check-gate.sh ENVIRONMENT="$one" -- o/r
if [ "$code" = 0 ]; then pass "gate: one reviewer"; else fail "gate: one reviewer" "$(details)"; fi
run check-gate.sh ENVIRONMENT="$one" "${cr_jq[@]}" -- o/r
if [ "$code" = 0 ]; then pass "gate: jq output with CR"; else fail "gate: jq output with CR" "$(details)"; fi

# wait-for-amml.sh

url=https://example.invalid/registry.json
runs=https://github.com/alaydriem/amml-registry/actions
listed='{"amml":{"versions":[{"version":"26.72.0"},{"version":"26.71.1"}]}}'
unlisted='{"amml":{"versions":[{"version":"26.71.1"}]},"mods":"26.72.0"}'

# answers TEXT...; the answers of the curl calls in order
answers() {
  local n=0 text
  rm -f "$work"/curl/*
  for text in "$@"; do
    n=$((n + 1))
    printf '%s\n' "$text" > "$work/curl/$n"
  done
}

# waits NAME CALLS [VAR=value]...; the version is found after CALLS fetches
waits() {
  local name="$1" calls="$2"
  shift 2
  run wait-for-amml.sh "$@" -- "$url" 26.72.0 1
  if [ "$code" = 0 ] && [ "$(grep -c . "$work/curl-calls")" = "$calls" ]; then
    pass "wait: $name"
  else
    fail "wait: $name" "$(details)"
  fi
}

# gives_up NAME VERSION MINUTES
gives_up() {
  run wait-for-amml.sh -- "$url" "$2" "$3"
  if [ "$code" = 1 ] && [[ "$err" == *"::error::"*"$2"*"$runs"* ]]; then
    pass "wait: $1"
  else
    fail "wait: $1" "$(details)"
  fi
}

answers "$listed"
waits "found at once" 1
answers FAIL "$unlisted" "$listed"
waits "found on the third try" 3
if [ "$(grep -c -e 'Cache-Control: no-cache' "$work/curl-calls")" = 3 ] \
  && [ "$(grep -o 'https://[^ ]*' "$work/curl-calls" | sort -u | grep -c "^$url?")" = 3 ]; then
  pass "wait: every try asks for a fresh copy"
else
  fail "wait: every try asks for a fresh copy" "$curl_calls"
fi
answers '<html>' '' "$listed"
waits "an answer that is not JSON is tried again" 3
answers "$unlisted" "$unlisted" "$unlisted" "$listed"
waits "found on the fourth try" 4
if [ "$(printf '%s\n' "$out" "$err" | grep -c 'not listed')" = 1 ]; then
  pass "wait: the same reason is printed once"
else
  fail "wait: the same reason is printed once" "$(details)"
fi
answers "$listed"
waits "jq output with CR" 1 "${cr_jq[@]}"
answers "$unlisted"
gives_up "the time limit" 26.72.0 0
answers '<html>'
gives_up "not JSON until the limit" 26.72.0 0
answers FAIL
gives_up "fetch failed until the limit" 26.72.0 0
# the version shows up only on call 10, so a wait that does not stop at its limit ends with exit 0
answers "$unlisted" "$unlisted" "$unlisted" "$unlisted" "$unlisted" "$unlisted" "$unlisted" "$unlisted" "$unlisted" "$listed"
run wait-for-amml.sh WAIT_MINUTE=1 WAIT_STEP=1 -- "$url" 26.72.0 2
tries=$(grep -c . "$work/curl-calls")
if [ "$code" = 1 ] && [[ "$err" == *"::error::"*"after 2 minutes"* ]] && [ "$tries" -ge 2 ] && [ "$tries" -lt 10 ]; then
  pass "wait: a limit above 0 is reached"
else
  fail "wait: a limit above 0 is reached" "$(details)"
fi
answers "$listed"
run wait-for-amml.sh -- "$url" 26.72.0 soon
if [ "$code" = 1 ] && [[ "$err" == *"::error::"*soon* ]] && [ -z "$curl_calls" ]; then
  pass "wait: a limit that is not a number"
else
  fail "wait: a limit that is not a number" "$(details)"
fi

# mark-latest.sh

# latest NAME ANSWER VERSION marked|kept|error [VAR=value]...
latest() {
  local name="latest: $1" answer="$2" version="$3" want="$4" edit="release edit $3 --repo o/r --latest" ok=false
  shift 4
  run mark-latest.sh LATEST="$answer" "$@" -- o/r "$version"
  case "$want" in
    marked) [ "$code" = 0 ] && [[ "$gh_calls" == *"$edit" ]] && ok=true ;;
    kept) [ "$code" = 0 ] && [[ "$gh_calls" != *"release edit"* ]] && [[ "$out$err" == *"::notice::"* ]] && ok=true ;;
    error) [ "$code" = 1 ] && [[ "$gh_calls" != *"release edit"* ]] && [[ "$err" == *"::error::"* ]] && ok=true ;;
  esac
  if [ "$ok" = true ]; then pass "$name"; else fail "$name" "$(details)"; fi
}

old="$(json old '{"tag_name":"26.72.0"}')"
new="$(json new '{"tag_name":"26.100.0"}')"
latest "higher by number" "$old" 26.100.0 marked
latest "lower by number" "$new" 26.72.0 kept
latest "equal" "$old" 26.72.0 kept
latest "none" 404 26.72.0 marked
latest "API error" 500 26.72.0 error
latest "answer that is not JSON" "$(json bad '<html>')" 26.72.0 error
latest "answer without a tag" "$(json bad '{}')" 26.72.0 error
latest "Latest tag that is not a version" "$(json bad '{"tag_name":"nightly"}')" 26.72.0 error
latest "version that is not a version" 404 v26.72.0 error
latest "jq output with CR" "$old" 26.72.1 marked "${cr_jq[@]}"

run mark-latest.sh LATEST=404 EDIT_CODE=1 -- o/r 26.72.0
if [ "$code" = 1 ] && [[ "$gh_calls" == *"release edit"* ]]; then pass "latest: a failed edit fails"; else fail "latest: a failed edit fails" "$(details)"; fi

# mod-amml-state.sh

# registry VERSION...
registry() {
  local list
  list=$(printf '{"version":"%s"},' "$@")
  json registry.json "{\"schema\":2,\"amml\":{\"versions\":[${list%,}]}}"
}

# held REPLACED VERSION...; REPLACED is the body of the replaced map
held() {
  local replaced="$1" list=
  shift
  if [ $# -gt 0 ]; then
    list=$(printf '{"version":"%s"},' "$@")
  fi
  json held.json "{\"schema\":${HELD_SCHEMA:-1},\"amml\":[${list%,}],\"mods\":[],\"replaced\":{$replaced}}"
}

public="$(registry 26.72.9 26.71.1)"

# state NAME REF ENTERED STATE HELD_FILE [VAR=value]...
state() {
  local name="mod state: $1" ref="$2" entered="$3" want="$4" file="$5"
  shift 5
  run mod-amml-state.sh REGISTRY="$public" HELD="$file" "$@" -- "$ref" "$entered"
  if [ "$code" = 0 ] && [ "$out" = "state=$want" ] && { [ "$want" != unknown ] || [[ "$err" == *"::warning::"*"$ref"* ]]; }; then
    pass "$name"
  else
    fail "$name" "$(details)"
  fi
}

# stops NAME REF HELD_VERSION HELD_FILE [VAR=value]...
stops() {
  local name="mod state: $1" ref="$2" newer="$3" file="$4" message
  shift 4
  message="::error::amml $newer is held and this mod would build against public amml $ref. Release amml-modmanager for $newer first, or enter amml_ref and modmanager_ref for a public fix."
  run mod-amml-state.sh REGISTRY="$public" HELD="$file" "$@" -- "$ref" false
  if [ "$code" = 1 ] && [ -z "$out" ] && [ "$err" = "$message" ]; then
    pass "$name"
  else
    fail "$name" "$(details)"
  fi
}

# unreadable NAME REGISTRY_ANSWER HELD_ANSWER
unreadable() {
  run mod-amml-state.sh REGISTRY="$2" HELD="$3" -- 26.72.9 true
  if [ "$code" = 1 ] && [ -z "$out" ] && [[ "$err" == *"::error::"* ]]; then
    pass "mod state: $1"
  else
    fail "mod state: $1" "$(details)"
  fi
}

none="$(held '')"
cp "$none" "$work/none.json"
none="$work/none.json"

state "public ref with nothing held" 26.72.9 false public "$none"
state "held ref" 26.73.0 false held "$(held '' 26.73.0)"
stops "newer held AMML in the series, by number" 26.72.9 26.72.10 "$(held '' 26.72.10)"
stops "the highest held AMML is named" 26.72.9 26.72.11 "$(held '' 26.72.10 26.72.11)"
state "newer held AMML with an entered ref" 26.72.9 true public "$(held '' 26.72.10)"
state "older held AMML in the series" 26.72.9 false public "$(held '' 26.72.8)"
state "held AMML in another series" 26.72.9 false public "$(held '' 26.73.0 27.72.10)"
state "replaced ref of a public AMML" 26.72.0 false public "$(held '"26.72.0":"26.72.9"')"
state "replaced ref of a held AMML" 26.73.0 false held "$(held '"26.73.0":"26.73.1"' 26.73.1)"
stops "replaced ref with a newer held AMML" 26.72.0 26.72.10 "$(held '"26.72.0":"26.72.9"' 26.72.10)"
state "branch name" master false unknown "$none"
state "held ref that a person entered" 26.73.0 true held "$(held '' 26.73.0)"
state "version in both files" 26.72.9 false public "$(held '' 26.72.9)"
state "version in neither file" 26.99.0 true unknown "$none"
state "jq output with CR, public" 26.72.9 false public "$none" "${cr_jq[@]}"
state "jq output with CR, held" 26.73.0 false held "$(held '' 26.73.0)" "${cr_jq[@]}"
stops "jq output with CR, stop" 26.72.9 26.72.10 "$(held '' 26.72.10)" "${cr_jq[@]}"

run mod-amml-state.sh REGISTRY="$public" HELD="$none" -- 26.99.0 false
if [ "$code" = 1 ] && [ -z "$out" ] && [[ "$err" == "::error::amml 26.99.0 is not in the registry"*"Wait until the AMML run asks for approval"*"amml_ref and modmanager_ref"* ]]; then
  pass "mod state: version in neither file, not entered"
else
  fail "mod state: version in neither file, not entered" "$(details)"
fi

unreadable "registry.json missing" 404 "$none"
unreadable "held.json missing" "$public" 404
unreadable "registry.json API error" 500 "$none"
unreadable "held.json API error" "$public" 500
unreadable "registry.json not JSON" "$(json bad '<html>')" "$none"
unreadable "held.json not JSON" "$public" "$(json bad '<html>')"
unreadable "held.json empty" "$public" "$(json bad '')"
unreadable "registry.json without versions" "$(json bad '{"amml":{}}')" "$none"
unreadable "held.json of a later schema" "$public" "$(HELD_SCHEMA=2 held '')"
unreadable "held.json without replaced" "$public" "$(json bad '{"schema":1,"amml":[],"mods":[]}')"
unreadable "held version that is not a version" "$public" "$(held '' next)"

run mod-amml-state.sh REGISTRY="$public" HELD="$none" -- 26.72.9 yes
if [ "$code" = 1 ] && [ -z "$out" ] && [[ "$err" == *"::error::"*yes* ]]; then
  pass "mod state: entered that is not true or false"
else
  fail "mod state: entered that is not true or false" "$(details)"
fi

echo "$((total - failed)) of $total cases passed"
[ "$failed" = 0 ]
