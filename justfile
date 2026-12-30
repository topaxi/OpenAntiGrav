# Every WAD-internal path on these discs is authored with backslashes
# (`Data\Ships\Feisar\ship.vex`). `just` interpolates a bare `{{ARGS}}` into the
# shell command line unquoted, and an unquoted backslash is an escape
# character to `sh` - it deletes the separators silently, with no error; the
# failure surfaces later as "no such entry", which reads like a wrong path
# rather than a mangled one. `positional-arguments` makes each recipe's own
# parameters available as real, already-quoted shell arguments (`$1`, `$2`,
# ... and `$@`), so a recipe body that references `"$@"` instead of `{{ARGS}}`
# gets the argument text back exactly as typed. This setting alone changes
# nothing - `{{ARGS}}` is still textually substituted unquoted wherever a
# recipe still uses it - so every recipe below that only ever took `*ARGS` had
# its body's trailing `{{ARGS}}` changed to `"$@"` to actually pick this up.
#
# A recipe with named parameters *before* `*ARGS` (the `launch-*`, `rpcs3-*`
# and `pcsx2-*` families, plus `scripted-sim`, `scripted-emu`, `frame-shot`
# and `capture-ghidra-state`) was deliberately left alone: `$1` there is the
# first *declared parameter*, not the first extra argument, so `"$@"` would
# re-include whatever that parameter already names via its own `{{...}}`
# interpolation. Fixing those needs a `#!/usr/bin/env sh` body plus `shift N`
# for the right `N`, which is a real edit with no WAD-path bug behind it -
# none of them take a WAD-internal path, only an image, a scenario file or an
# emulator flag - so it stays undone here.
set positional-arguments

default: check

# The feature lists `check-ballisticng`, `check-extensions` and `gate-prep` build with:
# one spelling, so a prebuild compiles what the gate compiles.
bng_features := "oag-game/ballisticng,oag-raceplay/ballisticng"
ext_features := "oag-game/extensions,oag-raceplay/extensions"

# Emulator binaries used by the launch-* recipes below. Override per-invocation with
# `just --set ppsspp_bin /path/to/PPSSPP launch-pulse-psp`, or export PPSSPP_BIN etc.
ppsspp_bin := env_var_or_default("PPSSPP_BIN", "PPSSPPSDL")
pcsx2_bin := env_var_or_default("PCSX2_BIN", "pcsx2")
rpcs3_bin := env_var_or_default("RPCS3_BIN", "rpcs3")
mangohud_bin := env_var_or_default("MANGOHUD_BIN", "mangohud")

# The PSP disc a scripted run reads its track and handling out of, and the ISO
# PPSSPP itself wants (it will not open a CHD). Override with OAG_IMAGE / OAG_ISO.
#
# Deliberately left on USA, unlike `just play`'s own default - ADR-0048 makes
# psp-pulse-eu the Ghidra *static-analysis* target of record, but every
# scripted trace/watch recipe below (`trace-compare`, `pads`) pairs this image
# with `scripts/psp-*.py`'s hardcoded memory addresses, which were all derived
# by breakpointing the *running* USA build. Flipping this without re-deriving
# every one of those addresses against a live EU session would have a scripted
# run read the wrong offsets silently, not fail loudly - worse than leaving the
# two policies decoupled and documented as such.
psp_image := env_var_or_default("OAG_IMAGE", "data/images/pulse-psp-usa.chd")
psp_iso := env_var_or_default("OAG_ISO", "data/cache/pulse-psp-usa.iso")

# The scenario `just scripted-sim` and `just scripted-emu` run when given none:
# the recorded whole lap of Talon's Junction. See docs/tools/oag-trace.md.
default_scenario := "verification/scenarios/talons-junction-time-trial-lap.inputs"

# fmt + lint + test + docs + architecture rules, the gate every commit must pass
#
# `[parallel]` so the script checks (about four seconds of Python in all) and
# `rustfmt` run while cargo is compiling rather than after it. `lint` and `test`
# still take cargo's own build-directory lock one after the other, in whichever
# order they get there, so nothing here changes what either asserts. Output of
# the recipes interleaves; a failure names its recipe.
[parallel]
check: fmt-check lint check-ballisticng check-extensions check-web check-consoles test check-sdk-docs check-docs check-deps check-unused-deps check-determinism check-size check-too-many-args check-material-encoding check-program-numbers check-comment-history check-title-branching check-title-reach check-render-rules check-wgpu-reach check-frame-thread-reads check-names check-captures check-hd-clock-grab check-pair-provenance check-test-data-script check-release-tag check-ghidra-names-scripts check-gate-run check-gpu-vram-cap check-disc-picks check-xvfb-own check-rpcs3-drive-env check-ppsspp-start check-android-stack-script check-handover check-link-data check-push-data check-pipefail-grep check-strings check-licences check-just-args check-status check-weapon-lineage check-test-groups check-temp-use check-schemas (check-guests "--strict")

# The guest SDK's rustdoc is the website's API reference (`just sdk-json`), so a broken
# or private intra-doc link in `oag-ext` or `oag-ext-abi` fails here. `oag-ext/test`
# is on so the `test` module's docs are covered too.
check-sdk-docs:
    RUSTDOCFLAGS="-D warnings" cargo doc -p oag-ext -p oag-ext-abi --features oag-ext/test --no-deps

# The rustdoc JSON of the two SDK crates, copied into OUT, for the website's `/mods/sdk/`
# pages (docs/tools/mods.md). JSON output is nightly-only; the date is the one
# `scripts/build-web.sh` pins and yields `format_version` 61, which the website checks.
sdk_nightly := "nightly-2026-10-08"
sdk-json OUT:
    cargo +{{sdk_nightly}} rustdoc -p oag-ext-abi --lib --target-dir target/sdk-json -- -Z unstable-options --output-format json
    cargo +{{sdk_nightly}} rustdoc -p oag-ext --lib --features test --target-dir target/sdk-json -- -Z unstable-options --output-format json
    mkdir -p "$1"
    cp target/sdk-json/doc/oag_ext.json target/sdk-json/doc/oag_ext_abi.json "$1"

# Documentation is a deliverable, so its links are checked like any other build output
check-docs:
    python3 scripts/check-doc-links.py
    python3 scripts/compare-page.py --check-statement
    python3 scripts/compare-page.py --selftest
    python3 scripts/tour_places.py selftest
    python3 scripts/compare_circuits.py selftest
    python3 scripts/check-compare-environment.py

# The licence list the game shows must match what it links (docs/tools/licences.md).
check-licences:
    scripts/gen-licences.py --check

# Rewrite assets/ui/licences.toml after a dependency or bundled asset changes.
gen-licences:
    scripts/gen-licences.py

# Every assets/ui/menu.toml row/title needs a string_id and real English text
# in assets/ui/strings/english.toml, unless it predates the rule (a ratchet,
# see scripts/check-strings.py's own module doc for the baseline it freezes).
check-strings:
    python3 scripts/check-strings.py --self-check
    python3 scripts/check-strings.py

# Fixture for check-just-args.py, never called directly: proves a `*ARGS`
# recipe that references `"$@"` hands its arguments back exactly as typed -
# backslashes, spaces and all - rather than mangled the way an unquoted
# `{{ARGS}}` interpolation is. See the `positional-arguments` comment at the
# top of this file. `_`-prefixed, so `just --list` does not offer it.
_just-args-echo *ARGS:
    printf '%s\n' "$@"

# Regression test for the backslash-eating bug the `positional-arguments`
# comment at the top of this file describes: every `*ARGS` recipe that was
# switched to `"$@"` must hand its arguments back unmangled. No disc data
# needed, so this runs in the plain gate.
check-just-args:
    python3 scripts/check-just-args.py

# Proves scripts/link-worktree-data.sh's own guarantees (never clobber a real
# file or directory, still reach an untracked entry beside a tracked one)
# against a throwaway temp directory - no worktree or real data/ needed, so
# this runs anywhere, including the main checkout.
check-link-data:
    bash scripts/link-worktree-data.sh --self-check

# Proves scripts/push-game-data.sh's rows on a fake data folder: every decrypted copy the
# engine opens is offered (images, plain DLC zips, extracted Vita, PS4 and PS3 installs), and
# nothing under data/encrypted/ is.
check-push-data:
    bash scripts/push-game-data.sh --self-check

# No early-exit grep at the end of a pipe under `pipefail`: the producer dies of SIGPIPE.
check-pipefail-grep:
    bash scripts/check-pipefail-grep.sh

# HANDOVER.md must stay under 256 KiB - the Read tool's own ceiling, not a style preference
check-handover:
    python3 scripts/check-handover-size.py

# One overview of known tech debt: ratchet baselines and `kind: debt` threads
debt:
    python3 -I scripts/debt.py

# The handover threads from their frontmatter: just threads [--status S] [--title T] [--category C] [--counts|--paths]
threads *args:
    python3 -I scripts/handover-threads.py {{args}}

# Delete data/scratch lane dirs untouched for 7 days (`--days N`, `--yes`); lists first
clean-scratch *args:
    python3 -I scripts/clean-scratch.py {{args}}

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

lint:
    cargo clippy --workspace --all-targets -- -D warnings
    # The headless server alone: `oag-net` with its default features takes
    # `oag-raceplay` without `view`, a configuration the workspace run above never
    # compiles (`oag-game` unifies `view` back on). Rule 6 of `just check-deps`
    # holds what it links; this holds that it builds.
    cargo clippy -p oag-net --lib --bins -- -D warnings
    # A console port's build: the race with its effects (`fx`) and no renderer, which the
    # workspace run never compiles either (`docs/architecture/workspace-layout.md`).
    cargo clippy -p oag-raceplay --no-default-features --features fx --lib --test fx_ground_truth -- -D warnings
    cargo clippy -p oag-raceplay --no-default-features --features camera --lib -- -D warnings
    # The features a port's menu turns on, alone: each names every crate its files use.
    cargo clippy -p oag-raceplay --no-default-features --features endrace-pages --lib -- -D warnings
    cargo clippy -p oag-raceplay --no-default-features --features ship-select --lib -- -D warnings
    cargo clippy -p oag-raceplay --no-default-features --features front --lib -- -D warnings

# The `ballisticng` feature (BallisticNG Workshop tracks as foreign circuits) is
# off by default and enabled by no build, so nothing above compiles it. This
# builds and lints the code behind it, and runs the tests that only exist with
# it on (the custom-track survey and its cache, the survey listings), so it does
# not rot. The disc-backed mapping ground truth (`oag-bng-import`'s `ground-truth`
# feature) is compiled and linted here and run by hand, never by `test-data`:
# `cargo nextest run -p oag-bng-import --features ground-truth --run-ignored only`.
check-ballisticng:
    cargo clippy -p oag-bng-import -p oag-game -p oag-raceplay --features {{bng_features}},oag-bng-import/ground-truth --all-targets -- -D warnings
    cargo nextest run -p oag-game -p oag-raceplay --features {{bng_features}} --tests --cargo-profile quick -E 'test(custom_tracks::) | test(survey::)'

# The `extensions` feature (simulation mods in WebAssembly through `oag-modhost` and
# wasmtime) is `oag-game`'s default, so `test` compiles it through feature unification;
# this keeps it covered package by package. It lints the code behind it and runs, with
# it on, the host's tests and every `oag-raceplay` unit
# test (the hash goldens among them, which a vanilla race must still meet with the
# feature on). The disc-backed Wall Penalty test runs by hand:
# `cargo nextest run -p oag-raceplay --features extensions --run-ignored only -E 'test(/wall_penalty_ground_truth::/)'`.
check-extensions:
    cargo clippy -p oag-modhost -p oag-raceplay -p oag-game --features {{ext_features}} --all-targets -- -D warnings
    cargo nextest run -p oag-modhost -p oag-raceplay --features oag-raceplay/extensions --lib --cargo-profile quick

