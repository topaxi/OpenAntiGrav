//! What the simulation asks the sound system to play: [`Cue`], every sound a
//! race fires by the name the original passes to `Sound_Play`, and
//! [`CueEvent`], one cue and the craft that raised it.
//!
//! A per-tick **output** of the simulation, never `World` state (ADR-0018).
//! It lives here rather than beside the mixer so a race runs, and a server
//! builds, with no audio crate at all; which bank, bus, radius and emitter a
//! cue plays on is `oag_sound::sfx::CueTables`, on the playing side.

use oag_core::math::Vec3;

/// Seconds a wall contact must persist before another collision burst is
/// allowed, sparks and [`Cue::Collision`] alike.
///
/// **Recovered.** `ShipCollisionFx_Trigger` re-arms exactly this long after
/// every collision-variant spawn: `instance + 100 = now + 0.8`, checked on
/// entry and skipped while still armed. Here rather than beside the sparks
/// (`oag_fx::sparks`) because the cue's re-arm is simulation state.
pub const COLLISION_COOLDOWN: f32 = 0.8;

/// A sound the simulation asks for, by the name the original passes to
/// `Sound_Play`.
///
/// Every one has a recovered call site, cited on each variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cue {
    /// Crossing onto a speed pad.
    ///
    /// `Ship_ApplySpeedupPad` calls `Sound_Play(..., "SPEEDUPPAD", ...)` in its
    /// new-pad branch, the same edge that arms the engine flare
    /// (`oag_raceplay::Race::test_speedup_pads`).
    /// `docs/ghidra/functions/psp-pulse-usa/pads.md`, confidence 88. Pure's
    /// `FUN_0886b548` fires the same cue on both branches:
    /// `docs/ghidra/functions/psp-pure-usa/dry-play-cues.md`, confidence 78.
    SpeedupPad,
    /// The perfect start: a human craft's first thrust inside the launch boost's
    /// perfect window.
    ///
    /// `Race_UpdateLaunchGrade` (`0x0882773c`) writes grade 2 and calls
    /// `ExhaustFlare_OnPerfectStart` (`0x08904fd4`), which arms the flare's boost
    /// timer to `0.8` and plays `"TURBO"` from `weapons.bnk` (`DAT_08ac1df8`)
    /// like [`Self::SpeedupPad`]. `docs/ghidra/functions/psp-pulse-usa/perfect-start.md`,
    /// confidence 85, not watched.
    Turbo,
    /// Hull against wall or track.
    ///
    /// `ShipCollisionFx_Trigger` (`0x089246b4`) fires it once per contact past
    /// the 0.8 s spark cooldown, so it rides the sparks' gate.
    /// `docs/ghidra/functions/psp-pulse-usa/contact-response.md`, confidence 85.
    /// Pure's `ShipCollisionFx_Trigger` (`0x0888e340`) matches (`.COLLISIONS` in
    /// `SHIP_CL`/`SHIP_ZM`): `docs/ghidra/functions/psp-pure-usa/rocket-and-collision-fx.md`,
    /// confidence 82, the only one of the nine cues checked on a second title;
    /// the module doc's confidence-50 bet covers the rest.
    Collision,
    /// A scrape: `.GRIND`, the player's craft only.
    ///
    /// `Ship_UpdateCollisionCues` (`0x000d8bd0`) starts it for a contact that is not nose-on and
    /// over a small impulse, every other tick; no other craft grinds. Wipeout HD/Fury only
    /// (`oag_title::contact_cue::ContactCues::Impulse`). It carries a [`ContactCue`]. Not in
    /// [`Self::ALL`]: see [`Self::HD_CONTACT`].
    /// `docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`, "`Ship_UpdateCollisionCues`".
    Grind,
    /// `.COLLSHIELD`: the player's [`Self::Collision`] while its slot's Shield runs.
    ///
    /// `Ship_UpdateCollisionCues` (`0x000d8bd0`) swaps the name on the Shield pickup's slot
    /// bit; another craft plays `.COLLISIONS` whatever its shield. Wipeout HD/Fury only, and not
    /// in [`Self::ALL`]: see [`Self::HD_CONTACT`].
    /// `docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`, "`Ship_UpdateCollisionCues`".
    CollisionShield,
    /// `.GRINDSHIELD`: the player's [`Self::Grind`] while its slot's Shield runs. Wipeout
    /// HD/Fury only; see [`Self::CollisionShield`].
    GrindShield,
    /// A Detonator mine going off, at the mine.
    ///
    /// `DetonatorMine_Explode` (`0x00138e58`) plays `MINEEXPL` at volume `1.0` positioned at the
    /// mine, whether the mine was live, dark, shot or touched (confidence 82,
    /// `docs/ghidra/functions/ps3-hdfury-eu/detonator-mine.md`). Wipeout HD/Fury only, and not in
    /// [`Self::ALL`]: see [`Self::DETONATOR`]. Which weapon bank a Detonator race plays is unread
    /// (`weapons.bnk` or `weapons_det.bnk`, `cue-variables.md`, "Not determined"); `weapons.bnk`.
    MineExplosion,
    /// A Detonator bomb going off, at the bomb.
    ///
    /// `DetonatorBomb_Detonate` (`0x00134540`, `detonator-bomb.md`, 78) plays `BOMBEXPL_PC` when the
    /// bomb's `+0x58` equals its `+0x5c` and the mode is at most `14`, else `BOMBEXPL`. Those two
    /// fields are unread, so **chosen, not measured:** `BOMBEXPL` always. Wipeout HD/Fury only; see
    /// [`Self::MineExplosion`].
    BombExplosion,
    /// A pickup absorbed into the pool, or Eliminator's lap refill.
    ///
    /// `Ship_PlayAbsorbFeedback` (`0x08840640`) plays an `ABSORB` sound once
    /// before staggering ten spark instances. Not a shielded contact: its four
    /// callers are the absorb handler, `Ship_RefillLapShield` and two network
    /// callbacks (`docs/ghidra/functions/psp-pulse-usa/shield.md`, 2026-09-16).
    /// Pure's `FUN_08925e20` is the same with eight sparks, not ten:
    /// `docs/ghidra/functions/psp-pure-usa/rocket-and-collision-fx.md`, confidence 80.
    Absorb,
    /// The engine, held while the craft runs.
    ///
    /// `Exhaust_UpdateEngineSound` (`0x08904cf4`) opens the voice in its
    /// constructor and writes pitch and volume every tick;
    /// `docs/ghidra/functions/psp-pulse-usa/exhaust.md`, confidence 80. The law
    /// is in `oag_sound::sfx::Engine`. Pure's `ExhaustFlare_Init` opens the same
    /// `~ENGINE` voice with two constants (`-1143.0` base pitch, `0.01` lerp)
    /// matching bit-for-bit; the per-tick write is unchecked there:
    /// `docs/ghidra/functions/psp-pure-usa/exhaust-sound.md`, confidence 82.
    Engine,
    /// The shield, held while it is up.
    ///
    /// `Shield_Activate` (`0x0883e544`) calls `Sound_PlayLooping(1.0,
    /// entity->0x50, ..., "~SHIELD", entity + 0x54)` and keeps the handle.
    /// `docs/ghidra/functions/psp-pulse-usa/shield-pickup.md`. Pure's
    /// `FUN_0892425c` fires the same cue in the same order after `ShieldActive`:
    /// `docs/ghidra/functions/psp-pure-usa/shield-sound.md`, confidence 80.
    ///
    /// HD plays it on every craft's emitter (`Craft_ActivateShield`), with a list
    /// block of its own for a craft that is not the player's:
    /// `docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Every craft's
    /// shield and the owner's beam emitter".
    Shield,
    /// The announcer, on the same activation.
    ///
    /// The other half of `Shield_Activate`'s pair: `Sound_Play(entity, ...,
    /// "shieldactive", 0x400, 0)`. In `speech.bnk`, so a voice line. Pure fires
    /// the same cue at `0x400`, first of the pair, through a deeper call chain
    /// (unread): `docs/ghidra/functions/psp-pure-usa/shield-sound.md`, confidence 80.
    ShieldActive,
    /// The Autopilot's hum, held while the pickup is active.
    ///
    /// `Ship_FireHeldWeapon`'s held-id-6 case opens it through `FUN_0883e9b0`
    /// (the dry, no-emitter path [`Self::Blowup`] and [`Self::Disengaging`]
    /// take) and keeps the handle at `param_1+0x58`. `Autopilot_Update`'s
    /// `<= 0.0f` arm (timer expiry, not the one-second warning edge) releases
    /// it: `if (entity->0x58 != 0) { Scream_StopSound(); entity->0x58 = 0; }`.
    /// `docs/ghidra/functions/psp-pulse-usa/autopilot.md` ("`Ship_FireHeldWeapon`
    /// opens both cues", "`Autopilot_Update` counts it down"), confidence 88,
    /// wired 2026-09-25 (correcting that page's "no located opener").
    /// `Data\Sound\hud.bnk`, three waveforms, one looping, 3.04 s total
    /// (`oag-wad sounds`, `pulse-psp-usa.chd`). The string is `~AUTOPILOT`,
    /// read from the executable bytes at `0x08a7b6b0`; Ghidra's auto-label
    /// `PTR_s__AUTOPILOT_08a7b6af_1_08a7b6bc` only looks split because it
    /// substitutes `_` for the non-identifier `~`.
    ///
    /// Driven off the level `ships[0].autopilot_timer > 0.0`, as [`Self::Blowup`]
    /// is off `craft_is_exploding`, not the cue queue: the timer's expiry is the
    /// release condition, so the level reproduces open-on-rise, close-on-fall.
    Autopilot,
    /// The one-shot "autopilot engaged" line, on the same edge as [`Self::Autopilot`].
    ///
    /// Second half of the same `Ship_FireHeldWeapon` case:
    /// `FUN_0883e9b0(param_1, speech.bnk, "autopilot_eng", 0x400, 0)`, return
    /// discarded (one-shot, dry path like [`Self::Disengaging`]).
    /// `Data\Sound\speech.bnk`, two waveforms, 3.14 s total (`oag-wad sounds`,
    /// `pulse-psp-usa.chd`); `autopilot.md`'s "cue 0, 1.28 s" was one waveform.
    /// Confidence 88, 2026-09-25.
    Engaging,
    /// The announcer, one second before an Autopilot pickup lets go.
    ///
    /// `Autopilot_Update` (`0x08861404`) plays it when the remaining time crosses
    /// `1.0` (an edge kept at `craft+0x144`) through the dry, full-volume path
    /// rather than the craft's emitter, so a voice line in the player's ear.
    /// `docs/ghidra/functions/psp-pulse-usa/autopilot.md`, confidence 85. Its
    /// partners are [`Self::Autopilot`] and [`Self::Engaging`]. Pure's
    /// `FUN_0884c794` fires the same cue through the chain `ShieldActive` uses;
    /// its threshold is unread: `docs/ghidra/functions/psp-pure-usa/dry-play-cues.md`,
    /// confidence 78.
    Disengaging,
    /// The player's own craft blowing up.
    ///
    /// `Ship_SetState`'s case 4 (`0x0884430c`, via the nine-entry jump table at
    /// `0x08a7bc18`) arms the `0.5 s` state timer and plays `~BLOWUP` through
    /// `FUN_0883e9b0` (dry, volume `0x400`), keeping the handle at
    /// `craft+0xcac`: held, and the player's alone (`FUN_0883e9b0` returns
    /// without playing when `craft+0x368` is non-zero). See
    /// [`zone-mode.md`](../../../../../docs/ghidra/functions/psp-pulse-usa/zone-mode.md),
    /// confidence 85. An opponent's destruction plays nothing here; where its
    /// sound comes from was not found.
    ///
    /// Plays its list as it runs (`[key-on loop, 0x15, key-on, 0x1a 0, 0x16]`):
    /// the loop held from the start, the second waveform re-keyed every 43
    /// master ticks, by `oag_sound::sfx::repeating::Held::drive_blowup`.
    ///
    /// The one cue of nine with no confirmed Pure trigger: the string and the
    /// disc cue exist but six search methods found no call site;
    /// `docs/ghidra/functions/psp-pure-usa/blowup-sound-open.md` records them.
    Blowup,
    /// The lock-on reticle, seeking and then locked.
    ///
    /// `HudSight_UpdateTone` (`0x0881b34c`) opens one `~ROCKLOCK` voice the first
    /// frame the reticle has anything and switches a parameter between `0`
    /// (seeking) and `1` (locked), stopping the voice when the target goes. See
    /// [`lock-sight.md`](../../../../../docs/ghidra/functions/psp-pulse-usa/lock-sight.md),
    /// confidence 85.
    ///
    /// A repeating list, not two blips: `~ROCKLOCK` (`hud.bnk` cue 6) is
    /// `[0x15, guard(param 0 == 0), key-on (delay 30), guard(param 0 == 1),
    /// key-on (delay 15), 0x16]`, a beep every 30 master ticks (116 ms)
    /// seeking and every 15 (58 ms) locked, on one 0.052 s waveform (`sound.md`,
    /// "Cue parameters"). It runs as `oag_formats::sblk::runner::Runner`, held
    /// by `oag_sound::sfx::repeating::Held::drive_sight`, which writes parameter 0 each
    /// frame. A title with no measured tick builds no program and falls back to
    /// one blip per forward edge (waveform `0` seeking, `1` locked).
    ///
    /// Pure's `HudSight_UpdateTone` is a near line-for-line match (same
    /// three-state toggle, `0x400` volume, dry-chain middle hop called directly):
    /// `docs/ghidra/functions/psp-pure-usa/lockon-sound.md`, confidence 82.
    LockOn,
    /// A mine leaving the back of a craft, one per charge of a cluster.
    ///
    /// `Weapon_DropMines` (`0x088675cc`) calls `Mine_Init` (`0x08859ac8`) per
    /// charge; its first of two cue plays is `MINELAUNCH`. The emitter argument
    /// traces through two pointer hops to `+0x50`, the firing craft's emitter
    /// (as [`Self::Collision`] and [`Self::Shield`] read it). See
    /// [mine.md](../../../../../docs/ghidra/functions/psp-pulse-usa/mine.md#2026-09-06-minelaunch-is-a-plain-positional-craft-emitter-cue---mineradar-is-not),
    /// confidence 78 (two hops, short of single-hop reads' 82-85).
    ///
    /// `MINERADAR`, the second cue, is deliberately not here: it anchors to a
    /// new per-mine emitter `Mine_Init` allocates, a held per-projectile voice
    /// [`CueEvent`] and `oag_sound::sfx::SfxVoices` cannot address (held voices
    /// are keyed by grid slot). `BOMBLAUNCH`/`~BOMBRADAR` stay unwired too:
    /// `Weapon_FireBomb` (`0x08863a20`) never calls the play function.
    MineLaunch,
    /// The Plasma's wind-up, at the press rather than at release.
    ///
    /// `Plasma_Init` (`0x0885bd18`, confidence 90) plays it off the firing
    /// craft's own emitter, not the bolt's (`Sound_Play(1.0, craft->emitter, ...,
    /// "PLASMA", 0)` runs before the bolt's emitter is constructed at its
    /// `+0x5c`); decompiled 2026-09-16, see
    /// [plasma.md](../../../../../docs/ghidra/functions/psp-pulse-usa/plasma.md#plasma_init-0x0885bd18-plays-plasma-and-wo_plasma_head).
    /// So it fires when [`oag_weapons::projectile::plasma::CHARGE_SECONDS`]'s
    /// wind-up starts, not at [`Self::PlasmaTravel`]'s release edge. A plain
    /// one-shot: `PLASMA`, 3 waveforms, 0 looping, `weapons.bnk` (`oag-wad sounds`).
    Plasma,
    /// The Plasma bolt's travel loop, from release to whatever ends it.
    ///
    /// `Plasma_Launch` (`0x0885bf84`, confidence 90) starts `Sound_Play(1.0,
    /// p->emitter, ..., "~PLASMATVL", &p->pose)` on the bolt's own emitter,
    /// pointed at the bolt's matrix (`p->emitter->node = &p->matrix`, from
    /// `Plasma_Init`'s decompile 2026-09-16), so it is heard from where the bolt
    /// is, unlike [`Self::Plasma`]. `~PLASMATVL`: one waveform, 1 looping,
    /// `weapons.bnk`.
    ///
    /// Held per projectile slot, not grid slot: the gap `mine.md`'s `MINERADAR`
    /// note names. `oag_sound::sfx::SfxVoices::plasma_travel` holds
    /// [`oag_weapons::projectile::MAX_PROJECTILES`] handles driven off the
    /// world's projectile array each tick, as `oag_sound::sfx::Engine` reads craft
    /// position directly. Never pushed through the cue queue; `oag_sound::sfx::CueTables::held` is
    /// `true` so a stray push is dropped rather than played as a one-shot.
    PlasmaTravel,
    /// A Plasma bolt ending on a wall, or the 10 s timeout, never a craft.
    ///
    /// `Plasmas_Update`'s teardown pass (`0x0886b490`, confidence 90) plays it
    /// unconditionally (`Psys_Release_q`, `Plasma_SpawnDetonation`,
    /// `Sound_Play(1.0, p->emitter, ..., "PLASMAHITWALL", 0)`) for a wall hit and
    /// the `10.0 < age` timeout alike (instruction-level reread 2026-09-16), on
    /// the bolt's own emitter where it stopped.
    ///
    /// A craft hit plays [`Self::PlasmaHitShip`] instead: `Plasma_SweepCraftHit`
    /// (`0x0886afb8`) plays `PLASMAHITSHIP` and clears the emitter before pass
    /// two, so the original never plays both (`docs/ghidra/functions/psp-pulse-usa/plasma.md`,
    /// "a craft hit is the third ending"). The gate in `oag_raceplay::tick`
    /// mirrors that split; an earlier pass reused this cue as a **chosen, not
    /// measured** placeholder. A craft ending is
    /// `Impact::struck.is_some()` (`crates/weapons/src/projectile/flight.rs`).
    ///
    /// Placed at the impact point (`oag_sound::sfx::Placement::Point`,
    /// [`CueEvent::at_point`]). `PLASMAHITWALL`: 4 waveforms, 0 looping.
    PlasmaHitWall,
    /// A Plasma bolt ending on a struck craft.
    ///
    /// Measured, confidence 88 on the routing. `Plasma_SweepCraftHit`
    /// (`0x0886afb8`), the per-tick hull-cylinder sweep, plays `Sound_Play(1.0,
    /// p->emitter, ..., "PLASMAHITSHIP", 0)` and clears the emitter (`+0x5c = 0`)
    /// before `Plasma_HitCraft` and `Plasma_ApplyBlastForce`, so pass two's
    /// [`Self::PlasmaHitWall`] never also fires, by construction. See
    /// `docs/ghidra/functions/psp-pulse-usa/plasma.md` ("a craft hit is the third
    /// ending", `Plasma_SweepCraftHit` subsection).
    ///
    /// In `weapons.bnk`, bank `#866` (hash `01bec824`): `oag-wad sounds
    /// data/images/pulse-psp-usa.chd:PSP_GAME/USRDIR/Data.wad --cue PLASMAHITSHIP`
    /// reports `cue 14, cmds 35..40, 4 waveform(s), 0 looping, 3.59s total`.
    ///
    /// Placed at the impact point like [`Self::PlasmaHitWall`] (the bolt has its
    /// own emitter), via `oag_sound::sfx::Placement::Point` and [`CueEvent::at_point`].
    PlasmaHitShip,
    /// A Rocket volley's launch, once per press.
    ///
    /// `Ship_FireHeldWeapon` (`0x08844ae8`) plays `Sound_Play(1.0,
    /// *(param_1+0x50), weapons.bnk, 0, "ROCKET", 0)` in its held-id-0 case, a
    /// positional call, not the dry path of [`Self::Disengaging`] and
    /// [`Self::Autopilot`]. Confidence 88, found in the same read as
    /// `QUAKELAUNCH` and the Autopilot cues:
    /// `docs/ghidra/functions/psp-pulse-usa/autopilot.md` ("`Ship_FireHeldWeapon`
    /// opens both cues", full switch and cross-checks). Local player only: the
    /// switch sits behind `entity+0x368 == 0`, matching `Race::spend_pickup`, so
    /// it fires where [`Self::Leach`] does. It fires on the press, ahead of the
    /// spawn loop, as [`Self::QuakeLaunch`] explains: the gate never tests whether
    /// the volley got anywhere.
    Rocket,
    /// The Rocket bolt's travel loop, from launch to whatever ends it.
    ///
    /// `Rocket_Init` (`0x0885cdb8`) allocates a `0x70`-byte emitter, writes
    /// `+0x38 = 0x44160000` (`600.0f`, a rolloff distance, not
    /// `oag_audio::Emitter::CRAFT_RADIUS`) and starts a looping `~ROCKETTVL`
    /// at volume `1.0`. Confidence 85;
    /// `docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md` ("Audio, in
    /// passing"). Held per projectile slot like [`Self::PlasmaTravel`]
    /// (`oag_sound::sfx::travel::TravelVoices`).
    RocketTravel,
    /// A Rocket bolt ending on a wall or track.
    ///
    /// `RocketPool_Update`'s teardown plays `ROCKEXPLWALL` (flag `0x10`) on the
    /// bolt emitter [`Self::RocketTravel`] plays from; confidence 90. This port's
    /// 5.0 s pool-reap timeout never reaches this edge:
    /// `crates/weapons/src/projectile/flight.rs` resets the slot without writing
    /// an `Impact`, so every impact seen here is a real wall hit. The original is
    /// silent on a timeout too (settled 2026-09-25): `RocketPool_Update`
    /// (`0x0886de60`) sets only flag `0x4` on an age reap and the teardown's
    /// `Sound_Play` branches only on `0x10` vs `0x20`
    /// (`rocket-visuals.md`, "What a rocket hit spends"). Placed at the impact
    /// point (`oag_sound::sfx::Placement::Point`) like [`Self::PlasmaHitWall`].
    RocketHitWall,
    /// A Rocket bolt ending on a struck craft.
    ///
    /// The same teardown plays `ROCKEXPLSHIP` (flag `0x20`); confidence 90. Routed
    /// on `oag_weapons::projectile::Impact::struck`, as [`Self::PlasmaHitShip`].
    RocketHitShip,
    /// The Missile leaving the rail, the player's press or an opponent's
    /// (`Race::fire_missile` serves both).
    ///
    /// `Missile_Init` (`0x0885a160`, confidence 90) plays `MISSILE` and
    /// `~MISSILETVL` together (`missile.md`, "Three independent things say bit
    /// `0x40` is the Missile") without naming the emitter. Placed on the firing
    /// craft: chosen, not measured.
    Missile,
    /// The Missile's travel loop, from launch to whatever ends it.
    ///
    /// `~MISSILETVL` (the bank spells it with `~`; `missile.md` prose says
    /// `_MISSILETVL`, trust the bank) is played by `Missile_Init` (`0x0885a3f8`)
    /// on an emitter the round allocates (`round+0x64`, `+0x50` at the round's
    /// matrix, radius `+0x38 = 0x44160000` = 600.0), handle at `round+0x68`.
    /// Read 2026-09-30, confidence 88: placement and radius, which this port
    /// had chosen by reusing [`Self::RocketTravel`]'s, are measured.
    /// [`Self::Missile`] rides the caller's emitter.
    MissileTravel,
    /// A Missile glancing off a wall: every bounce, and on Pulse, Pure and HD the last wall too.
    ///
    /// `missile.md` (around line 391) reads `Missile_Update`'s bounce branch as
    /// playing `WO_MISSILE_BOUNCE` and `MISSILEEXPWALL` together, on the edge of
    /// the bounce visual (`oag_raceplay::weapons::visuals::flares::bounced_this_tick`). The
    /// wall past the last glance, and Pulse's collision cage, set bit `0x10`, off which the
    /// pool's teardown plays `MISSILEEXPWALL` again; 2048's and Omega's play
    /// [`Self::MissileExpire`]'s there
    /// (`docs/ghidra/functions/vita-2048-eu-v104/missile-endings.md`). Placed
    /// at the bolt's position, radius `600.0` ([`Self::MissileTravel`]).
    MissileHitWall,
    /// A Missile ending on a craft.
    ///
    /// `MissilePool_Update` (`0x08869588`, confidence 88, read whole 2026-09-30)
    /// plays one of two cues off the round's flags: `MISSILEEXPWALL` for bit
    /// `0x10`, `MISSILEEXPSHIP` for `0x20` (the craft-hit bit
    /// `MissilePool_TestCraftHits` sets, as `CannonPool_Update` tests), on the
    /// round's emitter with radius `600.0`. The `Sound_Play` is the `lw` at
    /// `0x08869af8` (pointer cell `0x08a7c93c`, string `0x08a7c92c`). Fires when a
    /// Missile's [`oag_weapons::projectile::Impact`] names a struck craft, at the
    /// impact point, like [`Self::RocketHitShip`].
    MissileHitShip,
    /// A Missile that outlived its fuse.
    ///
    /// The pool's second pass tests `3.0 < age` and plays the cue at pointer cell
    /// `0x08a7c950` on the round's emitter (radius `600.0`) before setting the
    /// destroy bit. That cell holds `"SHURIKENEXPL"` (read at `0x08a7c940`), a
    /// real `weapons.bnk` cue: a copy-paste slip in the original, but the
    /// original plays it, so it plays. Confidence 88 for the trigger; that it is
    /// a slip is inference. Fires for the Missile impact that struck nothing and
    /// spends no blast (`blast: false`): the fuse, and on 2048 and Omega the wall
    /// past the last glance, which posts the same cue there (`missile_ending_cue` in
    /// `oag_raceplay::weapons`). HD posts `SHURIKENEXPL` at its fuse too (`0x00143bc4`).
    MissileExpire,
    /// The Cannon's round leaving the barrel.
    ///
    /// Played at the end of `Cannon_Init` (`0x088648ec`, confidence 80),
    /// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md` around
    /// lines 460-474; the emitter is not stated. Placed on the firing craft:
    /// chosen, not measured.
    Cannon,
    /// A Cannon round ending on a wall or the track.
    ///
    /// `CannonPool_Update`'s despawn pass (`0x088582b0`, confidence 88) splits
    /// `CANNONEXPLWALL`/`CANNONEXPLSHIP` on the round's `0x10` (wall) / `0x20`
    /// (craft) flags, set by `Cannon_UpdateRound` and `Cannon_MarkCraftHit`
    /// (mirrored in `oag_weapons::projectile::cannon`). As for
    /// [`Self::RocketHitWall`], `flight.rs`'s `MAX_FLIGHT_SECONDS` reap writes no
    /// `Impact`, so an aged-out round is silent. The original matches (settled
    /// 2026-09-25): `CannonPool_Update` enters the teardown on
    /// `1.0 < age || (flags & 4) != 0`, but `Sound_Play` branches only on `0x10`
    /// vs `0x20`. Placed at the impact point; no emitter override is stated, so
    /// `oag_audio::Emitter::CRAFT_RADIUS` stays.
    CannonHitWall,
    /// A Cannon round ending on a struck craft.
    ///
    /// The despawn pass's `0x20` branch. `CANNONEXPLSHIP` plays
    /// `CANNONEXPLWALL`'s nine waveforms, verified: it owns one command in
    /// `Data.wad`'s weapon bank, opcode `0x05` (one of
    /// `oag_formats::sblk::child::CHILD_OPCODES`), whose record indexes cue 37
    /// directly. See `cue_tree_sounds` in `crates/formats/src/sblk/child.rs`.
    CannonHitShip,
    /// A Quake wave's launch, once per press.
    ///
    /// `Ship_FireHeldWeapon`'s held-id-2 case plays `Sound_Play(1.0,
    /// *(param_1+0x50), weapons.bnk, 0, "QUAKELAUNCH", 0)`, positional like
    /// [`Self::Rocket`] from the same read
    /// (`docs/ghidra/functions/psp-pulse-usa/autopilot.md`, confidence 88). It
    /// fires on the press, not a successful launch: the busy check is
    /// `Weapon_FireQuake`'s own (`cannon-quake-leachbeam.md`), reached through
    /// `Weapon_RequestFire`'s bit. Wired at `Race::spend_pickup`'s press point
    /// ahead of its busy check, so a re-press while a wave travels still plays
    /// it and the pickup is kept. Local player only (`entity+0x368 == 0`, as
    /// [`Self::Rocket`]); an opponent's Quake (`fire_opponent_quake`) is silent.
    QuakeLaunch,
    /// The Quake's wave reaching a craft, once.
    ///
    /// `QUAKEHIT` plays in the per-craft update on the rising edge of the "wave
    /// reached me" latch (`entity+0x860 & 0x40`), confidence 85,
    /// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md` around
    /// lines 930-1001. This port's edge is [`oag_weapons::projectile::quake::Wave::hit`]
    /// rising, snapshotted before `Race::advance_quake`. Placed on the struck
    /// craft: the page names the argument `owner_craft_cue_slot` but the shield
    /// gate and damage fields around it are the victim's, so this sides with the
    /// victim.
    QuakeHit,
    /// The Quake wave travelling: a held loop while its span is active.
    ///
    /// `Quake_Update` (`0x0891d268`, confidence 85), per road span: when
    /// `Quake_SampleSpan` first reports it active it spawns `WO_QUAKE`, allocates
    /// a `SoundEmitter` at the span's matrix with radius `600.0` (`0x44160000`)
    /// and plays `~QUAKETRAVEL` (pointer cell `0x08a88554`, string `0x08a88544`,
    /// `lw` at `0x0891d954`), handle kept per span; on inactive it releases the
    /// effect and stops the voice.
    ///
    /// One voice here, not two (the original has one per span, two at a join).
    /// Placed at the wave's road midpoint, where the `WO_QUAKE` visual follows.
    QuakeTravel,
    /// Detonator's speed pad charging the EMP: `"WEAPONPICKUP"` in the weapons bank, which
    /// `Craft_ApplySpeedPad`'s mode-14 arm plays on the craft's emitter in place of the boost
    /// (`docs/ghidra/functions/ps3-hdfury-eu/detonator-emp.md`, "Pads charge, they do not
    /// boost"). Raised only by a Detonator pad entry.
    WeaponPickup,
    /// The LeachBeam firing, locked onto somebody.
    ///
    /// `LeachBeam_InitLocked` (`0x08873d3c`, confidence 82) plays `LEACH` once on
    /// the shooter's emitter
    /// (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md` around
    /// lines 2058-2080). Not the unlocked case, which the page does not confirm
    /// for the same cue, so it fires from `Kind::Locked` only, in
    /// `Race::spend_pickup`'s LeachBeam arm and `Race::fire_opponent_leach_beam`.
    Leach,
    /// The LeachBeam fired with nothing to lock onto.
    ///
    /// `LeachBeam_InitUnlocked` (`0x08872da8`, confidence 85) ends with
    /// `Sound_Play(1.0, param_4, ..., "LEACHFAIL", 0)` (pointer cell
    /// `0x08a7cc20`, string `0x08a7cc14`) on the emitter `Weapon_FireLeachBeam`
    /// (`0x08866658`) fills from `shooter->emitter`, the one [`Self::Leach`]
    /// rides. A fire with no lock (`craft+0x16c == -1`) reaches it. Fires from
    /// `Race::spend_pickup`'s unlocked arm; an opponent only fires with a lock.
    LeachFail,
    /// The LeachBeam's body, one held voice per **locked** beam instance, for as
    /// long as it exists: through its disconnect linger and not only while
    /// [`connected`](oag_weapons::projectile::leach_beam::Beam::connected).
    ///
    /// `LeachBeam_InitLocked` allocates a dedicated `SoundEmitter_Init` emitter at
    /// the instance's `+0x4c` (falloff `600.0`) "carried by the beam itself", so
    /// its life is the `Instance`'s, the span
    /// `oag_raceplay::weapons::visuals::advance_leach_beam_ribbon` reads for the ribbon.
    /// The bank spells it `~LEACHATTACH` (prose says `_LEACHATTACH`; trust the
    /// bank, the trap [`Self::MissileTravel`] warns of). Where it is heard is
    /// title data (`oag_title::LeachAttachEmitter`): the firing craft's emitter
    /// on HD; elsewhere the midpoint between the two craft, chosen, not
    /// measured, as the page never resolves what the beam's scene node tracks.
    LeachAttach,
    /// A locked LeachBeam's pulse, once each time its ribbon's scroll cursor
    /// wraps to zero.
    ///
    /// `LeachBeam_Advance`'s pulse block re-spawns `WO_LEACHBEAM_ENERGY` at the
    /// target and plays `LEACHENERGY` (falloff `300.0`), both read off the
    /// decompile: `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`,
    /// "Assets and cues - checked, not assumed". Wired 2026-09-25 off
    /// `oag_fx::beam::Ribbon::advance`'s pulse edge, pushed as a
    /// [`CueEvent::at_point`] in
    /// `oag_raceplay::weapons::visuals::advance_leach_beam_ribbon`.
    ///
    /// Position is chosen, not measured: the page does not show `LEACHENERGY`'s
    /// emitter argument apart from the effect's, so it uses the effect's point
    /// (`Ribbon::energy_point`), not [`Self::LeachAttach`]'s midpoint, like
    /// [`Self::ShurikenTravel`]'s unread emitter.
    LeachEnergy,
    /// A Shuriken leaving the craft.
    ///
    /// `Shuriken_Init` (`0x08877280`, confidence 88) plays `SHURIKEN` (pointer
    /// cell `0x08a7cd44`, string `0x08a7cd38`, `weapons.bnk` cue 29) on the
    /// caller's emitter, the firing craft's, before it allocates the blade's,
    /// like [`Self::Plasma`]. Fires from `Race::spend_pickup`'s Shuriken arm and
    /// `throw_opponent_shuriken`.
    ShurikenLaunch,
    /// A Shuriken glancing off a wall.
    ///
    /// `Shuriken_Bounce` (`0x088778ac`, confidence 88) plays `SHURIKENHIT` on
    /// every bounce (`Sound_Play` at `0x08877b60`), on the edge of the
    /// `WO_SHURIKEN_BOUNCE` visual (`oag_raceplay::weapons::visuals::flares::bounced_this_tick`).
    /// On the blade's own emitter: it loads `round+0x50`, writes `300.0`
    /// (`0x43960000`) to `+0x38` and plays through it, correcting an earlier
    /// "placed on the firing craft" choice.
    ShurikenHit,
    /// The Shuriken's travel loop, from throw to whatever ends it.
    ///
    /// `Shuriken_Init` allocates a bolt-owned emitter at `round+0x50`
    /// (`SoundEmitter_Init`, pointed at the round's matrix at `round+0xf0`,
    /// `+0x38 = 300.0`) and plays `~SHURIKENTRAVEL` through it, handle at
    /// `round+0x54`. Read 2026-09-30, confidence 88, replacing the reading that
    /// it rode the craft's emitter. Held per projectile slot at the blade's
    /// position, radius `300.0`.
    ShurikenTravel,
    /// The Repulser firing: `REPULSOR`, `weapons.bnk` cue 33, five waveforms.
    ///
    /// `Repulser_Init` (`0x08875210`, confidence 84) plays it with
    /// `Sound_Play(1.0, firer_emitter, ..)` on the firing craft's emitter
    /// (`rec->node->+0x50`). Pushed by `Race::fire_repulser` on the firer's slot.
    /// `docs/ghidra/functions/psp-pulse-usa/repulser.md`.
    Repulsor,
    /// A Repulser wave hitting a craft: `REPULSORHIT`, `weapons.bnk` cue 35.
    ///
    /// `Repulser_HitCraft` (`0x0886d254`, confidence 84) points the Repulser's
    /// emitter at the struck craft's node, sets radius `300.0` (`0x43960000`) and
    /// plays this: one waveform, 1.14 s, on both PSP discs (`sfx_ground_truth`).
    /// `oag-wad sounds` lists zero waveforms in its command range, a limit of
    /// that listing, not the bank.
    RepulsorHit,
    /// The start-of-race voice: `"ready"`, a timeline of several waveforms.
    ///
    /// `RaceMode_SetState` (`0x08827350`) plays it entering state 1, which
    /// `RaceMode_UpdateIntro_q` (`0x08829e6c`) hands the race to after its intro
    /// substates: `Sound_PlayNamedInSlot(..., "ready", 0x400, 0, 0, 0)`, the dry
    /// path of [`Self::Disengaging`]. Measured live on Pulse (PSP), Time Trial,
    /// a single race and Eliminator: it starts 180 ticks before [`Self::Go`]
    /// (`oag_raceplay::countdown`) with no other cue between. Its words are not
    /// identified, and the gantry's `3`, `2`, `1` start no cue.
    ///
    /// The bank is the mode's speech bank, picked by `World_LoadTrack`:
    /// `speech.bnk` (cue 11, six waveforms, 3.73 s), `speech_elim.bnk`
    /// (Eliminator, cue 19, 3.00 s) or `speech_zone.bnk` (Zone, cue 15, 2.48 s).
    /// Not in [`Self::ALL`]: it loads only on a title whose
    /// `oag_title::RaceDefaults::countdown_voice` is set (measured on Pulse and Pure, lent to the rest), through
    /// `oag_sound::sfx::Banks::load_countdown`.
    /// `docs/ghidra/functions/psp-pulse-usa/countdown-voice.md`.
    Ready,
    /// The voice that says go: `"go"`, 0.80 s in every speech bank.
    ///
    /// `RaceMode_UpdateCountdown` (`0x088274b4`) plays it in the call that runs
    /// `Race_StartRacing` and `RaceMode_SetState(2)` when the timer reaches zero.
    /// Measured live: the frame before the first craft update that applies
    /// thrust, the last gated tick here. See [`Self::Ready`].
    Go,
    /// The announcer line `"cont_elim"`, the only sound an opponent's destruction
    /// makes in the original: `FUN_08840500` (`0x08840590`) plays it dry
    /// (`Sound_PlayNamedInSlot`, `0x400`) when a non-player craft's state 6
    /// expires, in every mode except 2, 8 and 18 (Demo, Elimination, Multiplayer
    /// Elimination); confidence 90 (three live logs and a decompile,
    /// `docs/ghidra/functions/psp-pulse-usa/zone-rest.md`). In the mode's speech
    /// bank, loaded beside [`Self::Ready`]. Raised by `Race::tick_destroyed_craft`.
    ContElim,
    /// The perfect-lap announcer line, played on the crossing tick the
    /// perfect-lap message line is raised: `"PERFECT_LAP"` in the speech bank.
    ///
    /// Pulse: `FUN_08829778` (`0x08829778`) plays it dry (`Sound_PlayNamedInSlot`,
    /// `0x400`) in the mode's speech slot `DAT_08ac1dfc` while the race is
    /// running and `craft+0x860 & 0x200000` is set, the bit
    /// `Craft_UpdateLapProgress` sets with the HUD's perfect-lap flag. HD:
    /// `Sound_QueueAnnouncerCue` in the message drain (`0x91d20`). The name is
    /// title data (`oag_title::lap_hud::LapVoices`); a title without one plays
    /// nothing. Not in [`Self::ALL`]: it loads through
    /// `oag_sound::sfx::Banks::load_lap_voices` only where a title names it.
    /// `docs/ghidra/functions/psp-pulse-usa/hud-message-triggers.md`.
    PerfectLap,
    /// The new-lap-record announcer line: `"NEW_LAP_REC"`, raised with the
    /// new-lap-record message line. HD only; Pulse's bank carries it and its
    /// executable never names it. See [`Self::PerfectLap`].
    NewLapRecord,
    /// Detonator's EMP reaching its threshold: the `"EMPREADY"` announcer line
    /// (`Detonator_UpdateRace` through `Sound_QueueAnnouncerCue`, `detonator-emp.md`). Named
    /// by the title (`oag_title::DetonatorVoices`); not in [`Self::ALL`].
    EmpReady,
    /// The EMP's gauge full: `"EMPFULL"`. See [`Self::EmpReady`].
    EmpFull,
    /// HD's in-race Speed Lap gold jingle: `"gold_med_shrt"` in
    /// `speech_results.bnk`, played by `Craft_UpdateLapProgress` (`0x000e553c`)
    /// with the medal line on every new race-best lap inside the tier. A
    /// title's name for it is `oag_title::lap_hud::SpeedLapMedal`; not in
    /// [`Self::ALL`], loaded only where a title names it.
    SpeedLapGold,
    /// `"silver_med_shrt"`. See [`Self::SpeedLapGold`].
    SpeedLapSilver,
    /// `"bronze_med_shrt"`. See [`Self::SpeedLapGold`].
    SpeedLapBronze,
    /// The wrong-way warning lighting: `"WRONGWAY"`, once per blink, played dry at `0x400`
    /// with the HUD's own bank (`Hud_UpdateWrongWay`, `docs/gameplay/wrong-way.md`).
    WrongWay,
    /// The HUD's message line sounding: `"MESSAGE"` in `hud.bnk` (0.34 s), played
    /// dry (`Sound_PlayNamedInSlot`, `0x400`) by `Hud_UpdateMessages`
    /// (`0x0881f148`) the tick a slot starts showing. Decompiled, not yet heard
    /// against a live frame: `docs/ghidra/functions/psp-pulse-usa/hud-messages.md`.
    /// Raised by `Race::tick` off `oag_hud::messages::MessageBoard::just_shown`.
    Message,
    /// The HD-lineage magstrip hum, started once as a craft comes onto a strip.
    ///
    /// `Ship_StartMagstripSound` (`0x012f8c70`, Omega) starts `_magstrip01`
    /// (`~magstrip01` in HD's `shiphd.bnk`, under a `### Magstrip` label) on a
    /// group named `MagStrip_Player` or `MagStrip_NPC`. The per-tick update
    /// `FUN_01762e80` raises it behind an arming flag that is `1` at
    /// construction: over the strip and armed, start and disarm; on the falling
    /// edge, stop and re-arm. Shape 80, arguments 55 -
    /// `docs/ghidra/functions/ps4-omega-eu/ships-effects.md`, "2026-10-05,
    /// magstrip-omega-law lane". Raised by `RaceView::advance_magstrip_wake`, on a
    /// title that builds the class only.
    ///
    /// Held: the cue is the start and [`Self::MagstripStop`] the end, so it never
    /// reaches the one-shot path; the arming flag stops a restart until the craft
    /// leaves the strip.
    ///
    /// Chosen, not measured: the sound group has no mixer counterpart, so the
    /// player's craft and a rival's differ only in slot, and `~magstrip01` is a
    /// 35-waveform tree this reader flattens, so the voice is drawn until one
    /// loops (see `sfx::slot_held`).
    Magstrip,
    /// The falling edge of [`Self::Magstrip`]: `Ship_StopMagstripSound`
    /// (`0x01312770`) sets the stop bit on the instance and every group voice. An
    /// action, not a sound: loads nothing, not in [`Self::ALL`].
    MagstripStop,
    /// HD's destroyed craft at the blast, the local player's: `EXPLBIG_PC`.
    ///
    /// `Ship_PlayDestroyExplosion` (`0x000d96c8`) plays it with `Sound_PlayBankCue` (flags
    /// `0x400`) on the emitter that rides the body; every other craft plays [`Self::ShipExplosion`].
    /// Raised on entering state 4 when `oag_title::destroyed::DestroyedSound::Ship` is the
    /// title's. `docs/ghidra/functions/ps3-hdfury-eu/ship-destroy.md`, row 3, confidence 82.
    ShipExplosionPlayer,
    /// HD's destroyed craft at the blast, any craft but the local player: `EXPLBIG`.
    ShipExplosion,
    /// Pure's small blast, `EXPLSMALL` on the craft's own emitter at state 5 (every craft, no
    /// `_PC`: `docs/ghidra/functions/psp-pure-usa/ship-destroy.md`, row 14). Its big blast is
    /// [`Self::ShipExplosion`], thrown at state 6 (row 18). Loaded from the title's ship bank
    /// where `DestroyedSound::BlowupAndBlasts` or `BlowupAndPlayerBlasts` is the title's; not in
    /// [`Self::ALL`].
    ShipExplosionSmall,
    /// Pulse's small blast on the local player's craft, `EXPLSMALL_PC`, dry
    /// (`FUN_0883e064`, `docs/ghidra/functions/psp-pulse-usa/emitter-range.md`, "The destroyed
    /// craft's cues"). Not in [`Self::ALL`].
    ShipExplosionSmallPlayer,
    /// Pulse's `SHIP_DEST`, the announcer's line with the player's big blast in Zone, out of the
    /// results speech bank (`FUN_088407b0`, the same page). Not in [`Self::ALL`].
    ShipDestroyedLine,
    /// The local player's looped `~SHIP_DESTROYED`, started with the blast (row 3).
    ///
    /// Held, per slot: the cue is the start and [`Self::ShipDestroyedStop`] the end, which
    /// state 6 and state 8 raise (rows 12 and 15). Not in [`Self::ALL`]: see [`Self::HD_DESTROYED`].
    ShipDestroyed,
    /// The end of [`Self::ShipDestroyed`]. An action, not a sound.
    ShipDestroyedStop,
    /// `~SHIP_ONFIRE` on a destroyed craft's own emitter, ordinary races only (row 3).
    ///
    /// Held, per slot, started with the blast and stopped by [`Self::ShipOnFireStop`] when
    /// state 8 is reached (row 15), which an ordinary race never reaches: the wreck burns to
    /// the race's end.
    ShipOnFire,
    /// The end of [`Self::ShipOnFire`]. An action, not a sound.
    ShipOnFireStop,
    /// A Zone craft's end: `"shipdestroy"` out of the race's environment bank, played dry once
    /// every other cue is stopped (`Ship_SetState`'s case 4 in mode 6, row Z5 of
    /// `docs/ghidra/functions/ps3-hdfury-eu/zone-destroy.md`, confidence 85). Named by the title
    /// (`oag_title::destroyed::ZoneEnd::cue`); not in [`Self::ALL`].
    ShipDestroy,
    /// The front end's cursor moving up a list: `"UPDOWN"` in Pulse's
    /// `frontend.bnk`, `"navUp"` in HD's.
    ///
    /// Pulse: `Sound_PlayNamedInSlot(ui, bank slot 0, "UPDOWN", 0x400, 0, 0, 0)`,
    /// the dry no-emitter path, from `FUN_088a3b1c` (grid move that landed),
    /// `FUN_088a4e60`, `FUN_088a9db4`/`FUN_088a9e7c`, `FUN_088b528c`,
    /// `FUN_088cae88`, `GridSelection_Update` and `TrackSelection_Update`
    /// (`docs/ghidra/functions/psp-pulse-usa/menu-sounds.md`, confidence 88).
    /// Three waveforms on Pulse, one on Pure. HD plays a cue per direction
    /// (`docs/ghidra/functions/ps3-hdfury-eu/menu-sounds.md`). The four move
    /// cues and the two step cues are one role each so a title can name a
    /// cue per direction; the name is `oag_title::MenuCues`'s, not
    /// `oag_sound::sfx::CueTables::name`'s. Not in [`Self::ALL`]: they load through
    /// `oag_sound::sfx::MenuSfx` from `oag_title::SoundBanks::frontend`.
    MenuUp,
    /// The cursor moving down. See [`Self::MenuUp`].
    MenuDown,
    /// The cursor moving left. See [`Self::MenuUp`].
    MenuLeft,
    /// The cursor moving right. See [`Self::MenuUp`].
    MenuRight,
    /// A value stepped left: Pulse's `"LEFTRIGHT"` (`FUN_088aaae4`,
    /// `FUN_088cae88` and `FUN_088e4fd0` play it on a row's value changing),
    /// HD's `"navLeft"`. See [`Self::MenuUp`].
    MenuStepLeft,
    /// A value stepped right. See [`Self::MenuStepLeft`].
    MenuStepRight,
    /// A confirmed choice: `"ACCEPT"`. `ConfirmButton_Update` plays it when
    /// the button's redirect resolves, `FUN_088ed05c` the same on the track
    /// screen; a widget's `+0x269` flag suppresses it. HD plays `accept` or,
    /// in the Fury style, `accept_fury`. See [`Self::MenuUp`].
    MenuAccept,
    /// Back, or a refused move: `"DECLINE"`. Played for the back button
    /// (`ConfirmButton_Update`'s secondary-button branch), for a confirm the
    /// button's own check refuses, and for a grid move onto an empty cell
    /// (`FUN_088a3b1c`) - there it takes the place of [`Self::MenuUp`],
    /// it does not follow it. HD's is `reject` or `reject_fury`. See [`Self::MenuUp`].
    MenuDecline,
    /// A line of text typing in: `"TELETYPE"`, one waveform at 48,051 Hz.
    /// `FUN_088b6514` plays it per character, pitched by the glyph's measured
    /// width (`(width / 100 - 1) * 0.2 * 90`). Nothing in this port types text
    /// in, so it is declared with its name and bank and neither loaded nor
    /// fired: it is not in [`Self::FRONT_END`].
    MenuTeletype,
    /// The finishing-place line for first: `"FIRST_PLACE"`, in `speech_results.bnk`.
    /// `EndRaceResults_Update` plays it dry (`Sound_PlayNamedInSlot` at `0x400`)
    /// for a place of 1; see [`Self::RESULTS`] and
    /// `docs/ghidra/functions/psp-pulse-usa/menu-sounds.md`.
    ResultsFirst,
    /// `"SECOND_PLACE"`. See [`Self::ResultsFirst`].
    ResultsSecond,
    /// `"THIRD_PLACE"`. See [`Self::ResultsFirst`].
    ResultsThird,
    /// The gold medal jingle: `"gold_med"`, in `speech_results.bnk`.
    /// `EndRaceRewards_OnEnter` plays it dry as the gold trophy is unpaused,
    /// campaign cells only.
    MedalGold,
    /// `"silver_med"`. See [`Self::MedalGold`].
    MedalSilver,
    /// `"bronze_med"`. See [`Self::MedalGold`].
    MedalBronze,
    /// The start beat: `"HBEAT"`, three groups of key-ons on delays of 125, 205 and 205
    /// master ticks, played **with** [`Self::Ready`].
    ///
    /// Wipeout HD's `RaceManager_SetPhase` phase 1 (`0x0005673c`) queues `ready` and then
    /// calls `Sound_PlayBankCue(..., "HBEAT", 0x400)`, and a live cue-start log on RPCS3 shows
    /// the two 8 audio ticks apart with nothing else between them and `go`
    /// (`docs/ghidra/functions/ps3-hdfury-eu/countdown-voice.md`). Wipeout 2048 plays it in a
    /// named mode the same way. Not in [`Self::ALL`] or [`Self::COUNTDOWN`]: it loads only
    /// where `oag_title::CountdownVoice::beat` names it, through
    /// `oag_sound::sfx::Banks::load_countdown`.
    StartBeat,
    /// A weapon pad refused the craft, its `<WeaponSet>` holding nothing of the pad's class:
    /// 2048's and Omega's `NGP_DenyWeapon`, for a person's craft only
    /// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md`, "The refusal"). Not in
    /// [`Self::ALL`]: it loads only where `oag_title::SoundBanks::pad_refused` names it.
    PadRefused,
    /// The gifted heavy Cannon's round leaving the barrel: 2048's and Omega's `NGP_CannonHeavy`
    /// in place of `NGP_Cannonfire` (`docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md`,
    /// "Presentation"). Not in [`Self::ALL`]: it loads only where a title's
    /// `oag_title::HashedCues` or Wwise table names it, and plays [`Self::Cannon`]'s own
    /// sound where it is not loaded.
    CannonHeavy,
    /// The second post of a speed-pad crossing, the crossing team's own layer: 2048's
    /// `Pad_<team>` out of its ship bank, posted beside [`Self::SpeedupPad`]'s `Pad_General`
    /// (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`). Raised with every
    /// [`Self::SpeedupPad`]; not in [`Self::ALL`]: it loads only where
    /// `oag_title::Crossfade::speed_pad` names the team's cue.
    SpeedupPadTeam,
    /// A new pad counted by the Feisar prototype's meter: 2048's and Omega's
    /// `FeisarProtoSpeedPad`, posted to the manager for a person's craft alone
    /// (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`, "The prototype's pad"). Not
    /// in [`Self::ALL`]: it loads only where a title names it.
    SpeedupPadProto,
    /// A weapon pad answered the craft (its `<WeaponSet>` holds the pad's class and the pad is
    /// not cooling down): 2048's `ActivateWPad`, posted with [`Self::WeaponPadOffensive`] or
    /// [`Self::WeaponPadDefensive`]
    /// (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`). Not in [`Self::ALL`]: it
    /// loads only where a title's `oag_title::HashedCues` names it.
    WeaponPadActivate,
    /// An offensive weapon pad answered the craft: 2048's `WPickup_1`. See
    /// [`Self::WeaponPadActivate`].
    WeaponPadOffensive,
    /// A defensive weapon pad answered the craft: 2048's `WPickup_2`. See
    /// [`Self::WeaponPadActivate`].
    WeaponPadDefensive,
    /// The announcer naming the weapon a pad just handed the player: 2048's `NGP_PICKUP_<weapon>`,
    /// a streamed line in the team's voice (`docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md`).
    /// Raised for a person's grant only; not in [`Self::ALL`]: it loads only where
    /// `oag_title::SoundBanks::streamed_speech` names it.
    PickupVoice(PickupVoice),
    /// The announcer's verdict on the race summary: 2048's `RACE_Pass`, posted once as the summary
    /// writes `FE_PASS` (`docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md`). Raised by the
    /// end-of-race pages, not the simulation; not in [`Self::ALL`].
    PassVoice,
    /// [`Self::PassVoice`] for an elite pass: `RACE_Elite_pass`.
    ElitePassVoice,
    /// An announcer's line about the race itself, where a title names it in
    /// `oag_title::lap_hud::LapHud::race_voices`.
    RaceVoice(RaceVoice),
    /// The player's left air brake was pressed: 2048's `flaps_l`, or `ZONE_Airbrake` on a
    /// Zone craft, posted dry (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`,
    /// "The flap cues"). Raised only where the race loaded the cues; not in [`Self::ALL`].
    FlapLeft,
    /// The right air brake. See [`Self::FlapLeft`].
    FlapRight,
    /// An air brake's sound while it is held: `~AIRBRAKE_MONO`, one handle a side, dry and
    /// turned towards its side (`docs/ghidra/functions/psp-pulse-usa/air-brake-sound.md`,
    /// confidence 90; Pure's `air-brake-sound.md` has the same calls). A level the sound layer
    /// follows, never raised as an event. Not in [`Self::ALL`]: it loads only where
    /// `oag_title::SoundBanks::air_brake` says so.
    AirBrake,
    /// 2048's Zone stage wave starting: `ZONE_Wave` out of the Zone ship bank, posted dry
    /// (`Zone_UpdateStage`, `0x81044cfc`; `docs/rendering/2048-zone-growing.md`, "When the
    /// front runs"). Raised only where the circuit's law has a pulse; not in [`Self::ALL`].
    ZoneWave,
    /// The wave's shorter sibling starting: `ZONE_Pulse`. See [`Self::ZoneWave`].
    ZonePulse,
    /// The gear-up 2048 posts beside `go` when a Zone race's countdown ends:
    /// `Ship_Gear_up_PirProto`, through the plain sound manager
    /// (`docs/ghidra/functions/vita-2048-eu-v104/countdown-voice.md`, "The gear-up beside Go_NGP").
    /// Raised on every Zone race's GO tick and loaded only by an event's start; not in
    /// [`Self::ALL`].
    ZoneGearUp,
    /// A sound of a touch front end (2048's `newGUI_*` family), loaded by
    /// `oag_sound::sfx::MenuSfx` under the name `oag_title::TouchCues` gives it.
    /// Not in [`Self::ALL`] or [`Self::FRONT_END`].
    Touch(TouchCue),
}

