---
status: measure
titles: [hd]
updated: 2026-12-23
summary: "blast flash held on the bolt's timing; Bomb rings held; wind-up should ride; LeachBeam unpaired"
difficulty: medium (30)
---

# HD/Fury's weapons draw Pulse's fallbacks, not their own models and effects

2026-09-17. Found while drawing lanes for the weapon-fidelity pass. Every
weapon model entry in `oag_raceplay` is a Pulse PSP name
(`Data\Weapons\Rocket.vex`, `Pulse_Mine.vex`, `pulse_muzzleflash.vex`,
`pulse_plasma_*.vex` - `crates/raceplay/src/load/weapon_models.rs`), none of
which resolves on the PS3 disc, so on HD every projectile falls back to
`Race::projectile_sprites`' procedural billboard (`exhaust::sprite`) - a
stand-in - and only the `.pob` effects whose names HD shares
(`WO_ROCKET_FLARE`, `WO_MISSILE_HEAD`, `WO_PLASMA_HEAD`, ...) play.

**2026-09-17, same day: the per-title axis landed, and with it the Rocket,
Mine, Bomb and Cannon round all draw their own HD model too, not only
Plasma.** `oag_title::weapons::WeaponModels` is a new field on `Title`
(`crates/title/src/weapons.rs`), filled by all four title crates;
`load/weapon_models.rs::load` takes the PS3 external-geometry branch
`oag_livery::shield::shield_model` already had (`oag_vex::vex::geometry_is_external` +
`mesh::rcs::build`), so every entry below except the two still-open rows
now resolves off its `.vex`/`.rcsmodel` pair on a real HD race rather than
falling back to a billboard. Verified from the loader's own report line at
`--give <weapon>`: `hd_Rocket.vex`, `HD_Mine.vex`, `HD_Bomb.vex` and
`hd_muzzleflash.vex` (the Cannon round's own body - not the two hand-drawn
quads, which `cannon-quads` owns separately) all report a real triangle
count and material, not "falls back to a billboard".

What HD authors, all in DATA02 (`.vex` + `.rcsmodel` pairs, load
through `oag_mesh::mesh::rcs::build` the way a craft hull does; full entry
dump was taken with `scripts/psarc.py list` over all seven PSARCs):

