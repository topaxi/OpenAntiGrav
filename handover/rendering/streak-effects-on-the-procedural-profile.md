---
status: measure
titles: [hd, 2048, omega, pure]
updated: 2026-12-03
summary: "57 HD, 47 2048, 107 Omega and 8 Pure effects draw streaks on the white profile; each needs a matched capture; Pure's collision sparks are done."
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

Counts: HD 57 effects (28 wired), 2048 47 (15), Omega 107 (41), Pure 8 (4; the two collision sparks drew the bar on 2026-12-03). **Nothing here is
`ready-to-wire`: wiring is per effect against a matched capture of the original** (the list fields' own
rule), and no frame of these has been paired. Rows are ranked by how often the trigger fires in an
ordinary race (contacts, then hit and pickup effects, then weapons, then wrecks; the basis per effect
is in `pob.md`, "Ranked by exposure"):

| Row | Title | Effects | Status | The capture that decides |
| --- | --- | --- | --- | --- |
| 1 | HD | contacts: `WO_SHIP_COLL_SPARK_NODAMAGE` (c6 1, c7 1), the circuits' `WO_BLUE_WELDER` (c7 1) | measure | a cage or floor contact and a welder, each on the original |
| 2 | HD | the damage states `WO_DAMAGE_MODERATE`, `_MILD`, `_CRITICAL` (class 6; CRITICAL's one emitter is the white block at the nozzle and also needs `SPRITES`) | measure | RPCS3 rival struck below 40 shield, hulls a width apart, against `hd-hit-posed-pair.py --shield-percent 30` |
| 3 | HD | `WO_WEAPON_ABSORB` (c6 1), `WO_SHIP_SPARK_DAMAGE_WEAPON` (c6 3), `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` (c6 2) | measure | an absorb, a Cannon hit, a LeachBeam drain, each on the original |
| 4 | HD | `WO_PLASMA_CHARGING`'s class 7 `sparks`: the only streak inside an effect already on the far bar that no list reaches | measure | the Plasma pairing of `plasma.md`, capped bar on this emitter |
| 5 | HD | weapons: Mine and Detonator blasts, Cannon, Missile, Quake, Shuriken, Repulser, LeachBeam (class 6, 1 to 3 each); `WO_ROCKET_EXPLO` and the Bomb smoke ring are **decided procedural** | measure | per weapon, the pairs `particle-fill.md` already holds |
| 6 | HD | the wreck: `WO_SHIP_EXPLOSION` (c6 3), `WO_SHIP_DEATH_DAMAGE_PLUME` (c6 2), `WO_DEBRIS_FIRE` (c6 1, c7 1, `CAPPED_BARS`) | measure | the rival-wreck capture of `ship-destroy.md`, paired per effect |
| 7 | Pure | 4 wired effects: the wreck sparks (c7 1), Quake (c6 2), Missile bounce and explosion (c7 1 each). **Done 2026-12-03**: the two collision sparks (damage c6 2 + c7 1, no-damage c6 2) and the Plasma head (c6 1), `pool_bars` and `capped_bars` | measure | the original's GE list holds each one's strips (`particle-bars.md`, "Live"); Plasma head: wired on the picture 2026-12-03 (the arc-length metric did not separate it); Quake: bar nearer on count, level on hue, ours too strong either way; Missile: ours' missile must reach a wall; wreck sparks: the rival's wreck is too small and far in ours' frame |
| 8 | 2048, Omega | the collision spark pair, the weapon spark, the wreck explosion and plume, the weapons. All 13 of HD's far-bar files ship in both; five are white on both because only HD lists them, four Plasma files hold no streak on 2048 | measure | **checked, applies, not wired**: an HD pairing carries by lineage; own frames need Vita3K (2048); shadPS4 race shots are untrusted (Omega) |
| 9 | all | effects with no trigger (HD 29, 2048 32, Omega 66, Pure 4) | measure | none until a trigger is recovered: they draw nothing today |

## Next Steps

1. HD row 2: pair a CRITICAL rival (2026-11-25's attempt could not frame it: `particle-triggers.md`,
   "A second Missile film"), then list the three damage effects and `WO_DAMAGE_CRITICAL` in `SPRITES`.
   Kind: capture, then wire. 2 to 3 hours with the RPCS3 setup running.
2. Isolate the wreck effects: the hit-state controls are done (`pob.md`, "The HD hit fire"); the wreck
   frames show orange fireballs, so which wreck dash is white is open. Render with one effect listed at
   a time, locally, and compare. 30 minutes.
3. Pure row 7: settle Quake's strength, a Missile that reaches its wall, and the wreck sparks on a near wreck (`particle-bars.md`, "Not wired").
   Kind: capture, then wire. 3 to 4 hours (recipes: `scripts/psp-pure-contact-frames.py --spawn`,
   `psp-pure-weapon-fire.py --dump-at`, `psp-pure-contact-ours.py`; weapon pairs press **square**).
4. Pure's no-damage collision spark takes no severity scale (`rocket-and-collision-fx.md`, "The severity scale"): ours scales every
   `HitSpark` and the floor and craft-contact callers. Kind: read, then wire. 1 hour.
5. Ours lacks the original's large purple charge disc and violet glow around the Plasma head (the head's other emitters are muted on Pure; the
   pair frames show a dark disc about 40 px across and a glow). No work taken here.

The stretch law (particles elongating with age and speed) is a separate lane (`spark-trail`); this thread
changes no draw code.
