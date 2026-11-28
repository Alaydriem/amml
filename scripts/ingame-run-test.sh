# The body of the ingame-run-test mise task. Checks the refusals of scripts/ingame-run.sh and the log and build data
# functions of scripts/ingame-run-lib.sh on a fake instance and fake mod folders in a temporary folder. No build and
# no game: the runner runs with AMML_INGAME_RUN_CHECK_ONLY=1, so it stops after its checks.
set -u
root="$(mktemp -d)"
trap 'rm -rf "${root:?}"' EXIT
passed=0
failed=0

# a fake LOCALAPPDATA with one test instance, its data_dir and two fake mod folders
fake="$root/local app data"
instance="$fake/amml/instances/fake-test"
data="$fake/amml/test-data/fake-test"
mkdir -p "$instance/amml" "$data"
printf 'MZ fake exe that imports amml.dll\n' > "$instance/Minecraft.Windows.exe"
printf 'data_dir = "%s"\n' "$(cygpath -w "$data" | sed 's/\\/\\\\/g')" > "$instance/amml/instance.hcl"
mods="$root/mod repo/dist"
mkdir -p "$mods/@test/alpha" "$mods/@test/beta" "$mods/@other/alpha" "$mods/@test/nohcl"
for m in "@test/alpha" "@test/beta" "@other/alpha"; do printf 'name = "x"\n' > "$mods/$m/amml.hcl"; done
steps="$root/mod repo/scripts/ingame-steps.sh"
mkdir -p "$(dirname "$steps")"
printf 'ingame_play() { :; }\ningame_check() { :; }\n' > "$steps"
no_hooks="$root/no-hooks.sh"
printf '# no hooks here\n' > "$no_hooks"

# runs the runner in check-only mode with the fake LOCALAPPDATA; sets out and rc
run() {
  rc=0
  out=$(LOCALAPPDATA="$fake" AMML_INGAME_RUN_CHECK_ONLY=1 bash scripts/ingame-run.sh "$@" 2>&1) || rc=$?
}
# case $1: the last run exited $2 and its output holds the fixed text $3
expect() {
  if [ "$rc" -eq "$2" ] && printf '%s' "$out" | grep -q -F -- "$3"; then
    echo "ok   $1"
    passed=$(( passed + 1 ))
  else
    echo "FAIL $1 (exit $rc, wanted $2 and '$3'):"
    printf '%s\n' "$out" | sed 's/^/     /'
    failed=$(( failed + 1 ))
  fi
}

run --instance fake-test --mod "$mods/@test/alpha"
expect "no --steps" 1 "--steps"

run --instance fake-test --mod "$mods/@test/alpha" --steps "$no_hooks"
expect "steps file without hooks" 1 "ingame_play"

run --instance fake-test --mod "$mods/@test/nohcl" --steps "$steps"
expect "mod without amml.hcl" 1 "$mods/@test/nohcl"

run --instance fake-test --mod "$mods/@test/alpha" --mod "$mods/@other/alpha" --steps "$steps"
expect "two mods, one name" 1 "$mods/@other/alpha"

mkdir -p "$instance/mods-parked/20260101-000000"
run --instance fake-test --mod "$mods/@test/alpha" --steps "$steps"
expect "leftover parked folder" 1 "mods-parked/20260101-000000"
rm -rf "${instance:?}/mods-parked"

run --instance fake-test --mod "$mods/@test/alpha" --mod "$mods/@test/beta" --steps "$steps"
expect "mod folder path with a space" 0 "checks ok"

run --instance fake-test --mod "$mods/@test/alpha" --steps "$steps" --world-copy alpha --name alpha-run
expect "a good call" 0 "checks ok"

run --instance fake-test --mod "$mods/@test/alpha" --steps "$steps" --no-key-feed
expect "--no-key-feed turns the key feed binding off" 0 "key feed off"