| weapon | models | HD-only effects |
| --- | --- | --- |
| ~~Plasma~~ **bolt done; blast drawn** | `HD_plasma_ball` (the **bolt head**, loaded, its program routed to `RIM_EDGE` 2026-09-25, still not drawn - `HD_PLASMA_BALL_DRAWN`, held off by the cull thread below), `HD_plasma_ring`/`_sphere`/`_halo` (the explosion, ramps read: targets 100/7.1/7.0, rates 0.01/0.3/0.2, windows 1.7/1.3/1.3 s, 3.5 s life, [ps3-hdfury-eu/plasma.md](../../docs/ghidra/functions/ps3-hdfury-eu/plasma.md) - **drawn since 2026-09-23, culled as authored and on HD's own right-handed basis; the scale was right all along**) | `WO_PLASMA_CHARGING`, `WO_PLASMA_LAUNCH` still unwired; `WO_PLASMA_LIGHTNING_EXPAND`/`_COLLAPSE` wired and confirmed against the disc's own `.pob` internal name field, not just the fourcc |
| ~~Rocket / ~~Missile | ~~`hd_Rocket`~~ **model wired**, ~~`HD_missile_ball_bloomring`~~ **drawn 2026-11-07, two heads per missile** (placement chosen), ~~`HD_missile_explosion`~~ drawn; the Missile's own ribbons (two `FatLine` pools, not smoke) **drawn 2026-11-07** | `WO_MISSILE_LAUNCH` |
| ~~Mine / ~~Bomb | ~~`HD_Mine`~~, ~~`HD_Bomb`~~ **models wired**; **the Bomb's detonation drawn 2026-10-07** (`HD_bomb_sphere`, `_white`, `hd_bomb_sphere_bloomring`, `hd_bomb_shockwaves` x8 - four models, not five; `HD_bomb_halo` is the armed bomb's, `HD_Mine_halo` the Mine's); `HD_Mine_halo` **drawn 2026-12-23** | `WO_BOMB_RAYS` **wired 2026-10-07** (0.5 s in); `WO_BOMB_SHOCKWAVE_FLASH`, `WO_BOMB_EXPLO_DETONATOR` are the Detonator mode's |
| ~~Cannon~~ **done 2026-09-25** | `hd_muzzleflash` **is a muzzle flash, not a round body**: drawn at the craft's `cannon_flash` locator for the round's first 0.1 s; HD's own `.gtf` bolt/flash quads drawn; `detonator_cannonbolt` (Fury) still open | `WO_CANNON_MUZZLEFLASH`, `WO_CANNON_HOTSPOT`: **no trigger exists** (named by nothing but their own files); `WO_CANNON_SPARKS_DETONATOR` Detonator-only |
| LeachBeam | `hd_leachbeam_ball_bloomring` **drawn 2026-09-25** through its own program (`RIM_GLOW`, [hd-unlit-programs.md](../../docs/rendering/hd-unlit-programs.md)) | `WO_LEACHBEAM_ABSORB` **wired 2026-09-25** (fires each drain trip); `_LAUNCH`/`_BREAK`/`_HIT_TARGET` confirmed to have no discoverable trigger in the retail EBOOT (same shape as the Cannon's two); `_EMIT`/`_HITSHELL`/`_BALL_SPARKS`/`_CHARGING_SPARKS`/`_ENERGY_SPRAY` still unread |

The executable's own load-path strings name every model above
(`strings -a data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/EBOOT.elf | grep
'Data.Weapons'`), which is the evidence a model *is* loaded by the game.

## Open

- **The Plasma explosion draws (2026-09-23); three things of it still
  do not.** The scale is not the error: the ring/sphere/halo are discs and
  a ball of radius 8.8/4.1/9.0 m and `cur` is a plain uniform scale (select
  mask `0x00769cd0`). Each shell is authored twice (one each way) under
  material state bit 4 = `NV4097_SET_CULL_FACE_ENABLE`, which this engine now
  honours for the trio, on HD's own right-handed basis (halo checked by
  pixel diff). The 09-17 solid-grey frame was **not reproduced** on this tree
  either way; under continuous fire several overlapping blasts still fill the
  frame purple, culled or not. See plasma.md's 2026-09-23 section. (1) **closed 2026-10-05, rechecked 2026-11-03: the trio's Anim Transform keys are static (one scale key 1.0, one translation key, no rotation) and `UV_offset` is the blast's age, already played on the ring and halo (plasma.md, 2026-10-05); nothing to parse.** Formerly: the `UV_offset`
  binding `WeaponExplosions_Construct` makes to `node + 0xc0` of each model's
  first `PTR_PTR_008b3988`-class node, driven by `age` through
  `_opd_FUN_002c1b30` - **2026-09-25: the bind mechanism is read (by
  pointer, not by value - `Material_BindInstanceParamPointer`), and
  confirmed as the same helper pair Missile's own `UV_offset`/
  `Shockwave_scalar` bindings use on `MissileManager_Construct`, both
  aliasing the same `node + 0xc0`. What law drives that field's value is
  still unread - it needs the Anim Transform track's own keys parsed out of
  each `.vex`, not another code read; see plasma.md's 2026-09-25 section**;
  (2) ~~the sphere's `noise.gtf` second sampler~~ **read 2026-09-25**: unit 2,
  sampled at `(u + 10 UV_offset, 15 v + 10 UV_offset)`, modulating a
  twenty-fold sun specular added to the colour - see plasma.md's newest
  section. Left unwired: the program also needs the sun, the ambient,
  `0x7480de6d` (unauthored, source unread) and a paraboloid reflection probe,
  so even a played `UV_offset` would not complete it; (3) the
  sphere's track-fitted basis (`FUN_000a97f0`) - **2026-09-25: confirmed at
  the control-flow level that `WeaponExplosions_Start` branches on this
  call's found/not-found return, and only the found branch does the extra
  Gram-Schmidt pass that makes the shared basis track-fitted rather than
  the seeded identity; what feeds that construction (`r1+0x140`) was not
  traced to its source, confidence 60, below this project's rename
  threshold - see plasma.md's 2026-09-25 section**. The camera-facing basis
  still stands in for the engine's own draw. The live
  RPCS3 check that would falsify the scale reading (Z0 on `Draw`'s three
  `bl 0x327500` sites) was **not run**: getting a Plasma detonation in front
  of the player on the emulator needs the held-weapon slot, which is unread.
- ~~**Every other weapon model is placed with a reflection.**~~ **Fixed
  2026-09-24.** `Race::projectile_model_matrices` and
  `blast_models::billboard_matrix` now build `side = reference x forward`,
  a rotation - the original's own `Rocket_Update` basis, measured live on
  PPSSPP (`docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md`,
  2026-09-24 section). Correction to this bullet as first written: the laid
  Mine and Bomb were never mirrored (they take the quaternion branch); only
  the Rocket, the Cannon round, the Plasma head and Pulse's blast shells
  were. Every HD body now asks `cull_as_authored`: the Rocket and the Bomb
  cull (the log says "back faces culled"), the Mine and the Cannon round
  stay two-sided (mixed materials). Visible on HD: the red wash that filled
  the frame's right half when the chase camera sat inside the Bomb's
  see-through shell is gone. **HD's own placements are still unread** - the
  Rocket's is Pulse's measured basis on HD's model, the Mine's and Bomb's
  the frozen craft pose; all three chosen, not measured, until
  `/hdfury/EBOOT-ps3-hdfury-eu.elf`'s own per-tick updates are read.
- **LeachBeam's ball: period law recovered and wired 2026-09-25; the
  placement and draw path built the same day, second pass, and the model
  draws since the third.** `LeachBall_Advance`
  (`0x00114c78`) remaps the strip's own length (`param_4[4]`, plausibly but
  not confirmed to be the beam's own length), clamped `[20, 100]`, onto a
  `[0.3, 1.0]`-second period per drain trip; `oag_fx::beam::hd_ball`
  carries that law and `RaceView::advance_leach_beam_ribbon` drives a
  render-side accumulator off it, firing `WO_LEACHBEAM_ABSORB` (a real
  trigger, confirmed: it is inlined into `LeachBall_Advance`'s own wrap, not
  only in the standalone, uncalled `LeachBeam_SpawnAbsorbEffect` at
  `0x00114a00`) as a one-shot burst at the wrap point.
  **`LAUNCH`/`HIT_TARGET`/`BREAK` have no discoverable caller** - confirmed
  three independent ways this pass (the OPD block they sit in is ordinary
  `.opd` layout, not a vtable; the one real vtable `LeachBeam` installs
  resolves to generic render-node functions only; a raw byte/fourcc scan of
  the whole `EBOOT.elf` finds no reference to any of their OPD addresses
  anywhere, validated against a byte pattern known to exist) - the same
  shape `WO_CANNON_MUZZLEFLASH`/`_HOTSPOT` already have on cannon.md.

  **The ball draws since 2026-09-25 (third pass).** The earlier "flat grey
  sphere" had two causes: the inline sphere's `Uv1` was read out of its
  colour bytes (`NaN`), and its material's program had no shading path.
  Both are closed - see
  [hd-unlit-programs.md](../../docs/rendering/hd-unlit-programs.md) - and
  `LEACH_BALL_DRAWN` is deleted. Still chosen, not measured: the ball's
  orientation and scale (`_opd_FUN_001141d8` unresolved past 70), and no
  original capture exists to compare the picture against.
- **Cannon: done 2026-09-25**, see
  [ps3-hdfury-eu/cannon.md](../../docs/ghidra/functions/ps3-hdfury-eu/cannon.md).
  The earlier "round body wired" was wrong: `CannonBullet_Update` shows
  `hd_muzzleflash` only while the round is under 0.1 s old, at the firing
  craft's `cannon_flash_left`/`_right` locator (re-rolled scale 0.25..1.0,
  Z stretch 0.7..1.3), then hides it. It now draws that way
  (`oag_hd::race::CANNON_LOOK`, `race/weapons/visuals/cannon.rs`,
  `livery::cannon_flash`), with HD's own `Cannon_bolt.gtf`/`Cannon_muzzle_flash.gtf`,
  the 0.25 half-width and the full-segment streak. Still open on it:
  (1) the sim spawns the round a quarter-hull off the nose, where HD fires
  it from the locator itself (moving it moves the hashes); (2) which parity
  bit maps to `left` is chosen, not measured; (3) the quads' blend/depth
  state on HD (`0x002c4ad0`) is unread, Pulse's pipeline stands in;
  (4) `FUN_001310e8`'s `0x006778c8` call looks like a per-round point
  light, unread; (5) what sets `ship+0x5f42` (the `Ship Muzzle` fallback
  branch) is unread.
