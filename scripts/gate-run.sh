#!/usr/bin/env bash
# A gate recipe under the shared gate lock, built while it waits.
#
#   scripts/gate-run.sh gate-affected
#   scripts/gate-run.sh test-data-affected
#   scripts/gate-run.sh check                 # the lead's `just`
#
# What `flock -o "$HOME/.cache/oag/gate.lock" just <recipe>` did, plus two things
# (`docs/architecture/gate-wall-time.md`):
#
# - While the lock is busy it compiles what the recipe will compile (`just gate-prep`,
#   at idle priority, so it only takes cores nothing else wants) and no engine test runs.
#   The lock is then held for the checks and the tests, not for the build. If the lock
#   is free at once nothing is prebuilt, and when it is taken before the prebuild is
#   done the prebuild is stopped (a half-done cargo build is safe to stop) so the gate
#   does the rest at its own priority.
# - Before it queues, `gate-affected` and `check` run `just gate-early` (every check that
#   compiles nothing); a failure ends the run there. While the lock is busy they run in a
#   scope of idle CPU weight, because `nice` says nothing between two terminals' cgroups. A prebuild whose
#   clippy step fails ends the wait too, if the tree is still the one it saw. Neither
#   removes a check from the locked run, which judges the tree as it is then.
# - The first red check that is not a test ends the locked run: `just` would let the other
#   recipes, the tests among them, run to their end first (`scripts/gate-shell.sh`). The
#   exit code is that check's, and the last lines say whether the tests were cut short.
#   `OAG_GATE_KEEP_GOING=1` lets everything finish.
# - Every run appends a row to `$HOME/.cache/oag/gate-times.tsv`: when, who (the
#   worktree), the recipe, seconds waited, seconds held, prebuild state, exit code and
#   the load average at the start of the hold, and the failed recipes (comma separated,
#   empty when green) and the seconds `gate-early` took. A run ended before it took the lock has `early` or `clippy-red`
#   as its prebuild state and 0 seconds held.
#
# `OAG_GIT_HASH` and `OAG_BUILD_DATE` are fixed for the run (as `just test-data` fixes
# them): `oag-net`'s build script reruns on every new commit otherwise and rebuilds
# `oag-game`'s whole dependency cone once per profile. Set them yourself to keep yours.
#
# Never wrap this in `flock`, and never call it from inside a gate: it takes the lock
# itself (the same rule as `just bench-render` and `just lead-test-data`).
set -uo pipefail
cd "$(dirname "$0")/.."

lock="${OAG_GATE_LOCK:-$HOME/.cache/oag/gate.lock}"
times="${OAG_GATE_TIMES:-$HOME/.cache/oag/gate-times.tsv}"
mkdir -p "$(dirname "$lock")"

export OAG_GIT_HASH="${OAG_GIT_HASH:-test-data}"
export OAG_BUILD_DATE="${OAG_BUILD_DATE-}"

# The locked half marks that it ran, so a recipe that itself exits 111 is not read as a
# busy lock, and looks for the cancel file an interrupted gate leaves before it starts.
entered="${OAG_GATE_ENTERED:-}"
cancel="${OAG_GATE_CANCEL:-}"
prep_log="${OAG_GATE_PREP_LOG:-target/gate-prep.log}"
# The prebuild creates this file when a clippy step fails; beside it, the tree it saw.
prep_red="${OAG_GATE_PREP_RED:-}"

# The tree a verdict belongs to: the commit, the changes to tracked files (submodules
# included) and the untracked files.
tree_id() {
    {
        git rev-parse HEAD
        git diff --no-ext-diff --submodule=diff HEAD
        git ls-files -z --others --exclude-standard | xargs -0 -r sha256sum
    } 2>/dev/null | sha256sum
}
# True when the prebuild's clippy failed and the tree is still the one it judged.
prep_failed() { [ -n "$prep_red" ] && [ -e "$prep_red" ] && [ "$(cat "$prep_red.tree" 2>/dev/null)" = "$(tree_id)" ]; }
# record WAITED HELD STATE EXIT LOAD FAILED
record() {
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$(date -Is)" "$(basename "$PWD")" "$recipe" \
        "$1" "$2" "$3" "$4" "$5" "$6" "${OAG_GATE_EARLY_S:-}" >>"$times"
}
# Runs `just "$@"` with its stderr copied to the file, to name the recipes that failed.
failed_recipes() { sed -nE 's/.*error: [Rr]ecipe `([A-Za-z0-9_-]+)` (failed|was terminated).*/\1/p' "$1" 2>/dev/null | sort -u | paste -sd, -; }

