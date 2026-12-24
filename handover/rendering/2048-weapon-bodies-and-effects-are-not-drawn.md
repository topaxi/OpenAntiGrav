---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-24
summary: "Open: Rocket hit fire, mode 3 gain unconfirmed live, Missile hit, Omega casings, flipbooks, plasma sphere"
categories: [gameplay]
size: M (55)
difficulty: medium (50)
---

# 2048's weapon bodies and several effects are not drawn

2048 draws every body and ribbon its own events build, and raises the effects of the LeachBeam, the
Plasma's burst, a weapon hit, the Bomb and the Mine, and the shockwave rings. Omega draws the glowing bodies
through its own programs, and its own shockwave rings bend the picture. One Omega body is left. The per-weapon picture is the "Visuals" table in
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
6. **Omega's ring leftovers** (S (50), medium (40)). The rings are drawn
   ([shockwave.md](../../docs/ghidra/functions/ps4-omega-eu/shockwave.md)). Open: nothing was watched
   running; the environment settings' byte `+0x30d` that gates the draw has no key found; a split
   screen draws none (as its heat haze); the craft's end was not looked at in a still.
7. **2048's bolt slide in the charge** (S (70), easy (60)): in the view from inside, the bolt and its ring
   slide along the forward row for 0.4 s; the direction is unread (same page, "Not settled").
8. **Omega's particle flipbooks** (S (60), easy (60)): its emitter update is HD's step and hold, but
   `oag_pob` reads HD's offsets and Omega's record is 8 bytes longer from `+0xc84`
   ([particle-render.md](../../docs/ghidra/functions/ps3-hdfury-eu/particle-render.md), "The atlas
   frame").
9. **The Rocket hit's white fire** (M (40), medium (35)): with the colour walk fixed
   ([particle-colour.md](../../docs/ghidra/functions/vita-2048-eu-v104/particle-colour.md)) ours
   draws the black core, but not the original's bright fire on its lower right at 0.2 s. The
   craft-hit path spawns only `WO_ROCKET_EXPLO`; a second Rocket of the volley ending on a wall
   is the untested source. The yellow card there is the original's too, but ours is brighter at
   the same age ([2048-weapon-pairs.md](../../docs/rendering/2048-weapon-pairs.md), "The yellow
   card"). Also open there: whether a race runs the job update path, and why the wall burst's late smoke is darker.
10. **The gain of colour mode 3 emitters** (S (60), easy (60)): wired on 2048 from static reading,
    unconfirmed on a running draw
    ([particle-colour.md](../../docs/ghidra/functions/vita-2048-eu-v104/particle-colour.md), "The
    colour gain of mode 3 emitters"): poke the word `0x814d3024` from 2.0 to 1.0 on a frozen Rocket
    frame. Omega sets the same flag and is not wired.
11. **What is left of the Plasma and Mine pairs** (M (30), medium (35)): the release flash is drawn, with
    a paler edge than the original's, whose colour is a pool leftover (same page, "Templates of mode
    2"; whether ours should copy that is open); the travelling ring is
    fainter than the original's; the charge's wide circle is the launch shockwave ring copying the
    nose ([2048-weapon-pairs.md](../../docs/rendering/2048-weapon-pairs.md), "The charge ring's width"); ours' bolt strikes the wall
    at the pair's pose where the original's flies on; the pairs store no pose or input for ours;
    the HD-lineage events take 2048's own Mine halos in ours; Omega's Plasma
    templates are muted for want of an Omega frame.
12. **Omega's Cannon casings and the Cannon's 2048 wall effect** (S (50), medium (40)): 2048's
    casings, smoke and gift flash are drawn
    ([cannon-casings.md](../../docs/ghidra/functions/vita-2048-eu-v104/cannon-casings.md)).
    Omega needs a per-event HD or 2048 mode, and its flipbook offsets (item 8) checked. The wall
    hit's second effect (`0x811ddde4`, round state 5, fourcc `0x43424f57`) is unread.
13. **The Missile hit** (M (35), medium (35)): compared at matched pose 2026-12-24 (rival held
    25 units ahead by a scratch capture hack, not committed; the stored pair still holds 60).
    Two differences, causes unread: at 0.05 s ours draws a radial starburst from
    `WO_MISSILE_EXPLO`'s `FASTSPARKS` and spark emitters (shape 4, velocity mode 0, which ours
    reads as radial) where the original shows short vertical yellow lines; at 0.46 s the
    original still glows around the struck craft and ours has faded. Ruled out: the sprite
    templates (unmuting the effect barely changes the frame), and the ten streaks (they start,
    and are presumed to be the orange beams in both). At 0.46 s `WO_MISSILE_EXPLO` and `WO_DAMAGE_MILD` both still
    draw in ours (removing either changes the frame), but only as faint smoke and a few embers, with
    nothing as bright as the original's glow; the light is under 1 % by then. Next: a Vita3K capture at the hit tick and the particle
    spawn's shape-4 direction in 2048; `0x811f75fe` spawns the effect with a camera-facing frame.
14. **2048's laid Bomb hull is too dark, and so is the craft in a Bomb blast** (M (35), hard (30)): the
    hull's own GXP program is unread.
15. **Omega's Quake press and wave start** are unread; it runs 2048's
    ([quake-wave.md](../../docs/ghidra/functions/vita-2048-eu-v104/quake-wave.md)).
16. **A Missile's blast hurts the wrong craft** (M (45), medium (45), gameplay; its own lane):
    2048 damages the struck craft alone (`0x811f9492`, its hit test skips the firer) and pushes
    every craft in `blastradius` but the firer, `(1 - d / blastradius) * blastforce`
    (`0x811f937e`, the struck one included). A wall, the life and a laid charge reach nobody
    ([missile-endings.md](../../docs/ghidra/functions/vita-2048-eu-v104/missile-endings.md), "A
    craft hit: who pays"). Ours spends full damage and push on every craft in reach, the firer
    included, in `oag_weapons::projectile::blast::blast` (reached through `apply_impacts`; the
    wall path already spends none): 9 % of the firer's shield at 25 units. Every title runs that
    path. HD's push also skips the firer; Pulse's page reads its push as skipping the struck
    craft instead; Pure, HD's damage and Omega are unread. A fix changes race outcomes.

Already owned by other threads, not repeated here: Plasma triggers
(`hd-plasma-visual-leftovers.md` item 8), absorb shell and burst
(`the-weapon-absorb-effect-plays-in-no-title.md`), shield shell and palette
(`omega-2048-shield-shell-and-palette.md`), Detonator explosions and EMP light
(`../gameplay/detonator-2048-and-omega-parity-is-deferred.md`), Quake leftovers
(`../gameplay/quake-craft-open-leads.md`).

## Next Steps

The order for the pictures a player sees most, each measured again before it is changed (lights,
rings, frames and colours were wired after the ranked table was taken):

1. Item 11, the Plasma.
2. Item 10, the Mine's halo: HD's program is read
   ([mine-halo.md](../../docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md)), 2048's and Omega's are not.
3. Item 16, the Missile blast law, then item 13, its picture.
4. Omega: item 8 (flipbooks), then item 3 (plasma sphere, Missile explosion), then item 2.
5. The `ours.png` of the Quake, Bomb, Rocket and start beam pairs in the comparison repository are older
   than these fixes: `just compare-rerender-ours --only 2048-vita`.
6. Item 1: keep the balls and the strip of a beam cut in flight until its break.