/// The line a [`Cue::RaceVoice`] speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RaceVoice {
    /// The last lap starting.
    FinalLap,
    /// The player's race ending.
    Complete,
    /// The finishing place, `1` to `8`.
    Place1,
    Place2,
    Place3,
    Place4,
    Place5,
    Place6,
    Place7,
    Place8,
    /// The last round of a tournament ending.
    TournamentComplete,
}

impl RaceVoice {
    /// Every line.
    pub const ALL: [Self; 11] = [
        Self::FinalLap,
        Self::Complete,
        Self::Place1,
        Self::Place2,
        Self::Place3,
        Self::Place4,
        Self::Place5,
        Self::Place6,
        Self::Place7,
        Self::Place8,
        Self::TournamentComplete,
    ];

    /// The line for finishing `place`th, `None` past eighth.
    #[must_use]
    pub fn of_place(place: u8) -> Option<Self> {
        Self::ALL[2..10]
            .get(usize::from(place).checked_sub(1)?)
            .copied()
    }
}

/// The weapon a [`Cue::PickupVoice`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PickupVoice {
    Rockets,
    Missile,
    Mines,
    Plasma,
    Cannon,
    Quake,
    LeachBeam,
    Shield,
    Turbo,
    Autopilot,
    Bomb,
}

