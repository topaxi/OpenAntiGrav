---
status: measure
titles: [pulse, pure, 2048]
updated: 2026-12-13
summary: "Re-measure the finish frame on the Deck; Pure builds its end pages on the finishing frame; sweep the other frame-thread IO"
categories: [rendering]
size: S (60)
difficulty: easy (70)
---

# Render-thread IO after the finish-frame fix

`build_endrace`'s disc open, screen read and GPU build now run on a worker during the race
(`docs/rendering/frame-thread-cpu.md`, "The finish frame"). Open:

1. **Deck re-measure** (the maintainer's device; blocked on hardware): the same race with
   `OAG_PHASE_SPIKE_MS=11 --frame-log`, audio on, vsync off and `[display] frame_limit =
   "unlimited"`; read the first `frame-spike` line after `race finished`; expect `prep` under 2 ms.
2. **Pure's end pages** (`Session::build_endrace_pure`) open the source and build on the
   finishing frame; `EndRacePrepArgs::run` skips `Pure` (`docs/rendering/frame-thread-cpu.md`,
   "2048's end-of-race pages"). Measure: the command there with a Pure image, then give it the
   worker as 2048 has.
3. **Sweep** the remaining synchronous disc reads and parses on the frame thread (the campaign and
   picker screens open archives on the page's thread). Candidate scout.
4. **Language switch mid-race**: the prefetch uses the language live at race start.
5. **One 41 ms finishing frame after the fix** (2048, load 42, `ticks` 26.8 ms, `prep` 2.9) was
   not attributed; the other runs did not repeat it. Same command, repeat under load.
   Also unattributed: one `ghost::save` of 15.9 ms at a mid-race best lap (load 16, a timer
   around the call, removed again). Only the write moved off the frame thread; the copy of the
   lap (`take_new_best_ghost`) and the thread spawn are still on it.
6. **The disc dialects' worker uploads the whole front-end sheet too** (`EndRacePrep::build`).
   On 2048 that upload cost the race's first frames 20 ms and more, so the pages now cut their
   sheet (`Sheet::subset`). Pulse measured no frame over budget; HD's race start was not measured.
   Measure: worst `frame-spike` total of race ticks 1 to 30 on HD, with and without the worker.

Measuring command (desktop): see the doc section above.
