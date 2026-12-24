---
status: re-first
titles: [pulse]
updated: 2026-10-04
summary: "A player wreck never reaches Race End Photo; the HUD and legend languages disagreed in one run; other titles' post-finish AI"
categories: [rendering, frontend]
---

# After the finish the race keeps running under AI: the leftovers

The flag, the AI takeover, the `56.7` post-finish thrust, the `Race End Photo` state and its
spectator camera modes are measured and ported for Pulse PSP:
[after-the-finish.md](../../docs/gameplay/after-the-finish.md),
[race-finish.md](../../docs/ghidra/functions/psp-pulse-usa/race-finish.md).

## Open

- **A player wreck never reaches `Race End Photo` in the original** (measured 2026-10-02: the
  state goes to 3, the HUD hides, the front end stays `InGame` for 17,800+ frames). Ours shows the
  legend and panels on the line's timing (decided 2026-10-02, "hold, then results": chosen,
  contradicted by the original). Unread: what the original waits for, a wreck drained rather than
  injected, the pause menu from that state, Zone and Eliminator.
- **A station camera draws a wall the original sees past**: Talon's Junction station 0 on a wreck
  at `(-104.2, -49.7, -180.3)`. The extra geometry is a handful of opaque back-face-culled
  12-triangle boxes (opaque draw `#572`, node 524, texture 51, section bit 30, centre
  `(-137.5, -31.0, -142.1)`, radius 45; neighbours nodes 518, 527, 530, 535, 537 at `x` about
  `-137` and `-52`, `z` about `-146`). Ruled out: the section mask (both read section 11, row
  `08000003f0003c02`), PVS off, the near plane, node-545 meshes, mirrored transforms (all
  identity). Candidates: the second-tier section box test (`oag_render::pvs::section_view`), a
  state mesh the original hides by animation, a draw flag.
- **Race End Photo leftovers**: photo mode (`forward="select"` to `InGame Photo`), why the fade is
  0.7 s, the real `Pulse_14.fnt` atlas (ours is the menu face narrowed by a chosen 0.90).
- **Post-finish thrust**: the law's unsaturated regime needs the opponents' `spread` wander
  (`FUN_08852ef4`).
- **Spectator camera**: whether a barrel roll is inside the craft matrix modes 1 to 4 ride on; the
  original's subject and drawn-craft drift after a left/right press is not ported.
- **Untested call sites**: `Session::tick_endrace` into `Race::spectator_press`;
  `scene/frame.rs`'s `race.visible_set(..)`.
- **Zone and Eliminator** wrecks use the destroy camera masked by the wreck's section (changed,
  not seen); their other endings still stand still in ours (original not measured).
- **A player shot down after the finish**: ours checks the spectator camera before the destroy
  camera; unmeasured.
- **HUD and legend language disagreed** within one windowed run (French HUD, English legend and
  `Results`, then French legend the next run). Not investigated.
- Audio after the flag is unmeasured; only `16_Track`'s camera node list was read live.
- **HD/Fury (where the report came from), Pure and 2048 were not checked.**

## Next Steps

1. Take a GE dump of the original at the wall pose
   (`scripts/psp-wreck-capture.py --place -104.18,-49.69,-180.31 --ge-dump-k 30`) and list which
   of nodes 518-537 it submits.
2. Read what a wreck waits for before `Race End Photo`.
3. Name `FUN_088418e0` (the per-entity update holding the finish rule).
