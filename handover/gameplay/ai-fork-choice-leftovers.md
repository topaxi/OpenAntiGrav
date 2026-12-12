---
status: re-first
titles: [pulse, 2048]
updated: 2026-12-11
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
  `sol` is not done. **2026-11-25 (`floor-followers`):** it now reddens
  `sol_ground_truth::a_field_of_seven_laps_omega_sol_at_ace`, which is `#[ignore]`d behind
  `OAG_REVIEW_FINDINGS` as an open defect. HD's parallel floor arm changed the weapon history, the
  RNG draws shifted with it, and the fork coin put slot 1 on the route at path sample 5168. The craft
  cannot drive it: it slows near sample 1289, falls into a reset zone near 1350, is put back at
  sample 941 before the same fork, and repeats, 28 resets in 12,000 ticks. It holds a Cannon and is
  never hit. Deterministic; `OAG_PERTURB` does not reach this test. **2026-12-11
  (`recommit-guards`):** the same route is why the mouth rule stays: without it
  `a_field_of_seven_laps_2048_sol_at_skilled` goes red (other craft re-committed onto the route
  at ring sample 5185, slot 6 then reset at the gap, line index 3272, 20 times).
- **2048's per-circuit override.** `Ai_ChooseBranch` (`0x8119ae90`) can force a
  side after the coin from the circuit record's `+0x150`/`+0x154`/`+0x158`
  and a per-craft table at `+0x2b2c4`. What fills them is not found.
- **2048's own re-commit** (the player-proximity switch with the `ai+0x160`
  timer) and its construction coin `ai+0xc8 = rand() % 2` (reader unknown).
- **Three re-commit guards of ours stay, each standing in for a named cause** (2026-12-11, lane
  `recommit-guards`; `docs/gameplay/ai.md`, "The re-commit's guards"). The original's scoring
  (projected own record, sibling control point) and its turn gate are wired.
  - *Mouth rule, for 2048 sol:* without it slot 6 of the Skilled field is reset at sol's gap
    (line index 3272) 20 times and never laps, after other craft are re-committed onto route 1.
    It costs the original's pre-merge re-commits on 05 (rate 0.54 against 0.57 without it,
    original 0.61); `a_craft_short_of_05_tracks_merge_is_re_committed_as_the_original_does` is
    parked behind `OAG_REVIEW_FINDINGS` until sol's route 1 and gap are drivable. The rule
    reaches slot 6 only through the race: slot 6 falls into the gap's reset zone with the rule
    too (tick 6135) but escapes. The real fix is a craft put back before the gap clearing it
    (`OAG_SWEEP=1 OAG_SWEEP_CAUSES=1`).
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
