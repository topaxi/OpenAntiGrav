---
status: re-first
titles: [pulse, 2048]
updated: 2026-12-25
summary: "2048's +0x150 override writer unread, 2048's re-commit, three re-commit guards kept as ours (sol, nose pin, in-air), 05 crest jump, route pad seeking"
---

# AI fork choice: what is left after the coin

2026-10-05 (ai-forks lane). Opponents flip the original's coin at every fork
and drive the route they draw, on every title; lap progress is read off the
route. Evidence: `docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`,
`docs/gameplay/ai.md` "Branch choice at a fork".

## Open

- **Routes our craft cannot drive** are located (2026-10-31, `docs/gameplay/ai.md`, "Where each undriven
  route fails its verification") and have threads of their own: `outpost-7s-route-runs-into-the-ring-bridge.md`,
  `cathedrals-routes-fail-only-their-standing-start.md`. `square`'s is closed (2026-11-11: its ring plan and
  every route verify, ai.md, "A road under the line is a failure").
  `sol` is not done: our craft cannot drive its route 1 (they slow near path sample 1289 and fall
  into a reset zone near 1350). A craft that falls there three times is put past it
  (2026-12-25), so it costs time and no longer a race.
- **A craft put back from a route lands at the wrong place.** `field.rs` maps the driver's index with the
  ring's table (`sample_index_of(index)`, the `last_good` of the opponents' step) although the craft may be
  on a route, so a stalled craft on Outpost 7's lower road was put back about 700 units away.
  `sample_index_for(slot, index)` is the right lookup. Tried on 2026-12-25: 1 of 84 forked races moved
  (Omega `subway` VENOM Elite), 1,266 to 884 wall ticks. Not wired: it puts a craft back beside what
  stopped it, which needs its own run on the circuits our driver gets stuck on.
- **2048's per-circuit override.** `Ai_ChooseBranch` (`0x8119ae90`) can force a
  side after the coin from the circuit record's `+0x150`/`+0x154`/`+0x158`
  and a per-craft table at `+0x2b2c4`. What fills them is not found.
- **2048's own re-commit** (the player-proximity switch with the `ai+0x160`
  timer) and its construction coin `ai+0xc8 = rand() % 2` (reader unknown).
- **Three re-commit guards of ours stay, each standing in for a named cause** (2026-12-11, lane
  `recommit-guards`; `docs/gameplay/ai.md`, "The re-commit's guards"). The original's scoring
  (projected own record, sibling control point) and its turn gate are wired.
  - *Mouth rule, our driver only, for 2048 sol:* the original's field goes without it since
    2026-12-25. Our driver kept it because re-commits onto sol's route 1 made the Skilled field
    lose a craft at the gap for good; the third-fall rule now ends that loop, so the rule may no
    longer be needed. Take it out and run `sol_ground_truth` and `recommit_board` (cathedral's nose
    pin costs 2,448 wall ticks more without it).
  - *Airborne guard, for the in-air cause:* the original never re-commits over 05's deck in
    flight (captured deck scores 0.2-3.1), though state 2 reads no grounded flag; ours without
    the guard still scores the deck 1.8-21.6 in the air under the original's scoring. Read
    whether `Craft_UpdateLapProgress` (`0x08842a18`) stops moving the lap cursor
    (`racer+0x260`) while airborne. If it does, port that and drop the guard.
  - *Margin, for two causes in our driver:* the cathedral nose pin below (margin and mouth
    off: 22,058 flips over 8 seeds), and our line at Omega park's fork mouth (x about 800),
    where the craft runs just over the ring's edge (own 1.08-1.23 against route 3's
    0.91-1.11; margin off, park's walls 78 -> 213-248). Fix either and re-run
    `recommit_board` with the margin at 0 (scratch toggle) on park, cathedral (16 seeds)
    and 05.
  - *Omega's turn gate:* ours runs Omega's re-commit one tick in eight from its measured
    `every_tick` (false); the gate in Omega's `FUN_012c0480` (2048's is `racer+0x988` at
    `0x8119ae9e`) is not read. Read it and say whether it is the turn flag.
  - *05 crest jump:* a craft leaves the ring's crest at x -545, flies at y 60-63, stops dead at
    x -649 (ring index 207), falls onto route 1's deck and crawls until the cage rescue. Every
    extra 05 respawn under the round robin was this (Elite 4 -> 5 with the mouth rule, 4 -> 7
    without); every tick meets it too. Trace what it hits at x -649 and why the craft is that
    high (`OAG_RG_TRACE` scratch probe on `recommit_board`, seed 2, slots 1 and 7).
- **Omega `mall` has no field test for the re-commit's stretch-end rule** (2026-12-11). 2048's
  `the_field_finishes_mall` pins it; Omega ships the same circuit and code. A `the_field_finishes_mall`
  row in `omega_original_ai_ground_truth.rs` would close it.
- **2048 cathedral's fork-nose pin.** A craft scraping the second fork's nose (x 3948, z -5) is
  re-committed onto route 1, then held against the divider at route index 4649-4650 until a `Stalled`
  respawn. Both the tangent law and the height law make that re-commit (8 seeds, Elite field: 10 and 9);
  respawns 3 and 4. Under the original's scoring it carries 3,133 of cathedral's 9,092 wall
  ticks (16 seeds; 5,581 of 11,472 without the mouth rule), and the margin stands in for it. The steering after
  it is ours; a trace of the pinned craft's commanded heading
  against the route's line is the next step (`recommit_board`, `OAG_EVENTS=1 OAG_ONLY=cathedral`).
- **Pad seeking on a route.** Weapon-pad indices are ring indices, so a craft
  on a route seeks no pad until it is back (ours).
- **Runtime confirmation.** A PPSSPP watchpoint on `ai+0x60` over a few races
  of `05_Track` would lift `Ai_ChooseBranch` past 90.
- **Load cost.** A route plan is built per route per race: `sol` spends about
  250,000 steps on three routes it then discards.

## Next Steps

1. Find the writer of 2048's circuit record `+0x150` (start from the
   `Definition.xml` track plugin parse).
