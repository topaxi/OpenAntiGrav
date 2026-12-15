---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-15
summary: "2048 bodies and ribbons draw; open: rim-glow set (with Omega), unread triggers, HD/Omega launch element, GXP-read smoke frame 2"
categories: [gameplay]
size: L (55)
difficulty: medium (50)
---

# 2048's weapon bodies and several effects are not drawn

2048 draws its Rocket, Mine, Bomb, muzzle flash, plasma shells, cockpit
shield sphere and weapon ribbons (Rocket smoke, Missile pair, LeachBeam strip; Omega's Rocket
and Missile ribbons too). The rim-glow bodies, the plasma bolt's head and several triggers are
still missing. The per-weapon picture is the "Visuals" table in
[weapon-lineage.md](../../docs/gameplay/weapon-lineage.md); the ribbon read is
[weapon-ribbons.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md). Do not
copy them here.

## What is settled

- **Root and names** are read off 2048's constructors: all go through `0x8120c3b4`, `Data/Weapons`
  below mode `0x17`, else `Data/Weapons2048`
  ([weapon-models.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md)).
- **The builder exists** for the rest: `oag_raceplay::load::weapon_models` builds Vita models.
- **2048's Missile has no ball heads in its own events**: the executable builds them only below
  mode `0x17`, so `missile_head` is absent there, not held back. The LeachBeam ball is the same:
  `WO_LEACHBEAM_BALL` takes its place.

## Open

Lanes in order. Sizes are estimates, confidence in brackets.

1. **Rim-glow bodies, one lane for both titles** (L (40), hard (50)). Plasma ball, bomb blast set,
   LeachBeam ball, Missile head. They build and draw wrong on Omega because
   `oag_mesh::mesh::rcs::rim_glow` fingerprints PS3 programs only. Needs the GXP and GCN
   programs identified. 2048's draw of them has not been tried.
2. **Triggers, RE first** (M (40), medium (40)). `hit_spark`, `leach_hit_spark`, `bomb_rays`,
   `bomb_glow`: what raises each on 2048 is unread. Do not fire them on a guess. 2048's
   `WO_LEACHBEAM_BALL` is now read (the ball in 2048's own events, `0x811ebda8`) and not fired.
3. ~~Missile explosion model~~ landed 2026-12-15: `oag_2048` names none; the blast keeps its streaks and
   its light (whether the light also runs in 2048's own events was not read). No race this project
   starts on 2048 is below mode `0x17`, so no HD-mode case exists to keep it for.
4. ~~The pool colour~~ landed 2026-12-15 for the pair and the streaks on HD, 2048 and Omega
   (`MissileTrail::colours`). Open: an original frame of HD's in-flight pair to pair against (none is
   kept; RPCS3 grab with `grab_with_clock`, [weapon-ribbons.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md)).
5. **Small ribbon leftovers** (S (40), medium (40)). The LeachBeam launch element draws on 2048
   (landed 2026-12-15, trigger and cadence read, blend chosen); HD's and Omega's `+0xa0`/`0x017445d0`
   copy is not wired (their push unread). Still open: the Rocket smoke's frame 2 and the strip's
   motion are inherited from HD, not read off 2048's GXP; the cockpit shield sphere was not seen
   in a headless internal-view capture, before or after its path changed.

Already owned by other threads, not repeated here: Plasma triggers
(`hd-plasma-visual-leftovers.md` item 8), absorb shell and burst
(`the-weapon-absorb-effect-plays-in-no-title.md`), shield shell and palette
(`omega-2048-shield-shell-and-palette.md`), Detonator explosions and EMP light
(`../gameplay/detonator-2048-and-omega-parity-is-deferred.md`), Quake leftovers
(`../gameplay/quake-craft-open-leads.md`).

## Next Steps

1. Lane 1 (rim-glow) for 2048 and Omega together.
2. Item 5 leftovers: the HD/Omega launch push, the smoke frame 2.
