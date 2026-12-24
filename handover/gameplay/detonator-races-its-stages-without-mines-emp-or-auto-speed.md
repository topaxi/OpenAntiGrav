---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-12-24
summary: "Detonator open: mine look, cannon pairs, HUD and medal gaps, unread 2048/Omega laws"
categories: [rendering]
---

# Detonator on HD, 2048 and Omega: what is left

The 15-phase plan has landed (see `git log` for `det-*`): stages, mines and bombs, the pulse cannon and score, own
hull, handling and models, EMP, auto-speed, HUD, HD end screen, campaign launch, Omega and 2048 parity. Evidence:
`docs/ghidra/functions/ps3-hdfury-eu/detonator-*.md`, `docs/gameplay/race-modes.md` ("Detonator"). Race it with
`oag-game --race --mode detonator [--autopilot --ticks N]` on the HD disc. The autopilot flies through mines, so
ground truths use `dodge`/`keep_alive` in `crates/raceplay/tests/detonator_ground_truth.rs`. Keep new Detonator
state empty outside the mode (`World::detonator` hashes only when non-empty).

## Open

- **Cannon bolt** (`detonator-cannon.md`, "The bolt's look and the loop"): the wall spark's `-0.3` along the normal,
  size, brightness and timing need a camera-matched pair at a close wall hit (read the view matrix in the death
  pause, fire ours through the simulation, `--camera-pose`). The 0.05 to 4.8 unit sideways drift through the loop (60
  against 30 Hz suspected). No side-on capture of the original's bolt; 2048 and Omega have no original frame.
  The round's draw (`0x00121e68`) and flash window are HD's Cannon's (chosen), the effects use the procedural
  profile, the Detonator weapon bank is unread, and so are the effects' visibility gate and the `CANNONRELOAD` and
  `BONUS_*` cues. The fire dispatcher and manager order in a tick and the 0.5 s owner grace are not wired.
- **Lap rewards** (`detonator-mode.md`, "What a completed lap pays"): the original's `+1000` block also needs speed
  above 10 (not modelled); `GameState+0xc`, which lets the finishing lap pay, is unread on a Racebox race; 2048's and
  Omega's setters of the clean-lap flag are not read; no `PERFECT LAP` line shows on the fourteenth crossing.
- **Mine look** (`detonator-mine-material.md`, `detonator-mine-draw.md`): a pair's mines stay dark because the
  envelope has no history under raw bands below 0.3 (carry each mine's `m+0xf4`/`m+0xf8` out of the original's RAM
  into a flag that seeds `MineEnvelopes`); ours' body is still darker than the original's white (core 157.5 against
  188); the `pad` record carries no mines, so a re-grab with mine reads would pin its rings; the spin is not located
  on 2048 or Omega.
- **Bomb look:** drawn on HD and within 10 levels of the original on each part (`detonator-mine-material.md`, "The
  bomb's parts"). Left: 2048 and Omega (same three models, recompiled shaders and both animate functions unread, so
  their bombs hold still); the flash of a hit is wired but not compared with a picture; two words read `0` and unnamed.
- **Mine shading and scale:** the bomb's vertex block takes the scaled matrix into the tangent frame, which lights
  a large plate more than a small one. Whether the mine's (`#15`) does too, and `mine_rim` then misses it, is not checked.
- **Mine envelope runs at the display's rate:** `MineEnvelopes::advance` steps once per distinct race clock, and the clock
  a frame draws at moves with the draw alpha, so above 60 Hz the music envelope decays once a frame. Read in the
  code, not timed. `BombPoses::advance` counts ticks instead; the mines want the same.
- **Exposure on RPCS3 0.0.44-20683:** a Detonator frame is exposed at `3.71` where ours takes `1.72`, because its adapted
  luma is about the linear mean and not the byte mean (`detonator-mine-material.md`, "Seen against the original"). Every
  HD brightness pair taken on that build is open to it until `rpcs3-hd-adapt-probe.py` is run there.
- **Other binds:** `Electric_Visualiser`, a dark mine's negative output, the band source and envelope call rate. 2048 and Omega:
  checked, applies, not wired.
