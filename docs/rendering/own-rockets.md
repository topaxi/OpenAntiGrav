# Our own rocket effect for Pulse and Pure

An opt-in extra of this project's, **not the original's**: the official mod `oag.rocket-fx` (**Smoke Trail Rockets**,
MODS page, off by default, takes effect the next race) plays a rocket effect of ours in place of the flare and the
blasts Pulse's or Pure's disc authors. It is a sanctioned exception to "never invent what the assets author": the
effect is authored here and reads **no byte from any disc**, so it works with only a Pulse or Pure disc present.
The mod's `titles` are Pulse and Pure, so HD, 2048 and Omega neither list nor play it.

**The mod is cosmetic**: it changes the picture and nothing a race computes. That is why it carries no
`fallback/` entries (below): no weight in the LAN or online fingerprint, no replay that refuses without it.

Until 2026-11-30 it was the setting `graphics.own_rockets` (GRAPHICS ADVANCED). A settings file that still carries
the key loads, ignores it and drops it on the next rewrite; the mod is not switched on for it.

Wipeout HD's rocket is the reference for *which* elements exist and how they read in motion (a rocket with a lit
tail, a pale smoke trail that outlives it, a flash at the muzzle, a fireball with sparks and smoke where it lands).
The look is Pulse's: additive round glows in Pulse's white-yellow to orange to deep red fire range, and chunky
flat puffs for smoke and fire, as its own `.pob` sprites are. Nothing of HD's is copied: no ribbon, no HD texture.

## What it is made of