# The browser module (`just web`'s `oag_web` example for wasm32-unknown-unknown)
# type-checked with `scripts/build-web.sh`'s own flags, and its page staged and
# checked to load nothing outside pkg/<hash>/, so a change that breaks
# the web build fails here and not on the next deploy. Needs the nightly that
# script names, with `rust-src` and the wasm32 target; its own target directory
# (`target/web-threads`). See docs/tools/web.md, "Verifying it".
check-web:
    ./scripts/build-web.sh --check

# The simulation crates and the readers type-checked for two 32-bit consoles rustc knows,
# so a 64-bit assumption, a `std` call a target lacks or a C dependency fails here. Skips,
# loudly, without the nightly and `rust-src`. See docs/architecture/console-targets.md.
check-consoles:
    ./scripts/check-consoles.sh

# Sends the last 3DS build (`ports/n3ds/build.sh`) to a 3DS on this network. First on the
# console: the Homebrew Launcher, then Y. Without an address the console is found by itself;
# `just send-3ds ADDRESS` where a router keeps broadcasts back. `3dslink` comes from the PATH
# or from DEVKITPRO's tools.
send-3ds address="" file="ports/n3ds/target/armv6k-nintendo-3ds/release/race.3dsx":
    #!/usr/bin/env bash
    set -euo pipefail
    export PATH="$PATH:${DEVKITPRO:-/opt/devkitpro}/tools/bin"
    command -v 3dslink >/dev/null || { echo "3dslink not found: set DEVKITPRO to a devkitPro folder" >&2; exit 1; }
    [ -f "$2" ] || { echo "no build at $2: run ports/n3ds/build.sh first" >&2; exit 1; }
    echo "build of $(date -r "$2" '+%Y-%m-%d %H:%M'), $(du -h --apparent-size "$2" | cut -f1)"
    exec 3dslink ${1:+-a "$1"} -r 10 "$2"

# `--tests` builds what has tests to run - libraries, binaries, integration tests.
#
# `--cargo-profile quick` builds the workspace at opt-level 0 (Cargo.toml's
# `[profile.quick]`): nothing here runs a ground-truth test, so the opt-level 2
# `just test-data` needs would only cost build time. Its artefacts land in
# `target/quick`, beside dev's `target/debug`.
test:
    cargo nextest run --workspace --tests --cargo-profile quick

# Behavioural / ground-truth tests that need data/images populated.
#
# `scripts/test-data.py` runs it. It skips every test binary that passed in
# full on an earlier run of this checkout and is byte-identical since, with
# unchanged inputs (`data/`, the repository files tests read, the environment
# variables they read) - see that script's doc comment for the fingerprint.
# Skipped binaries are listed by name before and after the run, and nextest
# counts their tests as skipped, never as passed. `just test-data --full`, or
# `OAG_TEST_DATA_FULL=1`, runs everything. The record is
# `target/test-data-pass.json`; deleting it is the same as `--full` once.
#
# `--no-fail-fast` because this run's job is to produce a *list*. Without it the
# sweep stops at the first failure - and the two `oag-formats` ones sort early
# enough to stop it at 138 of 3,300, which reads as a far worse tree than it is
# and hides the rest entirely. Six pre-existing reds sat documented as one
# because of exactly that; see HANDOVER.md's "Read this first".
#
# The run is teed to `target/test-data.log` and handed to `check-test-budget`,
# which is the only place the suite's own cost is measured - see that script for
# why a per-test ceiling catches what a total cannot. A run that skipped
# binaries is marked as partial in the log, and the suite ceiling is judged
# only on a run that skipped nothing.
#
# A red test wins the exit code over the budget, as "the suite is red" is the
# more urgent of the two things to say.
#
# `--tests` for the reason `test` gives: the examples are never run here either,
# and the selection is the same 8,323 tests with or without it (2026-10-13).
test-data *ARGS:
    python3 scripts/test-data.py "$@"

# The lead's full `test-data` as M slices (`-n M`, default 4), each under its own
# `flock -o` on the shared gate lock so a member's gate waits at most one slice.
# Never wrap it in `flock`: it takes the lock itself (same rule as `bench-render`).
# See `scripts/test-data.py`, "Slices", for what is recorded when.
lead-test-data *ARGS:
    bash scripts/lead-test-data.sh "$@"

# The record rule and the argument parsing of `test-data --partition`, on made-up
# listings. Offline, no build.
check-test-data-script:
    python3 scripts/test-data.py selftest

# The release workflow's tag check (`scripts/release-version.py`): which `v*` tags
# match the workspace version, and which are candidates. Offline, no build.
check-release-tag:
    python3 scripts/release-version.py selftest

# `apply-ghidra-names.py` and `audit-ghidra-names.py` against a stand-in ghidra-mcp 7
# bridge on a free localhost port: the request shape of each endpoint, a refused
# rename, a missing function, a data label, an address inside another function, and a
# program that is not open. Offline, no Ghidra, no build.
check-ghidra-names-scripts:
    python3 scripts/check-ghidra-names-scripts.py selftest

# `scripts/gate-run.sh` against a stand-in `just` and a private lock: the prebuild
# starts only when the lock is busy and is stopped when the lock comes first, and
# every run leaves a row in the times file; a red check ends a run beside its tests.
# Then `scripts/gate-queue.sh` over a stand-in gate. Offline, no build, under a minute.
check-gate-run:
    bash scripts/check-gate-run.sh
    bash scripts/check-gate-queue.sh

# The disc tests that match the branch best, about 3 minutes; `--run` runs them
test-data-picks *args:
    python3 scripts/disc_picks.py {{args}}

check-disc-picks:
    python3 scripts/disc_picks.py selftest

# The VRAM probe that sizes the `gpu-vram` group from the free graphics memory:
# unreadable cards keep the committed cap (`docs/architecture/gate-wall-time.md`,
# "The cap follows the free memory").
check-gpu-vram-cap:
    python3 scripts/gpu_vram_cap.py selftest

# `scripts/xvfb-own.sh` against a stand-in `Xvfb` and private socket, lock and
# scratch directories: `start` records its pid and refuses a taken display, `stop`
# signals only the recorded pid while it is still an `Xvfb` for that `:N`. Starts no
# real display. Offline, no build, about a second.
check-xvfb-own:
    bash scripts/check-xvfb-own.sh

# `scripts/rpcs3-drive.py` refuses the user's own RPCS3 cache and config, as a CLI
# and when imported, and touches nothing when it does. Starts no emulator or
# display. Offline, no build, about two seconds.
check-rpcs3-drive-env:
    bash scripts/check-rpcs3-drive-env.sh

# `scripts/ppsspp-start.sh` against stand-in `PPSSPPSDL` and `Xvfb`: `stop` signals
# only this lane's recorded processes, kills a PPSSPP that ignores TERM, and can run
# twice; `start` refuses a running lane. Offline, no build, about six seconds.
check-ppsspp-start:
    bash scripts/check-ppsspp-start.sh

# The prologue reader behind `scripts/check-android-stack.py` (the guard on the
# frames under Android's 2 MiB `android_main` thread, run by `build-apk.sh`), on
# aarch64 disassembly snippets. Offline, no NDK, no build.
check-android-stack-script:
    python3 scripts/check-android-stack.py --selftest

# A member lane's gate: every check in `check` in full, but only the tests the
# branch's change can reach. `scripts/affected.py` says what it selected and
# why: the packages that link a changed one, narrowed to the test modules that
# do; a docs-only or comments-only change selects nothing, and a workspace build
# input (the root `Cargo.toml`, the toolchain, `.cargo/`) selects everything.
# The rules, what each could miss and the measurements are in
# `docs/architecture/affected-gate.md`. The lead still runs the full `just` and
# `just test-data` once per merge batch - see
# `.claude/skills/oag-drive/member-rules.md`.
# `check-status` is left out: a member never commits `status.md`, so a stale table is
# the lead's to regenerate, and the full `just` checks it.
[parallel]
gate-affected: fmt-check lint check-ballisticng check-extensions check-web check-consoles test-affected check-sdk-docs check-docs check-deps check-unused-deps check-determinism check-size check-too-many-args check-material-encoding check-program-numbers check-comment-history check-title-branching check-title-reach check-render-rules check-wgpu-reach check-frame-thread-reads check-names check-captures check-hd-clock-grab check-pair-provenance check-test-data-script check-release-tag check-ghidra-names-scripts check-gate-run check-gpu-vram-cap check-disc-picks check-xvfb-own check-rpcs3-drive-env check-ppsspp-start check-android-stack-script check-handover check-link-data check-push-data check-pipefail-grep check-strings check-licences check-just-args check-weapon-lineage check-test-groups check-temp-use check-schemas (check-guests "--strict")

# The checks of `gate-affected` and `check` that compile nothing: `scripts/gate-run.sh`
# runs them before it queues for the gate lock and ends there if one fails. They run again
# under the lock, on the tree as it is then. `check-gate-run` holds this list to a subset
# of both gates.
[parallel]
gate-early: fmt-check check-docs check-deps check-unused-deps check-determinism check-size check-too-many-args check-material-encoding check-program-numbers check-comment-history check-title-branching check-title-reach check-render-rules check-wgpu-reach check-frame-thread-reads check-names check-captures check-hd-clock-grab check-pair-provenance check-test-data-script check-release-tag check-ghidra-names-scripts check-gate-run check-gpu-vram-cap check-disc-picks check-xvfb-own check-rpcs3-drive-env check-ppsspp-start check-android-stack-script check-handover check-link-data check-push-data check-pipefail-grep check-strings check-licences check-just-args check-weapon-lineage check-test-groups check-temp-use

# `just test`, narrowed to what `scripts/affected.py` selects. A selection is
# nextest arguments, one per line; `--no-tests=pass` because a narrowed
# selection may hold no test of the kind this run takes.
test-affected:
    #!/usr/bin/env bash
    set -euo pipefail
    selection=$(python3 scripts/affected.py)
    case "$selection" in
        none) echo "test-affected: nothing selected, nothing to run" ;;
        full) cargo nextest run --workspace --tests --cargo-profile quick ;;
        *)
            mapfile -t args <<<"$selection"
            cargo nextest run "${args[@]}" --tests --cargo-profile quick --no-tests=pass
            ;;
    esac

# `just test-data`, narrowed the same way. A full selection is `just test-data`
# itself, suite ceiling included. A partial one runs only the `#[ignore]`d tests
# (`gate-affected` already ran the rest) into `target/test-data-affected.log`,
# and the budget check holds every test to its own ceiling but not the suite's
# total, which only means something for a whole run.
test-data-affected:
    #!/usr/bin/env bash
    set -uo pipefail
    selection=$(python3 scripts/affected.py) || exit $?
    case "$selection" in
        none) echo "test-data-affected: nothing selected, nothing to run"; exit 0 ;;
        full) exec just test-data ;;
    esac
    mapfile -t args <<<"$selection"
    # Skips the binaries whose selected tests already passed unchanged.
    python3 scripts/test-data.py affected "${args[@]}"
    tests=$?
    budget=0
    python3 scripts/check-test-budget.py --partial target/test-data-affected.log || budget=$?
    [ "$tests" -ne 0 ] && exit "$tests"
    exit "$budget"

# Compiles what `gate-affected` and `test-data-affected` (scope `affected`) or `check` and
# `lead-test-data` (scope `full`) would compile, and runs no engine test (the mod guests'
# own tests run, as in the gate): `scripts/gate-run.sh`
# runs it while it waits for the gate lock, so the lock is held for the checks and the
# tests and not for the build. The same commands as the recipes they mirror (the
# feature lists are shared variables), so a prebuild that falls behind a recipe costs the
# lock a little compile and never a wrong answer. A clippy failure ends the gate run if
# the tree has not changed since (`gate-run.sh`); any other failure here is not the gate's:
# the gate rebuilds and reports it.
[parallel]
gate-prep scope="affected": (prep-cargo scope) check-web check-consoles (check-guests "--strict")