- ~~**Missile (2026-09-23, read, not wired):**~~ **Both models drawn (head 2026-11-07, explosion 2026-10-08).** `HD_missile_ball_bloomring` is
  the flying missile's head (`Missile.cpp` constructor `0x0011ccc8`), not an
  explosion model; `HD_missile_explosion` loads in `0x00154cf0` (from
  `MissileManager_Construct`), binds `UV_offset` and `Shockwave_scalar`, and
  grows by its own keyed `Anim Transform` (1 -> 18x). What starts it is
  unread - see weapons.md's 2026-09-23 section for every address.
- `0x00121418` (`Plasma_PostUpdate`'s visual placement) suggests a
  velocity-plus-carried-normal basis for the bolt, not velocity alone, but
  is not resolved past confidence ~55 - stays unrenamed per `CLAUDE.md`'s
  below-70 rule. The engine draws the bolt velocity-only for now, same as
  the Rocket, documented as chosen rather than measured.

- **2026-10-05 (`hd-weapons`): the Plasma explosion's `UV_offset` is played on
  the ring and halo, and was never a keyed track.** The trio's `Root` node
  authors one constant key; the field is the blast's age in seconds
  (`MeshImporter_SetTime`, see plasma.md's 2026-10-05 section, which corrects
  the 09-25 "keyframe evaluator" reading). `slots::CLOCK_SCROLL_RING`/`_HALO`
  plus a per-drawable `model_clock`. Still open on the explosion: the sphere's
  noise tap (needs the sun, ambient, `0x7480de6d` and the reflection probe, all
  unwired), and the ring/halo's own colour and alpha combine (the engine's
  path stands in; only the tap coordinates are the program's).
- ~~**Missile's detonation pair and the Bomb's five detonation models: no
  trigger read, so nothing drawn.**~~ **Drawn since 2026-10-07/08 (below).** `HD_missile_explosion`'s object (vtable
  `0x00864b38`, shared with the constructors at `0x00154990`/`0x00155c10`/
  `0x00155d00`; slot 5 `0x00155420` only writes the per-viewport matrix at
  `this + 0xf0`) has no found writer of `this + 0xf0` and nothing that starts
  its clock; `Shockwave_scalar` and `UV_offset` are both its age. The Bomb's
  `HD_Mine_halo`/`HD_bomb_*` have neither a load order nor a placement read.
  Next: the manager's per-tick walker on the hit path.

