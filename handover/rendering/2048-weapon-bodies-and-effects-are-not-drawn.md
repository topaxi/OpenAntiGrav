---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-13
summary: "2048 weapon bodies draw from Data/Weapons2048; still missing: trails, rim-glow set (with Omega), triggers, small wiring"
categories: [gameplay]
size: L (55)
difficulty: medium (50)
---

# 2048's weapon bodies and several effects are not drawn

2048 draws its Rocket, Mine, Bomb, muzzle flash, plasma shells and Missile explosion from
`Data\Weapons2048` (`oag_2048::weapons`). The rim-glow bodies, the trails, the plasma bolt's head
and several triggers are still missing. The per-weapon picture is the "Visuals" table in
[weapon-lineage.md](../../docs/gameplay/weapon-lineage.md); do not copy it here.

## What is settled

- **Root and names** are read off 2048's constructors: all go through `0x8120c3b4`, `Data/Weapons`
  below mode `0x17`, else `Data/Weapons2048`
  ([weapon-models.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md)).
- **Lane 1 landed** (2026-12-13), Omega check: ported.
- **The builder exists** for the rest: `oag_raceplay::load::weapon_models` builds Vita models.

## Open

Lanes in order. Sizes are estimates, confidence in brackets.

1. **Trails and ribbons** (M (40), medium (45)). `rocket_trail`, `missile_trail`, `missile_head`,
   `leach_strip`. HD draws them; 2048 ships `data/ribboneffects`. Omega's leach strip drew too
   faint to see, so judge it from a screenshot. Missile ribbons:
   `hd-furys-weapons-draw-pulses-fallbacks-not-their-own-models.md`.
2. **Rim-glow bodies, one lane for both titles** (L (40), hard (50)). Plasma ball, bomb blast set,
   LeachBeam ball, Missile head. They build and draw wrong on Omega because
   `oag_mesh::mesh::rcs::rim_glow` fingerprints PS3 programs only. Needs the GXP and GCN
   programs identified. 2048's draw of them has not been tried.
3. **Triggers, RE first** (M (40), medium (40)). `hit_spark`, `leach_hit_spark`, `bomb_rays`,
   `bomb_glow`: what raises each on 2048 is unread. Do not fire them on a guess.
4. **Small wiring** (S (60), easy (50)). HD's `WO_ROCKET_FIRE` launch bars (checked, applies, not
   wired). The comment on `oag_2048::race::DETONATOR_OBJECTS` calls its `Data\Weapons` chosen; it is
   read now (Detonator is mode `0xe`, `weapon-models.md`), so relabel it.
5. **Seen while wiring** (S (60), easy (55)). The muzzle flash model blends alpha-over (chosen: the
   Vita blend factors are unread, the plasma shells too) and reads dim brown-orange. On several
   craft it sits under the wing, where their `cannon_flash` locators are; unchecked against the
   original. The race loads `Data\Weapons\vr_shield_cockpit` although a mode `>= 0x17` takes
   `Data\Weapons2048` ([shield.md](../../docs/ghidra/functions/vita-2048-eu-v104/shield.md)).

Already owned by other threads, not repeated here: Plasma triggers
(`hd-plasma-visual-leftovers.md` item 8), absorb shell and burst
(`the-weapon-absorb-effect-plays-in-no-title.md`), shield shell and palette
(`omega-2048-shield-shell-and-palette.md`), Detonator explosions and EMP light
(`../gameplay/detonator-2048-and-omega-parity-is-deferred.md`), Quake leftovers
(`../gameplay/quake-craft-open-leads.md`).

## Next Steps

1. Lane 1 (trails), judged from screenshots.
2. Lane 2 (rim-glow) for 2048 and Omega together.
