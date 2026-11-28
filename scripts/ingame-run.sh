# The body of the ingame-run mise task: the mod-neutral in-game runner (docs/ingame.md). A mod repo's
# `mise run ingame` packages its mods and calls it with --mod folders and a --steps file. The runner knows no mod: it
# installs the given folders, starts and closes the game, and runs the steps file's hooks in between.
#
# Order: flags and folders are checked; then the instance (resolve_test_instance, no running game, no leftover
# mods-parked folder); the HUD is shown and the world restored; the loader, recipes and data are copied; compat runs on
# each dist folder; the instance's mods are parked and the given ones installed; ingame_setup; the game starts and the
# key feed is bound; ingame_play; the game is closed; the logs of the run are printed; ingame_check and the generic
# log checks give the result. On exit (also on Ctrl+C) the game this run started is closed, the mods and the options
# are put back. With AMML_INGAME_RUN_CHECK_ONLY=1 the runner stops after the checks of flags, folders and instance.
set -e
amml_root="$PWD"
. scripts/ingame-instance.sh

instance_name=""
steps=""
label=""
world_arg=""
world_copy=""
out_arg=""
key_feed="on"
mod_args=()
while [ $# -gt 0 ]; do
  case "$1" in
    --instance | --mod | --steps | --name | --world | --world-copy | --out)
      [ $# -ge 2 ] || { echo "$1 needs a value"; exit 1; }
      case "$1" in
        --instance) instance_name="$2" ;;
        --mod) mod_args+=("$2") ;;
        --steps) steps="$2" ;;
        --name) label="$2" ;;
        --world) world_arg="$2" ;;
        --world-copy) world_copy="$2" ;;
        --out) out_arg="$2" ;;
      esac
      shift 2 ;;
    --no-key-feed) key_feed="off"; shift ;;
    *) echo "unknown argument '$1' (see docs/ingame.md)"; exit 1 ;;
  esac
done

[ -n "$steps" ] || { echo "--steps <file> is required: the steps file of the mod (see docs/ingame.md)"; exit 1; }
[ -f "$steps" ] || { echo "no steps file $steps"; exit 1; }
steps="$(cd "$(dirname "$steps")" && pwd -P)/$(basename "$steps")"
steps_dir="$(dirname "$steps")"
# the hooks are read in a subshell, so a bad steps file changes nothing here
if ! ( . "$steps" > /dev/null 2>&1; declare -F ingame_play > /dev/null && declare -F ingame_check > /dev/null ); then
  echo "the steps file $steps must define ingame_play and ingame_check (see docs/ingame.md)"
  exit 1
fi
[ "${#mod_args[@]}" -gt 0 ] || { echo "--mod <dir> is required, once per mod to install"; exit 1; }
if [ -n "$world_arg" ] && [ -n "$world_copy" ]; then echo "give --world or --world-copy, not both"; exit 1; fi
case "$world_arg" in
  */* | *\\* | .* | *:*) echo "--world must be one world folder name, got '$world_arg'"; exit 1 ;;
esac

# each mod: <dist>/<namespace>/<name> with amml.hcl; the <name> is its log name, so two mods cannot share it
mods=()
mod_ids=()
declare -A mod_by_name=()
for mod in "${mod_args[@]}"; do
  [ -d "$mod" ] || { echo "no mod folder $mod"; exit 1; }
  mod="$(cd "$mod" && pwd -P)"
  [ -f "$mod/amml.hcl" ] || { echo "the mod folder $mod has no amml.hcl: give a packaged mod folder <dist>/<namespace>/<name>"; exit 1; }
  name="$(basename "$mod")"
  if [ -n "${mod_by_name[$name]:-}" ]; then
    echo "two mods have the folder name $name (the log name): ${mod_by_name[$name]} and $mod"
    exit 1
  fi
  mod_by_name["$name"]="$mod"
  mods+=("$mod")
  mod_ids+=("$(basename "$(dirname "$mod")")/$name")
done
label="${label:-$(basename "${mods[0]}")}"

resolve_test_instance "$instance_name"
for left in "$instance"/mods-parked/*/; do
  [ -d "$left" ] || continue
  left="${left%/}"
  echo "a run left mods in $left: move each $left/before/<namespace>/<name> back to $instance/mods/amml/<namespace>/<name>, then delete $left"
  exit 1
done

if [ "${AMML_INGAME_RUN_CHECK_ONLY:-}" = "1" ]; then
  echo "checks ok: instance $instance, mods ${mod_ids[*]}, steps $steps, label $label, key feed $key_feed"
  exit 0
fi

. scripts/game-pid.sh
. scripts/ingame-run-lib.sh
before=""
game_pid=""
launched=""
require_no_game "$instance"
hud_shown
if [ -n "$world_copy" ]; then
  seed_mod_world "$world_copy"
else
  manual=""
  world="$world_arg"
  pick_test_world
fi
pause_on_focus_lost_off
run_options=()
made_namespaces=()
trap ingame_on_exit EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