## 2026-10-07 (`hd-weapon-fx`): the Missile's pool measured on two boots, not wired

`weapons.md` last section and `rpcs3-capture.md`, "Polling guest memory live". The pool is entered
only when a missile reaches a craft (never on a wall), lives 1.0 s (age field `p` linear 0 to 1, point
light `(1 - p)^2`, conf 80), and plays the model's own keys. Original film with a known firer
(`m5`): white-out at 9.67-10.0 s of video, the rival's hull inside it. The three material programs
are read (core: texture times vertex colour; rays: Fresnel shell; shockwave: ramp lookup on
`Shockwave_scalar`). **Not wired**; remaining: the rays and shockwave programs in `shade.wesl`/
`rim_glow.rs` (the shape `BOMB_FIRE`/`BOMB_SHOCK` took), one drawable per live blast with its own
`write_node_anims` clock, a render-side hook at `ignite_blast` for `Missile` with `struck.is_some()`
on HD (`struck` already is the craft), then a pair against `m5`'s frames with the camera pinned
as `hd-bomb-match` did. `scripts/rpcs3-mem-poll.py --behind-rival` reproduces the hit.

## 2026-10-08 (`hd-missile-blast`): the Missile's explosion drawn, the white-out open

Wired (see `weapons.md`, 2026-10-08). Open: the film's frame-wide white-out that washes the HUD (luma 139 to 217 in one frame, ours
136 at the same age); candidates are bloom/exposure on HD, the point light `(1-p)^2`, or a flash object. Also the entry's orientation
and the 16 entries at `+0x190`. `--force-missile-hit TICK:SLOT` frames it (`hd_missile_blast_ground_truth.rs`).

## 2026-10-08 (`hd-whiteout`): the Missile's white-out measured, the Bomb core read

`weapons.md`, "`hd-whiteout`". Closed: the white-out is **not** a flash object and **not** a pass over the HUD. The HUD
is the last thing drawn and its programs do not change; the wash is the explosion's additive geometry with the eye
inside it (26 units from the centre, core radius 31), lit, and then bloomed by the ordinary chain (pixels at or above
250 double from 22.7 % to 45.8 % through the composite at age 0.27 s). The translucent HUD panels read as washed over
that white. Closed by `hd-blast-fill` (`weapons.md`): ours puts the eye inside the shell at every age (19-22 units against a radius of 31 and up)
and the node scales match the original within 3 %; the quarter-frame was the missing point light, now wired. Still open: the point light `(1-p)^2` (lane `hd-weapon-lights`), the HD bloom strength, a pair with a
moving player, and ours' livery/brightness at rest (196 grey-mean against the original's 93, so whole-frame luma compares
nothing). Bomb: the original draws the core with the eye inside it (same state as the fireball, cull off); the `AlphaAnim`
lead is closed (0.996105 is our own law at age 0.81), but ours' core still whitens an inside-the-blast frame where the film is yellower
(`hd-blast-fill`: mean blue 250 against 120-216), cause open; the next measurement is the original at a known age and eye offset. Tools:
`scripts/rpcs3-hd-whiteout.py`, `scripts/rsx-draw-list.py`.

## 2026-11-15 (`hd-plasma`): the Plasma paired phase by phase; what is left

Landed: see plasma.md (HD), 2026-11-15 section. Open, in the order a player notices (causes and addresses there):

1. The flying bolt lacks the original's white-hot core; the head's two templates load, whether they draw is open.
2. The charge glow at 0.9 s is faint (`WO_PLASMA_CHARGING`'s `GLOW` template's scale as played).
3. The release burst is too wide and violet. `FLASH` plays since 2026-12-23; `START_FLASH` is below.
4. The blast after 0.5 s: the original's haze and two explosion lights (`*0x008aa260 +0x30/+0xa0`) are unwired.
5. The sphere's probe and `iblScalePower` are the glass's, not read on the sphere's draw (two RSX dumps missed it).
6. The Plasma's blast lights (two) are unwired; the release light is wired, the wind-up pair was the rings.