prep-cargo scope:
    #!/usr/bin/env bash
    set -uo pipefail
    # A clippy step that fails here fails the gate too: `OAG_GATE_PREP_RED` tells
    # `gate-run.sh`, which then ends without waiting for the lock.
    clippy() {
        cargo clippy "$@" -- -D warnings
        local rc=$?
        if [ "$rc" -eq 101 ]; then
            [ -n "${OAG_GATE_PREP_RED:-}" ] && : >"$OAG_GATE_PREP_RED"
            exit "$rc"
        fi
    }
    clippy --workspace --all-targets
    clippy -p oag-net --lib --bins
    clippy -p oag-bng-import -p oag-game -p oag-raceplay --features {{bng_features}},oag-bng-import/ground-truth --all-targets
    clippy -p oag-modhost -p oag-raceplay -p oag-game --features {{ext_features}} --all-targets
    cargo nextest run -p oag-game -p oag-raceplay --features {{bng_features}} --tests --cargo-profile quick --no-run
    cargo nextest run -p oag-modhost -p oag-raceplay --features oag-raceplay/extensions --lib --cargo-profile quick --no-run
    cargo nextest run --workspace --tests --cargo-profile quick --no-run
    if [ "{{scope}}" = full ]; then
        cargo nextest run --workspace --tests --run-ignored all --no-run
    else
        # `-p` builds unify features over the selected packages only, so they are units of
        # their own next to the workspace build above, in both profiles.
        selection=$(python3 scripts/affected.py) || exit 0
        case "$selection" in
            none) ;;
            full) cargo nextest run --workspace --tests --run-ignored only --no-run ;;
            *)
                mapfile -t args <<<"$selection"
                cargo nextest run "${args[@]}" --tests --cargo-profile quick --no-run --no-tests=pass
                cargo nextest run "${args[@]}" --tests --run-ignored only --no-run --no-tests=pass
                ;;
        esac
    fi

# The ratchet on how long `just test-data` takes, per test and in total.
#
# Not in the default `just` gate: that runs `test`, which skips every
# `#[ignore]`d test, so there would be nothing to measure.
check-test-budget log="target/test-data.log":
    python3 scripts/check-test-budget.py {{log}}

# Symlinks the main checkout's data/ subdirectories into this worktree.
# `data/` is gitignored, so it does not travel into a `git worktree add` and
# every disc-backed test skips here until this is run. No-op in the main
# checkout, and it never replaces a real file or directory - a directory
# that is only partly tracked (data/traces) is descended into
# rather than skipped whole, so its untracked entries still get linked.
link-data:
    bash scripts/link-worktree-data.sh

# Fetches the FidelityFX SDK shader sources the FSR ports are diffed against,
# into ~/.cache/oag-fsr and never into the repository. Nothing is vendored:
# ADR-0012 chose a WGSL port over linking the SDK, and the port's only defence
# against drifting from upstream is that it stays diffable against a pinned
# tag. See docs/rendering/fsr3.md for the pin and why it is v1.1.4.
fsr-reference:
    bash scripts/fetch-fsr-reference.sh

build:
    cargo build --workspace

# The build a shipped binary gets (`[profile.dist]`: fat LTO, one codegen unit),
# slow to build and into `target/dist/`. The local `--release` recipes stay on
# the quick profile. See docs/tools/packaging.md, "The dist profile".
build-dist *ARGS:
    cargo build --profile dist -p oag-game --no-default-features --features extensions {{ARGS}}

# A release `oag-game` tuned for a CPU tier, in its own target directory so the
# baseline build is untouched: `just build-cpu` for `x86-64-v3` (AVX2, FMA,
# BMI2 - any Intel since Haswell, any Zen), `just build-cpu znver2` for the
# Steam Deck's own core. The simulation hashes are unchanged under either -
# see docs/tools/packaging.md, "A CPU-tier build", for what was measured.
build-cpu cpu="x86-64-v3" *ARGS:
    CARGO_TARGET_DIR=target/cpu-{{cpu}} RUSTFLAGS="-C target-cpu={{cpu}}" cargo build --release -p oag-game --no-default-features --features extensions {{ARGS}}

docs:
    cargo doc --workspace --no-deps --document-private-items

# Workspace-internal crate dependency graph (normal deps only - dev-deps like
# oag-testdata's fan-out into nearly every crate are excluded) as SVG. Built
# straight from `cargo metadata` and `dot` (graphviz), no cargo-depgraph
# install needed. A PNG is a one-liner from the SVG if a raster is ever
# wanted: `dot -Tpng target/deps.dot -o deps.png` (this recipe keeps the
# intermediate .dot file next to the .svg for that).
crate-graph out="target/deps.svg":
    #!/usr/bin/env bash
    set -euo pipefail
    out={{out}}
    mkdir -p "$(dirname "$out")"
    dotfile="${out%.svg}.dot"
    {
        echo 'digraph oag {'
        echo '  rankdir=LR; node [shape=box, fontname="Helvetica", fontsize=11];'
        cargo metadata --format-version=1 --no-deps | jq -r '
          .packages as $pkgs
          | ($pkgs | map(.name)) as $names
          | .packages[] | .name as $from | .dependencies[]
          | select(.kind == null)
          | select(.name as $d | $names | index($d))
          | "  \"\($from)\" -> \"\(.name)\";"
        ' | sort -u
        echo '}'
    } > "$dotfile"
    dot -Tsvg "$dotfile" -o "$out"
    echo "wrote $out (and $dotfile)"

unpack *ARGS:
    cargo run -q -p oag-tools --bin oag-unpack -- "$@"

# Place an Omega package's pictures beside its unpacked folder (data/extracted/ps4/sce_sys/), so the launcher card needs no .pkg
omega-art *FOLDER:
    cargo run -q -p oag-tools --bin oag-unpack -- omega-art {{FOLDER}}

