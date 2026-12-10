---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-10
summary: "2048/Omega arena: Beneath still fires on the deck road after WIDE_MARGIN (Omega PHANTOM @4713 with our Rocket lean 0); the test pins a field no race flies"
size: M (40)
difficulty: medium (45)
---

# `arena`'s Beneath rescue fires on the field's own road in a game race

Found by lane `ai-fire-law` (2026-12-08) when the fire law began to follow the
driver (`docs/architecture/adr/0110-the-fire-law-follows-the-driver.md`).

## What is known

`arena_beneath_ground_truth::arena_classes` asserts that no craft is rescued as
`RespawnCause::Beneath` on 2048's and Omega's `arena`, where from ring sample
about 4560 to 4790 the line runs over a deck and the road is 21 units under it
(`docs/gameplay/ai.md`, "A road under the line is a failure"). It was measured
on a field of **this project's driver firing on `FireLaw::Original`**, which was
what a race without `use_original_ai` ran until ADR-0110. No game race flies that
mix any more, so the test now pins it (`Field::Measured`).

The two fields a player gets both fail it (seed 1, Single Race, Ace, seven
opponents, the player parked):

| Field | 2048 PHANTOM | Omega VENOM |
| --- | --- | --- |
| Measured (pinned, green) | 0 Beneath | 0 Beneath |
| Original driver, `FireLaw::Original` (default race) | 1: slot 5 lap 5 @4711 | 3: @4665, @4633, @4638 |
| Our driver, `FireLaw::Ours` (`--ai ours`, several humans) | 1: slot 5 lap 4 @4617 | 1: slot 4 lap 1 @4646 |

Under the original driver every class on both titles (VENOM, FLASH, RAPIER,
PHANTOM) has 1 to 5 `Beneath` rescues, all between samples 4633 and 4724.
Reproduce: `OAG_REVIEW_FINDINGS=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p
oag-raceplay --run-ignored all -E 'test(/arena_beneath_ground_truth::.*(original_field|field_of_ours)/)'`
(four gated tests, red today).

Related, same cause class: `projectile_tilt_ground_truth::pulse_missile_rides_the_floor_on_a_bank`
is now pinned to `FireLaw::Original` too. Flown beside our driver on its own law the
player's Missile rode 2.20 units off its ride height, beside the original driver
2.69 (tolerance in the test); the field changes which craft the Missile homes on and
so which floor it crosses. Not investigated.

## Measured (2026-12-08, lane `arena-beneath-census`)

Full table and numbers: `docs/gameplay/arena-beneath-census.md`. Short form: all 24 rescues
under the original driver are craft on their own road (grounded, y 41.5, line 21.3 above, never
airborne). **Cause: the corridor test's latch** (`beneath_wide`): a grounded tick 0.0-1.2 units
outside the corridor while the line climbs onto the deck (ring 4516-4554, the corridor
narrowing from 15.7 to 12.9, `under` masked off on unsupported samples) raises it, and it is
never lowered once the craft counts as under. Not the line, the height or the road. The rule is
ours (`BENEATH_LINE`, chosen); with it off the same fields finish 7 of 7 with no respawn.
Missile ride (Next Step 3): not measured; a Missile ride is not a rescue, so it does not share
the mechanism, and it stays unexplained.

## Still fires after `WIDE_MARGIN` (2026-12-10, lane `ai-aim-tuning`)

With our driver's Rocket lean off (`oag_ai::Tuning::aim.rocket.pull = 0`, an otherwise
neutral change on hits), the pinned field `Field::Measured` on Omega `arena` PHANTOM is
rescued once as `Beneath`: slot 2, lap 2, line index 4713, inside the deck region. With
`OAG_BENEATH_OFF=1` the same race runs with no respawn of slot 2 and it finishes (6 of 7,
the seventh eliminated as before), so the rescue is the rule's false positive, not a craft
under the circuit. The pull ships at 0.8, so `main` is green; the rule stays fragile to any
change in where the field drives. Reproduce on a branch:

```sh
# crates/ai/src/driver/tuning.rs, AimTuning::default: rocket: WeaponAim { pull: 0.0, ..CANNON_AIM }
OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all --no-capture \
  -E 'test(/the_omega_arena_field_is_not_rescued_from_its_own_road_at_phantom/)'
# red: "slot 2 lap 2 Some(Beneath)@4713"; add OAG_BENEATH_OFF=1: slot 2 finishes
```

Same change, `sol_ground_truth::a_field_of_seven_laps_omega_sol_at_elite` (survivors bound
6, chosen) went to 5 together with the Plasma's lean off, as it did on lane
`pulse-mine-lay`: that bound is fragile to any race change, a separate matter from this rule.

## Open

- Pick the fix (see Next Steps). Tried: skipping the latch on unsupported samples fixes 2048
  PHANTOM on the original driver only; Omega (rise at ring 4516 on a supported sample, margin
  under 0.05) and the airborne rise of our driver still fire.
- Whether the Pulse `05_Track` pit rescue still fires for a default field (0 under the original
  driver, as measured before).

## Next Steps

1. ~~**Fix, option A (policy, small):** do not arm `Beneath` for a field on the original driver
   (`use_original_ai`), as ADR-0110 does for the fire law: the original's own four triggers only.
   Leaves `OurDriver` red: that one needs option B.~~ Landed (ADR-0111): `beneath_too_long` is off while `original_ai` is set; the eight original-driver rows are in `arena_original_driver`.
2. ~~**Fix, option B (the latch):** a craft is wide only when outside the corridor by more than a
   margin (the 24 rises are all under 1.2 units; 2.0 clears them) **and** on the ground, never
   from an airborne tick; mirror it in `oag_ai::plan` (`Failure::Beneath`, `plan.rs:632-641`),
   whose latch is the same. `beneath_wide` is hashed (`hash.rs:97`): expect golden hashes to
   move wherever the latch changes, so regenerate in a separate commit. Check with the
   `05_Track` pit rescue test and `race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`
   (all twelve clean, before and after).
   Landed: `WIDE_MARGIN` 2.0 and `oag_ai::plan::latch_wide`, shared; the airborne-never-rises half was dropped (it left 2048 PHANTOM red); `VANILLA_FOLD` regenerated.~~
3. **Tests:** remove the guard and `#[ignore]` from the four `arena_findings` tests and fold
   them into `arena_classes` under `Field::OriginalDriver` (`OriginalDriver` done; `OurDriver` once B lands).
4. Missile ride beside a default field: separate cause (it moves with which craft the Missile
   homes on); measure the floor the Missile crosses, not the rescue.