impl PickupVoice {
    /// Every weapon an announcer line names.
    pub const ALL: [Self; 11] = [
        Self::Rockets,
        Self::Missile,
        Self::Mines,
        Self::Plasma,
        Self::Cannon,
        Self::Quake,
        Self::LeachBeam,
        Self::Shield,
        Self::Turbo,
        Self::Autopilot,
        Self::Bomb,
    ];

    /// The line for `weapon`, or `None` for one no line names (the Repulser, the Shuriken, the
    /// Disruptor, a mod's own).
    #[must_use]
    pub fn of(weapon: oag_tables::weapons::Weapon) -> Option<Self> {
        use oag_tables::weapons::Weapon;
        Some(match weapon {
            Weapon::Rocket => Self::Rockets,
            Weapon::Missile => Self::Missile,
            Weapon::Mine => Self::Mines,
            Weapon::Plasma => Self::Plasma,
            Weapon::Cannon => Self::Cannon,
            Weapon::Quake => Self::Quake,
            Weapon::LeachBeam => Self::LeachBeam,
            Weapon::Shield => Self::Shield,
            Weapon::Turbo => Self::Turbo,
            Weapon::Autopilot => Self::Autopilot,
            Weapon::Bomb => Self::Bomb,
            Weapon::Repulser | Weapon::Shuriken | Weapon::Disruptor | Weapon::Extension(_) => {
                return None;
            }
        })
    }
}