# Report platform + serial for every image present in data/images/
unpack-info:
    #!/usr/bin/env bash
    set -euo pipefail
    shopt -s nullglob
    for img in data/images/*.chd data/images/*.iso; do
        echo "=== $img ==="
        cargo run -q -p oag-tools --bin oag-unpack -- info "$img"
    done

# Full file listing for every image present in data/images/
unpack-list:
    #!/usr/bin/env bash
    set -euo pipefail
    shopt -s nullglob
    for img in data/images/*.chd data/images/*.iso; do
        echo "=== $img ==="
        cargo run -q -p oag-tools --bin oag-unpack -- list "$img"
    done

# Record SHA-256 of every source image (paste into docs/reverse-engineering/source-images.md)
hash-images:
    #!/usr/bin/env bash
    set -euo pipefail
    shopt -s nullglob
    for img in data/images/*; do
        [ -f "$img" ] || continue
        printf '%s  %s\n' "$(sha256sum "$img" | cut -d' ' -f1)" "$(basename "$img")"
    done

# Reads data/images/pulse-psp-usa.chd unless a source is given. The first run
# decodes the music into data/cache/, which is gitignored and always safe to
# delete. See docs/architecture/frontend-boot.md.

# Run the game: intro video, the Language Selection menu, then a race.
# With no argument at all, opens the player's launcher (a card per title, the
# same screen a packaged build shows; `just launch` is the list that names every
# image). Any flag or keyword boots an image directly: a flag alone (`just play
# --race`) boots the EU PSP disc (pulse-psp-eu.chd) - a British game, EU
# build. `psp-usa`/`pulse-psp-usa`/`usa` swaps in the USA disc (the
# reverse-engineering target of record - see source-images.md); `ps2`/
# `pulse-ps2` swaps in the PS2 disc (EU). `pure`/`pure-eu`/`pure-psp-eu`
# swaps in the Pure EU PSP disc, `pure-usa`/`pure-psp-usa` the Pure USA one -
# oag-game does not play Pure yet, so these fail fast with a named
# `WrongTitle` error rather than booting a race; they exist so that error
# path stays reachable by keyword, ready for whenever Pure becomes playable
# (roadmap M8).
#
# `2048`/`wipeout2048`/`vita` swaps in Wipeout 2048:
#
#     just play 2048
#
# **This one names a directory, not an image**: 2048 ships as a `.pkg` and what
# the recipe reads is the decrypted package extracted under
# `data/extracted/vita/PCSF00007`. The recipe says so if it is not there.
#
# **`--race` is no longer required** (2026-09-21). The boot walks 2048's own
# declared chain - `Boot Connect`, the Studio Liverpool card for its authored
# 4.0 s, `Boot Intro Movie`, the save check, `TitleScreen` - and lands on the
# `GameModeChoice` touch grid, drawn off the disc's own `<TouchButton>`s in the
# disc's own font; see docs/formats/2048-frontend.md. Two things to know:
# `intro.mp4` has no demuxer yet, so the movie screen is black and waits for a
# button (any of the six the XML authors - press X), and the grids answer the
# pad (left/right, X) and the mouse alike. `--race` still skips straight to a
# race. The circuit and the craft both draw - `.rcsmodel`'s normal, diffuse
# UV, material table and per-submesh binding are all read, and `PVRTII4BPP`
# (almost every 2048 texture's pixel format) decodes - see
# docs/formats/2048-status.md. Still missing: `.envsettings` (lighting/fog/
# bloom fall back to the stand-in rig) and `track.pvs` (every chunk draws).
#
# `hd`/`fury`/`hd-ps3-eu` swaps in Wipeout HD / Fury:
#
#     just play hd
#
# **Only the decrypted image works**, so the keyword names
# `hdfury-ps3-eu-dec.iso` and never the `.iso` beside it; this project does not
# decrypt (docs/overview/legal.md), and docs/formats/ps3-disc.md says what an
# encrypted image is. The recipe says so rather than letting the archive open
# fail with something obscure.
#
# **`--race` is no longer needed**, and this paragraph used to say the opposite
# twice over. The front end refused HD by name while `oag_hd::TITLE` set
# `front_end: None`; ADR-0025 replaced that with a boot chain that carries its
# provenance, and the boot now walks HD's own declared order, plays its logo
# reel and opens the menus - in HD's 1920x1080 grid, in its own `helv.fnt`.
# **The order is no longer only declared, either**: three cold boots on RPCS3
# (2026-09-05) walked all eight steps and the report now says `Measured`, not
# `Declared` - see docs/formats/hd-frontend.md. That capture watched the
# screen order, not the audio; which of HD's front-end music cuts the
# original actually plays is still unobserved.
#
# Six of the eight declared steps are dialogs this build cannot drive, so the
# chain it walks is the picker and `Studio Logo`; running out of it opens this
# build's own menu tree, and the report names the screen it ran out on. See
# docs/formats/hd-frontend.md.
#
# **`--race` still skips straight to one**, verified on this disc: Talon's Junction with
# Assegai, which is `oag_hd::race::DEFAULTS` and the same circuit as Pulse's
# `16_Track` in the same coordinates, so an HD run is directly comparable with
# an existing Pulse capture. The circuit and the ships both draw, textured -
# `.rcsmodel`'s geometry and `.gtf` (HD's own PS3 texture container) are both
# read - see docs/formats/hd-status.md.
#
# `omega`/`omega-collection`/`omega-ps4-eu` swaps in Wipeout: Omega
# Collection:
#
#     just play omega
#
# **Ships as a base `.pkg` plus a day-one patch**, two sibling directories the
# recipe reads together (`data/extracted/ps4/omega-eu` and `-patch`); the base
# alone runs as an older build, and with neither the recipe names the step.
# Its front end is HD's own `PI001` plugin carried forward - see
# docs/formats/omega-frontend.md - so the boot chain and menu layout are the
# same shape HD's are, walked with `Provenance::Declared` rather than
# `Measured`: no PS4 emulator exists in this project's toolchain to watch a
# real boot; `crates/omega/tests/omega_title_ground_truth.rs` names which of
# the nine archives serves each front-end file, as a tripwire rather than a
# log line.
#
# **`--screenshot` alone stops on `Language Selection`** - German is not
# offered (its plugin's own `Definition.xml` is one of the disc's own
# all-zero copies, `docs/formats/omega-frontend.md`'s census already found
# this for every title), so the picker is shown and the sequence waits for a
# choice the same way it would for a real player. `--menu-page main` draws
# this build's own reimplemented main menu instead - the disc's own `Main
# Menu` screen is never parsed for an HD-idiom front end at all, on HD's own
# terms (`crates/game/src/boot/includes.rs`'s module doc): only a title whose
# `FrontEnd::touch` is `Some` (2048) has its `LoadXML` includes followed.
# `--menu-page grid-select`/`cell-select` draw the campaign screens off
# Omega's own nineteen grids (`oag_omega::campaign::GRID_COUNT`, HD has
# sixteen) - twelve of nineteen parse this lane, the rest failing per-row
# the same tolerant way a bad HD grid already does.
#
# **A race starts**, on a whole extraction only (2026-09-29, `omega-race`):
# real spline, collision, hull and textured circuit geometry, see
# docs/formats/omega-status.md. `data/extracted/ps4` is the whole extraction
# since 2026-09-29; a short-read copy (the old one was deleted 2026-10-12)
# fails a race on `tech_de_ra\track.vex` having no `WO Track` node. To read a
# different pair of directories, set `OAG_OMEGA_SRC`:
#
#     OAG_OMEGA_SRC=<dir> \
#         just play omega --race --no-audio --screenshot out.png
#
# A debug build spends about three minutes decoding the circuit's ~460 textures.
# The node table is read (scenery is placed by its bind matrix); not read:
# the skeleton and clip, lightmaps, the sound banks.
#
# RACE REMIX itself - track from one title, craft from another, picked live
# ([ADR-0034](docs/architecture/adr/0034-a-race-may-open-two-titles-at-once.md)) -
# is not a `play` keyword: it needs no source of its own, only a normal boot
# with more than one title's disc on the search path. `just play` (any
# keyword) reaches it the same way a player would - START at the title
# screen, then down to REMIX. The backend alone, no menu, is
# `--race --craft-source <source>` on any keyword, e.g.
# `just play 2048 --race --craft-source data/images/pure-psp-eu.chd`.
#
# A bare flag (`--ticks 5`) still gets the EU default; anything
# else (a path or `image:entry` spec) is passed straight through unchanged,
# so `just play data/images/foo.chd --ticks 5` still works.
# Every mod guest is rebuilt first (`rebuild-guests`, about a second once
# cached), so a guest edited since its last build never runs stale.
play *ARGS: rebuild-guests
    #!/usr/bin/env bash
    set -euo pipefail
    # `--interpreter` is ours, not the game's: it builds with `wasm-interpreter` (the
    # simulation mods on wasmtime's Pulley interpreter instead of Cranelift).
    # `--dev` is ours too: the dev profile instead of release, so a rebuild after an
    # edit is quicker and the game runs slower (our crates are not optimised).
    interpreter=""
    profile="--release"
    args=()
    for arg in "$@"; do
        case "$arg" in
            --interpreter) interpreter=1 ;;
            --dev) profile="" ;;
            *) args+=("$arg") ;;
        esac
    done
    first="${args[0]:-}"
    case "$first" in
        "")
            args=(--launcher)
            ;;
        --*)
            args=("data/images/pulse-psp-eu.chd" "${args[@]}")
            ;;
        pulse|pulse-psp-eu|psp-eu|eu)
            args=("data/images/pulse-psp-eu.chd" "${args[@]:1}")
            ;;
        pulse-psp-usa|psp-usa|usa)
            args=("data/images/pulse-psp-usa.chd" "${args[@]:1}")
            ;;
        pulse-ps2|ps2)
            args=("data/images/pulse-ps2-eu.chd" "${args[@]:1}")
            ;;
        pure|pure-psp-eu|pure-eu)
            args=("data/images/pure-psp-eu.chd" "${args[@]:1}")
            ;;
        pure-psp-usa|pure-usa)
            args=("data/images/pure-psp-usa.chd" "${args[@]:1}")
            ;;
        2048|wipeout2048|vita)
            src="data/extracted/vita/PCSF00007"
            # 2048 ships as a `.pkg`, not a disc, so this recipe reads a
            # *directory* where every other keyword reads an image - the
            # decrypted package, extracted. Nothing under `data/` is shipped;
            # name the step that produces it rather than letting the archive
            # search fail with "no archive named PSP2/data.psarc".
            if [ ! -f "$src/base/PSP2/data.psarc" ]; then
                echo "$src/base/PSP2/data.psarc is missing." >&2
                if [ -f "data/encrypted/packages/2048-vita-eu.pkg" ] || [ -f "data/images/2048-vita-eu.pkg" ]; then
                    echo "The package is there but not extracted. Decrypt and" >&2
                    echo "unpack it into $src/base first - see" >&2
                    echo "docs/formats/2048-status.md and data/README.md." >&2
                else
                    echo "No 2048 package at all under data/images/; this recipe" >&2
                    echo "reads your own copy and none is shipped. See data/README.md." >&2
                fi
                exit 1
            fi
            args=("$src" "${args[@]:1}")
            ;;
        omega|omega-collection|omega-ps4-eu)
            src="${OAG_OMEGA_SRC:-data/extracted/ps4}"
            # Omega ships as a base `.pkg` plus a day-one patch, two sibling
            # directories under `$src` - `omega-eu` and `omega-eu-patch`. The
            # base alone opens too, as an older build
            # (docs/formats/omega-status.md, "The base package alone").
            if ! find "$src" -maxdepth 3 \( -path '*/uroot/data09.psarc' -o -path '*/uroot/data00.psarc' \) 2>/dev/null | grep . >/dev/null; then
                echo "$src has no */uroot/data00.psarc or */uroot/data09.psarc." >&2
                if [ -f "data/images/omega-ps4-eu.pkg" ] || [ -f "data/images/omega-ps4-eu-patch.pkg" ]; then
                    echo "The package(s) are there but not extracted. Decrypt and" >&2
                    echo "unpack both into $src/omega-eu and $src/omega-eu-patch -" >&2
                    echo "see docs/reverse-engineering/source-images.md and data/README.md." >&2
                else
                    echo "No Omega package at all under data/images/; this recipe" >&2
                    echo "reads your own copy and none is shipped. See data/README.md." >&2
                fi
                exit 1
            fi
            args=("$src" "${args[@]:1}")
            ;;
        hd|fury|hd-ps3-eu)
            img="data/images/hdfury-ps3-eu-dec.iso"
            # An encrypted PS3 image reads as noise, and sits right beside the
            # decrypted one under the same stem - so the likely mistake is having
            # only the wrong one. Say so rather than letting the archive open
            # fail on a bad header.
            if [ ! -f "$img" ]; then
                echo "$img is missing." >&2
                if [ -f "data/encrypted/images/hdfury-ps3-eu.iso" ] || [ -f "data/images/hdfury-ps3-eu.iso" ]; then
                    echo "The encrypted image is there, and OpenAntiGrav does not decrypt." >&2
                    echo "It needs a decrypted image or extracted game folder from your" >&2
                    echo "own disc. See docs/formats/ps3-disc.md." >&2
                else
                    echo "No HD image at all under data/images/; this recipe reads" >&2
                    echo "your own disc and none is shipped. See data/README.md." >&2
                fi
                exit 1
            fi
            args=("$img" "${args[@]:1}")
            ;;
    esac
    # Simulation mods run by default (`oag-game`'s default `extensions` feature,
    # wasmtime); `OAG_NO_EXTENSIONS=1` builds without it. `OAG_PLAY_FEATURES` adds more;
    # `--interpreter` adds `wasm-interpreter`, which turns `extensions` back on.
    features="${OAG_PLAY_FEATURES:-}"
    [ -z "$interpreter" ] || features="${features:+$features,}wasm-interpreter"
    no_default=""
    [ -z "${OAG_NO_EXTENSIONS:-}" ] || no_default="--no-default-features"
    ${OAG_PLAY_WRAPPER:-} cargo run $profile -p oag-game $no_default ${features:+--features "$features"} -- "${args[@]}"

# `just bench-render [title ...] [--tag NAME] [--repeat] [--profile debug] [--views 1,2h,2v] [--size WxH]`, titles from
# pulse pure hd 2048 omega (default all). Builds a release `oag-game` OUTSIDE the lock, then
# `scripts/bench-render.py` takes the gate lock ($HOME/.cache/oag/gate.lock, the one
# gate-affected and test-data-affected hold) for the runs only, so a bench runs on a quiet
# machine. `OAG_BENCH_NO_LOCK=1` skips it, for a human on an idle machine. Never run it from
# inside a gate or wrap a gate in it: the same lock held twice deadlocks.
# Results: data/bench/<tag>/<title>.json and .csv. docs/tools/render-bench.md.
#
# Whole-race rendering benchmark: one fixed race per title, every frame measured
bench-render *ARGS:
    cargo build --release -p oag-game
    python3 scripts/bench-render.py run "$@"

# Deltas between two bench-render results: two .json files, or two run directories
bench-compare A B:
    python3 scripts/bench-render.py compare "{{A}}" "{{B}}"

# Start with no image named: survey the search path and choose one on screen
#
# The other half of `play`, which names an image for you. This one names none,
# reads every `.chd` and `.iso` under `data/images/` - and beside the AppImage,
# and under `~/.local/share/oag/images` - and lists each with what it turned out
# to be. Up and down choose, Enter or X boots, Escape quits. The list is passed
# explicitly (`--launcher-list`): a player's chooser draws a card per title, the
# list is the one that names every image, which is what debugging wants.
#
# `--launcher` is passed explicitly rather than relying on the bare no-argument
# path, so this recipe shows the screen even for a developer who has `$OAG_IMAGE`
# set or a `[source] image` in their `settings.toml`.
#
# An image that will not open is listed and marked rather than hidden - the
# encrypted `hdfury-ps3-eu.iso` (in `data/encrypted/images/`, or beside its
# decrypted twin on a machine that has not moved it yet) is what that is for; see docs/formats/ps3-disc.md.
launch *ARGS:
    cargo run --release -p oag-game -- --launcher --launcher-list "$@"

# Same as `play`, but wrapped with MangoHud for an FPS/frametime overlay. Needs
# `mangohud` installed; override the binary with `MANGOHUD_BIN`.
play-mangohud *ARGS:
    OAG_PLAY_WRAPPER={{mangohud_bin}} just play "$@"

# Capture the boot sequence, the menu and the race it launches, without a display
#
# `--no-audio` on every leg: a machine with a real device otherwise paces the
# boot movie against wall-clock time (ADR-0019), and this headless run
# finishes in far less real time than the movie takes to play. The two
# `--until` legs below both hold or press a skip button, so they reach their
# target long before that would matter - but a machine slow enough to miss the
# skip's own timing window would silently start depending on it, so this pins
# every leg to the tick clock rather than to whatever audio happens to be
# attached. See `crates/game/src/capture.rs`'s `MAX_TICKS` doc comment.
play-screenshots out="target/tmp/play-screenshots":
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{out}}"
    cargo run -q --release -p oag-game -- --screenshot "{{out}}/oag-intro.png" --ticks 400 --no-audio
    cargo run -q --release -p oag-game -- --screenshot "{{out}}/oag-language.png" \
        --until "Language Selection" --hold start --no-audio
    # Launch Game hands off to a race, so this one is a ship on a track that was
    # reached through the menus. `--press` pulses cross on alternating ticks, which
    # is what picks the language and then leaves the throttle on half of them.
    cargo run -q --release -p oag-game -- --screenshot "{{out}}/oag-launch.png" \
        --until "Launch Game" --press start,cross --ticks 60 --no-audio