- **Own hull and models** (`detonator-hull.md`): no wreck or death shell (HD's hull build loads none in any mode; the
  Detonator `shipwreck.vex` is an outline placeholder); 2048's object models are read from HD's `Data\Weapons` prefix;
  the circuit's own pad is hidden under the Detonator pad on a code shape only (no original frame on Omega or 2048);
  the substitution table's reader, the race-side write of `ship+0x6298`, and whether the hull strip lights at exactly
  the ready count (`0x002a3718`'s body, live at EMP not ready, ready, full).
- **Contact and placement** (`detonator-mine.md`, `detonator-bomb.md`, `detonator-placement.md`):
  `points_per_metre`/`max_distance` have no reader; who spends the pending push; update order within a tick; the lap
  survey's collision return codes (probes are chosen); a live read of the lap array on a forked circuit; what the
  mine and bomb inits do with the matrix and `sec+0x40`/`+0x60`; how a mine or bomb leaves its pool. The placement
  RNG cannot match the original's `Libc_Rand` (a departure).
- **Out-of-race ending** (`+0x6a64 & 0x1000`): its writer is read (`Ship_SetState` state 4).
- **EMP** (`detonator-emp.md`): `~MAGPULSETRAVEL` is unwired on all three titles; the wave's light changes no scenery
  pixel in ours on 2048 and Omega (read each title's Zone shader combine); whether the wave hurts the player; the
  ready pulse and post-fire flash on `EmpReady`; 2048's pads' EMP charge and `EmpCharge`/`EmpFull`; Omega's
  announcer lines (Wwise, not located).
- **Auto-speed** (`detonator-speed.md`): no player-input speed curve on a clean lap against the original. HD's own
  Zone runs the same branch with the ramp (`psp-pulse-usa/zone-start.md` says otherwise and was not edited); this
  build's Zone has none.
- **HUD** (`detonator-hud.md`): `EmpBarEffect` is not drawn (an `<ImageModel>`); the bullet icons' per-state art
  (`0x0007f0a0`) and per-volley fired words; the bomb-ahead warning (HUD message 8, needs `Detonator_IsBombAhead`
  and a capture); `ScoreFeedBack0..15` on Omega and 2048;
  what `Detonator_UpdateHud` raises into the message lines. Medals: colour wired (`detonator-hud.md`, "The
  medals' program"; unseen on the original's screen, alpha 0, so whether a campaign cell shows one is unread;
  Omega's PSSL medal program unread). Left: when each widget enables and whether a lower tier stays under a higher, 2048's
  `ImageX 720` skin, and HD's end-race `MedalModel*`; their cues and `ER_*MA` lines are unmeasured. The ammo gauge
  material on 2048 and Omega (`detonator-ammo-gauge.md`) is not wired.
- **End screen** (`detonator-endrace.md`): HD, Omega (`endrace-screens.md`, "Omega's widget groups") and 2048
  (`endrace-2048.md`, "The Results table") end on their own pages. Left: a 2048 event on Omega keeps the built-in
  table (`2048Items` is not filled); 2048's Summary shows a place (`1ST`) after a Detonator run, the chosen
  result line, and what the original words there is unread.
- **Weapon table**: `WeaponStats::detonator()` decodes attributes no race spends (`weapon-stats.md`, "Detonator's
  attributes").
- **Other**: the radial bloom (`oag-post` has no pass, Zone included), the floor spectrum feed (the pairs stay black
  under `--no-audio`), Omega's sky (`zone_sky: None`) and its stage-10 music change, an `Environments2048` circuit's
  own `ZoneMode2048` table, a black floor on 2048's `zone_1`..`zone_4` in every mode, and no original 2048 frame.

- **Left from the reads**: 13 other HD emitters author the noise force the EMP sparks needed and are not listed; the
  bomb pool is 2 and the spawn does not check it; `0x0012ae38`/`0x0012ae10`/the mine's vslot `+0x3c` are unread;
  `detonator_pickup` and `detonator_mine_explosion_kaleidoscopic` ship with no loader found (70, negative).
- **Cross-title**: contact law, hit test, score adds, reload and percentage are HD's reads, not re-read on 2048 or
  Omega; the detonation effects are wired there with no original frame; Omega's camera scale is
  inherited from HD, its craft constructor unread.
- **`World` size ratchet**: new state means raising `LIMIT` in `crates/gameplay/src/world.rs`
  (`the_world_snapshot_does_not_grow`) with a comment naming the field.

## Next Steps

1. Muzzle flash and wall light (`detonator-cannon.md`, "The blue wash of a volley"): the `+0x130` alpha word's
   reader, a watchpoint on the flash material's `V_Offset` (inferred never written), and the 2048 and Omega
   `PulseBullet` updates.
2. A camera-matched pair at a close wall hit for the spark; the mine envelope read off RPCS3 RAM.

## Render accuracy

Measured 2026-11-22 (`det-pairs`): the original (HD/Fury EU on RPCS3, Racebox RACE TYPE Detonator, `GetMode()==14`, Talon's
Junction, Feisar, no stick, no throttle) against ours at the original's own pose, camera, fov, lap clock and world clock. Three
pairs, `data/reference/compare-page/hd/detonator-talons-{mines-ahead,cannon-volley,pad}` (manifest `detonator.toml`, also in
`curated/`); method in `docs/tools/compare-page.md`, "Detonator pairs". Each was seen on one boot; the same scene (hull, mines
ahead, HUD, the pad at the right edge) was seen on four boots between lap clock 2.0 and 2.7 s. Whole-frame RMSE 0.26-0.30, edge
correlation 0.08-0.12, mean grey 28-41 (all three red on `compare_env.METRIC_BANDS`). Ours' craft is held at rest on the original's pose (`--pose-hold-ticks`): a first version let ours fly 130-190 units past the pose before the frame and was re-made, so rounds, mines and energy in the table are from the held version only. Region numbers below are RMSE (0-1) on the
three pairs and the region's share of the 1920x1080 frame; "area x error" is the product in percent, the order to fix in. Mine
positions differ by construction (ours places with its own seeded `Rng`), so a mine-only crop compares looks, not places.

| # | Region | Area | RMSE | Area x error | What differs (confidence 70 unless stated) |
| ---: | --- | ---: | ---: | ---: | --- |
| 1 | Sky and background (upper band, y < 340) | 31 % | 0.38-0.41 | 12-13 | Ours draws the circuit's day sky (clouds, blue); the original's frame is near black (mean `(18, 10, 11)` over `x 200..900, y 60..300`, ours `(96, 111, 121)`). **Cause read (80):** the original swaps in `ZoneSky.gtf` and draws the gradient dome on `g_ZoneEffectsActive`, which mode 14 sets; Detonator stage 1 authors `Sky horizon colour` and `Sky zenith colour` `0 0 0`, so the dome is black. Ours gates the sky swap and dome on `Mode::Zone` (`load/environment.rs:71`). `docs/ghidra/functions/ps3-hdfury-eu/detonator-look.md`. |
| 2 | Mid band (far track, mines, pad, y 340-640) | 28 % | 0.18-0.36 | 5-10 | Mines (row 4), pad (row 5), the original's bluish-purple ambient on gantries against ours' neutral grey. The gantry violet is likely the stage's `EQ colour tint` `171 9 255` on the billboards, which ours leaves off (the shared stage target is `Mode::Zone` only, `load/gantry_visibility.rs:25`; the original's gate is the byte, 80). |
| 3 | Lower band (near track, hull, y > 640) | 41 % | 0.14-0.22 | 6-9 | The original's track is a saturated blue-violet with red edge strips; ours is near black with the same red strips. Brighter by 10-19 grey in the original. Ours already applies Detonator's grade (its file, texture sets, Track recolour `[0.97, 0, 0]`); **Cause read (85, `det-track-look`, `detonator-look.md`, "The floor's violet"): the floor is the `zoneTexVis` visualiser, which is spectrum-driven and wholly black under the pairs' `--no-audio`.** 87 % of Detonator's track texture indexes smooth slot 164 (band 3), which takes `EQ analogue colour tint` `14 1 55` times the band's level; the dashes are bar segments (3.5 % of the texels) in `EQ colour tint` `171 9 255`. Ours wrote the bar tint into the smooth slots too (hue wrong at every level); now the analogue tint (`EqTints`). Floor boxes under `--zone-spectrum-test`, ours before to after against the original: A `(33.7, 5.0, 41.3)` to `(9.5, 0.0, 21.7)` against `(5.9, 0.0, 18.0)`, B `(65.7, 10.8, 80.1)` to `(19.8, 0.0, 42.9)` against `(9.0, 0.0, 31.5)`. **The pairs now record the original's held bands and ours is fed them (2026-11-23, `det-pair-bands`, next paragraph): the floor is lit, but ours is 2.2 to 3 times too bright on blue.** 0.22 on the volley pair (the ground ahead of the hull lit by the flash in the original). |
| 4 | Mines | 1-3 % (by eye) | not cropped | 1-2 (estimate) | Original: a spiky purple-white sphere with a lit shell, grows large as it nears. Ours: a small hard white ball before `det-colour`; since then a stage-coloured rim sphere (the colour and brightness binds are wired; the spikes still barely show at a distance, and the mine's size breathing is wired since `det-mines`: football `clamp(2.3 s, 1, 2.3)`, spikes `clamp(4 t, 1, football + 0.95)`, long spikes and a bigger shell; a mine's own `s` is not carried, so ours is the original's size only by chance). |
| 5 | Detonator pad | 2-3 % (by eye) | pad-box mean grey original 45.8, ours 32.6 to 50.0 | under 1 | **Fixed (2026-11-24, `det-pad-glass`).** Original: grey slab, white walls, red squares, matt. Ours was lavender with black squares and no walls. Causes read (85): the pad's `diffuse_normal_specular_emmissive_alpha` never reached `pad_ne` on an object model, so `emissive()` added the `_ne` normal map as a glow (lavender) and its index ORed onto the pad colour's (a missing entry, black squares); and the walls (`emissivecolourchange`, white, 0.76 below the model origin) sank under the road. Now `pad_ne` binds the mask and its red `0x7611a2d8`, and each pad matrix is raised by the model's own depth (**chosen, not measured**: the original's binding loop is unread; the crop agrees to about 1 px). `pad` pair 8.43 to 8.17; `mines-ahead` 14.65 to 14.65. |
| 6 | Cannon muzzle flash and rounds | under 1 % (by eye) | cropped: ours' flash is flat, see the row | under 1 (estimate) | Original: two blue-white flashes at the wing tips and blue-white rounds with a trail, still lit 6 ticks after the hold. Ours (craft held at rest, volley of 16 ticks, frame 4 ticks after it): no flash at the wing tips, and a white burst far ahead where a round hit one of ours' mines (score 0000100). Confidence 55: ours' flash window and round colour were not read, only the one frame compared. Re-read 2026-11-24 over four grabbed frames of the flash (lap 2.000 to 2.050): the original's two bursts change size and outline every tick and differ between the sides, translucent blue-white, with a blue tint on the scene while they last; ours is one identical blown-out white frame for its 5 ticks (crop mean grey 76.7 each tick against 60.3, 79.4, 55.4, 54.9). Read and wired 2026-11-24 (`det-muzzle-flash-re`): `PulseBullet_Update` rolls the flash every tick of its `0.1 s` window as the ordinary Cannon's does (a turn about its forward, a size of 0.25 to 1.0 on all axes, a stretch of 0.7 to 1.3 on forward; the render queue only places it), and the queue submits two vertex lights, a blue `(0, 30, 40)` one of range 2.7 at each muzzle and a faint one on each round (`SpuLight_AddCandidate`, polled live on two boots). Ours now rolls and lights the same: crop mean grey 63.8, 54.6, 52.6, 58.9, 50.0 and 56.6, 58.4, 53.7, 63.3, 50.5 over two volleys (original 55 to 79), bright share 10 to 17 % (original 11 to 22 %), left and right differ; the `cannon-volley` pair 14.99 to 15.00 (unchanged: lights off 15.00 too). The blue wash is wired 2026-11-24 (`det-flash-wash-re`): ours' top-left quarter at the volley goes B 11.9 to 29.2 (original 7.3 to 32.6), the pair's frame is unchanged (its rounds are out of range by then). Still open: the frame strip (`V_Offset` has no bind, inferred never advanced). |
| 7 | Hull | 6.6 % | 0.25-0.29 | 1.6-1.9 | Pose agrees (0.000 units, 0.9 degrees). Original: dark gunmetal body, blue strip lit, cyan wing edges. Ours was a pale silver body with white wing edges. **Cause read and fixed (90, `det-hull-look`, `detonator-look.md`, "The hull's paint"): `emissive` added the hull's second texture as a glow** (`detonator_stripe.gtf`, a facing ramp, on the panels; `detonator_ao.gtf`, the picture itself, on the body), and the panels' iridescent overlay `2 * Colour * AO * stripe(N.V)` is now drawn (`mesh::rcs::hull_overlay`, 85). Side-panel box mean RGB ours `(109.4, 97.4, 98.1)` to `(67.7, 50.1, 50.6)` (`(54.1, 30.9, 32.0)` with the glow refusal alone), original `(60.5, 44.2, 44.5)`; ours is now 6 grey above it, cause open; the other HD pairs unchanged. **Still open:** the fuselage's own overlay (`rich_iridescent`, the iridescence ramp at another coordinate), and the lit blue strip and cyan wing edges (the `Charge1`/`Charge2` block's writer, `detonator-hull.md`). **Cockpit glass fixed (2026-11-24, `det-pad-glass`):** `emissive_constant` (state `0x39`, `SrcAlpha`/`One`) drew black in Detonator's rig; drawn unlit the dome box reads (25, 56, 74) against the original's (34, 70, 91), lit (6, 0, 6) (55, chosen from the frame). The blue segmented gauge on the back is not this lane. |
| 8 | HUD score panel | 5.7 % | 0.46-0.59 | 2.6-3.4 | The numbers, layout and clip pips agree; the translucent red panel in ours lets the bright sky through (the "red translucent layer"), the original's panel sits on a dark scene. Mostly row 1 bleeding through, not a HUD error; panel alpha not separately measured. |
| 9 | HUD stage, energy, clip | 8 % | 0.05-0.14 | under 1 | Close: `1/14`, `100` (both, with ours held at rest) and the `15`/`12` clip match, including the clip falling to 12 after three volleys; the score reads 0 in the original and 100 in ours after its round hit a mine, ours' mines being elsewhere. |

**The volley pair split (2026-11-26, `det-cannon-hot-gap`; `docs/tools/compare-page.md`, "The volley pair's difference, split").** Its
capture state is partly fixed (picture lag off the static scene, ours at the picture's tick, mine ages; 11.47 to 10.32). **Open draw gaps, on every Detonator
pair:** ~~bright striped grilles ours draws where the original is black~~ (fixed 2026-11-26, `det-dark-scenery`: the `scanlinebillboard` hologram's Zone variants draw the Zone surface, `docs/rendering/hd-zone-recolour.md`, "Holographic billboards in a Zone frame"; -hot 10.32 to 8.96, pad 7.60 to 5.88), ~~the score box's white-striped wings (1.2), HUD digits
and `1/14` too wide (1.2)~~ (fixed, `det-hud-score-box`: `docs/formats/hd-hud.md`, "Detonator's score box" and "Text scales on two axes"), hull too bright (0.7). ~~Open capture state: input latency before ours' fire, the volley pair's mine
envelopes~~ carried (`det-cannon-regrab`, "The volley clocks and the picture-clock reads"). **Open from that grab:** ~~ours' mine blast
draws white puffs where the original shows small shards~~ (2026-11-26, `det-mine-blast`: the mine effects draw their disc sprites, the
`Debris` atlas is the shards, `detonator-mine.md`, "The shards, against the original"). ~~Still open there: the destroyed mine is not
carried~~ (2026-11-26, `det-mine-ribbon`: carried, the pair script now keeps a mine that left the pool during the shot; `cannon-volley`
10.80 to 10.53, score 100 on both; `detonator-mine.md`, "Carrying the destroyed mine"). ~~The core near-white where
the original's is dim pink~~ (2026-11-26, `det-mine-blast-glow`: the whole live blast takes the stage's mine colour, read 85 and wired,
`detonator-mine.md`, "The blast's colour"; carried pair 12.31 to 12.12; 2048's `FUN_811e6ebc` and Omega's `FUN_0133ac10` carry the same
law, checked, applies, not wired until those titles answer the mine triggers; the blast takes `detonator_stage(laps)`, not a pinned
grade's stage). Muting the root's glows had no measured effect in that frame (12.12); their draw law is unread.
~~What is left is the `Trail_Ribbon` dot chains~~ (not the whole of it: "`cannon-volley` split by region" below). The ribbon (on the carried pair, muted: 10.22 against 10.53, so even a perfect ribbon leaves it above 10): ours draws each speed-0 ribbon particle as a dot,
the original shows a few thin lines; the far bar (12.41) and the root's noise force (12.15) are both worse. Next: one RPCS3 capture of the
blast's particle quads a few ticks after a hit, and who reads the child instance's `+0x130`/`+0x140` (same page, "The ribbon, open").
The `+100` is drawn (2026-11-27), 15 px above the original's because ours' shot is 9 ticks older at the picture. The craft-speed carry on the rounds is right physics: put back by `v` times their age, ours hits the mine at round age 8 against
the original's 10 (without the carry, 1). But it raised the carried pair to 13.75 (12.98 with the recolour), because the younger blast shows more of those gaps. Re-try it once
the glows are right; it is about 40 lines in `oag_raceplay::detonator` behind a `--detonator-cannon-craft-speed` flag.

**`cannon-volley` split by region (2026-11-26, `det-volley-split`; `docs/tools/compare-page.md`, "The `cannon-volley` difference, split by
region").** 10.53 = mines 3.11 (audio-driven), floor 2.58, right wall 1.01, upper-right screen 0.94, HUD 0.70, far scenery 0.66, hull 0.58,
ribbon 0.30, shot-specific rest under 0.2 each. ~~Next, ready to wire: the visualiser strip's sRGB decode~~ wired on HD (2026-11-27, `det-vis-srgb`; `zone-vis-gamma.md`,
"Wired"): `cannon-volley` **9.11**, all four race pairs fall. **Next:** read the upper-right screen's grey smear
(also on `mines-ahead`). ~~The right wall's missing window lights~~ wired (2026-11-27, `det-volley-wall`; `hd-zone-recolour.md`, "Window lights
on a plain chunk"): the lights draw, the wall row stays at 1.03 (registration); Omega's `tunnel_fx_noAlpha` is checked, applies, not wired. The ribbon is
0.31 of it. **Open:** (1) the floor is now darker than the original's on three of four pairs (second factor, `zone-vis-gamma.md`,
"Still unread"); (2) Omega: its `zoneTexVis` is an sRGB texture too, ours draws its strip raw (`oag_omega` has no `ZoneFrame`);
(3) 2048's HD-lineage circuits author the EQ tints through HD's tables and ours draws the strip raw: read whether their
Zone GXP squares the `zoneTexVis` tap and the strip's gamma mode (`zone-vis-gamma.md`, "Cross-title"), then port or record differs.

**Hull camera and size, re-based (2026-11-23, `det-camera`).** The maintainer's "ours is far, the original is close" was true and the
camera flags were not the cause: the pair fed the RAM body (2 to 4 ticks ahead of the presented frame) with the push-buffer camera, and
ours drew the Detonator hull at 0.75 where the original draws 0.63. Both fixed (`docs/tools/compare-page.md`, "The hull's frame pose in a
Detonator pair"; `ps3-hdfury-eu/camera.md`, "The drawn hull in Detonator is 0.63"). Hull rim box now within 9 px of the original on
top, left, right on all three new grabs (before: 229x134 against 266x248); the bottom is 18-24 px short (nozzles, exhaust flare; ours'
hull rear is lit blue where the original's is dark metal). Whole-frame mean absolute grey difference / RMSE, before then after, against
the same new `theirs.png`: `mines-ahead` 19.81 to 19.81 / 0.174 to 0.175, `cannon-volley` 18.60 to 18.74 / 0.167 to 0.169, `pad` 16.85 to
16.90 / 0.149 to 0.150: **the whole-frame score does not move with the hull** (6 percent of the frame), so the earlier 18.58 / 18.28 / 12.74
stand as the floor-and-sky scores of the old grabs and are not comparable with these (new boots, new music phase). **Open:** 2048 and
Omega draw the hull at the model's 0.75 (`hull_scale: None`) until a live frame reads their hull matrix; the physics and camera-rig use
of the `0.7` scale is wired for the rig only; `--field` still feeds the RAM body (the Detonator pairs do not use it).

**The three pairs re-grabbed and published (2026-11-23, `det-regrab`).** The new grabs of `det-camera` had no world clock and read 1.4 to
1.9 degrees of heading. Both are explained (`docs/tools/compare-page.md`, "Detonator pairs re-grabbed"): the clock read refuses a world clock
under 13.3 s (`GANTRY_WINDOW_END`, a guard that keeps a gantry node from passing for scenery) and a state saved at the grid prompt a few
seconds in restores to a world clock of about 7 at the lap clock's start; a state saved 60 s into the prompt
(`hd-detonator-talons-feisar-grid-late`, world clock 54 to 59 s at the pair) reads 24 nodes. The heading is pitch: `--pose` carries a yaw,
ours' craft pitches 1.6 to 2.0 degrees where the original's pitches 1.9 to 3.2, and the 1.0 degree tolerance stays. Result, on `main` `c6582af`
(whole-frame mean grey / RMSE of the page's own scorer, two boots each, heading degrees, clock offset s):

| Pair | Mean grey (boot 1, boot 2) | RMSE | Heading | Clock offset | Hull rim box original / ours |
| --- | --- | --- | --- | --- | --- |
| `pad` (lap 2.0) | 10.48, 11.80 | 0.137, 0.147 | 0.35, 0.15 | 54.12, 52.90 | 826,705-1093,943 / 827,706-1094,939 |
| `mines-ahead` (lap 2.67) | 18.53, 19.39 | 0.195, 0.212 | 0.17, 0.79 | 54.12, 52.90 | 826,703-1091,932 / 826,703-1091,935 |
| `cannon-volley` (lap 2.63, 0.75 s after the volley) | 17.42, 20.10 | 0.187, 0.207 | 0.70, 0.85 | 54.72, 54.93 | 823,707-1087,945 / 824,708-1088,943 |

The hull is within 1 to 4 px on every edge but the bottom (3 to 14 px, the exhaust flare). **No pair is under 10 mean grey: `pad` is closest
(10.48, 11.80), the campaign goal is not reached.** Biggest remaining difference, 3 x 3 grid mean absolute grey difference of the frame (grey 0-255, signed ours minus original): the
**upper-middle third on all three** (31 to 34, ours 12 to 14 brighter: ours draws the lit billboard wall and gantry above the track where the
original is near black), then on `mines-ahead` and `cannon-volley` the **middle right third** (25 to 37, ours 19 to 22 darker: the original's
lit mines and, on the volley, debris, where ours' mines are elsewhere and its rims dark). `pad` has no mine in the right third and its next
region is the upper left (11, ours 9 brighter). **`cannon-volley` was re-framed:** at lap 2.21 (0.23 s after the release) the heading
check refused on 3 of 3 boots (1.06, 1.54, 1.10 degrees); the refusal is pitch (`--pose` carries yaw only) and the cause of the extra pitch at 2.2 s is undetermined: unfired frames at lap 2.6 sit inside the
fired range, and no unfired frame exists at 2.21 (open: one no-fire boot at `--shot 2.21`); the fired frames at 2.6 and 3.0 s passed on every boot
(0.70 to 0.89 degrees), and one more boot's volley never fired (the press landed with no tick running), so the pair is the 2.6 s frame. Hull crops read: the fuselage's lit blue strip is missing in ours and its rear is lit pale blue where the original's is dark with a magenta flare.

**The original's bands in the pairs (2026-11-23, `det-pair-bands`).** `--zone-bands` / `--zone-bands-raw` feed the original's held
(`+0x32f8`) and raw (`+0x32b8`) bands, read in the frame's own pause, to the floor visualiser and the mine envelope
(`docs/tools/compare-page.md`, "The original's music bands in a Detonator pair"). The three pairs were re-grabbed (the old ones recorded
no bands; the music phase follows the START RACE tap), so "before" is ours silent against the new `theirs.png`. Whole-frame RMSE
silent to fed: `pad` 0.154 to 0.158, `mines-ahead` 0.206 to 0.200, `cannon-volley` 0.201 to 0.198 (a repeat boot: 0.150 to 0.169 and
0.246 to 0.238). Floor box A mean RGB, original / silent / fed: `pad` `(6.7, 0, 19.1)` / `(0.1, 0, 0)` / `(21.5, 4.3, 45.5)`,
`mines-ahead` `(5.1, 0, 14.0)` / `(0, 0, 0)` / `(15.1, 2.9, 33.1)`, `cannon-volley` `(6.2, 0, 18.3)` / `(0.1, 0, 0)` / `(25.8, 3.7, 51.7)`; box B
`(9.5, 0, 29.1)` / `(0.7, 0, 0)` / `(36.3, 8.0, 74.7)`, `(7.4, 0, 24.9)` / `(0.6, 0, 0)` / `(31.0, 6.6, 65.3)`, `(8.5, 0, 28.2)` / `(0.7, 0, 0)` /
`(44.8, 7.1, 88.2)`. **Result: the held bands are live under the muted emulator and non-zero at the grab (band 3 between 0.51 and 0.93
on 5 frames), the floor lights in the right hue, and ours' blue is 2.2 to 3.1 times the original's (5 times on one repeat) with RMSE barely
moving.** Ours' box blue against band 3 alone is gamma-shaped (0.29: 33.8, 0.58: 45.5, 1.0: 58.0, about level^0.43), so matching the
original's 19 would take a presented band 3 near 0.07. Whether the original's box tracks band 3 is **undetermined**: the frame is 0 to 3
ticks older than the RAM read and on three of five frames raw equals held (rising at the read); the two falling frames order as band 3
predicts. **Open:** grabs where raw is below held, or a lag-scanned frame; the visualiser's texel-to-pixel gain in ours; the dashes (faint
in ours, bright violet in the original, not measured); the mine rims (a one-frame capture gives the envelope no history, and ours picks its
own band and places its own mines).

**Floor visualiser, re-measured (2026-11-23, `det-floor`).** The three pairs re-rendered on `main` with the recorded bands (`--zone-bands`),
then with the glow's depth factor on the original's near plane (`zone-shader.md`, "The glow's depth factor": near 0.4773-0.4805 on the
Detonator pairs, 0.5417 on circuits, off `view_proj`). Whole-frame mean grey / RMSE, floor box A `x250..800 y780..850` and B `x1090..1230 y780..1000`
mean RGB ours / original:

| Pair | Mean grey main to after | RMSE | A ours before to after / original | B ours before to after / original |
| --- | --- | --- | --- | --- |
| `mines-ahead` | 19.96 to 18.58 | 0.200 to 0.198 | `(15.1, 3.1, 33.2)` to `(9.8, 1.5, 23.3)` / `(5.1, 0, 14.0)` | `(31.0, 6.8, 65.4)` to `(20.4, 3.3, 46.4)` / `(7.4, 0, 24.9)` |
| `cannon-volley` | 19.60 to 18.28 | 0.198 to 0.192 | `(25.8, 3.6, 51.7)` to `(17.6, 1.7, 37.3)` / `(6.2, 0, 18.3)` | `(44.9, 7.1, 88.2)` to `(31.2, 3.7, 64.1)` / `(8.5, 0, 28.2)` |
| `pad` | 14.52 to 12.74 | 0.158 to 0.149 | `(21.5, 4.2, 45.5)` to `(14.2, 1.8, 32.2)` / `(6.7, 0, 19.1)` | `(36.3, 7.9, 74.7)` to `(24.6, 3.8, 53.4)` / `(9.5, 0, 29.1)` |

Ours' blue is still about 1.7 to 2.3 times the original's (a constant of about 2 in linear light is unread: the vis texel's gamma flags at
`0x003d6dc8`, and the original's floor blue is nearly flat across held band 3 0.51 to 0.93, so the texel the frame sampled is unmeasured; recipe in
`zone-shader.md`). Where the rest of the mean grey sits (6 x 8 grid, signed ours minus original, any pair): the mid-distance red band (ours 30 to 55
darker: the Track Fog `1.8 0.141 0.007` is not drawn), the upper right (ours 15 to 40 brighter), the floor (ours 10 to 20 brighter, now about 5 to 10),
the mines and pad. Ours' floor also carries more red than the original's (box A red 9.8 against 5.1).

**Track fog and the glass floor, wired (2026-11-24, `det-mines-ahead-structure`).** The mid-distance red band's cause is wired: a track chunk
takes the stage's Track Fog (`mesh_render::TrackFog`), and `etched_glass_tech`'s Zone variants run no facing-ramp sheen (the "grey-green
structure" on `mines-ahead` was this glass floor, present in the original, dark). `mines-ahead` 14.65 to 13.74, `pad` 8.17 to 7.68,
`cannon-volley` 15.00 to 14.18; evidence on `detonator-look.md`, "Track fog and the glass floor". The far-curve box's "8 low" (`det-glass-box-colour`, 2026-11-25) is the
mine drawn black in ours and pale violet in the original: without it the box is within 1.8 grey per channel (`detonator-look.md`, "The \"8 low\" was the mine"); the mine's lit look is `det-colour`'s. Open: the Zone variant's grid and paraboloid reflection; 2048/Omega Track fog (checked, applies, not wired: no original frame).

**The vis texel's gamma flag, read (2026-11-23, `det-floor-gain-re`, `docs/ghidra/functions/ps3-hdfury-eu/zone-vis-gamma.md`).** `zoneTexVis`'s address
word is `0x60730303` (gamma nibble 7, confidence 75): the original sRGB-decodes the strip, ours samples it raw into the linear sum. Applied alone (scratch,
reverted) it overshoots: box blue ours over original goes from 1.7-2.3 to 0.38-0.89. ~~Ready to wire on its own~~ wired (the page, "Wired"). Open, in
order: the viewport z mapping (`SET_VIEWPORT_SCALE`/`OFFSET` z; a doubled depth factor is about 1.33x after the encode), the band-independent floor term
(the original's floor red 5-9 is not the strip: Track Fog, the Detonator radial bloom), and one RPCS3 frame dump confirming `0x60730303` on the vis unit.

**The upper-middle third, partly found (2026-11-23, `det-scene`).** Cause: the stage's zero `Fog density` was read as "keep the circuit's
fog", so Talon's Junction's lilac fog (`0.26 0.22 0.38`, `0.001`) lay over the far scenery where the original's frame is black. Now a
stage that authors density 0 has no fog (`ZoneGrade::fog`; `detonator-look.md`, "Fog"). Cell (3 x 3 grid, mean absolute grey
difference, signed ours minus original) and whole-frame mean grey, before to after: `pad` 31.0 (+12.3) to 21.7 (+2.3) and 10.48 to
**8.81**; `mines-ahead` 32.3 to 24.7 and 18.53 to 16.23; `cannon-volley` 33.5 to 25.7 and 17.42 to 14.88. `pad` is under 10, the other
two are not. "Well under half" of the cell is not reached: what is left there is a white-grey ribbed slab over the track at the right
of the cell (near black in the original; not the ambient, sky reflection, bands, shadow tier, track shine or the scene-class surface,
which reads black at the slab; its draw is unfound) and the HUD panel (about 45 % of the cell; the cell without it is 10.5, 15.0 and
14.1). **Zone stages 0, 13 and 14 now draw no circuit fog too** (they author density 0); no original frame of those stages is held.
Next biggest difference per pair: the middle right third on `mines-ahead` (36.4, ours 20.7 darker) and `cannon-volley` (26.2, ours 17.8
darker), the lit mines and debris; `pad`: the upper-middle cell (21.7) then the lower-middle (14.4, ours 7.3 brighter).

Cheapest first was row 1, then row 2's gantries, then the bloom arm (all three wired, below), then rows 7 and 4.

**Zone's look in Detonator (read 2026-11-22, `det-look-re`, `detonator-look.md`).** Mode 14 is in the effect gate's mask
(`0x00206040`: modes 6, 13, 14, 21), so the Zone pieces that test the byte and not the mode run in Detonator: the
`ZoneSky.gtf` swap and gradient dome, the stage block's publication, the billboards' shared stage target. The mode-keyed
pieces have Detonator arms of their own: the settings file (`DetonatorMode[DLC3].effectSettings`), the texture sets, the
stage source (`RaceManager+0x2e10`) and the bloom block. Stage 1 authors Sky horizon and zenith `0 0 0`, Sun `0`, Fog
`0`, Scene colours `0`, Track Texture Colour `0.97 0 0`, EQ tint `171 9 255` (full table on the page).

**How ours applies it today.** `zone_grade` (`crates/raceplay/src/load/environment.rs`) already builds Detonator's grade
from `oag_hd::race::DETONATOR`: its file and DLC3 split, both texture sets, the lap-counter stage; fog, light rig, Track
and Scene recolour, hull sun and probe tint follow it per frame. So the track and scene colours are the file's.

**Wired 2026-11-22 (`det-look`).** 1. Sky: `hd_sky_model` takes `mode.on_zone_mask()`; Detonator on Talon's Junction loads
`ZoneSky.gtf`, draws the dome, and stage 1's horizon and zenith are `(0, 0, 0)` (`zone_sky_ground_truth::a_detonator_race_draws_the_zone_dome_in_its_own_stage_colours`).
2. Billboards: `zone_shares_texture` reads the new `Adverts::detonator_shares_one_texture` (HD `true`; Omega and 2048 `false`,
their Detonator frames are unread), so slots 1 to 7 show the stage's equaliser target in Detonator on HD only. 3. Bloom:
`bloom::for_mode` takes the table's feedback, sizes, frame exponent and alpha for Detonator and keeps the circuit's frame
contribution and adaption boost (`ZoneFrame::detonator_arm`, HD only). Upper band `x 200..900, y 60..300`, ours before then after
against the original `(17, 10, 10)` on mines-ahead: `(96, 111, 121)` to `(16, 8, 8)`; pair RMSE 0.289 / 0.297 / 0.264 to
0.205 / 0.223 / 0.159 (cannon-volley / mines-ahead / pad), mean grey 35.9 / 41.5 / 28.3 to 20.6 / 20.9 / 12.6.

**Still open from this list.** The bloom arm's radial values (contribution `0.1`, exponent `0.1`, distance scale `0.6`, enabled)
are not applied: `oag-post` has no radial bloom pass, in Zone either (`zone-frame.md`, "Open"). The slot 8 gate in
`gantry_visibility.rs` (`mode == Mode::Zone`, the card's Zone-grade exemption) was tried on `on_zone_mask()` and drew a
pixel-identical Detonator start frame (whether the exemption fires there was not separated), so it is left. **The pairs' violet
billboards need a spectrum:** the re-render runs `--no-audio`, whose held bands are zero, so the equaliser target is a black grid
on black and the pairs show no violet panel; with `--zone-spectrum-test` the same pad frame draws violet bars on the billboards
where the original's are (checked by eye, upper right). Row 3's floor violet is the spectrum-driven `zoneTexVis` (row 3), not a missing term; row 2's gantry violet and row 8 are not fixed by
these three: the frames still show a lit grey scenery band at upper right where the
original is dark (Scene colours authored black), so the grade's Scene recolour is the next suspect. Re-measure
the hull (row 7) and the mine and bomb colours (row 4): the colours' binds are `det-colour-re`'s reading.

What stays as it is: palette, textures, stage source, hull model, handling. 2048 and Omega: Omega's `zone_sky` is `None`
(sky source unread), 2048's Detonator sky is unread and has no frame pair; nothing to wire there yet.

**The cannon button (read 2026-11-22, `detonator-cannon.md`, "The buttons", 80): ours is right.** The cannon reads the
controls record's `+0x1a` (the ordinary *use* hold), the reload `+0x1b` (the *absorb* button), the EMP `+0x1c` (L1). From
`Pad_Update`'s index table, use is SQUARE, absorb is CIRCLE and change camera is TRIANGLE. The pairs lane's "TRIANGLE
fires, SQUARE changes the camera" is the harness: `rpcs3_pad.py` sends `triangle` as `BTN_NORTH` and `square` as
`BTN_WEST`, which RPCS3's evdev default reads as Square and Triangle, so the two reach the game swapped (swap
mechanism 70; the live result and the static read agree independently). Ours' Square fires and Circle reloads: no change
(the reload is a press edge in ours, chosen; the original's level-or-edge is unread). Also measured: the craft does not
steer itself (auto-speed is speed only);
with no stick it keeps the line for about 6 s on the first straight, and it flies into the first laid mine near 3 s (original: energy 100 to 90, an
orange screen flash, grey shards and a blue shield glow, scratch capture, no pair).
A START RACE tap before the prompt is up is held into the race and sends the craft off the track within 4 s (the capture script
waits 30 s after a restore).

The pair scripts' `--press`/`--hold` names are the harness's: its `triangle` is the game's SQUARE (fire) and its `square` the game's TRIANGLE (camera). A script that fires the original's cannon uses `triangle`; ours' fires on its own Square.

Not reached: **the EMP and the pad pair's contact.** One steered attempt (stick right 0.5 s from lap clock 1.5 s) moved the craft
toward the pad but into a mine first; the pad is at the right edge about 2.0-2.3 s into the lap and needs a steered line past the
first mines. The EMP pips, L1 and the wave were not captured. `rpcs3-hd-detonator-shots.py --steer` and `--emp-clock` exist for a
next try (tune the stick window; mines near 3 s may need the cannon fired first).

**The original's mines (2026-11-23, `det-mines`; `docs/tools/compare-page.md`, "The original's mines in a Detonator pair"; `detonator-mine.md`, "Where a mine stands").**
Claim: the middle-right cell of `mines-ahead` (36.4) and `cannon-volley` (26.2) falls well below its value and the frame toward under 10.
**False as it stands.** *Placement is carried exactly*: the pair reads the 80 `DetonatorMine` objects (heap scan, vtable `0x008642f0`) and
ours lays each on the survey lane nearest its position (`--detonator-mines`, `RaceSim::carry_detonator_mines`); the layout is the same to the bit on
three boots, all 80 within 0.47 units across the section, and the objects stand **3.0 above** ours' lane point (`HOVER`, now the mine's draw,
contact, cannon and EMP point). But with the mines in the original's places the cell stays at 35 to 46 (seeded 36.4): **the look dominates, not
the placement** (ours was a small dark rim disc, the original a lit white-violet shell with its holes and long spikes about twice the size). Size
breathing is wired (the original's `m+0xd8 = 2.3 s` read back to the digit), and the frames get *worse* (`mines-ahead` 16.23 to 18.59, `cannon-volley`
14.88 to 15.24, `pad` 8.81 to 8.80) because **the original draws its near mines about 30 % closer to the screen centre than their objects**
(`mines-ahead`; 0.87 on the volley; none at 83 to 89 units in `pad`; the far mines exact): undetermined, and ours' mines are 7 units nearer. Per pair
cell MAD (signed ours - original) seeded to carried+lift+size: `pad` 6.3 (-2.1) to 6.3 (-2.1), `mines-ahead` 36.4 (-20.7) to 46.4 (-12.7), `cannon-volley`
26.2 (-17.8) to 27.6 (-17.0). **Next:** (1) the displacement: read it from a third frame at another depth (a `--shot` at 2.3 s puts the three near mines
at 30 to 40 units), or have the maintainer say whether the original's mines are drawn ahead of their objects; (2) carry each mine's `s`/`t`
(`+0xf4`, `+0xf8`, read in the same pass with `OAG_MINE_RAW=1`) so a pair's mine is the original's brightness and size, not a history-less envelope;
(3) the pairs stay unpublished with the flag until (1).

**The displacement is the pair's camera (2026-11-24, `det-mine-look-re`; `detonator-mine-draw.md`).** The original draws each mine part at its
object's position (`SceneNode_SetLocalMatrix` `0x00327500`, no view term); the pair's push-buffer camera is 1.5 to 4 ticks of travel newer than
the picture (`mines-ahead` 3.55, `cannon-volley` 2.30, `pad` 1.55, fitted on the near mines, one cross-track scenery edge agrees; 70, not
reconciled with `hd-pair-lag-scan.py`'s 0 to 3 ticks: settle that first). The "twice the size" reads as the ring and the long spikes around an
ordinary football (by eye on one mine, 55): the ring is the `Electric_Visualiser` (bounding radius 2.45), a camera-facing billboard ours does not
draw (`DetonatorMine_PoseVisualiser` `0x00139308`, scale `1 + 0.4 (m+0xd8 - 1)` live, `0.9` dark; 65). **Ready to wire, in order:** (1) pair
tooling: render ours from the picture's camera, moving `--camera-pose` and `--pose` back by a per-grab fitted `k` (`compare-page.md`, "The picture
is older than the push buffer's camera"); likely moves every HD pair with near scenery; (2) draw the visualiser billboard; (3) carry `s`/`t` per
mine (above). Superseded: Next (1) of the paragraph above.

**Row (1) is wired for Detonator (2026-11-24, `det-pair-lag`; `compare-page.md`, "The presented lag of a Detonator grab").** Reconciled: the picture is 6.0 ticks behind RAM on 15 grabs (85), which is 2 or 4 behind the push buffer as the hull's skew is 4 or 2; `hd-pair-lag-scan.py`'s 0 to 3 was a race-mode whole-frame score. `rpcs3-hd-pair.py --detonator` fits `k` per grab from the mines (`hd_picture_lag.py`) and moves ours back; mean grey 25.3 to 17.5, 20.3 to 17.2, 23.5 to 17.1 on three pairs, unchanged where no mine is 8 to 50 units ahead (`pad`, `cannon-volley` at 2.2 s). **Next:** grab `pad` and `cannon-volley` at 2.6 to 2.7 s so a fit exists; a stop within 8 ticks of the previous one reads 4.5 to 5.5 and fits worse (50, mechanism unknown); race-mode lag is unmeasured, so `--field` stays uncorrected; the heading check refuses most fresh Detonator pairs at 1.0 to 1.7 degrees (open pitch).

**Pitch found, mines-ahead re-grabbed with the fit (2026-11-24, `det-regrab-fitted`).** The heading refusals were ours: `--pose` plus
`--pose-hold-ticks` held the spline attitude (forward y 0.030) where the original body and ours' own free flight read 0.041 to 0.047. The pair now
feeds the push buffer's hull attitude as an exact pose; heading reads 0.000 on every pair (`docs/tools/compare-page.md`, "The pitch the heading
check refused"). `mines-ahead` re-grabbed as the first stop of a boot: fit 6.03 and 6.15 ticks, mean grey 16.40 published to 14.65 and 15.79
(fit off 15.75 and 17.23); `pad` 8.82 to 8.43; `cannon-volley` 15.33 to 14.99 (the 2.2 s frame, refused before, now makes a pair at 12.95).
Goal under 10 reached on `pad` only. **Next:** the mine's body (dark ball with ring where the original's is a bright spiked sphere), the lit billboard
wall, the hull's lit strip; a cannon-volley grab at 2.7 s with the fit (the stored `b6/01` read 16.65 fitted) only if the mine body closes first.

## Zone Battle (HD mode `0xd`, Omega also `0x15`; 2048) is unread

**Read 2026-12-21**: the rules, and the writer of `rm+0x2dfc` (the Zone Battle state's per-viewport
stage counter, stepped by a human's boost), are on [zone-battle-rules.md](../../docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md);
the wiring is [zone-battle.md](zone-battle.md). The rest of this section is history.

The brief's second priority. Nothing in `docs/` recovers its rules: the stage source
`*(rm + 0x2dfc + n*4)` (per viewport) has no recorded writer
(`zone-effectsettings-loader.md`, tenth pass); `race-hud.md` names MPNitro as the Zone Battle
manager and the campaign authors it as `mode="NitroBattle"` (`AICount="7"`, `laps="0"`, a real
`NitroElim*` target triple: `crates/hd/tests/campaign_grids_ground_truth.rs`). Read recipe:
`SPNitro`'s race-manager vtable (`race-manager.md` table) for its `Update`, then
`search_instructions` for `stw` at `0x2dfc(` (folded-bias trap: also scan with
`scripts/ps3-dform-scan.py` over the update's real extent) to find what steps a viewport's
stage and what the elimination targets count. 2048 and Omega checked against it per CLAUDE.md.

**The medal side is read, the wiring waits for the race.** A `NitroBattle` cell's medal is its
race position against the rung's `1`/`2`/`3` (`<=`, unflipped; confidence 70,
`docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`), and `Cell::evaluate_medal_for_difficulty`
already reads it that way for a title whose `counting_modes` omits the mode. Not wired:
`oag_game::campaign::race_mode_for_cell` refuses the mode, and `RaceStage::campaign_tier` has no
value arm for `Other("NitroBattle")`, so the day it launches that arm needs the race-position
value (the original passes `param_1[0xb22]` there, a `u16` off the race record, not read).

## 2048 Combat is unread

`GameMode_GetKindLabel` (`0x812b021a`) shows `FE_GAMEMODE_ELIM` as `COMBAT`, so 2048's Combat
label is its Elimination; but `TrackStartup_Read`'s Combat board test `FUN_812b0880(mode, 1)`
(`track-startup-sound-bank.md`) is unread, so which mode id picks `321Go_2048_Combat.vex` is
not known. Read `FUN_812b0880` before mapping the board to `Mode::Eliminator` on 2048.

**The visualiser ring is drawn on HD (2026-11-24, `det-mine-visualiser`; `detonator-mine-draw.md`, "The visualiser, wired").** Row (2) above: the
ring is posed camera-facing and drawn with `electricity.rcsmaterial`'s own program. Published pairs (no picture-lag fit): `pad` 8.82 -> 8.82,
`mines-ahead` 16.38 -> 16.40, `cannon-volley` 15.32 -> 15.33; middle-right cell MAD 36.79 -> 36.87 and 26.42 -> 26.46: the ring lands on the wrong pixels
because ours' near mines are not where the picture has them (re-grab the pairs with the fitted lag, then re-measure). The original's ring is two smooth
circles; ours a ragged band at the disc's rim: the ring's clock `t`, the unread level readers and the roll are the candidates. **Omega draws it too (2026-11-25, `det-visualiser-2048-omega`;** its GCN program is HD's law, `detonator-mine-draw.md`). **2048 draws it too (2026-11-25,
`det-visualiser-2048`):** its USSE program is HD's law with two prefetched taps (five fetches, not three) and the colour-bearing taps squared
in code (`detonator-mine-draw.md`). **Open:** the original's ring look against ours on a lag-fitted pair (HD; no 2048 or Omega capture of the ring).