/// What happened on a touch front end, one role per cue name the title posts
/// (`docs/ghidra/functions/vita-2048-eu-v104/menu-sounds.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TouchCue {
    /// A tile or button tapped.
    Select,
    /// The pad's or the pointer's focus moved across a screen's tiles.
    Focus,
    /// An event card's Launch, or a results screen's continue.
    Confirm,
    /// An event card's Back.
    Deny,
    /// A slider stepped, or a press on a screen's `<Redirect>` that went through.
    Step,
    /// A list's choice or a card's page changed.
    Change,
    /// The profile screens came up.
    ProfileEnter,
    /// The title screen came up, or an event opened from the map.
    Reveal,
    /// The objective summary came up.
    Objective,
    /// The race summary came up, or the home square was tapped.
    Summary,
}

impl TouchCue {
    /// Every role.
    pub const ALL: [Self; 10] = [
        Self::Select,
        Self::Focus,
        Self::Confirm,
        Self::Deny,
        Self::Step,
        Self::Change,
        Self::ProfileEnter,
        Self::Reveal,
        Self::Objective,
        Self::Summary,
    ];
}

impl Cue {
    /// The in-race Speed Lap medal jingles. See [`Self::SpeedLapGold`].
    pub const SPEED_LAP_MEDAL: [Self; 3] = [
        Self::SpeedLapGold,
        Self::SpeedLapSilver,
        Self::SpeedLapBronze,
    ];

