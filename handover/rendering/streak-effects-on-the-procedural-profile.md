---
status: measure
titles: [hd, 2048, omega, pure]
updated: 2026-12-03
summary: "55 HD, 47 2048, 107 Omega and 11 Pure effects draw streaks on the white profile; each wiring needs a matched capture, HD's hit fire first."
categories: [rendering]
size: L (60)
difficulty: medium (55)
---

# Streak emitters still on the procedural white profile

2026-12-02. The maintainer asked for "a list or census of such missing pieces" after the hit fire drew
white lines. The census is a sweep over the disc images
(`crates/raceplay/src/tests/streak_census.rs`, command and counts in
[pob.md](../../docs/formats/pob.md#streak-emitters-on-the-procedural-profile---2026-12-02)). A streak
(class 6 or 7 emitter) draws its title's own law only for an effect in `far_bars`, `pool_bars` or
`capped_bars`; every other draws the procedural white strip. Pulse PSP and PS2 are exempt (the PSP's law
runs on both).

## Open

Counts: HD 55 effects (26 wired), 2048 47 (15), Omega 107 (41), Pure 11 (7). **Nothing here is
`ready-to-wire`: wiring is per effect against a matched capture of the original** (the list fields' own
rule), and no frame of these has been paired. Rows are ranked by how often the trigger fires in an
ordinary race (contacts, then hit and pickup effects, then weapons, then wrecks; the basis per effect
is in `pob.md`, "Ranked by exposure"):

| Row | Title | Effects | Status | The capture that decides |
| --- | --- | --- | --- | --- |
| 1 | HD | contacts: `WO_SHIP_COLL_SPARK_NODAMAGE` (c6 1, c7 1), the circuits' `WO_BLUE_WELDER` (c7 1) | measure | a cage or floor contact and a welder, each on the original |
| 2 | HD | the damage states: `WO_DAMAGE_MODERATE` and `_CRITICAL` **wired** 2026-12-03 (far bar, CRITICAL also `SPRITES`; CRITICAL captured on the original, `pob.md`, "The HD hit fire"); `_MILD` open: no original frame shows its nozzle | measure | MILD: a rival struck above 70 with the nozzle in view (blast off the frame): `rpcs3-hd-missile-film.py --back 12 --ai-floor 0 --rival-shield-at-launch 100`, ages 0.35 to 0.75 |
| 3 | HD | `WO_WEAPON_ABSORB` (c6 1), `WO_SHIP_SPARK_DAMAGE_WEAPON` (c6 3), `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` (c6 2) | measure | an absorb, a Cannon hit, a LeachBeam drain, each on the original |
| 4 | HD | `WO_PLASMA_CHARGING`'s class 7 `sparks`: the only streak inside an effect already on the far bar that no list reaches | measure | the Plasma pairing of `plasma.md`, capped bar on this emitter |
| 5 | HD | weapons: Mine and Detonator blasts, Cannon, Missile, Quake, Shuriken, Repulser, LeachBeam (class 6, 1 to 3 each); `WO_ROCKET_EXPLO` and the Bomb smoke ring are **decided procedural** | measure | per weapon, the pairs `particle-fill.md` already holds |
| 6 | HD | the wreck: `WO_SHIP_EXPLOSION` (c6 3), `WO_SHIP_DEATH_DAMAGE_PLUME` (c6 2), `WO_DEBRIS_FIRE` (c6 1, c7 1, `CAPPED_BARS`) | measure | the rival-wreck capture of `ship-destroy.md`, paired per effect |
| 7 | Pure | 7 wired effects: the collision sparks (every race), the wreck sparks, Quake, Missile, Plasma head; `pool_bars` names the absorb alone | measure | PPSSPP software renderer, one effect at a time; cheapest to settle (same strip law, `particle-bars.md`) |
| 8 | 2048, Omega | the collision spark pair, the weapon spark, the wreck explosion and plume, the weapons. All 13 of HD's far-bar files ship in both; five are white on both because only HD lists them, four Plasma files hold no streak on 2048 | measure | **checked, applies, not wired**: an HD pairing carries by lineage; own frames need Vita3K (2048); shadPS4 race shots are untrusted (Omega) |
| 9 | all | effects with no trigger (HD 29, 2048 32, Omega 66, Pure 4) | measure | none until a trigger is recovered: they draw nothing today |

## Next Steps

1. HD row 2, MILD: a frame with the rival's nozzle in view (see the row). Kind: capture, then wire one line. 1 hour with the RPCS3 setup running (cold walk 4 min, state `hd-racebox-talons-venom-weapons-grid-rpcs3-20683`).
2. Isolate the wreck effects: the hit-state controls are done (`pob.md`, "The HD hit fire"); the wreck
   frames show orange fireballs, so which wreck dash is white is open. Render with one effect listed at
   a time, locally, and compare. 30 minutes.
3. Pure row 6: one pair per effect on PPSSPP, the collision spark first. Half a day.

The stretch law (particles elongating with age and speed) is a separate lane (`spark-trail`); this thread
changes no draw code.
