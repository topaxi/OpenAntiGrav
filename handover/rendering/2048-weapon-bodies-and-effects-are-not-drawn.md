---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-17
summary: "Glow bodies landed on Omega and are absent in 2048's own events; open: hit and bomb triggers, Omega's plasma sphere, small ribbon leftovers"
categories: [gameplay]
size: M (55)
difficulty: medium (50)
---

# 2048's weapon bodies and several effects are not drawn

2048 draws every body and ribbon its own events build, and raises the LeachBeam's balls and the
Plasma's one burst. Omega draws the glowing bodies through its own programs. Several triggers and one
Omega body are left. The per-weapon picture is the "Visuals" table in
[weapon-lineage.md](../../docs/gameplay/weapon-lineage.md); do not copy it here.

## What is settled

- **Root and names** are read off 2048's constructors: all go through `0x8120c3b4`, `Data/Weapons`
  below mode `0x17`, else `Data/Weapons2048`
  ([weapon-models.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md)).
- **2048's own events build no glowing body at all**: no plasma head or shells, no bomb blast set, no
  missile heads, no LeachBeam ball
  ([weapon-models.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md), "The bodies
  only an HD-lineage mode builds"). Their GXP programs are read there and not drawn.
- **`WO_LEACHBEAM_BALL` is wired** as read
  ([leach-balls.md](../../docs/ghidra/functions/vita-2048-eu-v104/leach-balls.md)).
- **Omega's glow programs** are read and wired
  ([hd-unlit-programs.md](../../docs/rendering/hd-unlit-programs.md), "The weapon glows on Omega").

## Open

Lanes in order. Sizes are estimates, confidence in brackets.

1. **Triggers, RE first** (M (40), medium (40)). `hit_spark`, `leach_hit_spark`, `bomb_rays`,
   `bomb_glow`: what raises each on 2048 is not settled. Do not fire them on a guess. Already seen on
   the way: at mode `0x17` and up `WO_BOMB_RAYS` is raised by the blast's update once its age is over
   0.0 (`0x811da602`) and `WO_BOMB_SMOKERING` at `0x811da942`; the blast lives 1.5 s.
2. **Three LeachBeam effects whose triggers are read and not wired** (S (60), easy (60)):
   `WO_LEACHBEAM_LAUNCH`, `_HIT_TARGET`, `_BREAK`
   ([leach-balls.md](../../docs/ghidra/functions/vita-2048-eu-v104/leach-balls.md)).
3. **The pool a Plasma hit fills on 2048** (S (40), medium (40)): `0x81031a74` writes a 24-slot timed
   table at `0x816a4478`; find its reader. It is the only thing in the detonation not drawn.
4. **Omega's plasma sphere and Missile explosion programs** (M (50), medium (50)). The base programs
   are read; which lit variant a race binds for a weapon is not. The sphere's violet film at the edge
   of a Plasma hit is the visible part.
5. **Small ribbon leftovers** (S (40), medium (40)). The LeachBeam launch element draws on 2048
   (landed 2026-12-15, trigger and cadence read, blend chosen); HD's and Omega's `+0xa0`/`0x017445d0`
   copy is not wired (their push unread). Still open: the Rocket smoke's frame 2 and the strip's
   motion are inherited from HD, not read off 2048's GXP; the cockpit shield sphere was not seen
   in a headless internal-view capture, before or after its path changed.
6. **Two findings on HD** (S (40), medium (40)), both would move HD's frames: both recompiles read the
   ball's noise at `4v` where HD's reading has `v`, and HD builds four LeachBeam balls where one is
   drawn.

Already owned by other threads, not repeated here: Plasma triggers
(`hd-plasma-visual-leftovers.md` item 8), absorb shell and burst
(`the-weapon-absorb-effect-plays-in-no-title.md`), shield shell and palette
(`omega-2048-shield-shell-and-palette.md`), Detonator explosions and EMP light
(`../gameplay/detonator-2048-and-omega-parity-is-deferred.md`), Quake leftovers
(`../gameplay/quake-craft-open-leads.md`).

## Next Steps

1. Item 1, the four triggers.
2. Item 2 in the same lane: same functions, already read.