    /// The announcer lines beside the lap messages, loaded from the speech bank
    /// under the names a title gives them. See [`Self::PerfectLap`].
    pub const LAP_VOICES: [Self; 2] = [Self::PerfectLap, Self::NewLapRecord];

    /// The two start-of-race cues, loaded on their own because their bank is the
    /// mode's, not the title's. See [`Self::Ready`].
    pub const COUNTDOWN: [Self; 3] = [Self::Ready, Self::Go, Self::ContElim];

    /// Every cue this port fires, which is every one it knows how to load.
    /// The navigation sounds the front end plays, loaded by
    /// `oag_sound::sfx::MenuSfx` from the title's front-end bank and nothing else.
    ///
    /// Not in [`Self::ALL`]: a race does not read that bank. [`Self::MenuTeletype`]
    /// is left out because its trigger's extra argument is unread.
    pub const FRONT_END: [Self; 8] = [
        Self::MenuUp,
        Self::MenuDown,
        Self::MenuLeft,
        Self::MenuRight,
        Self::MenuStepLeft,
        Self::MenuStepRight,
        Self::MenuAccept,
        Self::MenuDecline,
    ];

    /// The end-of-race place and medal lines, loaded by `oag_sound::sfx::MenuSfx`
    /// from the title's results bank (`oag_title::FrontEndSounds::results`)
    /// when it names one.
    pub const RESULTS: [Self; 6] = [
        Self::ResultsFirst,
        Self::ResultsSecond,
        Self::ResultsThird,
        Self::MedalGold,
        Self::MedalSilver,
        Self::MedalBronze,
    ];

