---
status: re-first
titles: [pulse, 2048]
updated: 2026-12-11
summary: "2048's +0x150 override writer unread, 2048's re-commit, the airborne guard and margin kept as ours, cathedral nose pin, route pad seeking"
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
  never hit. Deterministic; `OAG_PERTURB` does not reach this test.
- **2048's per-circuit override.** `Ai_ChooseBranch` (`0x8119ae90`) can force a
  side after the coin from the circuit record's `+0x150`/`+0x154`/`+0x158`
  and a per-craft table at `+0x2b2c4`. What fills them is not found.
- **2048's own re-commit** (the player-proximity switch with the `ai+0x160`
  timer) and its construction coin `ai+0xc8 = rand() % 2` (reader unknown).
- **Two re-commit guards of ours stay, each masking something not found** (2026-12-11, lane
  `recommit-guards`; `docs/gameplay/ai.md`, "The re-commit's guards"). The round robin is wired
  and the mouth rule is gone.
  - *Airborne guard:* the original never re-commits over 05's deck in flight (captured deck
    scores 0.2-3.1), though state 2 reads no grounded flag. Read what keeps it from doing so:
    first whether `Craft_UpdateLapProgress` stops moving the lap cursor (`racer+0x260`) while
    airborne. If it does, port that and drop the guard.
  - *Margin:* masks our own record being the nearest discrete sample rather than the
    original's projected lap cursor (at cathedral's nose the two ring scores are 0.92 and
    0.41 at one position), park's mouth near-tie (0.98 against 0.91), and the nose pin
    below. A projected own record is the next try; re-run `recommit_board` with the margin
    at 0 on park, cathedral (16 seeds) and 05.
  - *Omega's turn gate:* ours runs Omega's re-commit one tick in eight from its measured
    `every_tick` (false); the gate in Omega's `FUN_012c0480` (2048's is `racer+0x988` at
    `0x8119ae9e`) is not read. Read it and say whether it is the turn flag.
  - *Round-robin cost on our driver:* `05_Track` field, 8 seeds, Elite respawns 4 -> 7
    (three `Cage`, each 9-12 ticks after a deck re-commit that came 3-6 ticks after
    touchdown), Novice 1 -> 3. Why our driver meets the cage there in those few ticks is not
    traced.
- **Omega `mall` has no field test for the re-commit's stretch-end rule** (2026-12-11). 2048's
  `the_field_finishes_mall` pins it; Omega ships the same circuit and code. A `the_field_finishes_mall`
  row in `omega_original_ai_ground_truth.rs` would close it.
- **2048 cathedral's fork-nose pin.** A craft scraping the second fork's nose (x 3948, z -5) is
  re-committed onto route 1, then held against the divider at route index 4649-4650 until a `Stalled`
  respawn. Both the tangent law and the height law make that re-commit (8 seeds, Elite field: 10 and 9);
  respawns 3 and 4. The steering after it is ours; a trace of the pinned craft's commanded heading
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
