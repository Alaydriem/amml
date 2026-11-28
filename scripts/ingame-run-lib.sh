# The functions a steps file of `mise run ingame-run` can call (docs/ingame.md). scripts/ingame-run.sh sources this
# file from the amml root; it needs scripts/ingame-common.sh (since, since_rotated, end_game) and scripts/game-pid.sh
# (pid_alive). Logs are named: `loader`, or the <name> of a mod folder <namespace>/<name>.

. scripts/ingame-common.sh

# A builtin write to a pipe with no reader (a server that died) raises SIGPIPE, which ends bash without its EXIT trap,
# so the parked mods would stay parked. With a handler the write fails and the run goes on. Child processes get the
# default action back, so a pipeline such as `grep -m 1` stops its writer as before. The handler writes nothing: when
# the closed pipe is also stderr, a write in the handler would raise SIGPIPE again
trap ':' PIPE

amml_root="${amml_root:-$PWD}"
declare -A log_file=()
declare -A log_start=()
log_marker=""
failures=()
game_gone=""

# Registers log $1 (a name) at file $2. log_mark takes the start of the run for every registered log
log_open() { log_file["$1"]="$2"; }

# Takes the start of the run: the size of each registered log, then a marker file for the logs that rotate during it
log_mark() {
  local name
  for name in "${!log_file[@]}"; do log_start["$name"]=$(size_of "${log_file[$name]}"); done
  log_marker="${log_marker:-$(mktemp)}"
  touch "$log_marker"
}

# Registers log $1 at file $2 after log_mark (for example a server log of ingame_setup): its start is its size now
log_add() {
  log_file["$1"]="$2"
  log_start["$1"]=$(size_of "$2")
}

# The lines that log $1 got during this run
run_lines() {
  local name="$1"
  [ -n "${log_file[$name]:-}" ] || { echo "no log named '$name'" >&2; return 1; }
  since_rotated "${log_file[$name]}" "${log_start[$name]:-0}" "$log_marker"
}

# The number of lines of this run of log $1 that match the extended regex $2
count_lines() { run_lines "$1" | grep -c -E -- "$2" || true; }

# False once the game this run started has exited; checked by wait_line every few seconds
alive() {
  [ -z "$game_gone" ] || return 1
  if [ -n "${game_pid:-}" ] && ! pid_alive; then
    game_gone="yes"
    game_pid=""
    echo "the game exited"
    return 1
  fi
  return 0
}

# Waits up to $3 s until more than $4 (default 0) lines of this run of log $1 match $2. False, with a line, when none
# came or the game exited
wait_line() {
  local waited=0 min="${4:-0}"
  while [ "$waited" -lt "$3" ]; do
    [ "$(count_lines "$1" "$2")" -gt "$min" ] && return 0
    if [ $(( waited % 5 )) -eq 0 ] && ! alive; then return 1; fi
    sleep 1
    waited=$(( waited + 1 ))
  done
  echo "no new '$2' line in the $1 log within $3 s"
  return 1
}

# A result row of the summary: ok, fail (counted) or info (not counted)
ok() { echo "ok   $1"; }
fail() { echo "FAIL $1${2:+ ($2)}"; failures+=("$1"); }
info() { echo "info $1: $2"; }

# Passes when $4 (default 1) or more lines of this run of log $1 match $2
check() {
  local log="$1" pattern="$2" label="$3" min="${4:-1}" got
  got=$(count_lines "$log" "$pattern")
  if [ "$got" -ge "$min" ]; then ok "$label"; else fail "$label" "$log log: $got of $min"; fi
}

# Runs scripts/$1 of amml with the arguments after it
ps_run() { powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$(cygpath -w "$amml_root/scripts/$1")" "${@:2}"; }

# Posted input to the game window of the run; nothing reaches another window. A failed post prints a line and does
# not stop the run
post_key() { ps_run post-key.ps1 -ProcessId "$game_pid" -Key "$1" -Phase "${2:-press}" || echo "posting key $1 ${2:-press} failed"; }
post_focus() {
  if [ "${1:-loss}" = "gain" ]; then
    ps_run post-focus-loss.ps1 -ProcessId "$game_pid" -Active || echo "posting the focus gain failed"
  else
    ps_run post-focus-loss.ps1 -ProcessId "$game_pid" || echo "posting the focus loss failed"
  fi
}
post_mouse_move() { ps_run post-mouse-move.ps1 -ProcessId "$game_pid" || echo "posting mouse moves failed"; }
post_char() { ps_run post-char.ps1 -ProcessId "$game_pid" -Char "$1" || echo "posting char $1 failed"; }
# $1: virtual-key codes, comma separated, in press order
post_chord() { ps_run post-chord.ps1 -ProcessId "$game_pid" -Keys "$1" || echo "posting chord $1 failed"; }
# $1 $2: the click position as fractions of the client area
post_click() { ps_run post-click.ps1 -ProcessId "$game_pid" -RX "$1" -RY "$2" || echo "posting a click at $1,$2 failed"; }

# A screenshot of the game window to $out_dir/$1.png (the capture script adds the .png)
shot() {
  ps_run capture-game-window.ps1 -ProcessId "$game_pid" -Out "$(cygpath -w "$out_dir/$1")" -ShotOnly | tr -d '\r' || echo "capturing $1 failed"
}

# True when the build data of the instance resolved entry $1; false when the entry failed, is missing or there is no
# build data. Use it for a check that depends on the build, in place of a build version or an instance name
entry_resolved() {
  [ -n "${build_data:-}" ] && [ -f "$build_data" ] || return 1
  grep -q -F -x -- "resolved \"$1\" {" "$build_data"
}

# A port for a server or hub of the run, in place of a port table by instance name: 28200 + 2 * (a checksum of the
# instance folder name, mod 400) + $1 (0 or 1). Each instance gets its own pair, so two test instances do not share
# a server port. No network call: the port is computed, not probed
ingame_port() {
  local sum
  sum=$(printf '%s' "$(basename "$instance")" | cksum | cut -d ' ' -f 1)
  echo $(( 28200 + 2 * (sum % 400) + ${1:-0} ))
}

# The EXIT trap of the runner: closes the game this run started, calls ingame_cleanup, puts the mods back, removes
# the namespace folders the run made and sets the options back. A step that fails does not stop the steps after it,
# and a second Ctrl+C does not stop the trap. Exits with the exit code of the run
ingame_on_exit() {
  local rc=$? ns
  set +e
  trap '' INT TERM
  end_game || echo "ending the game failed"
  if declare -F ingame_cleanup > /dev/null; then ingame_cleanup || echo "ingame_cleanup failed"; fi
  restore_mods "${mod_ids[@]}"
  for ns in "${made_namespaces[@]}"; do rmdir "$mods_root/$ns" 2> /dev/null; done
  pause_on_focus_lost_restore
  run_options_restore
  exit "$rc"
}

# The installed folder of mod $1 (<namespace>/<name>) in the instance, for its config files
mod_dir() { echo "$mods_root/$1"; }