    /// The contact cues only Wipeout HD/Fury's list-walking handlers have: loaded beside
    /// [`Self::ALL`] on a title whose sequence tick walks cue variables, and on no other, so a
    /// title without them reports no `.GRIND` it never had.
    pub const HD_CONTACT: [Self; 3] = [Self::Grind, Self::CollisionShield, Self::GrindShield];

    /// The four contact cues, `.COLLISIONS` and `.GRIND` and their Shield twins.
    pub const CONTACT: [Self; 4] = [
        Self::Collision,
        Self::CollisionShield,
        Self::Grind,
        Self::GrindShield,
    ];

    /// Detonator's two explosion cues, loaded beside [`Self::HD_CONTACT`] and on no other title:
    /// only HD's Detonator events raise them.
    pub const DETONATOR: [Self; 3] = [Self::MineExplosion, Self::BombExplosion, Self::WeaponPickup];

    /// HD's destroyed-craft cues, loaded beside [`Self::HD_CONTACT`] and on no other title.
    pub const HD_DESTROYED: [Self; 4] = [
        Self::ShipExplosionPlayer,
        Self::ShipExplosion,
        Self::ShipDestroyed,
        Self::ShipOnFire,
    ];

    pub const ALL: [Self; 44] = [
        Self::SpeedupPad,
        Self::Message,
        Self::WrongWay,
        Self::Turbo,
        Self::Collision,
        Self::Absorb,
        Self::Engine,
        Self::Shield,
        Self::ShieldActive,
        Self::Autopilot,
        Self::Engaging,
        Self::Disengaging,
        Self::Blowup,
        Self::LockOn,
        Self::MineLaunch,
        Self::Plasma,
        Self::PlasmaTravel,
        Self::PlasmaHitWall,
        Self::PlasmaHitShip,
        Self::Rocket,
        Self::RocketTravel,
        Self::RocketHitWall,
        Self::RocketHitShip,
        Self::Missile,
        Self::MissileTravel,
        Self::MissileHitWall,
        Self::MissileHitShip,
        Self::MissileExpire,
        Self::Cannon,
        Self::CannonHitWall,
        Self::CannonHitShip,
        Self::QuakeLaunch,
        Self::QuakeHit,
        Self::QuakeTravel,
        Self::Leach,
        Self::LeachFail,
        Self::LeachAttach,
        Self::LeachEnergy,
        Self::ShurikenLaunch,
        Self::ShurikenHit,
        Self::ShurikenTravel,
        Self::Repulsor,
        Self::RepulsorHit,
        Self::Magstrip,
    ];
}

