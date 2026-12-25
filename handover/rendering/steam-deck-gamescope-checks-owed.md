---
status: blocked-hardware
titles: [all]
updated: 2026-12-25
summary: "Five Deck launches owed for borderless first size at scale 6; vertical CUT drop unreproduced; HD 4K start-of-race"
---

# Steam Deck under gamescope: the confirmations owed

Fixed and tested on the host; the Deck's own gamescope (Xwayland reports scale 6) is needed.
Evidence: `docs/tools/packaging.md`, "Under gamescope", `docs/rendering/multi-window.md`,
`docs/rendering/split-screen.md`, "Cost".

## Open

- **Borderless first size at scale 6** (`window::held_to_monitor`): one single-view launch was clean
  on an earlier build; four more and one `--players 2` on the final build were not run.
- **Unreproduced report:** "FPS tanks the moment CUT goes VERTICAL on WINDOW LAYOUT".
- The CLI AI-order fix is not confirmed on the Deck (no change expected).
- `~/oag-perf/borderless-6x` is still on the Deck; remove it.
- **HD at 4K on a TV:** confirm the start-of-race stall fix (`docs/rendering/hd-gpu-cost.md`, last
  section). Same `--race --autopilot --frame-log` run at the default budget, base and fixed binary.
  Expected (estimated): no `frame:` warning, first line 45 to 60 fps, worst second after start 60 to
  64. About 250 ms of the 4K first second is unexplained; a first line in the 40s is that remainder.
- The RENDER SCALE row shows no "auto" label while the gamescope budget is in effect.

## Next Steps

1. `just appimage-deck` (in a worktree first replace the `data/appimage` symlink with a real
   directory), copy to `deck@steamdeck:oag-perf/<lane>/`, run with `--appimage-extract` through
   `~/oag-perf/deck-run.sh -- COMMAND` (exit 75: a Steam game runs; 76: `deck.reserved`), own
   `XDG_CONFIG_HOME`/`XDG_STATE_HOME`, `pause_on_focus_loss = false`, `DISPLAY=:1` with the
   environment of a gamescope child's `/proc/<pid>/environ`. Never through Steam or with virtual
   input devices.
2. Four borderless single-view launches and one `--players 2`, each `--frame-log` under `timeout`:
   each log shows `inner 3840x2160 (winit reports 23040x12960)`, no texel-limit warning, only
   `surface=3840x2160`.
3. Ask the maintainer to launch from Steam with `--frame-log` and pick VERTICAL; the `stage=` and
   `cut=` log fields place a drop.