No new RPCS3 capture is needed to start 1-3 (the frames are reproducible with `scripts/hd-weapon-pair.py`,
state 7, Talon's Junction, Feisar Venom); 4, 5 and 6 need RE.

## 2026-12-23 (`hd-weapon-effects`): the rings, and the first Bomb, Mine and LeachBeam pairs

In the order a player notices:

1. ~~The laid Mine's halo~~ **drawn 2026-12-23** (`hd-mine-glow`), with its light, its body's spin, the
   rear lay point (Mine and Bomb) and the `0.6 s` life step: 56.9 to 29.9 in the mines' box over eight
   frames ([mine-halo.md](../../docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md)). **Open:** the
   white beam on `HD_Mine`'s own spike is longer in ours and does not fade towards its tip; its
   program is unread. **2048 and Omega** run the same law below mode `0x17` and are not wired; their
   lay point and life step are unread.
2. **`WO_PLASMA_CHARGING` should ride the bolt.** The head does since `hd-plasma-light` (plasma.md, "The head
   plays at its own size and rides the bolt"); the wind-up is spawned the same way and all its emitters are
   local-space. Not wired: the 12-frame pair has the craft at rest and cannot show it. Needs a pair at speed.
   The same spawn is read on 2048 and Omega, for both effects, not wired there either.
3. **The Bomb's two rings, held back.** The ring's law is settled and wired (plasma.md, "The rings add
   light") and the Plasma blast's two are raised. The Bomb's still streak a clear sky at 0.9 s, and the only
   pair has the fireball on the other side of the frame. Needs a pair with the fireball in the same place.
   Also open: at 0.62 and 0.75 s of the Plasma's charge the original's core is solid white; ours shows a
   displaced hull and wall in the ring there. Try the history buffer as the ring's source first (plasma.md).
4. **`START_FLASH`, ready to wire.** The original flashes white at the blast; one line in
   `oag_hd::effects`' `TEMPLATES` (`PLASMA_LIGHTNING_EXPAND_EFFECT`) draws the same picture. Held back
   because our bolt goes off before the original's, which makes pair frame 07 worse (12.9 to 24.3).
   Settle the blast's tick, or pair by the blast and not by the clock.
5. **Bomb**: the pair is close; the original whites the frame out for longer at the trip and its
   fireball is paler. **LeachBeam**: no pair yet. The original was seen (a large white-cyan ball and a
   spark ring at the craft), ours was not caught at the same moment; a matched pair needs a posed
   camera (`rpcs3-hd-whiteout.py --leach` records none). A shot at rest on the grid at 4.4 s draws no beam on either side
   (four frames, `rpcs3-hd-weapon.py --state 10`): nobody is in reach. So the pair needs a rival, and
   `oag-game` has no flag that poses one. Do that first: a rival pose beside `--pose`, then the
   camera read of `rpcs3-hd-weapon.py` in `--leach`, which already records every craft's body.

## Next Steps

2. ~~Cannon~~ **done 2026-09-25** (see the Open bullet). ~~LeachBeam~~
   **its period law, `WO_LEACHBEAM_ABSORB`'s trigger, and the ball's own
   placement/draw path done 2026-09-25** (see the Open bullet);
   `LAUNCH`/`HIT_TARGET`/`BREAK` confirmed to have no trigger. **Drawn
   2026-09-25** through its own program. Left open: the ball's own orientation
   and scale are chosen, not measured (`_opd_FUN_001141d8` unresolved past
   confidence 70); whether `param_4[4]` really is the beam's own length is
   still not confirmed; and `WO_LEACHBEAM_ENERGY` playing on HD when the
   retail executable never names it is still unfixed. A live RPCS3 look at
   one Cannon shot would settle the Cannon's own open points (side sense,
   spawn point, blend).
3. **The Missile's explosion: lifetime, streaks and materials landed 2026-11-08
   (`hd-missile-blast-wire`)**; read in `docs/ghidra/functions/ps3-hdfury-eu/missile-explosion.md`,
   wired in `oag_raceplay::missile_blast` and its `streaks` module (the "Wired" section of
   that page names what is read and what is chosen).
   2. ~~The sixteen streaks~~ **done**: the shared 20-element pool, `Ribbon::push`'s new
      scale argument, a view-side `Rng`, drawn after the Missile ribbons. **Film kept and
      paired 2026-11-09 (`hd-missile-capture`)**, `data/reference/hd-capture/missile-hit/`,
      `missile-explosion.md` "Film": the clearing-time conflict is **resolved** (a parked eye
      against a flying one; at the film's own eye path ours clears at 0.5 s, and a held original
      stays white to 0.75 s and clears by 0.95 s like ours' model alone). **Open (new):** at a
      held eye ours with the streaks is +18 to +35 luma over the film at 0.83 to 0.92 s and +21
      at 1.08 s: the strip is a wide white sheet where the film's lines are thin. Halving the
      half-width leaves -7, +1, +14, +11 at 0.75, 0.83, 0.92, 1.08 s; reversing the node's
      width and alpha direction matches 0.92 s on and undershoots 0.75 and 0.83 s by 20 and 18.
      Next: read `FatLine_PushChains`'s use of `f1` and `FatLine_Update`'s `t` for the
      streak pool (config `0x00921050`) against the film's thin lines, not tune. The strip's
      `v` side order is untested (luma cannot see it). The 60 Hz candidate: the age moves in
      whole 1/60 s (270 steps), so `dt` per `Update` is 1/60 s. Do not tune the law to any
      of it. The blast's basis (the struck craft's own) is chosen.
   4. **Bloom boost** (confidence 80, effect not measured), **still open**: while a blast
      lives, the HD bloom's `adaption_boost` is `6 + p (authored - 6)`, unless another live
      Missile **or Bomb** blast already owns it (the Bomb writes the same field at
      `0x001518f8`); restored at retirement. Wire it into `oag_post::hd_bloom`'s per-frame
      parameters behind the blast list. Open first: `hd-whiteout`'s "gate constants
      identical in base and hit" conflicts with this (the page's section 4 names the read
      that settles it).
   2048/Omega: same model and streak texture ship; checked, applies, not wired (the streak
   path needs the title's `missile_trail`, unread there); the boost differs (neither has
   the key).
4. ~~Settle the Plasma explosion's scale~~ **Done 2026-09-23**. ~~Read what
   `node + 0xc0` is on the `PTR_PTR_008b3988` node class~~ **Done
   2026-09-25 at the mechanism level**: it is a generic Anim-Transform
   node's own live output, bound to the shader's `UV_offset` constant *by
   pointer* (`Material_BindInstanceParamPointer`), the same two-helper
   pattern Missile's own `UV_offset`/`Shockwave_scalar` bindings use on a
   different node - see plasma.md's 2026-09-25 section. **Done 2026-10-05**: the field is the blast's age
   (not a track - the keys are constant), played on the ring and halo.
   ~~The sphere's track-fitted basis~~ **2026-09-25: the found/not-found
   branch structure in `WeaponExplosions_Start` is read (confidence 60,
   see plasma.md); what actually seeds the found branch's construction
   (`r1+0x140`, presumably from the `RaceManager+0xbc` track/spatial
   query `FUN_000a97f0` calls) is not traced to its source.** The sphere's
   `noise.gtf` sampler role remains unread. Compare against a real RPCS3
   capture of one detonation when the held-weapon slot is known - no
   capture of the original's blast exists yet.
5. ~~Make `Race::projectile_model_matrices` a rotation and honour state bit
   4 for every HD weapon model~~ **Done 2026-09-24.** Next on it: read HD's
   own Rocket/Mine/Bomb per-tick placement (the `Rocket` vtable off
   `Rocket_Construct` `0x001254c8`) so the HD poses stop borrowing Pulse's.

## 2026-10-06 (hd-weapons): re-check

Every HD weapon that has a model draws it now and takes the circuit's scene
block (`docs/rendering/hd-unlit-programs.md`, "Weapon scene blocks"). Still
undrawn: the Missile's pair, the Bomb's five (blast pair unwritten), the
beam's strips (`hds-bomb-blast-scene-block-and-leach-strips.md`). No trigger
was found for the effects listed above.

## 2026-10-07 (`hd-weapon-ref`): a held weapon now exists on RPCS3

`scripts/rpcs3-hd-weapon.py --state N` gives the player any weapon and films the
shot (`docs/reverse-engineering/rpcs3-capture.md`, "Giving the player a weapon").
State 9 is the Bomb, 7 the Plasma, 3 the Cannon (needs rounds: `rpcs3-hd-particle-ring.py --arm-cannon`; 8, once
read as the Cannon, is unidentified), 0 the Rocket, 4 the Turbo. Not done from it, in order of ready-ness:

- **Plasma ring reference.** State 7 was fired twice on one boot:
  a white flash and violet sparks at the craft within 0.3 game seconds, **no growing violet
  shell** in the 5 fps contact sheet. That is not the "violet shell around the track" this
  build draws; the shot hit something at the craft's nose, so it may be the bolt's own
  impact rather than the ring. Re-film at 30 fps down an open straight with `--teleport-back` and
  compare frame by frame before judging the ring.
- **Missile** (state 1 or 2, readouts 15 and 15 do not tell them apart), **LeachBeam** (state 3
  or 10, readout 1; state 3 never fired) and **Cannon's side sense**: one boot each with the
  recipe; none was filmed this pass.
- **Absorb shell colour**: circle with a held state spends it and plays the shell; a clean
  frame was not taken.

## 2026-10-07 (`hd-rocket`): Rocket filmed against ours; the smoke ribbon and launch light are what differ

Two RPCS3 boots agree (fire on video frame 173): thick white smoke ribbons ahead of the craft for
~0.8 s and a yellow-white scene flash for ~2 frames at launch; ours draws neither. The ribbon is
`rockettrail_triangle` of `ribboneffects/` (see `docs/rendering/trail-ribbon.md`, 2026-10-07), built
by a `WakeTrail`-style manager whose law is unread. The flash is probably a point light (`0x006778c8`,
unread). Our sim fires 3 rockets per press; the film shows at least two ribbons, count not settled.
Pitfall: our rocket's fire button is `square` in `--input-script`; `triangle` does nothing.
~~Next: read the `0x00ad81f0` job's extrusion and draw `rockettrail_triangle`.~~ **Done 2026-10-08
(`hd-rocket-trail`)**, see below.

## 2026-10-08 (`hd-rocket-trail`): the smoke ribbon is read, measured live and drawn

Not the `WakeTrail` SPU job: a PPU pool manager, `RibbonEffects_Construct` (`0x002a7560`), pool 4.
Law (life 1.85 s, half-width 0.4 to 2.0, alpha from `smoke_trails_opacity_ramp.tga` read at byte
20, three single-sided fins, alpha-over, ambient forced to 0.8) matched against a live RPCS3 dump,
695/695 node alphas exact: `docs/ghidra/functions/ps3-hdfury-eu/rocket-trail.md`. Drawn by
`oag_fx::rocket_smoke` + `oag_raceplay::rocket_smoke`; ground truth
`crates/raceplay/tests/hd_rocket_smoke_ground_truth.rs`. The shadow ribbon draws nothing in the original
(its alpha is always 0), so none here. Omega: checked, differs (ships the textures, no ramp).

Open:
- **Vertex RGB is white, chosen**: the original samples a lighting volume (`0x002a4280` ->
  `0x003c2598`/`0x003c2488`, data at `*0x00d43cc4`), read 2026-12-03 (the circuit's `.probes`,
  `env-probes.md`, "The scene light"), not yet wired into the ribbon. Live it ran `0xbaffff` to `0x2b5d7b`
  on the dumped circuit, so ours is the bright end. Matched pair (team and grid view differ from
  the film): `pair_trail.png`; ours reads greyer than the film.
- **Engine trail facing may be two-sided too**: `hd_enginetrail_bluered.rcsmaterial`'s facing `MIN`
  carries the same NV40 `SRC0_ABS` bit (word 1 bit 29) that made the smoke two-sided, and
  `exhaust.wesl` draws it one-sided (`clamp(dot, 0, 0.15)`). `ps3-microcode.py` prints `|x|` now.
  Unchecked against a picture; not changed here.
- Push offset from the rocket origin (`0x00124880..0x00124888`) and `Libc_Rand`'s range (jitter
  symmetry) are unread.