/// What a mod's `play-mod-sound` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModSoundMode {
    /// Once, from the craft.
    Once,
    /// A loop that follows the craft until a [`Self::Stop`].
    Loop,
    /// Ends the loop of the same sound and slot.
    Stop,
}

/// One of a mod's own sounds asked for, and the craft it comes from: a per-tick output
/// beside [`CueEvent`], never `World` state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModSoundEvent {
    /// The mod that asked.
    pub mod_id: String,
    /// The sound's place in the mod's `[sounds]`, in name order.
    pub index: u16,
    /// The grid slot whose emitter plays it.
    pub slot: u8,
    /// Once, start a loop or stop one.
    pub mode: ModSoundMode,
}

/// A loop of a mod's own sound that is wanted now: a `play-mod-sound` `Loop` no `Stop` has
/// ended. What plays is brought to this set, so an event that was never heard (a tick re-run
/// silently, a seek) leaves no loop running and none missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModSoundLoop {
    /// The mod that asked.
    pub mod_id: String,
    /// The sound's place in the mod's `[sounds]`, in name order.
    pub index: u16,
    /// The grid slot whose emitter plays it.
    pub slot: u8,
}

/// What a contact cue's list is handed beside the perspective
/// (`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`, "`Ship_UpdateCollisionCues`").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactCue {
    /// Cue variable 0: 0 small, 1 medium, 2 large.
    pub severity: u8,
    /// Cue variable 1.
    pub surface: ContactSurface,
    /// The request's volume, 0 to 1.
    pub volume: f32,
}

