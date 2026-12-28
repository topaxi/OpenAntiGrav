#!/usr/bin/env bash
# `just check-gate-queue`: scripts/gate-queue.sh over a stand-in gate-run.sh in a repository
# of its own. A run ends with the stand-in's exit code and a result line; a second one for
# the same lane is refused while the first runs; it outlives the shell that asked; the
# caller's settings reach it; a cancel ends that run alone; a tree that changed under it is
# said to have moved. Skips where there is no systemd user session (CI).
set -uo pipefail
cd "$(dirname "$0")/.."
if ! systemd-run --user -q --wait --collect true 2>/dev/null; then
    echo "check-gate-queue: skipped, no systemd user session"
    exit 0
fi
. scripts/oag-tmp.sh
queue_script=${GATE_QUEUE_UNDER_TEST:-$PWD/scripts/gate-queue.sh}
tmp=$(mktemp -d -p "$(oag_tmp_root)")
lane="check-queue-$$"
other="$lane-other"
export OAG_GATE_QUEUE="$tmp/queue"
trap 'for name in "$lane" "$other"; do systemctl --user stop "oag-gate-$name.service" 2>/dev/null; done; rm -rf "$tmp"' EXIT
fail() { echo "check-gate-queue: $*" >&2; cat "$tmp"/queue/*/{asked,result,log} >&2 2>/dev/null; exit 1; }
for name in "$lane" "$other"; do
    mkdir -p "$tmp/$name/scripts"
    cp "$queue_script" "$tmp/$name/scripts/gate-queue.sh"
    # Runs until its lane's `go` file holds an exit code.
    cat >"$tmp/$name/scripts/gate-run.sh" <<'RUN'
#!/usr/bin/env bash
trap 'echo told to stop; exit 130' TERM
echo "recipe $* mark ${OAG_CHECK_MARK:-none} nice $(nice)"
until [ -s ../"$(basename "$PWD")".go ]; do sleep 0.1; done
exit "$(cat ../"$(basename "$PWD")".go)"
RUN
    chmod +x "$tmp/$name/scripts/gate-run.sh"
    git -C "$tmp/$name" init -q
    git -C "$tmp/$name" add .
    git -C "$tmp/$name" -c user.name=check -c user.email=check@localhost -c commit.gpgsign=false commit -q -m one
done
queue() { (cd "$tmp/$1" && shift && scripts/gate-queue.sh "$@"); }
log_has() {
    local n=0
    until grep -q -- "$2" "$tmp/queue/$1/log" 2>/dev/null; do
        [ "$n" -lt 300 ] || fail "$1's log never said: $2"
        sleep 0.1
        n=$((n + 1))
    done
}

queue "$lane" wait 2>/dev/null; [ $? -eq 2 ] || fail "waiting for nothing was not refused"

# Asked for by a shell that is gone at once.
OAG_CHECK_MARK=brought nice -n 3 bash -c "cd '$tmp/$lane' && scripts/gate-queue.sh submit gate-affected --flag" >/dev/null \
    || fail "submit failed"
want=$(($(nice) + 3)); [ "$want" -le 19 ] || want=19
log_has "$lane" "recipe gate-affected --flag mark brought nice $want"
queue "$lane" submit gate-affected 2>/dev/null && fail "a lane got a second run beside its first"
queue "$lane" status "$lane" | grep running >/dev/null || fail "a running lane is not shown as running"
echo 7 >"$tmp/$lane.go"
queue "$lane" wait >"$tmp/out"; [ $? -eq 7 ] || fail "wait lost the exit code: $(cat "$tmp/out")"
grep -q "^7 $(git -C "$tmp/$lane" rev-parse HEAD) gate-affected --flag [^ ]*\$" "$tmp/out" || fail "result line: $(cat "$tmp/out")"

# Two lanes; one is cancelled, the other goes on. The tree of the other changes meanwhile.
rm "$tmp/$lane.go"
queue "$lane" submit gate-affected >/dev/null && queue "$other" submit check >/dev/null || fail "submit failed"
log_has "$lane" recipe
log_has "$other" recipe
queue "$lane" cancel >/dev/null
queue "$lane" wait >/dev/null; [ $? -eq 130 ] || fail "a cancelled run did not end with 130"
log_has "$lane" "told to stop"
queue "$other" status "$other" | grep running >/dev/null || fail "a cancel took another lane's run with it"
echo changed >"$tmp/$other/new-file"
echo 0 >"$tmp/$other.go"
queue "$other" wait >"$tmp/out" || fail "the other lane did not end with 0"
grep -q ' moved$' "$tmp/out" || fail "a changed tree is not said to have moved: $(cat "$tmp/out")"
echo "check-gate-queue: ok"
