---
status: measure
titles: [hd, pulse, 2048, omega, pure]
updated: 2026-12-08
summary: "41 HD, 43 2048, 91 Omega, 8 Pure effects streak on the white profile; each needs a capture, a trigger or a size read."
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

Counts: HD 41 effects (11 triggered), 2048 43 (11), Omega 91 (25), Pure 8 (4; the two collision sparks drew the bar on 2026-12-03). **Nothing here is
`ready-to-wire`: wiring is per effect against a matched capture of the original** (the list fields' own
rule), and no frame of these has been paired. Rows are ranked by how often the trigger fires in an
ordinary race (contacts, then hit and pickup effects, then weapons, then wrecks; the basis per effect
is in `pob.md`, "Ranked by exposure"):

| Row | Title | Effects | Status | The capture that decides |
| --- | --- | --- | --- | --- |
| 1 | HD | contacts: `WO_SHIP_COLL_SPARK_NODAMAGE` **wired** 2026-12-03 (`ship-collision-fx.md`, "The no-damage spark against the original"; its root template quad is open); `WO_BLUE_WELDER` draws nothing on HD (`circuit_effects` unread) | closed for the spark | the welder waits on HD placed-effect loading (not a streak question) |
| 2 | HD | the damage states: `WO_DAMAGE_MODERATE` and `_CRITICAL` **wired** 2026-12-03 (far bar, CRITICAL also `SPRITES`; CRITICAL captured on the original, `pob.md`, "The HD hit fire"); `_MILD` **decided, stays procedural** (the original's nozzle shows no distinguishable difference, `pob.md`) | closed | - |
| 3 | HD | `WO_WEAPON_ABSORB`, `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` and `WO_SHIP_SPARK_DAMAGE_WEAPON` **wired** 2026-12-03 (`ship-collision-fx.md`, "The Cannon's craft hit against the original") | closed for HD | Omega's HD-layout copy of the Cannon spark has the same three class-6 emitters (checked, applies, not wired); the `particles2048` copies differ; neither is paired (row 8) |
| 5 | HD | weapons: `WO_QUAKE`, `WO_MINE_EXPLO`, `WO_MISSILE_HEAD` **wired** 2026-12-03; Missile bounce and LeachBeam absorb **wired** 2026-12-03 (HD's stepped size, `particle-channels.md`); decided or unpaired: Detonator mine and bomb blasts (worse on the pair, or no pair), LeachBeam charging and energy (nothing bound), Shuriken and Repulser (HD never fires them); `WO_ROCKET_EXPLO` and the Bomb smoke ring **decided procedural**; `WO_CANNON_SPARKS` **wired** 2026-12-04 | measure | `particle-fill.md`, "The weapon effects' streaks against the original"; the Next Steps below |
| 6 | HD | the wreck: `WO_SHIP_EXPLOSION`, `WO_SHIP_DEATH_DAMAGE_PLUME`, `WO_DEBRIS_FIRE` **wired** 2026-12-03 against two RPCS3 wreck films (`pob.md`, "The wreck against the original"); the blast carries twice the wreck's velocity since 2026-12-04, on HD, Omega and 2048 | closed except the plume `sparks` length | Next Step 1 |
| 7 | Pure | 4 wired effects: the wreck sparks (c7 1), Quake (c6 2), Missile bounce and explosion (c7 1 each). **Done 2026-12-03**: the two collision sparks (damage c6 2 + c7 1, no-damage c6 2) and the Plasma head (c6 1), `pool_bars` and `capped_bars` | measure | the original's GE list holds each one's strips (`particle-bars.md`, "Live"); Plasma head: wired on the picture 2026-12-03 (the arc-length metric did not separate it); Quake: bar nearer on count, level on hue, ours too strong either way; Missile: ours' missile must reach a wall; wreck sparks: the rival's wreck is too small and far in ours' frame |
| 8 | 2048, Omega | **Done 2026-12-03** (`streak-lineage`): HD's streak effects that either title ships with a trigger draw bars: 2048 the collision spark pair, the Plasma collapse and the Rocket flare; Omega those plus the absorb, Plasma head and expand and the Rocket track blast (`pob.md`, "The 2048 and Omega check"). Open: `WO_BOMB_RAYS` and the damage states have no trigger on either; 2048's draw is HD's law by lineage (its executable unread) and only the contact spark was framed; the Quake and Mine blast on Omega are listed too (2026-12-03, `omega-effects-sync`, unpaired); ours shows two or three streaks where the original's contact shows about a dozen (cause unread); `--pose-spark` panics on 2048 (the hull has no hit-spark anchors) | measure | the contact spark's count: matched poses and a count of ours' live particles, or the spawn read in 2048's executable |
| 9 | all | effects with no trigger (HD 29, 2048 32, Omega 66; **Pure 4 read and two wired 2026-12-08**: `WO_TRACK_ROCK_DEBRIS` (Rocket track hit) and `WO_QUAKE_VR` (Quake on a `<VrFx>` circuit) have triggers, live on PPSSPP, `psp-pure-usa/particle-spawn-census.md`; `WO_QUAKE_NEW_ROCKS` and `WO_VR_ENV_SPARK` are never spawned) | measure | none until a trigger is recovered: they draw nothing today |

## Next Steps

0. Pickup state 8 (HUD "Machine Gun", damage 5, a green shell for seconds) is not the Cannon (state 3 is) and
   is unidentified. Kind: capture. 30 minutes.
1. The wreck's leftovers (`pob.md`, "The blast carries the wreck's velocity"): the death plume's `sparks` are
   0.42 long in ours against 0.9 to 4.5; a moving anchor changes nothing and a carried velocity of once or twice
   reads 0.52 and 0.60, so it is not velocity: read how `PartRender` builds its previous point for an attached
   instance (and whether the attached matrix's motion reaches the instance). The explosion `SPARKS` 2.2x quad
   count at tick 4 is unexplained. Kind: read, then capture. 1 to 2 hours. 2048 and Omega: the carry is ported,
   no frame of either taken.
13. The Rocket wall blast's direction (`particle-fill.md`, "A Rocket on the wall paired"): HD hands the blast the
   rocket's velocity reflected about the hit normal (`Rocket_Update` `0x001246e0`-`0x00124738`), ours none. Open:
   the magnitude (read as `1.0` with no `1/60`, which would be 60x the other writers' unit); read `r1+0x84` and
   the unit of instance `+0x160` for this instance, or probe it live, then carry the hit normal in the track-hit
   event and pair on `rocketwall1`/`rocketwall2`. The volley's wall placement (ours narrower and tighter) is a
   separate `oag-weapons` projectile question. Kind: read, then wire. Half a day. Omega and 2048 unread.
2. Pure row 7: settle Quake's strength, a Missile that reaches its wall, and the wreck sparks on a near wreck (`particle-bars.md`, "Not wired").
   Kind: capture, then wire. 3 to 4 hours (recipes: `scripts/psp-pure-contact-frames.py --spawn`,
   `psp-pure-weapon-fire.py --dump-at`, `psp-pure-contact-ours.py`; weapon pairs press **square**).
3. Pure's no-damage collision spark takes no severity scale (`rocket-and-collision-fx.md`, "The severity scale"): ours scales every
   `HitSpark` and the floor and craft-contact callers. Kind: read, then wire. 1 hour.
4. Ours lacks the original's large purple charge disc and violet glow around the Plasma head (the head's other emitters are muted on Pure; the
   pair frames show a dark disc about 40 px across and a glow). No work taken here.
5. The stepped size is wired for HD, Omega, Pulse and Pure (`docs/ghidra/functions/psp-pure-usa/particle-channels.md`); left
   open: the same step on the alpha, roll-rate and frame-rate lanes (ours still reads their keys at the age). Kind: pair,
   then wire. 2 hours for alpha on HD (re-run the bounce/absorb films' alpha).
   Pure updates its particles about 30 times a second (`0.03337` s a step) and ours 60: stepped at the original's length
   ours matches to `0.004` on one boot, at 60 Hz it is off by up to `0.41` just past a short segment. Decide whether Pure's
   particles step at 1/30, its own game rate (a departure from the fixed 60 Hz step of ADR-0007), and check the step on HD
   and Omega films too. Kind: decision, then wire. 2 to 3 hours.
   Also from that read, unmeasured: on Pulse a constant or random size block looks unscaled by the severity
   (`particle-channels.md`, "Not read or not wired"); read `ParticleSystem_DrawParticle` for it, then probe `+0x70` on a
   hit spark. Kind: read, then capture. 1 hour.
6. Every title plays out of its original's shared particle pool (`docs/ghidra/functions/ps3-hdfury-eu/particle-pool.md`).
   Open: a block of 32 per instance, per-instance authored caps, per-instance draw order and the 64 child emitter states
   against HD's 1024 handles are not modelled (the Detonator bomb's `Trail_Ribbon` hits the 64); the Pulse PS2 allocator is
   unread; the 2048 and Omega EMP's longer-lived sparks have no frame of either original, and their GPU cost on an
   integrated GPU is unmeasured. Kind: wire (child states), capture (2048 EMP on Vita3K). 2 hours each.
7. The Quake's fire is 26 % saturated pixels in the original against 0.2 to 2 % in ours at the same age: pose a pair
   (`rpcs3-hd-particle-ring.py` records no camera; take one with `rpcs3-hd-rocket-film.py`'s camera read) and isolate bloom,
   additive gain and draw order. Kind: capture, then read. 2 hours.
8. The Missile head's `sparks_out` is 0.35x on one free-flight frame and ours carries no firer velocity into it
   (`particle-fill.md`, "The weapon effects' streaks against the original"): read the `+0x4d0` inherit on the head's spawn and film
   a second free flight. Kind: read, then capture. 1 to 2 hours.
9. The Detonator blasts: find why `hd-detonator-talons-cannon-volley`'s original holds no `Trail_Ribbon` where ours does
   (the dead mine variant, or the blast's age), then re-score. Kind: capture. 1 hour.
10. 2048's streak count: on the collision spark pair filmed on Vita3K, ours draws 2 to 3 streaks where the original
   draws about 12. Unread whether the emit rate, the lifetime or the pool hands out fewer; film the same contact with
   `Psys` instance state read, then compare. Kind: capture, then wire. Half a day with item 11.
11. `--pose-spark` panics on 2048: the hit-spark anchor table is empty there, so posing a spark indexes nothing. Make
   the flag skip or refuse a title with no anchors, then fill 2048's anchors from its ship files. Kind: wire. 1 hour.
12. The triggers (row 9): HD 29 (opus, half day+), 2048 32 and Omega 66 read together (opus, a day), Pure 4 **read**
   (2026-12-08): wire `TrackBlast` = `WO_TRACK_ROCK_DEBRIS` on Pure (one table line, then the bar decided on a tunnel-state rocket pair:
   `psp-pure-weapon-fire.py 1 ... --skip 150` on `time-trial-vineta-vector-feisar-tunnel.ppst`) and `WO_QUAKE_VR` on `<VrFx>` circuits
   (substitute for `WO_QUAKE`, add it to `extents` and `quake_look`; pair a Quake on a Classic circuit with `psp-pure-weapon-fire.py 3`).
   Kind: wire, then capture. 2 hours. The other two stay unwired (nothing spawns them). Then one wire lane per title. Omega's 28 and 2048's 11 triggered but white effects are rows 8's
   continuation: a file comparison plus each executable, half a day each.

The stretch law (particles elongating with age and speed) is a separate lane (`spark-trail`); this thread
changes no draw code.
