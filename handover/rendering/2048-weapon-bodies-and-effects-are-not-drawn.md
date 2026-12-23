---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-23
summary: "Bodies, hit, LeachBeam, Bomb and shockwave ring effects landed; open: small LeachBeam and ribbon leftovers, Omega's plasma sphere and shockwave rings"
categories: [gameplay]
size: M (55)
difficulty: medium (50)
---

# 2048's weapon bodies and several effects are not drawn

2048 draws every body and ribbon its own events build, and raises the effects of the LeachBeam, the
Plasma's burst, a weapon hit, the Bomb and the Mine, and the shockwave rings. Omega draws the glowing bodies
through its own programs. One Omega body and Omega's own rings are left. The per-weapon picture is the "Visuals" table in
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
- **The hit and Bomb triggers** are read and wired, and Pulse's locator sparks are absent on 2048
  ([bomb-and-hit-effects.md](../../docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md)).
- **Omega's glow programs** are read and wired
  ([hd-unlit-programs.md](../../docs/rendering/hd-unlit-programs.md), "The weapon glows on Omega").

## Open

Lanes in order. Sizes are estimates, confidence in brackets.

1. **Small LeachBeam differences** (S (60), easy (60)): the balls and strip of a beam cut in flight stay
   until its break, and the charging effect rides the held ball
   ([leach-balls.md](../../docs/ghidra/functions/vita-2048-eu-v104/leach-balls.md), "Read and not
   wired").
2. **Billboard roll and aspect on Omega and HD** (S (70), medium (60)): `Effects::rolled_quads` is on
   for 2048 only. Omega's original stretches and turns its billboards, HD's stretches them and its turn is unread
   ([particle-near-law.md](../../docs/ghidra/functions/vita-2048-eu-v104/particle-near-law.md), "The
   roll and the aspect"); it moves HD's paired frames, so it wants the pairs run beside it.
3. **Omega's plasma sphere and Missile explosion programs** (M (50), medium (50)). The base programs
   are read; which lit variant a race binds for a weapon is not. The sphere's violet film at the edge
   of a Plasma hit is the visible part.
4. **Small ribbon leftovers** (S (40), medium (40)). The LeachBeam launch element draws on 2048
   (landed 2026-12-15, trigger and cadence read, blend chosen); HD's and Omega's `+0xa0`/`0x017445d0`
   copy is not wired (their push unread). Still open: the Rocket smoke's frame 2 and the strip's
   motion are inherited from HD, not read off 2048's GXP; the cockpit shield sphere was not seen
   in a headless internal-view capture, before or after its path changed.
5. **Two findings on HD** (S (40), medium (40)), both would move HD's frames: both recompiles read the
   ball's noise at `4v` where HD's reading has `v`, and HD builds four LeachBeam balls where one is
   drawn.
6. **Omega's shockwave rings** (M (55), medium (55)). 2048's are drawn
   ([bomb-and-hit-effects.md](../../docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md),
   "The shockwave ring"). Omega ships the same two programs, with a `0x60` byte block, numbers of its own and a
   composite of its own; the addresses are in that page's "Omega" table. Its blocks and its composite's
   use of the layer are to read first.
7. **2048's bolt slide in the charge** (S (70), easy (60)): in the view from inside, the bolt and its ring
   slide along the forward row for 0.4 s; the direction is unread (same page, "Not settled").
8. **Omega's particle flipbooks** (S (60), easy (60)): its emitter update is HD's step and hold, but
   `oag_pob` reads HD's offsets and Omega's record is 8 bytes longer from `+0xc84`
   ([particle-render.md](../../docs/ghidra/functions/ps3-hdfury-eu/particle-render.md), "The atlas
   frame").
9. **2048's and Omega's particle colour walk** (M (40), medium (40)): the reversed walk ours plays was
   read off the template update; the emitter updates index forward, and the job path lerps a light
   word ([particle-flipbooks.md](../../docs/ghidra/functions/vita-2048-eu-v104/particle-flipbooks.md),
   "Not read"). The wall burst's late smoke is darker than the original's.
10. **The Mine blast's red** (S (50), medium (40)): the red ring and glow are `WO_MINE_HALO`, still up
    at the blast in ours; the original's late frames are grey
    ([2048-weapon-pairs.md](../../docs/rendering/2048-weapon-pairs.md), "The smoke flipbook"). The
    `mine-blast` pair also wants ours taken about 35 ticks after the blast, not 20.

Already owned by other threads, not repeated here: Plasma triggers
(`hd-plasma-visual-leftovers.md` item 8), absorb shell and burst
(`the-weapon-absorb-effect-plays-in-no-title.md`), shield shell and palette
(`omega-2048-shield-shell-and-palette.md`), Detonator explosions and EMP light
(`../gameplay/detonator-2048-and-omega-parity-is-deferred.md`), Quake leftovers
(`../gameplay/quake-craft-open-leads.md`).

## Next Steps

1. Item 1: keep the balls and the strip of a beam cut in flight until its break.