/// What a contact met; cue variable 1 is `0` for [`Self::Craft`] and `1` for [`Self::Track`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactSurface {
    /// Another craft.
    Craft,
    /// The track: a wall, a floor or a step.
    Track,
}

/// A cue and the craft that raised it.
///
/// The slot is the original's own: `Sound_Play` takes an emitter first and
/// every one of these cues passes the craft's, the part this port once threw
/// away, so only the player was audible. [`Self::point`] is the same for
/// `oag_sound::sfx::Placement::Point`. No `#[derive(Eq)]`: `Vec3` holds `f32`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CueEvent {
    /// What to play.
    pub cue: Cue,
    /// The grid slot whose emitter plays it. Slot 0 is the player. Left at `0`
    /// and unread for a `oag_sound::sfx::Placement::Point` cue built with [`Self::at_point`].
    pub slot: u8,
    /// The world position a `oag_sound::sfx::Placement::Point` cue plays at, else [`None`].
    pub point: Option<Vec3>,
    /// The severity, surface and volume a contact cue's list is handed, else [`None`] (every
    /// cue but a title's impulse-law contact cues).
    pub contact: Option<ContactCue>,
}

impl CueEvent {
    /// A cue from `slot`.
    #[must_use]
    pub fn new(cue: Cue, slot: usize) -> Self {
        Self {
            cue,
            slot: u8::try_from(slot).unwrap_or(u8::MAX),
            point: None,
            contact: None,
        }
    }

    /// A contact cue from `slot`, with what its list is handed.
    #[must_use]
    pub fn contact(cue: Cue, slot: usize, contact: ContactCue) -> Self {
        Self {
            contact: Some(contact),
            ..Self::new(cue, slot)
        }
    }

    /// A cue at `point` rather than at a craft (`oag_sound::sfx::Placement::Point`).
    #[must_use]
    pub fn at_point(cue: Cue, point: Vec3) -> Self {
        Self {
            cue,
            slot: 0,
            point: Some(point),
            contact: None,
        }
    }
}
