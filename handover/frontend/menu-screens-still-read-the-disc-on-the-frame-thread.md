---
status: ready-to-wire
titles: [all]
updated: 2026-12-11
summary: "A fast player waits on the menu worker on Omega (1 s); Omega 2048-team previews; Grid Selection tap; Deck, Pure and HD walks"
categories: [rendering]
difficulty: easy (35)
---

# Menu screens still read the disc on the frame thread

2026-10-31 (`deck-menu-stalls`). Track Select and Ship Select no longer stall: the previews keep
their pipelines and a worker opens the source, reads the unlock gate and builds the first
previews while the menus are up. Numbers and attribution: `docs/rendering/frame-thread-cpu.md`,
"The race box's selection screens on the Deck". What is left breaks the maintainer's rule that
disc reads and parses leave the render thread, though none of it passes 50 ms on the Deck today.

## Open

2026-11-06 (`menu-read`): a picker's opening read is off the frame thread
(`docs/rendering/frame-thread-cpu.md`, "A picker's opening read"). Left:

- **RACE CAMPAIGN's Grid Selection is now the worst menu tap on the Deck**: 11 ms at 800p, 12 at
  1080p, 17 to 20 at 4K, the first open and each Back from Ship Select, unchanged by the picker
  work. Not split into read and upload; none of it passes 50 ms.
- **Only one complete Deck round** was taken (A, B, A/A at three sizes): the maintainer's game was
  on the Deck for the other two.
- **A variant or skin the worker did not build.** It warms each team with no skin or variant; a
  hull whose variant needs another pipeline (HD per-circuit models, a Zone hull) compiles on the
  frame thread once. Not measured off Pulse.
- **The Pure chain's art player and HD's campaign screens** read the disc on the frame thread from
  their own archives. Only Pulse's campaign was walked. Pure's team gate (`pure_locked_teams`)
  also reads on Ship Select's opening frame when nothing is unlocked by `--unlock-all`.
- **A race returning to the 2048 map** (`Session::show_campaign_map`) reads XP reveals and tier
  locks from the disc and builds the map's renderer on the frame thread: 4.3 ms and 18.6 ms
  (debug build, desktop, load 13, two runs). Not measured on the Deck.

- **A player faster than the menu worker waits for it on the frame thread** (2026-12-11, release,
  RX 7800 XT, load 4, Omega, headless gamescope). The worker takes 3.8 to 4.0 s, warm Mesa cache
  included, and `Session::menu_source` joins it, preview build and all. Taps 1 s apart (7 s from
  menu to Track Select): no wait, entry frame 18 ms. Taps 0.4 s apart: `menu source: waited` 967
  ms cold, 585 ms warm, entry frame 1027 and 639 ms. The archives and gate are open after 15 ms,
  so handing those over and letting the previews finish would remove the wait
  (`adopt_preview_pipelines` adopts only if the frame thread has built none).
  Measure: `oag-game omega-ps4-eu.pkg --no-audio --no-intro --unlock-all --frame-log --script
  "3:cross,4:down,4.4:cross,4.8:down,5.2:down,5.6:down,6:down,6.4:cross,18:quit"` with
  `OAG_PHASE_SPIKE_MS=0` and `RUST_LOG=oag_game=debug`.
- **Omega's five `*2048` teams have no `Ships\<Team>2048\ship.vex`** in the package (the worker's
  warm logs `no Ship preview to build ahead`). A `--drive` still with `Feisar2048` focused showed
  Assegai's hull under the Feisar badge; whether a window does too is not checked. Measure:
  `--drive "boot; select racebox; press cross; until page=race; select launch_race; press cross;
  until screen=picker within 600; press cross; ticks 600; select Feisar2048; ticks 3000;
  screenshot out.png; quit"`.

## Next Steps

1. Finish the Deck measure when the Deck is free: the exact walks and command are at the end of
   `docs/rendering/frame-thread-cpu.md`, "A picker's opening read". Compare, within one session,
   before, after and a copy of before, rotated, at 800p, 1080p and 4K, worst frame `total` per tap.
   Baseline: 13 to 17 ms, 37 ms at 4K in the 2026-10-31 walk; one round on this tree read 12.7, 13.9
   and 19.9 ms before and 3.5, 4.2 and 5.2 after.
2. Walk Pure's SINGLE PLAYER chain and HD's campaign the same way and read the worst taps. Not
   taken: a Pure and an HD tap script were written but never run, so none is recorded. Move a read off the frame thread only if it passes 50 ms; otherwise write its number here.
3. Split RACE CAMPAIGN's Grid open (`Session::open_campaign`) and say whether it is a read at all.