# Process groups. A job started under `set -m` is its own group from the fork on, so a
# group kill never races the child's own `setsid`. A group is gone when no member is
# left but zombies; the leader alone says nothing about its compilers.
group_alive() {
    ps -eo pgid=,stat= | awk -v g="$1" '$1 == g && $2 !~ /^Z/ { f = 1 } END { exit !f }'
}
# TERM once, then wait for the group to empty: a member that is shutting down is not
# interrupted again. KILL after thirty seconds.
stop_group() {
    local i=0
    kill -TERM -- "-$1" 2>/dev/null
    while group_alive "$1"; do
        if [ "$i" -ge 150 ]; then kill -KILL -- "-$1" 2>/dev/null; fi
        sleep 0.2
        i=$((i + 1))
    done
}

. "$(dirname "${BASH_SOURCE[0]}")/oag-tmp.sh"

if [ "${1:-}" = "--locked" ]; then
    # Re-entered through flock: this process holds the lock, and flock keeps holding it
    # until this process has exited, so nothing it starts outlives the lock.
    [ -n "$cancel" ] && [ -e "$cancel" ] && exit 130
    requested=$2 prep_pid=$3 prep_started=$4
    shift 4
    : >"$entered"
    recipe=$1
    state=none
    if [ "$prep_pid" != 0 ]; then
        if group_alive "$prep_pid"; then
            stop_group "$prep_pid"
            state="stopped@$(($(date +%s) - prep_started))s"
        else
            state=done
        fi
    fi
    waited=$((requested == 0 ? 0 : $(date +%s) - requested))
    load=$(cut -d' ' -f1 /proc/loadavg)
    if prep_failed; then
        record "$waited" 0 clippy-red 101 "$load" lint
        echo "gate-run: the prebuild's clippy failed and the tree is unchanged (log $prep_log); not run" >&2
        exit 101
    fi
    echo "gate-run: lock held after ${waited}s (prebuild: $state), load $load: just $*" >&2
    case "$1" in test-data-affected) export OAG_REQUIRE_GAME_DATA="${OAG_REQUIRE_GAME_DATA:-1}" ;; esac
    start=$SECONDS
    job=0
    # An interrupt stops the recipe's whole group and waits for it before this process
    # exits, which is what releases the lock.
    trap '[ "$job" != 0 ] && stop_group "$job"; cut_short=1' INT TERM HUP
    cut_short=0
    err=$(mktemp -p "$(oag_tmp_root)")
    exec 3> >(tee "$err" >&2)
    tee_pid=$!
    export OAG_GATE_RED="$err.red"
    set -m
    just --shell "$PWD/scripts/gate-shell.sh" --shell-arg -cu "$@" 2>&3 3>&- &
    job=$!
    set +m
    exec 3>&-
    red=
    while kill -0 "$job" 2>/dev/null; do
        if [ -s "$OAG_GATE_RED" ] && [ -z "${OAG_GATE_KEEP_GOING:-}" ]; then
            # `just` ends by itself when nothing else runs; its own exit code then stands.
            sleep 1
            kill -0 "$job" 2>/dev/null || break
            red=$(head -n 1 "$OAG_GATE_RED")
            tests=$(ps -eo pgid=,args= | awk -v g="$job" '$1 == g && /nextest run/ { print "yes"; exit }')
            stop_group "$job"
            break
        fi
        sleep 0.5
    done
    wait "$job"
    rc=$?
    while group_alive "$job"; do sleep 0.2; done
    [ -n "$red" ] && rc=${red#* }
    [ "$cut_short" = 1 ] && rc=130
    ran=$((SECONDS - start))
    # Bounded: a daemon the build left behind holds stderr open for as long as it lives.
    for _ in $(seq 25); do
        kill -0 "$tee_pid" 2>/dev/null || break
        sleep 0.2
    done
    failed=$(failed_recipes "$err")
    if [ -n "$red" ]; then
        failed=${red% *}
        echo "gate-run: $failed failed (exit $rc), so the rest was stopped" >&2
        if [ -n "$tests" ]; then
            echo "gate-run: THE TESTS WERE CUT SHORT; nextest's summary above counts those that never ran" >&2
        fi
    fi
    record "$waited" "$ran" "$state" "$rc" "$load" "$failed"
    rm -f "$err" "$OAG_GATE_RED"
    echo "gate-run: ran ${ran}s under the lock, exit $rc" >&2
    exit "$rc"
fi

[ $# -ge 1 ] || { echo "usage: scripts/gate-run.sh RECIPE [ARGS...]" >&2; exit 2; }
# These recipes ask for the lock themselves: holding it round them would wait for ever.
case "$1 $*" in
    "test-data-picks "*" --run-locked"*) ;;
    "test-data-picks "* | "lead-test-data "*)
        echo "gate-run: $1 takes the lock by itself; running just $*" >&2
        exec just "$@"
        ;;
esac
self="$PWD/scripts/gate-run.sh"
recipe=$1
early=
case "$1" in
    gate-affected) scope=affected early=1 ;;
    test-data-affected) scope=affected ;;
    check) scope=full early=1 ;;
    *) scope= ;;
esac

# Colour survives the copy of stderr the locked half takes.
[ -t 2 ] && export CARGO_TERM_COLOR="${CARGO_TERM_COLOR:-always}"