## 2026-10-08 (`hd-weapon-lights`): weapon point lights played

The mechanism was already there: `0x006778c8` is `SpuLight_AddCandidate`'s thunk
(`f1 = D`, `f2 = w`, `v2` position, `v3` colour, no slot), so the weapons add records to
the engines' `SpuLights` list (`oag_raceplay::weapon_light`, `Race::hd_spu_lights`).
Played: Missile explosion `(500, 200, 50)`, `D = 150 (1-p)^2`, `w = 7 (1-p)^2 + 1.5`;
Rocket `(7, 5, 1)`, `D = 50`, `w = 1`, per rocket (`0x00123de8`, read live: three records
in the visible buffer while a volley flew); Bomb two lights, envelope read off the original's
update in the emulator. Details and matched pairs in `weapons.md`, "Weapon point lights".
Open: `Rocket_Update`'s own `(14, 10, 2)`, `D = 100` call at `0x001246cc` is a contact-style flash read live
(`hd-blast-fill`: one to three frames, three times a shot, from 0.9 s, 12-25 units beside the rocket's path; one boot, two volleys), arming (`0x0007be58`'s trace) unread, unwired; the point light
alone does not reach the HUD, so the Missile's frame-wide white-out is still `hd-whiteout`'s;
the original keeps 8 visible records, this engine passes all of them (chosen); the Rocket
launch wash matches the film (re-measured 2026-10-08: +63 against +66 luma, same 0.33 s decay; the
bleached Vineta K still was `--press square` re-firing every other tick); the Cannon round's per-round light
(`FUN_001310e8`, colour `(0.3, 0.3, 0.2)`, `D = 10`) and the other producers in renderer.md's
table are still unwired.

