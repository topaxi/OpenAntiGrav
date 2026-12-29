#!/usr/bin/env bash
# A gate run that outlives whoever asked for it (`docs/architecture/gate-wall-time.md`,
# "A gate outside the session that asked").
#
#   scripts/gate-queue.sh submit gate-affected     # in the worktree to be judged; returns at once
#   scripts/gate-queue.sh wait [LANE]              # until it is done; exits with its exit code
#   scripts/gate-queue.sh status [LANE]
#   scripts/gate-queue.sh cancel [LANE]
#
# LANE is the worktree's folder name and defaults to this one. The run is
# `scripts/gate-run.sh RECIPE...` in a systemd user unit of its own, so an agent whose turn
# ends, a closed terminal or a full tmux takes nothing with it. The lock, the order and the
# exit code are gate-run.sh's: this only starts it elsewhere and keeps what it said.
#
# One folder a lane under `$OAG_GATE_QUEUE` (default `~/.cache/oag/queue`): `log`, `asked`
# (when, recipe, commit) and, once it has ended however it ended, `result`: one line
# `EXIT COMMIT RECIPE WHEN`, with `moved` at the end when the tree is no longer the one that
# was submitted: that verdict belongs to no commit.
set -uo pipefail
queue="${OAG_GATE_QUEUE:-$HOME/.cache/oag/queue}"

usage() { sed -n '5,8s/^# *//p' "$0" >&2; exit 2; }
here() { git rev-parse --show-toplevel 2>/dev/null || { echo "gate-queue: not in a worktree" >&2; exit 2; }; }
lane_of() {
    local lane="${1:-$(basename "$(here)")}"
    case "$lane" in
        '' | *[!A-Za-z0-9._-]*) echo "gate-queue: not a lane name: $lane" >&2; exit 2 ;;
    esac
    echo "$lane"
}
unit_of() { echo "oag-gate-$1.service"; }
active() { case "$(systemctl --user show -P ActiveState "$(unit_of "$1")" 2>/dev/null)" in active | activating | deactivating | reloading) ;; *) return 1 ;; esac; }
# The commit, plus a mark of what differs from it.
tree() { echo "$(git rev-parse HEAD) $(git status --porcelain | sha256sum | cut -c1-12)"; }

submit() {
    [ $# -ge 1 ] || usage
    local root lane dir
    root=$(here) && lane=$(lane_of) || exit 2
    dir="$queue/$lane"
    if active "$lane"; then
        echo "gate-queue: $lane already has a run: $(cat "$dir/asked")" >&2
        exit 1
    fi
    mkdir -p "$dir"
    rm -f "$dir/result"
    # Emptied here: systemd opens the files again for ExecStopPost, and `truncate:` would
    # throw the finished log away.
    : >"$dir/log"
    cd "$root" || exit 2
    tree >"$dir/tree"
    echo "$(date -Is) $* $(git rev-parse --short HEAD)" >"$dir/asked"
    # What decides how a build runs comes along by name, never by value: a command line is
    # readable by everyone. The variables gate-run.sh keeps for its own two halves stay out.
    local env=() name
    for name in $(compgen -e); do
        case "$name" in
            OAG_GATE_ENTERED | OAG_GATE_CANCEL | OAG_GATE_PREP_RED | OAG_GATE_EARLY_S | OAG_GATE_RED) ;;
            PATH | KACHE_* | OAG_* | RUSTUP_TOOLCHAIN | RUSTFLAGS | CARGO_NET_OFFLINE | CARGO_BUILD_JOBS | CARGO_TARGET_DIR | CARGO_INCREMENTAL)
                env+=(-E "$name")
                ;;
        esac
    done
    local io class level
    io=$(ionice -p $$ 2>/dev/null)
    case "$io" in idle*) class=idle ;; realtime*) class=realtime ;; *) class=best-effort ;; esac
    level=${io##*prio }
    case "$level" in [0-7]) ;; *) level=4 ;; esac
    # `mixed`: a stop reaches gate-run.sh alone, which ends its own groups in order and
    # frees the lock last.
    systemd-run --user -q --collect --unit "$(unit_of "$lane")" --working-directory "$root" \
        "${env[@]}" --nice "$(nice)" \
        -p IOSchedulingClass="$class" -p IOSchedulingPriority="$level" \
        -p KillMode=mixed -p TimeoutStopSec=180 \
        -p StandardOutput="append:$dir/log" -p StandardError="append:$dir/log" \
        -p ExecStopPost="$root/scripts/gate-queue.sh --ended $lane $dir $*" \
        "$root/scripts/gate-run.sh" "$@" || exit 1
    echo "gate-queue: $lane runs $*; log $dir/log"
}

# systemd calls this once the unit's main process is gone, in the unit's working directory.
ended() {
    local dir=$2 code="${EXIT_STATUS:-1}" moved=
    shift 2
    case "$code" in *[!0-9]*) code=130 ;; esac
    [ "$(tree)" = "$(cat "$dir/tree")" ] || moved=" moved"
    echo "$code $(cut -d' ' -f1 "$dir/tree") $* $(date -Is)$moved" >"$dir/result.new"
    mv "$dir/result.new" "$dir/result"
}

wait_for() {
    local lane dir
    lane=$(lane_of "$@") || exit 2
    dir="$queue/$lane"
    [ -e "$dir/asked" ] || { echo "gate-queue: nothing was submitted for $lane" >&2; exit 2; }
    until [ -e "$dir/result" ]; do
        if ! active "$lane"; then
            sleep 1
            [ -e "$dir/result" ] || { echo "gate-queue: $lane's run is gone without a result; log $dir/log" >&2; exit 1; }
        fi
        sleep 1
    done
    cat "$dir/result"
    exit "$(cut -d' ' -f1 "$dir/result")"
}

status() {
    local lane dir
    for dir in "$queue"/${1:-*}/; do
        [ -e "$dir/asked" ] || continue
        lane=$(basename "$dir")
        if active "$lane"; then
            echo "$lane  running  $(cat "$dir/asked")  $(tail -n 1 "$dir/log" 2>/dev/null | tr -d '\r' | cut -c1-120)"
        else
            echo "$lane  $(cat "$dir/result" 2>/dev/null || echo 'gone without a result')"
        fi
    done
}

cancel() {
    local lane
    lane=$(lane_of "$@") || exit 2
    active "$lane" || { echo "gate-queue: $lane has no run" >&2; exit 1; }
    systemctl --user stop "$(unit_of "$lane")"
    cat "$queue/$lane/result"
}

case "${1:-}" in
    submit) shift; submit "$@" ;;
    wait) shift; wait_for "$@" ;;
    status) shift; status "$@" ;;
    cancel) shift; cancel "$@" ;;
    --ended) shift; ended "$@" ;;
    *) usage ;;
esac
