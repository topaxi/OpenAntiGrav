---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-13
summary: "2048 draws no weapon bodies: wire Data/Weapons2048 (rocket, mine, bomb, cannon, blasts), then trails, rim-glow set and triggers"
categories: [gameplay]
size: XL (60)
difficulty: medium (50)
---

# 2048's weapon bodies and several effects are not drawn

2048's `weapon_models` (`crates/2048/src/lib.rs`) names only `magstrip_pob` and `ghost_static`.
The Rocket, Mine, Bomb, Cannon round, Plasma ball and every blast model are `None`.
The per-weapon picture is the "Visuals" table in
[weapon-lineage.md](../../docs/gameplay/weapon-lineage.md); do not copy it here.

## What is settled

- **The models ship.** 2048's base `data.psarc` carries the `hd_*` set under both `Data/Weapons`
  and `Data/Weapons2048` (`.vex` plus `.rcsmodel`), and `Data/Weapons/Textures/Cannon_bolt.gxt`
  and `cannon_muzzle_flash.gxt` are there. The `v1.04` patch overrides some of both directories.
- **The folder follows the mode.** `GameMode_IsHdLineage` (`0x81000930`, mode `< 0x17`) picks
  `Data/Weapons` or `Data/Weapons2048`, read for the shield cockpit
  ([shield.md](../../docs/ghidra/functions/vita-2048-eu-v104/shield.md)) and for particles
  ([particle-paths.md](../../docs/ghidra/functions/vita-2048-eu-v104/particle-paths.md)).
  2048's own events are all `>= 0x17`, so `Data\Weapons2048` is the expected root, as
  `Data\Particles2048` already is for effects. No per-mode plumbing is needed for this.
  **Unread:** that the weapon model constructors use the same gate.
- **The builder exists.** `oag_raceplay::load::weapon_models` already builds Vita models
  (`mesh::rcs::psp2`), and Omega draws its set through it.

## Open

Lanes in order. Sizes are estimates, confidence in brackets.

1. **Bodies that should build as Omega's do** (M (60), medium (55)). Rocket, Mine, Bomb body,
   cannon muzzle flash plus a `CannonLook` on the `.gxt` textures, Plasma ring/sphere/halo,
   Missile explosion. First confirm the root and file names from 2048's own constructors.
   Table: a `crates/2048` twin of `crates/omega/src/weapons.rs`; update the `weapon_models.*`
   rows of weapon-lineage (`just check-weapon-lineage`). Omega check: it already draws these.
2. **Trails and ribbons** (M (40), medium (45)). `rocket_trail`, `missile_trail`, `missile_head`,
   `leach_strip`. HD draws them; 2048 ships `data/ribboneffects`. Omega's leach strip drew too
   faint to see, so judge it from a screenshot. Missile ribbons:
   `hd-furys-weapons-draw-pulses-fallbacks-not-their-own-models.md`.
3. **Rim-glow bodies, one lane for both titles** (L (40), hard (50)). Plasma ball, bomb blast set,
   LeachBeam ball, Missile head. They build and draw wrong on Omega because
   `oag_mesh::mesh::rcs::rim_glow` fingerprints PS3 programs only. Needs the GXP and GCN
   programs identified. 2048's draw of them has not been tried.
4. **Triggers, RE first** (M (40), medium (40)). `hit_spark`, `leach_hit_spark`, `bomb_rays`,
   `bomb_glow`: what raises each on 2048 is unread. Do not fire them on a guess.
5. **Small wiring** (S (60), easy (50)). HD's `WO_ROCKET_FIRE` launch bars (checked, applies, not
   wired). `DETONATOR_OBJECTS` picks HD's `Data\Weapons` by choice; re-check it against lane 1's root.

Already owned by other threads, not repeated here: Plasma triggers
(`hd-plasma-visual-leftovers.md` item 8), absorb shell and burst
(`the-weapon-absorb-effect-plays-in-no-title.md`), shield shell and palette
(`omega-2048-shield-shell-and-palette.md`), Detonator explosions and EMP light
(`../gameplay/detonator-2048-and-omega-parity-is-deferred.md`), Quake leftovers
(`../gameplay/quake-craft-open-leads.md`).

## Next Steps

1. Measure the gap first: run a headless 2048 race with `--no-audio` and `--give <weapon>` per
   weapon, and read the loader's report lines. That turns the `?` cells into a list.
2. Start lane 1.