## 2026-10-08, hd-rocket-smoke: the Rocket's wall burst plays HD's own sprites

HD's particle sprites are `/data/psys/tex/*.gtf`, named per emitter at `record+0x4c4`,
and the loader read none of them: every HD effect drew the procedural radial glow.
`oag_title::Effects::sprites` now lists the effects whose `.gtf` sprites play (HD:
`WO_ROCKET_EXPLO_TRACK` only when this landed; more since, with the flipbooks walked).
Measured original: dark teal-grey smoke, smoke/background 0.47/0.59/0.66 at 1 s, lasting
past 3 s - `docs/ghidra/functions/ps3-hdfury-eu/particle-triggers.md`, "The Rocket's wall
burst".
- Open: the blue bias (HD's `psys_lit` takes scene light? unread); the other HD effects
  want a matched capture before they are listed (thread `hd-particle-fill-follow-ups.md`).

## 2026-10-12 (`hd-quake-render`): the Quake draws HD's wave

Held-weapon state 2 is the Quake (`rpcs3-capture.md`; the old "state 2 unresolved" row was this).
The wave HD draws is a band of fire across the whole road and a road that lifts, and ours drew one
offset blob of grey puffs. Now: `WO_QUAKE` plays under the emitter extent law with its own five
`.gtf` sprites (`oag_title::Effects::extents`, HD lists the effect beside `sprites`), and the
surfaces of materials that ship a `StaticQuake` vertex program are lifted by the decoded program
(`GpuVertex::quake`, `Scene::quake`, `quake.wesl`, amplitude and radius read live). Evidence, the
live `g_quake` block, the registers and the draw-class census: `docs/ghidra/functions/ps3-hdfury-eu/quake.md`.
Pulse, Pure and the PS2 are pixel-identical to main with a Quake in flight. Omega and 2048:
checked, applies, not wired (same page).

Open, in order of what a player would notice:
- **Which flagged chunks the original lifts** (the dump shows a selection this lane did not
  recover; ours lifts every vertex of a flagged material within 60 of the wave and may over-lift),
  and the **stationary-craft pair does not show the lift matching** (film walls straight at the
  wave's first half second, ours bent): the lift's evidence is the decoded program, the live
  registers and the overtaking film, not that pair.
- **The launch white-out and the scene-wide yellow tint** (green pipes lime, the hull orange, the
  HUD panels warm) are not drawn and have no producer found: none of `SpuLight_AddCandidate`'s
  twelve callers is in the Quake module, `Quake_Update` calls no flash. A screen-space wash from
  the near fire plus the bloom is the unproven reading (`hd-whiteout` found the Missile's the same).
- **The pale flat plane** on a wall in the first ticks: `molten_debris_colliding`'s own sprite (the
  film shows similar planes); whether a colliding particle lies flat is unread.
- **HD's own `ParticleSystem_EmitLine`** (the extent law is inherited from Pulse and matched by eye).
- **Whether HD's CPU `Quake_UpdateSpan` also moves what the RSX draws**; the big-endian span table
  `oag_vex::quake::spans` cannot read (every HD circuit authors the `Quake` node).
- **A matched pair with the same ship**: the film is the Fury campaign's first event.

## 2026-11-07 (`hd-weapons`): the Missile's body is its own model

Audit with `--give <weapon>` on Talon's Junction: the only HD projectile that still drew a procedural
billboard was the Missile (the closure in `scene/frame.rs` had no arm for it). `HD_missile_ball_bloomring`
is now `WeaponModels::missile_head`, two per missile on the two flare anchors (`weapons.md`,
"The flying Missile's head draws its own model"). Open on it, in order of what a player would notice:
- The original's per-tick placement and scale of the two nodes (`0x0011e640`, AltiVec, read with capstone
  over the raw bytes); the head is small under the particles, so a matched frame is the way to judge it.
- Omega: the model ships and builds, held with the LeachBeam ball (PS4 program for the rim glow).
- The `ScreenFlash` is Pulse PSP's alone, so the Missile's `flash::BLAST` runs on HD: no (checked).

## 2026-11-07 (`hd-weapons-2`): the Missile's rings fixed, the pair tooling, what is still unpaired

The Missile's white blob was its particles drawn without their sprite: `oag_hd::effects::SPRITES` gains
`WO_MISSILE_HEAD`, the atlas `vandergraf_balls_1024x512_missile` (8 x 4 red filament arcs) draws, and a pinned
pair (camera from the pushbuffer, ours at the same pose and lap-clock second) matches the original's mean colour
and centroid (`weapons.md`, "The Missile's red rings"). Tools: `scripts/rpcs3-hd-weapon.py --shot-at T,T`
(paused frames with camera and pose), `scripts/hd-weapon-pair.py` (ours at the same moment),
`scripts/hd-weapon-region.py` (the box metric). Open, in order:
- **LeachBeam and Cannon pairs.** Bomb and Mine paired 2026-12-23. Fire ONE weapon per fresh grid
  (`rpcs3-drive.py restart`); the craft is displaced by `--teleport-back`. A fire in the first second
  after GO fires nothing; `--fire-after 3` and `--hold 1.0` are the defaults that fired.
- ~~**Plasma's launch**~~ **wired 2026-11-15** (`hd-plasma`): `WO_PLASMA_CHARGING` and `WO_PLASMA_LAUNCH` on their
  read triggers, the muzzle node, the ball's frame, the blast's three programs and the release speed; every phase
  paired. What still differs is listed with cause and address in plasma.md (HD), "Open", and below.
- **Rocket**: the original's smoke is blue-grey and fans wider; ours white and tight (the ribbon vertex RGB, chosen).
- ~~**Missile ribbon**~~ **drawn** (see the next section). The heads' own scale and orbit are unread (`0x0011e640` stores the two matrices at `+0xf0`/`+0x130`).

## 2026-11-07 (`hd-missile-ribbon`): the Missile's ribbons are `FatLine`, drawn

The brief's pool `+0x74` / `smoke_trails_frame1_ALPHA` was wrong (`rocket-trail.md` corrected): the Missile's init
`0x0011c5d0` takes two elements of pool `+0x50` and two of `+0x68` and its update lays their nodes
(`FatLine_PushChains`). Law, config and the vertex program: `missile-ribbon.md`; the pair and its table: `weapons.md`,
"The Missile's ribbons". Open on it, in order:
- **The head orbit** (ours wider, so ours' loops are bigger and the heads further apart) and the heads' own scale:
  read `0x0011e640` (it stores the heads' matrices) with capstone; the ribbons follow whatever it fixes.
- **Vertex tint** (`c[209]`, white here, chosen): the source `LineBuilder_BindParams_q` (`0x002ec748`) negates a global
  vector at `[0x7378 slot] + 0x70`; read it live. The original's bands are softer and wider than ours.
- **Helix handedness** (the Rodrigues sine sign, chosen) and the strip's `v = 1` side: a live node dump of one helix
  (the `Ribbon_AgeSamples` method of rocket-trail.md) settles the first, the `v[4]` array the second.
- **Pool `+0x74`**: its user is a craft-side update `0x002db130` (speed-driven), unnamed; draws nothing here.
- **Omega / 2048** ship the same `FatLine` family (shaders and `ThickLine_*` textures): checked, applies, not wired.