- **Three effect files** in the mod ([`official-mods/own-rockets/fx/`](https://github.com/OpenAntiGrav/official-mods/tree/main/own-rockets)),
  written in the format a mod's effect is ([mod-effect.md](../formats/mod-effect.md)) and played by the same
  `oag_fx::psys::System` the disc's `.pob` effects play through. Each takes over one trigger through the manifest's
  `[effects]` `as` ([mods.md](../tools/mods.md#effects-that-take-over-a-trigger-effects-with-as)):

  | File (`own-rockets/fx/`) | `as` | Emitters |
  | --- | --- | --- |
  | `OAGRocketFlight.toml` | `rocket-flare`, riding the rocket | `launch-flash`, `launch-sparks` (once, at the muzzle), `core`, `halo`, `flame`, `smoke`, `smoke-b` (looping) |
  | `OAGRocketImpactTrack.toml` | `track-blast` | `flash`, `fireball`, `core`, `sparks`, `smoke` |
  | `OAGRocketImpactCraft.toml` | `craft-blast` | the same five |

- **Four puff sprites**, `own-rockets/fx/OAGRocketPuff1..4.oagmask`: 64 x 64 alpha masks drawn by the mod's
  `src/gen_puffs.py` from value noise (a disc with a wandering edge, dense inside, clear at the border). The smoke
  trail alternates two of them, the fireball and the impact smoke use the other two. The glows (flash, core, halo,
  flame, sparks) use the particle shader's own round profile and name no texture. They are ordinary files of the
  mod, not `fallback/` entries: a mod with fallback entries is a race changer, in
  the LAN and online fingerprint and demanded by a replay recorded with it
  ([ADR-0100](../architecture/adr/0100-a-mod-carries-fallback-entries.md)), and a cosmetic mod should be none of
  that. With `network-races = false` instead, online races would have drawn the disc's rockets.
- **The projectile** is the disc's own `Rocket.vex`, as before: the model is the rocket, not part of the effect.
- **The launch flash** is the flight effect's two one-shot emitters: every emitter starts when the effect is
  attached, which is the tick the rocket leaves the muzzle, so no new trigger was needed.
- **The trail** needs no ribbon. The flight effect's frame points `+Y` along the rocket's velocity (the Rocket's
  measured flare frame, `docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md`), a negative `speed` throws a
  particle back along the flight line, and a particle stays in the world where it was put. Flame and smoke puffs are
  spread over the gap a rocket covers in one tick (3.7 units at the Venom class's 800 km/h) by a signed speed under heavy drag. When the
  rocket is gone the effect is released: emission stops and the smoke finishes its own life (about a second).

## Wiring

- The mod's manifest is the whole of it: `titles = ["wipeout-pulse", "wipeout-pure"]`, `default-enabled = false`
  and three `[effects]` entries with an `as`. The engine names no mod and keeps no rocket code of its own.
- A race reads the claims of the enabled mods for the craft's title and platform
  (`oag_source::layers::Layering::effect_claims`) and `oag_raceplay::taken_effects` places each file in the race's
  effect library after every title and module effect (no sprite already on the sheet moves) and puts it on its
  trigger with `EffectHandles::lending`. A file that does not load is named in the loader report and its trigger
  keeps the disc's effect.
- With the mod off nothing is read, no library entry is added, no report line is written and no trigger moves.
- Render-side only. The rocket's law, timing, damage and the screen flash a detonation starts are what they were.
  The mod counts for nothing in the LAN or replay identity, and a network race draws it for the player who has it
  on.

## Evidence

Captures: `oag-game <image> --race --mode single_race --give rocket --no-audio --size 960x544 --input-script F
--ticks T --screenshot out.png`, `F` holding `cross` and pressing `square` on ticks 420 and 421 (the volley leaves
at tick 422), a settings file with `[mods] enabled = ["oag.rocket-fx"]` for "on" (the captures below the table
were first taken with the setting this mod replaced). Pulse USA is Talon's Junction, Pure USA
its default circuit, both from the back of the grid, so the volley meets the wall or the pack about a second later.

- **The mod draws what the setting drew** (2026-11-30). The same eleven ticks on Pulse USA and Pure USA, taken
  with the binary before the change and the setting on, and with the binary after and the mod on: all 22 frames
  compare pixel-identical (`compare -metric AE` reads 0; the PNG files differ only in their metadata). The same
  command on a setting-on against setting-off pair reads thousands of differing pixels. Pulse PS2 EU at ticks 445
  and 480: 0 differing pixels against the setting, and a clear difference against the mod off. With the mod off
  and `[graphics] own_rockets = true` still in the settings file, all 22 frames are byte-identical to the old
  binary's with the setting off.
- **Off is byte-identical.** Eleven ticks (423 to 560: launch, flight, impact, smoke gone) on Pulse USA and Pure
  USA, captured with the binary before the change and the one after with the setting off: all 22 PNGs compare
  equal with `cmp`.
- **On, as a player sees it (chase camera, 960 x 544), beside HD and the disc's own effect at the same ticks:**

  | Phase | HD (ours rendering HD's disc) | Pulse, disc effect | Pulse, ours | Pure, disc effect | Pure, ours |
  | --- | --- | --- | --- | --- | --- |
  | Launch (tick 423 to 436) | white ribbons leave the nose | an orange fire wash over the road | a warm flash at the nose, then three pale trails leaving it | three dark dots, no flash | a pale flash, then one bright streak ahead of the nose (the three trails overlap from behind) |
  | Flight (445 to 460) | three white ribbons to the vanishing point | a fire trail the length of the flight | three lumpy pale smoke trails with an orange head each | dots, nothing behind them | pale trails with orange heads at the pack |
  | Impact (470 to 500) | a white flash, orange sparks, dark smoke | a large orange fireball with dark chunks | a yellow-white heart, a lumpy orange fireball, sparks, grey smoke that thins over 1.5 s | a spark burst on a craft; nothing on a wall | the same fireball, sparks and smoke, on a wall too |

- **What a player would still say.** On Pulse the disc's own flare is a longer, hotter fire trail than ours: ours
  trades fire for smoke, HD's way. From far behind, a rocket's orange head is a few pixels. On a bright road the pale
  smoke has little contrast for its first half second (Talon's Junction's start straight, Pure's grid). From the
  chase camera the firing craft flies through its own trails. Pure's three trails merge into one streak until they
  fan out.
- **The first version drew next to nothing**, and passed its tests: the flame and smoke were authored at a hull's
  scale (half-size 0.6) with the round default sprite, and at chase distance they were a few faint pixels. The
  sizes and the puff sprite came from reading captures, not from the numbers.
- Tests: `taken_effects::tests` (each form of `as` lends its effect to its trigger; the mod's own picture first;
  a missing file leaves the disc's effect), `own_shield_ground_truth` (`rockets_are_the_discs_or_ours` on Pulse PSP,
  Pulse PS2 and Pure PSP on the loads that file already makes, with the official mod: off holds none of it, on plays
  it on each trigger with every sprite placed; HD loads none), `mods_effect_takeovers` (ships off, the three
  triggers on Pulse and Pure alone, no weight in the LAN identity), and the mod's manifest and effect files in
  `shipped_schema`.

## Open

- **A hotter fire tail** would need a streak emitter along the flight line; the effect format has billboards only.
- **Smoke is unlit and unsorted against other particles.** It is one tone whatever the circuit's light, and a puff
  in front of a flame draws by the stage's instance order, not by depth.
- **The Missile, Mine and the other weapons keep the disc's effects.** Only the Rocket's three triggers move.
- **Opponents' rockets** use the same triggers, so they draw ours too; no capture of one fired at the player was
  taken.
- **Pulse PS2** takes the same files (the disc test covers its load); the two PS2 frames above compare it with the
  setting, not with HD.
- **Cross-title check (CLAUDE.md "2048 and Omega")**: checked, differs. HD draws its own ribbon and effects, and
  2048 and Omega are its lineage, so the mod's `titles` leave them out. Not wired for them by design.