. "$steps"

cargo build -p amml-loader --release
cp target/release/amml.dll "$instance/amml.dll"
rm -rf "${instance:?}/amml/recipes" "${instance:?}/amml/data"
mkdir -p "$instance/amml/data" "$instance/amml/cache"
cp -r recipes "$instance/amml/recipes"
cp data/*.hcl "$instance/amml/data/"
build_id=$(mise run inspect -- build-id --exe "$(cygpath -w "$exe")" 2> /dev/null | tr -d '\r' | tail -n 1 || true)
build_data="$amml_root/data/$build_id.hcl"
if [ -z "$build_id" ] || [ ! -f "$build_data" ]; then
  echo "no build data for '$build_id' in data/; entry_resolved is false for every entry"
  build_data=""
fi
echo "build: ${build_id:-unknown}"

# a compat failure or a forbidden Win32 import warning stops the run before the game starts
out_dir="${out_arg:-$steps_dir/../target/ingame/$(basename "$instance")}"
mkdir -p "$out_dir"
out_dir="$(cd "$out_dir" && pwd -P)"
rm -f "${out_dir:?}"/*.png
declare -A compat_done=()
for mod in "${mods[@]}"; do
  dist="$(dirname "$(dirname "$mod")")"
  [ -z "${compat_done[$dist]:-}" ] || continue
  compat_done["$dist"]="yes"
  compat_out="$out_dir/compat-${#compat_done[@]}.txt"
  compat_rc=0
  mise run compat -- --exe "$(cygpath -w "$exe")" --mods "$(cygpath -w "$dist")" > "$compat_out" 2>&1 || compat_rc=$?
  cat "$compat_out"
  if [ "$compat_rc" -ne 0 ]; then echo "compat failed on $dist (exit $compat_rc); the game is not started"; exit 1; fi
  if grep -q -E "^warning: .* imports " "$compat_out"; then echo "compat warns of a forbidden import in $dist; the game is not started"; exit 1; fi
done

park_mods
for i in "${!mods[@]}"; do
  ns="$(dirname "${mod_ids[$i]}")"
  if [ ! -d "$mods_root/$ns" ]; then mkdir -p "$mods_root/$ns"; made_namespaces+=("$ns"); fi
  cp -r "${mods[$i]}" "$mods_root/${mod_ids[$i]}"
  echo "installed ${mod_ids[$i]} from ${mods[$i]}"
done

logs="$instance/amml/logs"
mkdir -p "$logs"
log_marker="$out_dir/.start"
log_open loader "$logs/loader.log"
for id in "${mod_ids[@]}"; do log_open "$(basename "$id")" "$logs/$id.log"; done
log_mark

if declare -F ingame_setup > /dev/null; then
  echo "--- setup"
  ingame_setup
fi

before=" $(echo $(game_pids)) "
game_pid=""
# the variables are set for the game process only
(cd "$instance" && AMML_TEST_BACKGROUND=1 AMML_TEST_WORLD="$world" ./Minecraft.Windows.exe > /dev/null 2>&1) &
launched="yes"
started=$(date +%s)
while [ -z "$game_pid" ]; do
  find_game_pid "$instance"
  [ -n "$game_pid" ] && break
  if [ $(( $(date +%s) - started )) -ge 30 ]; then echo "the game did not start within 30 s"; game_gone="yes"; break; fi
  sleep 2
done
game_started="${game_pid:+yes}"
# The key feed of some builds is not ready until a real key message has shown its thread, so F24 and mouse moves go
# to the window once the loader has subclassed it, again while the loader has not decided the key feed thread. With
# --no-key-feed the steps file posts the first real key itself (a run that proves input before any real key)
if [ "$key_feed" = "on" ] && alive; then
  wait_line loader "game window subclassed" 30 || true
  for try in 1 2 3; do
    alive || break
    post_key 135
    post_mouse_move
    wait_line loader "key feed thread|key injection not available" 5 && break
  done
fi

echo "--- start"
ingame_play

echo "--- close"
end_game
sleep 2
for name in loader "${mod_ids[@]}"; do
  name="$(basename "$name")"
  echo "--- $name log (this run)"
  run_lines "$name"
done

echo "--- summary"
failures=()
if [ -n "$game_started" ]; then ok "game started"; else fail "game started" "no game PID within 30 s"; fi
ok "compat on ${!compat_done[*]}"
ingame_check
for name in loader "${mod_ids[@]}"; do
  name="$(basename "$name")"
  bad=$(count_lines "$name" "event not available|area not available|loader too old|panic")
  if [ "$bad" -eq 0 ]; then ok "no unavailable, too-old or panic line in the $name log"; else fail "$name log" "$bad unavailable, too-old or panic lines"; fi
done
if [ "${#failures[@]}" -eq 0 ]; then
  echo "ingame $label: pass"
else
  echo "ingame $label: fail (${#failures[@]}): ${failures[*]}"
  exit 1
fi