# One race frame per upscaler, plus a supersampled reference, for judging a
# resampler by looking rather than by counting. An aggregate statistic ranks a
# sharpener below a blur every time - see docs/rendering/README.md, "Measuring a
# renderer change" - so this recipe produces images and deliberately no numbers.
#
# `--presented` is what puts the render scale, the upscaler and the grade in the
# way; without it a capture never reaches the blit and every image would be
# identical. The scale is an argument because a magnifier can only be judged
# where it is magnifying.
#
# `fsr3` is temporal, which makes its image mean something different from the
# other two: `off` and `fsr1` resolve one frame, while `fsr3` has been
# accumulating since the race began and the `--ticks` count is therefore part of
# what it is showing. On an adapter with no compute shaders it degrades to
# `fsr1` and the two images are identical - that is the fallback working, not
# the capture failing. See docs/rendering/fsr3.md.
compare-upscalers image scale="50" out="target/tmp/compare-upscalers":
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{out}}"
    for upscaler in off fsr1 fsr3; do
        cargo run -q --release -p oag-game -- "{{image}}" --race \
            --screenshot "{{out}}/oag-upscale-{{scale}}-$upscaler.png" \
            --ticks 300 --hold cross --presented \
            --render-scale "{{scale}}" --reconstruction "$upscaler"
    done
    # The ceiling to judge both against: the same frame with four times the
    # samples, which is what neither of them can do better than.
    cargo run -q --release -p oag-game -- "{{image}}" --race \
        --screenshot "{{out}}/oag-upscale-reference.png" \
        --ticks 300 --hold cross --presented --render-scale 200

# The engine only: no game content is ever packaged, and the script refuses to
# build if any found its way in. The player's own disc image is looked for
# beside the AppImage at runtime. See docs/tools/packaging.md, which also
# records why AppImage rather than Flatpak.

# Package the game as one x86_64 AppImage, built against this machine's glibc
appimage *ARGS:
    ./scripts/build-appimage.sh "$@"

# The page in web/, the dist profile and wasm-opt -O; `--dev` for a quick debug
# build, `--serve` to serve it on 127.0.0.1:8000 after. See docs/tools/web.md.
# The browser build (wasm32 + WebGPU) into target/web/dist
web *ARGS:
    ./scripts/build-web.sh {{ARGS}}

# wasm32-wasip1 is the browser target's codegen with a runner. Needs the
# target and wasmtime. See docs/tools/web.md.
# The simulation crates' tests, determinism reference included, on wasm32 under wasmtime
test-wasm:
    CARGO_TARGET_WASM32_WASIP1_RUNNER=wasmtime cargo test --release --target wasm32-wasip1 -p oag-core -p oag-physics -p oag-gameplay -p oag-race -p oag-ai

# The Android APK (NativeActivity, arm64): target/apk/OpenAntiGrav-<v>-android-arm64.apk.
# Needs cargo-ndk, the aarch64-linux-android target and an SDK + NDK; see
# docs/tools/android.md.
apk *ARGS:
    ./scripts/build-apk.sh {{ARGS}}

# OpenAntiGrav.app zipped, from a dist build of oag-game (macOS only for a bundle
# that launches; the layout assembles anywhere). See docs/tools/macos.md.
mac-app *ARGS:
    cargo build --profile dist -p oag-game --no-default-features --features extensions
    ./scripts/build-mac-app.sh {{ARGS}}

# OpenAntiGrav.app inside an unsigned-for-the-store .ipa, for aarch64-apple-ios
# (macOS only: needs the iOS SDK; the layout assembles anywhere). See docs/tools/ios.md.
ios-app *ARGS:
    cargo build --profile dist --target aarch64-apple-ios -p oag-game --no-default-features
    cargo build -p oag-game
    ./scripts/build-ios-app.sh {{ARGS}}

# The same package built in Debian bookworm, which is what a Steam Deck needs: a
# native build links libm symbols an older glibc does not have and refuses to
# start there. Needs podman or docker; the image is built once from
# packaging/appimage/Containerfile. Slower, so `just appimage` stays the fast
# path for a local run. See docs/tools/packaging.md#glibc.

# Package the AppImage against an older glibc, so it also runs on a Steam Deck
appimage-portable *ARGS:
    ./scripts/build-appimage.sh --container "$@"

# The Steam Deck's AppImage: the portable container build, compiled for the
# Deck's own Zen 2 core (`-C target-cpu=znver2`), written as
# data/appimage/OpenAntiGrav-x86_64-steamdeck.AppImage. It refuses to start on a
# CPU without AVX2/FMA/BMI2, which is why `appimage-portable` stays the
# baseline. See docs/tools/packaging.md, "A CPU-tier build".
appimage-deck *ARGS:
    ./scripts/build-appimage.sh --container --target-cpu znver2 --out data/appimage/OpenAntiGrav-x86_64-steamdeck.AppImage "$@"

# Install a .desktop entry and icon for this checkout into ~/.local/share, so a
# Wayland taskbar has something to resolve the window's app_id against - see
# docs/tools/packaging.md and scripts/install-desktop-file.sh
install-desktop-file *ARGS:
    ./scripts/install-desktop-file.sh "$@"

# Build and put the game on a device: `just deploy android|deck [REV | FILE] [args]`.
# Android gets an app of its own, "OpenAntiGrav (dev)", beside the release and the nightly.
# No REV builds this checkout; a git rev builds in a temporary worktree (removed after, artifact kept in data/deploy-builds);
# an .apk / .AppImage is deployed as is. Android installs with `adb install -r -d`
# (a downgrade keeps the app's data); deck copies the portable AppImage over ssh
# (`user@host` as an argument; `--fast` for a quick thin-LTO + mold dev build, never a release).
# No game data - that is `just push-data`. See
# scripts/deploy.sh, docs/tools/android.md and docs/tools/packaging.md#steam-deck
deploy TARGET *ARGS:
    ./scripts/deploy.sh {{TARGET}} {{ARGS}}

# Start the app on an adb device (asks which when several are connected) and
# follow its log; --app release|nightly|dev, --no-logs, --stop (cold start), --serial S. See
# scripts/launch-android.sh
launch-android *ARGS:
    ./scripts/launch-android.sh "$@"

# Follow the app's log (`adb logcat -s oag`) on the picked adb device; --clear,
# --dump, `-- ARGS` for another filter. See scripts/logcat-android.sh
logcat-android *ARGS:
    ./scripts/logcat-android.sh "$@"

# Pick game data (disc images, DLC, unpacked 2048/Omega packages, Pure's DLC
# keys, the PPSSPP texture packs `just fetch-texture-packs` fetched, a PCSX2 pack or collection zip in texture-packs/) in an fzf multiselect, each row marked as already on the device or not,
# and copy it: `just push-data deck [user@host]` or `just push-data android`.
# Globs instead of the picker: `just push-data android 'images/pulse-psp-*'`.
# See scripts/push-game-data.sh
push-data *ARGS:
    ./scripts/push-game-data.sh "$@"

# Fetch the PPSSPP texture packs for Pulse and Pure into data/texture-packs/<name>/ at the
# commit scripts/texture-packs.pin names (shallow clone; never committed, both are unlicensed
# fan work). `--update` moves the pin to each repo's head; `--install-ppsspp ~/.config/ppsspp`
# also links them into a PPSSPP install's PSP/TEXTURES/<serial>/. `just push-data` carries them to a
# device. See docs/tools/texture-packs.md and scripts/fetch-texture-packs.sh
fetch-texture-packs *ARGS:
    ./scripts/fetch-texture-packs.sh "$@"

# Run the tick loop with no renderer, no window and no disc, and print its hash
headless-sim *ARGS:
    cargo run -q -p oag-raceplay --bin oag-headless-sim -- "$@"

# View assets straight from a disc image
view *ARGS:
    cargo run -q -p oag-view -- "$@"

# Read a WAD archive
wad *ARGS:
    cargo run -q -p oag-tools --bin oag-wad -- "$@"

# Writes a mod folder as a `.oagmod` (zip, zstd for text and data, stored for PNG and OGG): `just pack-mod mods/my-mod`.
# `just mods-check <path>` opens one and checks its manifest; `just mods-list` lists what the search path finds.
pack-mod FOLDER *ARGS:
    cargo run -q -p oag-tools --bin oag-mod -- pack {{FOLDER}} {{ARGS}}

mods-check PATH:
    cargo run -q -p oag-tools --bin oag-mod -- check {{PATH}}

mods-list *DIRS:
    cargo run -q -p oag-tools --bin oag-mod -- list {{DIRS}}

# Rebuild the WAD entry-name candidate list from a disc image
mine-names image:
    python3 scripts/mine-names.py {{image}}

# Inspect a PS3 disc image: map|extract. `extract` writes the plain files only;
# nothing is decrypted. See docs/formats/ps3-disc.md.
ps3iso *ARGS:
    python3 scripts/ps3iso.py "$@"

# Read a PS3 .psarc archive in place inside a decrypted disc image:
# info|list|cat|extract. See docs/formats/psarc.md.
psarc *ARGS:
    python3 scripts/psarc.py "$@"

# Classify one set of PSARC archives against another (new / replaced / identical,
# grouped by asset family): a patch or DLC pack against its base. Names, sizes and
# MD5s only. `just psarc-diff --other <patch.psarc>... --base <base.psarc>... --tsv out.tsv`
# See docs/formats/patches.md.
psarc-diff *ARGS:
    cargo run -q -p oag-tools --bin oag-psarc-diff -- {{ARGS}}

# Re-derive every number on docs/formats/hd-status.md from the discs themselves.
# The second argument is optional and only feeds the Pulse control column.
hd-survey hd="data/images/hdfury-ps3-eu-dec.iso" pulse="":
    python3 scripts/hd-survey.py {{hd}} {{pulse}}

# Extract a raw ISO from a CHD, which is what the emulators want
extract-iso image="data/images/pulse-psp-usa.chd" out="data/cache/pulse-psp-usa.iso":
    chdman extractdvd -i {{image}} -o {{out}} -f