# the lib functions on a fake log and a fake build data file
lib_out=$(
  set -e
  . scripts/ingame-run-lib.sh
  logs="$root/logs"
  mkdir -p "$logs/@test"
  printf 'old line one\nold line two\n' > "$logs/@test/alpha.log"
  printf 'loader old\n' > "$logs/loader.log"
  log_open loader "$logs/loader.log"
  log_open alpha "$logs/@test/alpha.log"
  log_mark
  printf 'new line one\nnew line two\nnew line three\n' >> "$logs/@test/alpha.log"
  echo "count=$(count_lines alpha 'line')"
  echo "loader=$(count_lines loader 'old')"
  mkdir -p "$root/data"
  printf 'resolved "A.yes" {\n  kind = "function"\n}\n\nfailed "A.no" {\n  reason = "x"\n}\n' > "$root/data/b1.hcl"
  build_data="$root/data/b1.hcl"
  if entry_resolved A.yes; then echo "yes=true"; else echo "yes=false"; fi
  if entry_resolved A.no; then echo "no=true"; else echo "no=false"; fi
  if entry_resolved A.missing; then echo "missing=true"; else echo "missing=false"; fi
  instance="/x/instances/one-test"
  p1=$(ingame_port 0)
  p2=$(ingame_port 1)
  p3=$(ingame_port 0)
  instance="/x/instances/two-test"
  p4=$(ingame_port 0)
  if [ "$p1" -ge 28200 ] && [ "$p1" -lt 29000 ] && [ "$p2" -eq $(( p1 + 1 )) ] && [ "$p3" -eq "$p1" ] && [ "$p4" -ne "$p1" ]; then
    echo "ports=valid"
  else
    echo "ports=bad ($p1, $p2, $p3, $p4)"
  fi
) || true
rc=0
out="$lib_out"
expect "count_lines reads only the lines after the start" 0 "count=3"
expect "count_lines on a log with no new lines" 0 "loader=0"
expect "entry_resolved on a resolved block" 0 "yes=true"
expect "entry_resolved on a failed block" 0 "no=false"
expect "entry_resolved on an entry that is not there" 0 "missing=false"
expect "ingame_port: one port per instance and offset, in range, no network" 0 "ports=valid"

# a builtin write to a closed pipe raises SIGPIPE; the runner shell must live on, so its exit trap puts the mods back
pipe_out=$(bash -c '
  . scripts/ingame-run-lib.sh
  trap "echo trap ran" EXIT
  exec {fd}> >(exit 0)
  sleep 1
  echo stop >&"$fd" 2> /dev/null || true
  echo "survived the closed pipe"
' 2>&1) || true
rc=0
out="$pipe_out"
expect "a write to a closed pipe does not end the runner shell" 0 "survived the closed pipe"
expect "the exit trap runs after a write to a closed pipe" 0 "trap ran"

# the reader of the runner's output stops: stdout and stderr are one closed pipe. The exit trap must still run (it
# writes to a file, as the closed pipe takes no output)
marker="$root/exit-marker"
bash -c '
  . scripts/ingame-run-lib.sh
  trap "echo trap ran > \"$1\"" EXIT
  sleep 1
  echo stop
  echo "after the closed pipe" > "$1.after"
' _ "$marker" 2>&1 | true
rc=0
out="$(cat "$marker" 2> /dev/null; cat "$marker.after" 2> /dev/null)"
expect "the exit trap runs when stdout and stderr are one closed pipe" 0 "trap ran"

# ingame_on_exit: a step that fails does not stop the steps after it, and the exit code of the run is kept
exit_out=$(bash -c '
  set -e
  . scripts/ingame-run-lib.sh
  end_game() { echo "end_game"; }
  ingame_cleanup() { echo "cleanup"; false; }
  restore_mods() { echo "restore_mods $*"; false; }
  pause_on_focus_lost_restore() { echo "pause restore"; false; }
  run_options_restore() { echo "options restore"; }
  mod_ids=("@a/one")
  made_namespaces=()
  trap ingame_on_exit EXIT
  exit 3
' 2>&1)
out="$exit_out options-rc=$?"
rc=0
expect "ingame_on_exit runs every step after a failed one" 0 "options restore"
expect "ingame_on_exit keeps the exit code of the run" 0 "options-rc=3"

echo "ingame-run-test: $passed passed, $failed failed"
[ "$failed" -eq 0 ]
