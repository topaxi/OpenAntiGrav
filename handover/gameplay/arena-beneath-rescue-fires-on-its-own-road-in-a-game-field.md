---
status: measure
titles: [2048, omega]
updated: 2026-12-08
summary: "2048/Omega arena: a default race's field is rescued as Beneath on the deck its own road runs under; the test pins a field no race flies"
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

## Open

- Why the rescue fires there: whether the craft are on the deck road (a false
  positive of `RaceSim::beneath_too_long` against a line 21 units up) or really
  fell; the census probe `beneath_census_all_titles` prints the corridor state
  per rescue.
- Whether the Pulse `05_Track` pit rescue (`Field::Measured`: 1) still fires for
  a default field: under the original driver nobody runs wide there (0).

## Next Steps

1. Run `beneath_census_all_titles` (`OAG_SWEEP=1 OAG_TITLE=2048`) with the field
   on the original driver and read the corridor flags per rescue.
2. Fix the rescue or the line, then remove the `OAG_REVIEW_FINDINGS` guard and
   `#[ignore]` from `arena_findings` and fold them into `arena_classes` under
   `Field::OriginalDriver`.
3. Check the Missile ride beside a default field and either pin the cause or
   widen nothing.