# Extract every CHD in data/images/ to data/cache/, which is also what the
# ground-truth tests want.
#
# `oag_testdata::image` hands a test `data/cache/<stem>.iso` in place of
# `data/images/<stem>.chd` whenever the extract exists and is no older than the
# image - a CHD is compressed, so every read of one decompresses a hunk, and
# `Archives::open` measures 31 ms against the CHD against 0.05 ms against the
# extract. Entirely optional: with no extract the tests read the CHD and are
# only slower.
#
# It costs disk. Budget roughly 2x the CHD per disc, and note the PS2 image is
# 3.7 GB compressed. Delete anything under data/cache/ to reclaim it; nothing
# breaks.
extract-isos:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p data/cache
    for chd in data/images/*.chd; do
        out="data/cache/$(basename "${chd%.chd}").iso"
        if [ -f "$out" ] && [ "$out" -nt "$chd" ]; then
            echo "up to date: $out"
            continue
        fi
        echo "extracting $chd -> $out"
        chdman extractdvd -i "$chd" -o "$out" -f
    done

# Run an original disc image in its platform's emulator, for reference and
# behavioural ground-truth comparison. One recipe per (to be) supported title, see
# data/README.md for expected image names. Both PPSSPP and PCSX2 read .chd directly,
# no extract-iso needed. Override the emulator binary with PPSSPP_BIN / PCSX2_BIN /
# RPCS3_BIN, e.g. `PPSSPP_BIN=PPSSPP just launch-pulse-psp`.

# Wipeout Pulse (PSP) in PPSSPP
launch-pulse-psp image="data/images/pulse-psp-eu.chd" *ARGS:
    {{ppsspp_bin}} {{image}} {{ARGS}}

# Wipeout Pulse (PS2) in PCSX2
launch-pulse-ps2 image="data/images/pulse-ps2-eu.chd" *ARGS:
    {{pcsx2_bin}} -fullscreen {{image}} {{ARGS}}

# Wipeout Pure (PSP) in PPSSPP
launch-pure-psp image="data/images/pure-psp-eu.chd" *ARGS:
    {{ppsspp_bin}} {{image}} {{ARGS}}

# WipEout HD / Fury (PS3) in RPCS3. It has to be the DECRYPTED image - the
# encrypted twin beside it reads as noise and RPCS3 will not boot it; see
# docs/formats/ps3-disc.md.
launch-hdfury-ps3 image="data/images/hdfury-ps3-eu-dec.iso" *ARGS:
    {{rpcs3_bin}} {{image}} {{ARGS}}

# The same, with no window at all: `--headless` runs the null renderer, so the
# game ticks and nothing is drawn. This is the form a script drives, together
# with the GDB stub on 127.0.0.1:2345 that a stock config.yml already enables -
# see docs/reverse-engineering/rpcs3-debugger.md, whose trap list is the
# difference between a session that works and one that invents its results.
# `--input-config oag` is what makes a virtual pad reachable; without it RPCS3
# binds a keyboard that headless has no window to feed. `just rpcs3-preflight`
# says whether either half is missing. RPCS3 is single-instance: kill a previous
# run before starting this one.
launch-hdfury-ps3-headless image="data/images/hdfury-ps3-eu-dec.iso" *ARGS:
    {{rpcs3_bin}} --headless --no-gui --input-config oag {{image}} {{ARGS}}

# Can a script press a button on this machine? RPCS3 has no input API, so the
# only route is a uinput virtual pad, and two things have to be true for one to
# reach the game: `/dev/uinput` has to be openable (root-only until a udev rule
# says otherwise) and RPCS3 has to have an input profile naming the evdev
# handler (without one it binds a keyboard and swallows every press in silence).
# This checks both and prints the exact command for whichever is wrong - run it
# before blaming the emulator for ignoring input.
rpcs3-preflight:
    uv run --with evdev scripts/rpcs3_pad.py preflight

# Write the input profile `launch-hdfury-ps3-headless` selects. Three lines
# naming the evdev handler and the virtual pad; RPCS3 fills the rest from its
# own defaults.
rpcs3-input-config:
    uv run --with evdev scripts/rpcs3_pad.py install-config

# Create that virtual pad and hold it open, so another terminal can watch RPCS3
# pick it up. The pad must exist BEFORE the emulator starts; RPCS3 binds pads
# when it enumerates devices, and says so with `Evdev device 0 connected`.
rpcs3-pad seconds="30":
    uv run --with evdev scripts/rpcs3_pad.py pad {{seconds}}

# Start the virtual display everything below needs. It listens on TCP and is
# addressed as 127.0.0.1:77, because a sandboxed session may not be able to
# write /tmp/.X11-unix and then the unix socket never appears at all.
rpcs3-display:
    python3 scripts/rpcs3-drive.py display

# Stop that display - always run this when the whole session is done. Unlike
# pcsx2-stop this does not also stop RPCS3 itself: boot/race/shot/capture/
# browse/record already do that on the way out. Only tears down a display
# this tooling started; one that was already there is left alone.
rpcs3-stop:
    python3 scripts/rpcs3-drive.py stop

# Boot WipEout HD and hold it at the Main Menu, on that display, with no window
# on anyone's desktop. `--headless` cannot get here - it stalls inside
# cellGameDataCheck with the null renderer; see
# docs/reverse-engineering/rpcs3-debugger.md.
rpcs3-boot image="data/images/hdfury-ps3-eu-dec.iso" *ARGS:
    uv run --with evdev python3 scripts/rpcs3-drive.py --image {{image}} boot {{ARGS}}

# Watch the boot chain screen by screen and photograph each step - the capture
# that made `oag_hd::frontend::BOOT` a measurement rather than a declaration.
#
#     mv ~/.config/rpcs3/dev_hdd0/home/00000001/savedata/BCES00664-AUTO- /somewhere
#     just rpcs3-bootchain
#     mv /somewhere/BCES00664-AUTO- ~/.config/rpcs3/dev_hdd0/home/00000001/savedata/
#
# **The move is not optional.** With a save present HD skips `FirstPlay`, so the
# chain you watch is seven steps rather than eight and looks complete.
# See docs/formats/hd-frontend.md.
rpcs3-bootchain image="data/images/hdfury-ps3-eu-dec.iso" *ARGS:
    uv run --with evdev python3 scripts/rpcs3-drive.py --image {{image}} bootchain {{ARGS}}

# The whole thing: boot, walk the front end into a race (six taps of cross),
# hold thrust, and screenshot it. Run from the MAIN checkout - `data/` is
# gitignored and absent from a worktree.
rpcs3-race image="data/images/hdfury-ps3-eu-dec.iso" *ARGS:
    uv run --with evdev python3 scripts/rpcs3-drive.py --image {{image}} race --shots {{ARGS}}

# The same, capturing the driven part as video through RPCS3's own recorder.
# HD's HUD is in the frame - lap, position, lap time, shield and km/h - so a
# recording reads as a 30 Hz trace and not just a picture. The file lands in
# ~/.config/rpcs3/recordings/<TITLE_ID>/, a subdirectory per title.
rpcs3-record image="data/images/hdfury-ps3-eu-dec.iso" *ARGS:
    uv run --with evdev python3 scripts/rpcs3-drive.py --image {{image}} record {{ARGS}}

# Read HD's speed readout out of a recording and print it as CSV. Sparse on
# purpose: the HUD is alpha-blended, so an unreadable frame is a gap and never
# a guess. Check the coverage line it prints on stderr before leaning on the
# numbers - about 8 % on Talon's Junction, which is the brightest circuit there
# is. See docs/reverse-engineering/rpcs3-debugger.md.
rpcs3-speed video *ARGS:
    uv run --with numpy python3 scripts/rpcs3_hud.py read {{video}} {{ARGS}}

# Wipeout Pulse (PS2) with no window and no human: Xvfb, PCSX2's OpenGL
# renderer, PINE for memory and savestates, XTEST for buttons. Uses a data path
# of its own under ~/.cache/oag-pcsx2, so the user's ~/.config/PCSX2 is never
# touched. See docs/reverse-engineering/pcsx2-debugger.md, whose trap list is
# the one that costs runs - especially the two silent input gates.
pcsx2-boot image="data/images/pulse-ps2-eu.chd" *ARGS:
    uv run --with python-xlib python3 scripts/pcsx2-drive.py boot --image {{image}} {{ARGS}}

# What the harness thinks is up: the virtual display, the process, PINE, the game.
pcsx2-status:
    python3 scripts/pcsx2-drive.py status

# Tap abstract buttons at the running game: `just pcsx2-press cross start`.
pcsx2-press *BUTTONS:
    uv run --with python-xlib python3 scripts/pcsx2-drive.py press {{BUTTONS}}

# A frame the emulator is actually presenting, at GS resolution, into a file of
# your choosing. Not frame-exact - use `pcsx2-frame` for that.
pcsx2-shot path="target/tmp/pcsx2-frame.png":
    mkdir -p "$(dirname "{{path}}")"
    uv run --with python-xlib python3 scripts/pcsx2-drive.py shot {{path}}

# THE deterministic capture: load a savestate, step exactly `frames` emulated
# frames with `hold` held down, and grab the paused frame. Pass `--from-state
# <slot>` or it is not repeatable - two runs of
#   just pcsx2-frame target/tmp/a.png 30 cross --from-state 2
# produce byte-identical PNGs, without it they do not. Stepping is verified
# against a guest frame counter and costs about 0.35 s a frame, deliberately.
pcsx2-frame path="target/tmp/pcsx2-frame.png" frames="30" hold="cross" *ARGS:
    mkdir -p "$(dirname "{{path}}")"
    uv run --with python-xlib python3 scripts/pcsx2-drive.py frames {{frames}} --hold {{hold}} --shot {{path}} {{ARGS}}

# Save or load a PCSX2 savestate over PINE, by slot: `just pcsx2-state save 2`.
# The file lands in ~/.cache/oag-pcsx2/PCSX2/sstates/, never in the repository.
pcsx2-state action="save" slot="1":
    python3 scripts/pcsx2-drive.py state {{action}} {{slot}}

# Read EE memory at the Ghidra corpus's own addresses, no rebasing:
#   just pcsx2-read 0x002849e8 8
pcsx2-read addr count="1":
    python3 scripts/pcsx2_pine.py read {{addr}} {{count}}

# Stop the headless emulator AND its virtual display. Always run this when
# you are done; a stale process holds the PINE socket and the next launch
# looks broken, and an untorn-down Xvfb :78 just accumulates. Only stops the
# display if this tooling started it - one already there is left alone.
pcsx2-stop:
    python3 scripts/pcsx2-drive.py stop

# Run a committed scenario through OUR OWN physics and print a run report: where
# the ship is every N ticks, how fast, whether it is still on the track. Needs a
# disc image (for the track and the handling stats) and nothing else - no
# emulator, no capture, no GPU. This is the half that always works.
#
#   just scripted-sim                                    # the whole-lap scenario
#   just scripted-sim verification/scenarios/steer-left.inputs
#   just scripted-sim verification/scenarios/steer-left.inputs --every 20 --out target/tmp/ours.csv
#
# Add `--script-lead 2` if the run is going to be held next to a capture: every
# capture under data/traces/ was taken through `psp-trace.py --script-lead 2`,
# which never sends the script's first two ticks. See docs/tools/oag-trace.md.
[doc("Run a committed scenario through our own physics and print a run report")]
scripted-sim scenario=default_scenario *ARGS:
    cargo run -q -p oag-trace -- drive {{scenario}} --source {{psp_image}} {{ARGS}}

# Drive the same scenario into the ORIGINAL, running in PPSSPP, and capture a
# per-tick trace of what it did. Checks its preconditions first and explains them
# rather than failing deep inside a capture, then puts the craft back on the start
# line and sends the scenario with the measured three-frame input correction.
#
# Fully autonomous from a booted emulator: it walks the front end into a Time
# Trial itself, whatever screen the game is sitting on. All it needs from you is a
# PPSSPP with its websocket debugger enabled, and it prints how to start one if
# there is none. See docs/reverse-engineering/ppsspp-debugger.md.
#
#   just scripted-emu                                    # the whole-lap scenario
#   just scripted-emu verification/scenarios/steer-left.inputs data/traces/left.csv
[doc("Drive the same scenario into the original in PPSSPP and capture a trace")]
scripted-emu scenario=default_scenario out="data/traces/scripted-emu.csv" *ARGS:
    uv run --with websocket-client python scripts/psp-drive.py preflight \
        --image {{psp_image}} --iso {{psp_iso}} --emulator {{ppsspp_bin}}
    uv run --with websocket-client python scripts/psp-drive.py menu
    uv run --with websocket-client python scripts/psp-drive.py restart
    uv run --with websocket-client python scripts/psp-trace.py \
        --script {{scenario}} --script-lead 2 --out {{out}} {{ARGS}}
    @echo "captured {{out}}; compare it with:"
    @echo "    just trace-compare run {{out}} --source {{psp_image}} --script {{scenario}} --script-lead 2"

# Capture a per-tick trace out of the original running in PPSSPP. Needs a PPSSPP
# with its websocket debugger enabled and the game already in a race; see
# docs/reverse-engineering/ppsspp-debugger.md.
trace *ARGS:
    uv run --with websocket-client python scripts/psp-trace.py "$@"

# Put the original back on the start line, or send an input script at a
# free-running emulator in real time. `just drive restart`, `just drive drive
# --script F`; see docs/reverse-engineering/ppsspp-debugger.md.
[doc("Restart a race, or send a script at a free-running emulator in real time")]
drive *ARGS:
    uv run --with websocket-client python scripts/psp-drive.py "$@"

# Fly the original round a lap, steering off the track's own spline, and write
# down what it pressed. Needs `oag-trace track` output; see
# docs/tools/oag-trace.md#a-whole-lap-and-where-it-came-from.
[doc("Fly the original round a lap and record the input it took to do it")]
autopilot *ARGS:
    uv run --with websocket-client python scripts/psp-autopilot.py "$@"

# Compare our simulation against a captured trace: first divergent tick, and by
# how much. See docs/tools/oag-trace.md.
trace-compare *ARGS:
    cargo run -q -p oag-trace -- "$@"

# Where a track's speed/weapon pads are, with approach points for `just drive
# place`. See docs/tools/frame-compare.md.
#
#   just pads --before 50 > target/tmp/pads.csv
#   just drive place --pads-csv target/tmp/pads.csv --pad 3 --before 50 --speed 120
[doc("Dump a track's pad trigger volumes, with approach points for teleports")]
pads *ARGS:
    cargo run -q -p oag-trace -- pads --source {{psp_image}} "$@"

# One frame of ours, at PSP size, from a row of a capture: the ship pose always,
# the recorded camera too when the capture was taken with `--camera`. The other
# half of a comparison whose emulator half `psp-trace.py --shot-every` took.
# See docs/tools/frame-compare.md.
[doc("Render one frame from a captured pose at PSP size")]
frame-shot trace tick out="target/tmp/oag-frame.png" *ARGS:
    mkdir -p "$(dirname "{{out}}")"
    cargo run -q --release -p oag-game -- --race --screenshot {{out}} \
        --ticks 0 --size 480x272 --pose-from {{trace}} --pose-tick {{tick}} {{ARGS}}

# `compare` exits nonzero whenever the images differ, which here is always -
# hence the `|| true`; the diff image is the answer, not the exit code.
[doc("Side-by-side and difference image of an emulator shot and one of ours")]
frame-compare theirs ours out="target/tmp/frame-compare":
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{out}}"
    command -v magick >/dev/null || { echo "frame-compare needs ImageMagick"; exit 1; }
    magick "{{theirs}}" -resize '480x272!' "{{out}}/oag-theirs.png"
    magick montage "{{out}}/oag-theirs.png" "{{ours}}" -tile 2x1 -geometry +2+2 "{{out}}/oag-side.png"
    magick compare "{{out}}/oag-theirs.png" "{{ours}}" -compose src "{{out}}/oag-diff.png" || true
    echo "side-by-side: {{out}}/oag-side.png"
    echo "difference:   {{out}}/oag-diff.png"

# One static page of original-vs-ours pairs: split slider, onion skin, side by side, difference.
# Output and images stay under data/compare/ (gitignored). `--serve` serves it on the LAN.
# See docs/tools/compare-page.md.
#
#   just compare-page                                  # every manifest in data/reference/compare-page/
#   just compare-page data/reference/mine.toml --serve
[doc("Build the original-vs-ours comparison page from a manifest (--serve for the LAN)")]
compare-page *ARGS:
    python3 scripts/compare-page.py {{ARGS}}

# Re-make every recorded pair in place from the emulator's savestate, so ours takes its pose from the original (docs/tools/compare-page.md).
#   just compare-rerender [--only moa] [data/reference/compare-page]
[doc("Re-make every comparison pair in place from the savestate (ours posed from the original's RAM)")]
compare-rerender *ARGS:
    python3 scripts/compare-rerender.py {{ARGS}}

# Re-render only ours for every pair from its recorded flags, originals untouched, no emulator; then the manifests and page (docs/tools/compare-page.md).
#   just compare-rerender-ours [--only moa] [--no-build] [--no-page] [data/reference/compare-page]
[doc("Re-render only our side of every comparison pair (no emulator), then rebuild the page")]
compare-rerender-ours *ARGS:
    python3 scripts/compare-rerender-ours.py {{ARGS}}

# Boot each platform's emulator, restore every pair's state, re-make the pair, print one before/after table (docs/tools/compare-page.md).
#   just compare-rerender-all --out target/tmp/<lane>/compare-page [--platform psp] [--resume] [--dry-run]
[doc("Re-make every comparison pair on its own emulator and print the before/after table")]
compare-rerender-all *ARGS:
    python3 scripts/compare-rerender-all.py {{ARGS}}

# Rebuild the seed manifest from the reference sheets under data/reference/.
[doc("Split the HD lanes' reference sheets into the compare-page seed manifest")]
compare-seed:
    python3 scripts/compare-seed.py

# Sync data/saves/ with another workstation over ssh, both ways: the newer copy of a file wins and
# nothing is deleted. The other checkout sits at the same path under its own $HOME as this one
# (OAG_REMOTE_REPO overrides it). Save states are memory dumps, so they travel only between your
# own machines, never through a repository (ADR-0085). Pass -n for a dry run.
[doc("Sync data/saves/ with another workstation over ssh, both ways, newer file wins")]
sync-saves host *flags:
    #!/usr/bin/env bash
    set -euo pipefail
    remote="${OAG_REMOTE_REPO:-${PWD#"$HOME"/}}/data/saves/"
    rsync -a --update --info=stats1 {{flags}} data/saves/ "{{host}}:$remote"
    rsync -a --update --info=stats1 {{flags}} "{{host}}:$remote" data/saves/

# Rebuild data/compare/ strictly from the curated manifest directory (default data/reference/curated,
# never the seed set), then upload it to the separate compare Pages project with wrangler. Refuses
# unless the screenshot-policy ADR's status reads Accepted; never run in CI.
[doc("Publish the curated comparison page (data/reference/curated unless a directory is given)")]
publish-compare *manifests:
    python3 scripts/compare-page.py {{manifests}} --publish

# Pull the private comparison repo (data/reference), re-render our side of every pair at this tree,
# commit and push that re-render there so every host shares it, then publish the curated page.
# Refuses if data/reference has uncommitted changes, so another run's re-render is never mixed in.
[doc("Pull data/reference, re-render ours, commit and push it there, then publish the curated page")]
compare-publish:
    #!/usr/bin/env bash
    set -euo pipefail
    ref=data/reference
    if [ -n "$(git -C "$ref" status --porcelain)" ]; then
        echo "compare-publish: $ref has uncommitted changes; commit or discard them first" >&2
        git -C "$ref" status --short | head -20 >&2
        exit 1
    fi
    git -C "$ref" pull --ff-only
    python3 scripts/compare-rerender-ours.py
    tree="$(git rev-parse --short HEAD)"
    if [ -n "$(git -C "$ref" status --porcelain)" ]; then
        git -C "$ref" add -A compare-page
        git -C "$ref" commit -q -m "Comparison pairs: ours re-rendered at $tree"
        git -C "$ref" push -q
        echo "compare-publish: $ref committed and pushed ($(git -C "$ref" rev-parse --short HEAD))"
    fi
    python3 scripts/compare-page.py --publish

# Build the Allegrex processor module against the installed Ghidra.
# Stock Ghidra mis-decodes PSP vector code; see docs/psp/allegrex-vfpu.md.
build-allegrex *ARGS:
    ./scripts/build-ghidra-allegrex.sh "$@"

# Build a patched RPCS3 with working GDB write watchpoints (Z2/z2) - stock
# RPCS3 never implemented them, confirmed against upstream master; see
# docs/reverse-engineering/rpcs3-debugger.md ("A patched build exists").
# Clones into data/tools/rpcs3-watchpoints (gitignored, several GiB).
build-rpcs3-watchpoints *ARGS:
    ./scripts/build-rpcs3-watchpoints.sh "$@"

# Build the Emotion Engine (PS2) processor module against the installed
# Ghidra. Stock Ghidra mis-decodes R5900 code as MIPS Release 6; see
# docs/reverse-engineering/toolchain.md. Needs build-allegrex to have run at
# least once - this borrows its Gradle wrapper.
build-emotionengine *ARGS:
    ./scripts/build-ghidra-emotionengine.sh "$@"

# Build the Ps3GhidraScripts extension against the installed Ghidra, with this
# project's PS3 compiler-spec fix (scripts/ghidra-ps3-language/) added as a
# second language. See docs/reverse-engineering/toolchain.md#ps3.
build-ps3-scripts *ARGS:
    ./scripts/build-ghidra-ps3-scripts.sh "$@"

# Build the ELF/PRX loader for Vita binaries against the installed Ghidra.
# Needs build-allegrex to have run at least once - this borrows its Gradle
# wrapper too, same as build-emotionengine. Installation into Ghidra is
# manual; this only builds the zip.
build-vita-loader-redux *ARGS:
    ./scripts/build-vita-loader-redux.sh "$@"

# Build GhidraOrbis, the loader/analyzer extension for PS4 binaries, against
# the installed Ghidra. Stock Ghidra already decodes the CPU; this adds the
# SELF wrapper and Orbis-specific ELF program header/dynamic tag types. Needs
# build-allegrex to have run at least once - this borrows its Gradle wrapper
# too, same as build-vita-loader-redux and build-emotionengine. Installation
# into Ghidra is manual; this only builds the zip. See
# docs/reverse-engineering/toolchain.md#ps4.
build-ghidra-orbis *ARGS:
    ./scripts/build-ghidra-orbis.sh "$@"

# Add r2 to the unaffected list of Ghidra's PowerPC 64/32-addr compiler spec,
# which PS3 PPU code needs to decompile correctly - r2 is the TOC pointer and a
# call does not clobber it. Edits the Ghidra install, so it needs sudo and does
# not survive a Ghidra upgrade; `--check` reports whether it is still applied.
# Run `scripts/patch-ghidra-ppc-cspec.sh --help` for the rest. `just
# build-ps3-scripts` plus `scripts/import-ps3-eboot.sh --ps3-cspec` is an
# alternative that does not touch the Ghidra install at all.
patch-ppc-cspec *ARGS:
    ./scripts/patch-ghidra-ppc-cspec.sh "$@"

# Resolve the PSP import stubs from the binary's own NID tables.
#
# `boot`/`out` both default to the USA binary's own path/output, unchanged -
# `data/extracted/psp` is not region-tagged and everything downstream
# (`apply-ghidra-names.py`) still pairs the default `out` with `psp-pulse-usa`
# specifically. Point both at an EU BOOT.BIN and `data/ghidra/psp-imports-eu.tsv`
# once one is extracted, to build the EU counterpart ADR-0048 leaves open:
#
#     just resolve-imports boot=data/extracted/psp-eu/PSP_GAME/SYSDIR/BOOT.BIN \
#         out=data/ghidra/psp-imports-eu.tsv
resolve-imports boot="data/extracted/psp/PSP_GAME/SYSDIR/BOOT.BIN" out="data/ghidra/psp-imports.tsv":
    python3 scripts/resolve-psp-imports.py {{boot}} --modules -o {{out}}

# Apply every documented symbol name to each binary's own program in the Ghidra the bridge serves (`--url` for another port, `--dry-run` sends nothing)
apply-names *ARGS: resolve-imports
    python3 scripts/apply-ghidra-names.py "$@"

# Report names in each binary's Ghidra program that names.tsv does not sanction (read-only; `--prune` writes)
audit-names *ARGS:
    python3 scripts/audit-ghidra-names.py "$@"

# Export a PSP binary's names.tsv as a PPSSPP .sym symbol map - no Ghidra, no
# PPSSPP needed. Load the result in PPSSPP's Debug menu -> Load symbol map.
# See docs/reverse-engineering/ppsspp-symbol-bridge.md.
export-sym binary:
    python3 scripts/export-ppsspp-sym.py {{binary}}

# Harvest the names PPSSPP's own analysis already knows for a booted PSP
# binary, over its websocket debugger - no GUI, works right after boot. Never
# feeds names.tsv; see docs/reverse-engineering/ppsspp-symbol-bridge.md.
harvest-ppsspp-symbols binary port="47800":
    uv run --with websocket-client scripts/harvest-ppsspp-symbols.py {{binary}} --port {{port}}

# Assert no game content (or a reproduction this project itself writes) is tracked
audit-leakage:
    python3 scripts/check-leakage.py

# Assert the architecture dependency rules from CLAUDE.md still hold
check-deps:
    python3 scripts/check-dependency-rules.py

# Assert no workspace crate declares a dependency its code never uses, or a
# normal dependency only its tests and examples use (`cargo shear` exits 1)
check-unused-deps:
    cargo shear

# Assert no platform transcendental reaches simulation code - determinism.md's
# rule, which was enforced by review alone until an `acos` sat in `oag-ai` for
# months without anything failing
check-determinism:
    python3 scripts/check-transcendentals.py

# Size and alignment of every struct/enum a workspace crate lays out, largest
# first, into data/type-sizes.tsv. Needs nightly (`-Zprint-type-sizes`); only
# instantiated types appear. `just type-sizes oag-gameplay` for one crate
type-sizes *CRATES:
    python3 scripts/type-sizes.py {{CRATES}}

# A ratchet on file length: nothing new over 1,500 lines, and nothing already
# over it grows. race.rs reached 11,294 lines before anything measured it
check-size:
    python3 scripts/check-file-size.py

# A ratchet on `clippy::too_many_arguments` exemptions: per-file counts may only shrink, so a seven-plus-parameter function takes a parameter struct, not another `#[allow]`
check-too-many-args:
    python3 scripts/check-too-many-args.py

# `oag-mesh` holds no glow-table row (its `Model` carries `Material`s), no `PROGRAM_` constant is named outside `oag-mesh-render`'s `mesh_render::encode`, and no loader (`oag-mesh`, `oag-game`'s previews) writes a slot word's lighting or role bits or a vertex glow: `Model::looks` says what a draw looks like and `encode/slot_word.rs` lowers it (ADR-0123 step 2, ADR-0127, ADR-0128)
check-material-encoding:
    python3 -I scripts/check-material-encoding.py

# The mesh shaders ask for a program by name (`MODE_`, `shaders/modes.wesl`), and each name has the
# number `mesh_render::encode::programs` gives it: a renumbering cannot leave a shader behind.
check-program-numbers:
    python3 -I scripts/check-program-numbers.py --self-check
    python3 -I scripts/check-program-numbers.py

# A ratchet on history in code comments: a date, "maintainer" or a drive lane
# name in a `.rs`/`.wgsl`/`.wesl` comment (CLAUDE.md, "Code comments"). A crate
# may lose counted lines, never gain them; `--table` prints the counts
check-comment-history:
    python3 -I scripts/check-comment-history.py

# A ratchet on title-identity comparisons (`title.name == oag_hd::TITLE.name`)
# in generic crates: per-title behaviour is `Title` data, ADR-0058. A file may
# drop, never rise, and a new file may have none
check-title-branching:
    python3 scripts/check-title-branching.py

# A ratchet on generic crates naming a title package by path (`oag_hd::hud::ART`):
# they end up depending on `oag-title` only, ADR-0058. A file may drop, never
# rise, and a new file may have none
check-title-reach:
    python3 scripts/check-title-reach.py

# A ratchet on race rules asked in drawing code and in the console ports: a mode
# variant or a title's race rules where the answer should have been passed in
# (`docs/architecture/renderer-decides-nothing.md`). A file may drop, never grow.
check-render-rules:
    python3 -I scripts/check-render-rules.py --selftest
    python3 -I scripts/check-render-rules.py

# A ratchet on wgpu coupling, ahead of an engine-owned render interface: only the
# crates with a row may depend on wgpu, and a crate's wgpu references may not
# grow. `--table` prints the counts
check-wgpu-reach:
    python3 -I scripts/check-wgpu-reach.py --selftest
    python3 -I scripts/check-wgpu-reach.py

# Disc and file reads outside a worker closure are frozen per file and may only
# shrink (docs/architecture/frame-thread-reads.md).
check-frame-thread-reads:
    python3 -I scripts/check-frame-thread-reads.py --selftest
    python3 -I scripts/check-frame-thread-reads.py

# The names.tsv checks `just apply-names` already makes, minus the Ghidra bridge
# it needs to make them. CI has no Ghidra, so without this nothing reads the file
check-names:
    python3 scripts/check-ghidra-names.py

# docs/overview/status.md's RE-coverage table is generated from names.tsv and
# the evidence pages; a row that lands without regenerating it fails here
check-status:
    python3 scripts/gen-re-coverage.py --check

# docs/gameplay/weapon-lineage.md's "Checked axes" table agrees with the title
# crates' weapon data: every `Weapons` and `WeaponModels` field has a row, every
# value matches the source, and the provenance matches where the code carries an
# `Origin`. Text parsing, about 20 ms. What it does not check is on the page.
check-weapon-lineage:
    python3 -I scripts/check-weapon-lineage.py

# `.config/nextest.toml`'s `gpu-vram` group lists exactly the test modules that
# spawn the game or capture a frame through the default adapter, so a new one
# cannot bring the NVIDIA out-of-memory failures back on a loaded run. Text
# scan, no build, no GPU.
check-test-groups:
    python3 -I scripts/check-test-groups.py

# No test, script or recipe writes under the OS temp directory (a `tmpfs` with a
# per-user quota on Linux): `oag_testdata::scratch`, `scripts/oag_tmp.py` and
# `scripts/oag-tmp.sh` are where they write. Text scan, no build.
check-temp-use:
    python3 -I scripts/check-temp-use.py --selftest
    python3 -I scripts/check-temp-use.py

# Every mod guest crate under assets/mods passes its own tests, and each committed
# `ext/*.wasm` is what its guest builds: the main workspace compiles neither, a guest being a
# workspace of its own. Needs `rustup target add wasm32-unknown-unknown`. After an SDK, ABI or
# toolchain change, regenerate every module with `just rebuild-guests` and commit
# `assets/mods/*/*/ext/` in each submodule. Bare, a stale module is only reported; the gate and
# CI run `--strict`, which fails a stale module and a missing wasm target.
check-guests *ARGS:
    python3 -I scripts/check-mod-guests.py "$@"

# `git status` in `assets/mods/examples` and `assets/mods/official` shows which modules changed.
# Rebuild every mod guest's committed module (the one command after an SDK or toolchain change)
rebuild-guests:
    #!/usr/bin/env bash
    set -euo pipefail
    unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
    export CARGO_INCREMENTAL=0
    for build in assets/mods/*/*/guest/build.sh; do
        echo "== $build"
        bash "$build"
    done

# Every shipped TOML validates against the TOML Schema it names (schemas/v1/), the
# schema and its loader give the same verdict on each example, and the schemas
# stage to the path the Pages site serves them at. docs/formats/toml-schema.md
check-schemas:
    scripts/check-schemas.sh

# Every WGSL module the web build emits, created by a real browser's compiler
# (Chromium on a CPU adapter, no GPU needed). naga passes shaders Chrome's Tint
# rejects, and a rejected module draws nothing in the browser. Skips loudly,
# naming what it looked for, when no Chromium or Chrome is installed; CI sets
# OAG_REQUIRE_WEB_SHADERS=1 so a skip there fails. `--browser all` adds
# Firefox, which needs a GPU. Run in CI only, not in the local `just` gate\n# (maintainer, 2026-10-15). See docs/tools/web.md, "Shaders".
check-web-shaders *ARGS:
    python3 scripts/check-web-shaders.py "$@"

# Rebuild the Blender add-on's committed fixtures with a headless Blender and fail on a
# diff (`--update` rewrites them). Needs Blender 4.2+, so it is not in the gate.
# docs/tools/blender.md
blender-fixtures *ARGS:
    scripts/blender-fixtures.sh "$@"

# Write the textures a track file borrows from a disc (or every texture of one circuit
# entry, e.g. 'Data\Environments\03_Track\track.vex') as PNG files under OUT, for the
# Blender add-on's "Host texture folder". Disc content: keep OUT under data/, never
# commit it. docs/tools/blender.md, "Host textures"
export-host-textures IMAGE WHAT OUT:
    cargo run -p oag-raceplay --example export_host_textures -- "{{IMAGE}}" "{{WHAT}}" "{{OUT}}"

# The nearest pictures of the disc OTHER for the ones the track file TRACK borrows and OTHER does
# not have, as `also` lists and a sheet under OUT. IMAGE is the disc the track was made with.
# Content from your own discs: write it under `data/`, never commit it.
# docs/tools/blender.md, "Another platform's disc"
suggest-host-textures TRACK IMAGE OTHER OUT:
    cargo run --release -p oag-raceplay --example suggest_host_textures -- "{{TRACK}}" "{{IMAGE}}" "{{OTHER}}" "{{OUT}}"

# Regenerate that table after a names.tsv or evidence-page change
gen-status:
    python3 scripts/gen-re-coverage.py

# A drive lead's merge: --no-ff with MESSAGE, then status.md regenerated and
# committed if the merge changed it. MESSAGE carries the attribution trailer.
merge-lane BRANCH MESSAGE:
    #!/usr/bin/env bash
    set -euo pipefail
    git merge --no-ff -m "$2" "$1"
    python3 scripts/gen-re-coverage.py
    if ! git diff --quiet -- docs/overview/status.md; then
        git commit -m "status: regenerated" -m "$(git log -1 --format=%B | grep '^Co-Authored-By:' || true)" -- docs/overview/status.md
    fi

# docs/ghidra/captures/ is what a Ghidra database held that names.tsv does not:
# labels, plate comments, and the structs and prototypes that turned out not to
# exist. Offline, like check-names - it also catches a captured comment citing a
# docs page nobody wrote, which check-docs never sees. See ADR-0047
check-captures:
    python3 scripts/check-ghidra-captures.py

# Every grab of the HD/Fury original goes through scripts/rpcs3-drive.py's grab_with_clock, which writes the world
# clock beside the frame (`<stem>.clock.json`); an RPCS3/HD script that shells out to `import`, `xwd` or x11grab itself
# fails. A pair's own clock field is check-pair-provenance's (rule hd_world_clock). Offline.
check-hd-clock-grab:
    python3 scripts/check-hd-clock-grab.py

# Every comparison pair records how its original was made, breaks no refusal rule and names no worktree or
# scratch path (scripts/compare_provenance.py, docs/tools/compare-page.md "Provenance"). The pair scan reads
# $OAG_PAIR_DIR (default data/reference/compare-page) and is skipped, loudly, where that directory is absent.
check-pair-provenance:
    python3 scripts/compare_provenance.py selftest
    python3 scripts/compare_env.py selftest
    python3 scripts/hd_fury_backdrop.py selftest
    python3 scripts/hd_ship_step.py selftest
    python3 scripts/vita_2048_field.py selftest
    python3 scripts/psp-tour.py selftest
    python3 scripts/pcsx2-tour.py selftest
    python3 scripts/compare-rerender-all.py selftest
    python3 scripts/compare_provenance.py scan

# Re-snapshot every program in the open Ghidra project. Two steps because only
# the first needs Ghidra: run scripts/ghidra/DumpDatabaseState.java from the
# Script Manager (or the MCP bridge) with a scratch directory as its argument,
# then point this at the same directory. Not part of `just check` - it needs a
# running Ghidra, which CI has not got
capture-ghidra-state raw *ARGS:
    python3 scripts/capture-ghidra-state.py {{raw}} {{ARGS}}

# Assert the open PSP program actually had its relocations applied. Deliberately
# not part of `just check`: it needs a running Ghidra, which CI does not have.
# Three sessions each rediscovered the same empty relocation table by hand
# before anything measured it - see docs/ghidra/workflow.md
check-ghidra-import *ARGS:
    python3 scripts/check-ghidra-import.py "$@"

# Cross-build the Windows oag-game (MinGW, else zig) for wine, without running it:
# RELEASE=1 for a release build. See docs/tools/wine.md
wine-build:
    ./scripts/wine-run.sh build

# Build it, then start it under wine in its own prefix (a window on $DISPLAY):
# `just wine-run --dry-run ...`. See docs/tools/wine.md
wine-run *ARGS:
    ./scripts/wine-run.sh run "$@"

# The determinism tests and reports as Windows binaries under wine; every hash
# must equal the committed reference. See docs/tools/wine.md
wine-check:
    ./scripts/wine-run.sh determinism
