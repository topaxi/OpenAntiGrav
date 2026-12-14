---
status: ready-to-wire
titles: [all]
updated: 2026-12-14
summary: "The hit list is off the frame; left are rare fallback opens (picker, launcher placeholder), the PLAYER TAG screen's reads and three unmeasured paths."
size: S (60)
difficulty: easy (60)
---

# Frame-thread reads: what is left

The disc and file reads on this thread's hit list run on workers or are read ahead
(`docs/architecture/frame-thread-reads.md`, which holds the ratchet, the counter, the shapes and
the measurements; `just check-frame-thread-reads` froze 260 calls in 110 files, down from 295 in
124). The end-to-end check is `crates/game/tests/drive_ground_truth/frame_reads.rs`.

## Open

- **The selection screens' own disc open and unlock gate** (`session/picker.rs`, `open_picker`,
  `unlock_gate`). Reached only when the menus' source is not there: a failed open, or the web
  build (one thread). A cross-disc mod campaign's Ship Select reads no disc on the frame (the
  home disc is opened with the campaign screens, asserted by `cross_disc_campaign.rs`).
- **The launcher placeholder** (`session/placeholder.rs`), after a failed launch.
- **The PLAYER TAG screen** (`session/pilot_editor.rs`, two reads of the front end's root and
  the input screens). Found after the hit list.
- **`std::fs` calls the counter does not hook**: KEEP's copy and DELETE on the REPLAYS page.
- **Shape-A rows of the step 2 inventory not yet on `Prepared`** (they poll a `Task` of their
  own, so they are not frame reads): hud vector icons, the movie player, the VPK index and
  launcher art, `picker_stage/read.rs` (`finished_within`), the menu source, foliage builds, the
  sound crate's jobs and the audio route probe.
- **Inventory rows never traced to their consumer**: hud vector icons, launcher art, the web
  VPK index, foliage builds, the online rejoin probes, the net redial, the custom-track survey,
  the audio route probe. None is confirmed as a frame-thread read.
- **A race's teardown on RETURN TO GRID** (`leave_finished_race`) is the longest frame of a
  campaign return (HD, about 160 ms in a release build at load 50); not a read.
- Row 29 of the old inventory (`ensure_speed_plans` joins without a finished check) and row 6
  (`on_big_stack("race-stage")` joins at once) are frame waits, not reads.

## Next Steps

About 1 to 2 h for steps 1 and 2.

1. A pending picker state: `open_picker` starts the open and the unlock gate on a worker
   (`Prepared`, as `session/preps.rs` does), the screen on top stays until it lands, then the
   picker opens. A failed open keeps today's warning and no picker.
2. The same pending state for the placeholder's open after a failed launch.
3. The PLAYER TAG screen's two reads.