entered=$(mktemp -u -p "$(oag_tmp_root)")
cancel=$(mktemp -u -p "$(oag_tmp_root)")
prep_red=$(mktemp -u -p "$(oag_tmp_root)")
export OAG_GATE_ENTERED=$entered OAG_GATE_CANCEL=$cancel OAG_GATE_PREP_RED=$prep_red
unset OAG_GATE_EARLY_S
prep_pid=0
waiter=0

# An interrupted gate stops its prebuild and whatever it waits on. A locked recipe is
# signalled through its own process, never by killing `flock`, which would free the lock
# while the recipe still runs; the cancel file turns away one that is only starting.
interrupted() {
    : >"$cancel"
    [ "${early_pid:-0}" != 0 ] && stop_group "$early_pid"
    [ "$prep_pid" != 0 ] && stop_group "$prep_pid"
    if [ "$waiter" != 0 ]; then
        kids=$(pgrep -P "$waiter")
        if [ -n "$kids" ]; then kill -TERM $kids 2>/dev/null; else kill -TERM "$waiter" 2>/dev/null; fi
        wait "$waiter"
    fi
    exit 130
}
trap interrupted INT TERM HUP
trap '[ "$prep_pid" != 0 ] && stop_group "$prep_pid"; [ "${early_pid:-0}" != 0 ] && stop_group "$early_pid"
      rm -f "$entered" "$cancel" "$prep_red" "$prep_red.tree"' EXIT

# The checks that compile nothing, before the lock is asked for.
if [ -n "$early" ]; then
    err=$(mktemp -p "$(oag_tmp_root)")
    began=$SECONDS
    echo "gate-run: checks that need no lock (just gate-early)" >&2
    # Nobody to slow down when the lock is free. Otherwise the holder is in another
    # terminal's cgroup, where only the cgroup's own weight counts.
    low=()
    if ! flock -n -o "$lock" true; then
        low=(nice -n 19 ionice -c 3)
        scope_idle=(systemd-run --user --scope -q -p CPUWeight=idle)
        if "${scope_idle[@]}" true 2>/dev/null; then low=("${scope_idle[@]}" "${low[@]}"); fi
    fi
    set -m
    "${low[@]}" just gate-early >"$err" 2>&1 </dev/null &
    early_pid=$!
    set +m
    wait "$early_pid"
    rc=$?
    early_pid=0
    export OAG_GATE_EARLY_S=$((SECONDS - began))
    if [ "$rc" -ne 0 ]; then
        cat "$err" >&2
        record 0 0 early "$rc" "$(cut -d' ' -f1 /proc/loadavg)" "$(failed_recipes "$err")"
        rm -f "$err"
        echo "gate-run: gate-early failed after ${OAG_GATE_EARLY_S}s, exit $rc; the lock was not asked for" >&2
        exit "$rc"
    fi
    rm -f "$err"
    echo "gate-run: gate-early passed in ${OAG_GATE_EARLY_S}s" >&2
fi

# A free lock is taken at once, with nothing prebuilt (flock exits 111 when it is busy).
flock -E 111 -n -o "$lock" "$self" --locked 0 0 0 "$@" &
waiter=$!
wait "$waiter"
rc=$?
if [ "$rc" -ne 111 ] || [ -e "$entered" ]; then exit "$rc"; fi

prep_started=$(date +%s)
if [ -n "$scope" ]; then
    mkdir -p "$(dirname "$prep_log")"
    echo "gate-run: the lock is busy; prebuilding (just gate-prep $scope, log $prep_log)" >&2
    tree_id >"$prep_red.tree"
    set -m
    chrt -i 0 ionice -c 3 nice -n 19 just gate-prep "$scope" >"$prep_log" 2>&1 </dev/null &
    prep_pid=$!
    set +m
fi
requested=$(date +%s)
flock -o "$lock" "$self" --locked "$requested" "$prep_pid" "$prep_started" "$@" &
waiter=$!
# A clippy failure in the prebuild ends the wait. A waiting `flock` has no child; once it
# has one the lock is taken and the locked half decides.
while kill -0 "$waiter" 2>/dev/null; do
    if prep_failed && [ -z "$(pgrep -P "$waiter")" ]; then
        # A recipe that starts from here on sees the cancel file and does not run.
        : >"$cancel"
        if [ -n "$(pgrep -P "$waiter")" ]; then
            rm -f "$cancel"
        else
            kill -TERM "$waiter" 2>/dev/null
            wait "$waiter" 2>/dev/null
            record "$(($(date +%s) - requested))" 0 clippy-red 101 "$(cut -d' ' -f1 /proc/loadavg)" lint
            echo "gate-run: the prebuild's clippy failed and the tree is unchanged, exit 101 (log $prep_log):" >&2
            grep -m40 -E -A8 '^(error|warning)' "$prep_log" >&2
            exit 101
        fi
    fi
    sleep 1
done
wait "$waiter"
exit $?
