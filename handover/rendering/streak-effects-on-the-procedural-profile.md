---
status: measure
titles: [hd, 2048, omega, pure]
updated: 2026-12-03
summary: "51 HD, 43 2048, 94 Omega, 8 Pure effects still streak on the white profile; each needs a capture or a trigger."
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

Counts: HD 51 effects (22 wired), 2048 43 (11), Omega 94 (28), Pure 8 (4; the two collision sparks drew the bar on 2026-12-03). **Nothing here is
`ready-to-wire`: wiring is per effect against a matched capture of the original** (the list fields' own
rule), and no frame of these has been paired. Rows are ranked by how often the trigger fires in an
ordinary race (contacts, then hit and pickup effects, then weapons, then wrecks; the basis per effect
is in `pob.md`, "Ranked by exposure"):

| Row | Title | Effects | Status | The capture that decides |
| --- | --- | --- | --- | --- |
| 1 | HD | contacts: `WO_SHIP_COLL_SPARK_NODAMAGE` **wired** 2026-12-03 (`ship-collision-fx.md`, "The no-damage spark against the original"; its root template quad is open); `WO_BLUE_WELDER` draws nothing on HD (`circuit_effects` unread) | closed for the spark | the welder waits on HD placed-effect loading (not a streak question) |
| 2 | HD | the damage states: `WO_DAMAGE_MODERATE` and `_CRITICAL` **wired** 2026-12-03 (far bar, CRITICAL also `SPRITES`; CRITICAL captured on the original, `pob.md`, "The HD hit fire"); `_MILD` **decided, stays procedural** (the original's nozzle shows no distinguishable difference, `pob.md`) | closed | - |
| 3 | HD | `WO_WEAPON_ABSORB` and `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` **wired** 2026-12-03; `WO_SHIP_SPARK_DAMAGE_WEAPON` (c6 3) undecided | measure | a Cannon hit confirmed off the rival's shield, with no contact spark in the ring (`particle-triggers.md`, "The LeachBeam hit spark against the original") |
| 5 | HD | weapons: Mine and Detonator blasts, Cannon, Missile, Quake, Shuriken, Repulser, LeachBeam (class 6, 1 to 3 each); `WO_ROCKET_EXPLO` and the Bomb smoke ring are **decided procedural** | measure | per weapon, the pairs `particle-fill.md` already holds |
| 6 | HD | the wreck: `WO_SHIP_EXPLOSION` (c6 3), `WO_SHIP_DEATH_DAMAGE_PLUME` (c6 2), `WO_DEBRIS_FIRE` (c6 1, c7 1, `CAPPED_BARS`) | measure | the rival-wreck capture of `ship-destroy.md`, paired per effect |
| 7 | Pure | 4 wired effects: the wreck sparks (c7 1), Quake (c6 2), Missile bounce and explosion (c7 1 each). **Done 2026-12-03**: the two collision sparks (damage c6 2 + c7 1, no-damage c6 2) and the Plasma head (c6 1), `pool_bars` and `capped_bars` | measure | the original's GE list holds each one's strips (`particle-bars.md`, "Live"); Plasma head: wired on the picture 2026-12-03 (the arc-length metric did not separate it); Quake: bar nearer on count, level on hue, ours too strong either way; Missile: ours' missile must reach a wall; wreck sparks: the rival's wreck is too small and far in ours' frame |
| 8 | 2048, Omega | **Done 2026-12-03** (`streak-lineage`): HD's streak effects that either title ships with a trigger draw bars: 2048 the collision spark pair, the Plasma collapse and the Rocket flare; Omega those plus the absorb, Plasma head and expand and the Rocket track blast (`pob.md`, "The 2048 and Omega check"). Open: `WO_BOMB_RAYS` and the damage states have no trigger on either; 2048's draw is HD's law by lineage (its executable unread) and only the contact spark was framed; ours shows two or three streaks where the original's contact shows about a dozen (cause unread); `--pose-spark` panics on 2048 (the hull has no hit-spark anchors) | measure | the contact spark's count: matched poses and a count of ours' live particles, or the spawn read in 2048's executable |
| 9 | all | effects with no trigger (HD 29, 2048 32, Omega 66, Pure 4) | measure | none until a trigger is recovered: they draw nothing today |

## Next Steps

0. Cannon hit: film one confirmed off the rival's shield with no contact spark (control: `--button l2`). Kind: capture. 1 hour.
1. Isolate the wreck effects: the hit-state controls are done (`pob.md`, "The HD hit fire"); the wreck
   frames show orange fireballs, so which wreck dash is white is open. Render with one effect listed at
   a time, locally, and compare. 30 minutes.
2. Pure row 7: settle Quake's strength, a Missile that reaches its wall, and the wreck sparks on a near wreck (`particle-bars.md`, "Not wired").
   Kind: capture, then wire. 3 to 4 hours (recipes: `scripts/psp-pure-contact-frames.py --spawn`,
   `psp-pure-weapon-fire.py --dump-at`, `psp-pure-contact-ours.py`; weapon pairs press **square**).
3. Pure's no-damage collision spark takes no severity scale (`rocket-and-collision-fx.md`, "The severity scale"): ours scales every
   `HitSpark` and the floor and craft-contact callers. Kind: read, then wire. 1 hour.
4. Ours lacks the original's large purple charge disc and violet glow around the Plasma head (the head's other emitters are muted on Pure; the
   pair frames show a dark disc about 40 px across and a glow). No work taken here.

The stretch law (particles elongating with age and speed) is a separate lane (`spark-trail`); this thread
changes no draw code.
