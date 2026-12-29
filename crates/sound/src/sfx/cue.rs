//! [`CueTables`]: what a [`Cue`] plays as - its bank, bus, name, whether it is
//! held or repeats, its radius and where it is heard from. The cue itself is the
//! simulation's ([`oag_gameplay::cue`]); the evidence is on each variant's doc there.

use oag_audio::Bus;
use oag_gameplay::cue::{Cue, PickupVoice, RaceVoice, TouchCue};

use crate::sfx::{BankName, Placement};

/// The playing side of a [`Cue`].
pub trait CueTables: Copy {
    /// The cue name this front-end role plays in the title's bank, in the
    /// style the front end is in, or [`None`] for a cue that is not one.
    #[must_use]
    fn front_end_name(self, cues: &oag_title::MenuCues, fury: bool) -> Option<&'static str>;

    /// The bank the cue is looked up in.
    #[must_use]
    fn bank(self) -> BankName;

    /// Which mix bus this cue's voice belongs on.
    ///
    /// Read straight off [`Self::bank`], where the original draws the line:
    /// `shieldactive` sits in `speech.bnk`, not `weapons.bnk` beside `~SHIELD`,
    /// making it a voice line ([`Cue::ShieldActive`]); `Disengaging` agrees,
    /// `Autopilot_Update` playing it through the dry, full-volume path. A cue
    /// moves bus by moving bank, with no second list to disagree. See
    /// [ADR-0027](../../../../../docs/architecture/adr/0027-three-mix-buses.md).
    #[must_use]
    fn bus(self) -> Bus;

    /// The string to look up in that bank's name table.
    ///
    /// # The dot in `.COLLISIONS` is the executable's own, not a lookup fix-up
    ///
    /// Correction, 2026-09-04: this once read the executable as passing bare
    /// `"COLLISIONS"` and claimed the dot was added here to bridge a SCREAM
    /// sound/child-sound naming split (confidence 70). That misread the call
    /// site: `ShipCollisionFx_Trigger`'s string argument is loaded from a pointer
    /// table (`0x08924854: lw a3,0x46ec(a2)`), and the decompiler's inline
    /// literal showed the slot's apparent text, not the pointee. The pointer's
    /// target (`0x08a886e0`) is `.COLLISIONS\0`, dot included. See
    /// `docs/ghidra/functions/psp-pulse-usa/contact-response.md`.
    ///
    /// So this is a plain exact match, the only cue named `.COLLISIONS` on any
    /// disc. Wipeout HD's bank confirms the dot is a naming convention, not a
    /// parent/child marker: `.COLLISIONS` is the parent, playing the plainly
    /// named `c_CShipShip` and `c_CShipWall` (`oag_formats::sblk::child`).
    #[must_use]
    fn name(self) -> &'static str;

    /// Whether this port keeps a handle to the voice rather than firing and
    /// forgetting it.
    ///
    /// Both are cues the original opens with `Sound_PlayLooping` and an
    /// out-parameter (the `~` prefix, see
    /// `docs/architecture/adr/0018-audio-mixer-architecture.md`). The `~` is not
    /// the test: `~SPARKS` and `~FLYBY_DIST` carry it and are cancellable
    /// one-shots, so a held cue is one whose holder is written here.
    ///
    /// [`Cue::PlasmaTravel`], [`Cue::RocketTravel`], [`Cue::MissileTravel`]
    /// and [`Cue::ShurikenTravel`] are held per projectile slot
    /// ([`super::travel::TravelVoices`]); [`Cue::LeachAttach`] per LeachBeam pool
    /// entry ([`super::leach::LeachVoices`]);
    /// [`Cue::Autopilot`] as `Blowup` is, a level-driven handle
    /// (`ships[0].autopilot_timer > 0.0`). None of the six is pushed through the
    /// cue queue; this guards against a stray push being mis-played.
    #[must_use]
    fn held(self) -> bool;

    /// Whether this cue's list repeats while held, so it plays as the list runs
    /// rather than as one timeline or one picked waveform: `~BLOWUP` (a
    /// `0x15`/`0x16` loop around a re-keyed voice) and `~ROCKLOCK` (guards on cue
    /// parameter 0 inside such a loop). Pulse's and HD's lists differ; see
    /// `oag_formats::sblk::runner`.
    #[must_use]
    fn repeats(self) -> bool;

    /// Whether HD's list for this held cue plays as it runs, on HD's layout
    /// alone: `~AUTOPILOT`, the travel loops `~PLASMATVL`, `~ROCKETTVL`,
    /// `~MISSILETVL`, `~SHURIKENTRAVEL` and `~QUAKETRAVEL`, and `~SHIELD`,
    /// `~LEACHATTACH` and `~SHIP_DESTROYED`, whose lists start modulators
    /// (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Held cues the
    /// game starts and stops" and "Modulators (`0x04`)"). Pulse runs `~AUTOPILOT`'s own list
    /// through [`Self::plays_tail_on_psp`]; its lists of the other names are unread, so they
    /// keep their one waveform.
    #[must_use]
    fn runs_hd_list(self) -> bool;

    /// Whether Pulse's list of the cue runs as it plays and keeps its bend and its release
    /// sound ([`oag_formats::sblk::timeline::WalkModel::held_tail`]): `~AIRBRAKE_MONO` and
    /// `~AUTOPILOT`, whose handle stop runs the commands behind the list's `0x2b`
    /// (`docs/ghidra/functions/psp-pulse-usa/autopilot-sound-end.md`).
    #[must_use]
    fn plays_tail_on_psp(self) -> bool;

    /// Whether an HD walk of this cue's list is wired: a one-shot of the hud,
    /// ship or weapons bank. A held cue keeps one waveform unless it
    /// [repeats](Self::repeats) (a looping list only a runner plays), and
    /// `~ENGINE` is one voice driven per tick.
    #[must_use]
    fn walks_variables(self) -> bool;

    /// The four cue variables the original's caller hands this cue's list
    /// (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Where the four
    /// variables come from"): `[severity, surface, perspective, 0]`, of which
    /// this port supplies the perspective, `player` being whether the cue rides
    /// the player's craft.
    ///
    /// Perspective is 0 for a cue the original plays unplaced from the player's
    /// seat (the pad and the perfect start) and for a projectile's own emitter
    /// (the rocket, missile and plasma and everything they hit, measured live
    /// as `[0,0,0,0]`), 2 for another craft's emitter, and for the player's
    /// own craft 1, the chase view. The cockpit view makes it 0 in the original;
    /// this port does not read the camera there, so the chase reading is
    /// **chosen**. `ABSORB`, `SHURIKEN` and the player's own `CANNON` follow the
    /// same placement rule without a live capture of their own (**chosen**).
    /// Severity and surface stay 0: what computes them is unread.
    #[must_use]
    fn variables(self, player: bool) -> [i8; 4];

    /// How far this cue's voice can be heard, for a cue carrying its own emitter
    /// rather than riding a craft's.
    ///
    /// Read only by [`super::place`]'s [`Placement::Point`] arm and the bespoke
    /// held-voice trackers ([`super::travel::TravelVoices`],
    /// [`super::leach::LeachVoices`]); every [`Placement::Craft`] cue keeps
    /// [`oag_audio::Emitter::CRAFT_RADIUS`], `SoundEmitter_Init`'s default, unless
    /// its call site is read overriding it. Measured `600.0` for the Rocket
    /// (`Rocket_Init` writes `+0x38`) and the LeachBeam's body
    /// (`LeachBeam_InitLocked`'s `+0x4c` emitter); chosen `600.0` for the Missile,
    /// reusing the Rocket's figure ([`Cue::MissileTravel`]); the Cannon's hit
    /// cues keep the default; measured `300.0` for [`Cue::LeachEnergy`], half the
    /// body's, from its own call site.
    #[must_use]
    fn radius(self) -> f32;

    /// Which emitter the original plays this cue on: each call site's first
    /// argument to `Sound_Play`, the emitter record
    /// ([`positional-audio.md`](../../../../../docs/ghidra/functions/psp-pulse-usa/positional-audio.md)).
    /// An unread call site stays [`Placement::Unplaced`], not somewhere plausible.
    #[must_use]
    fn placement(self) -> Placement;
}

impl CueTables for Cue {
    fn front_end_name(self, cues: &oag_title::MenuCues, fury: bool) -> Option<&'static str> {
        Some(match self {
            Self::MenuUp => return cues.touch.map_or(Some(cues.up), |touch| touch.focus),
            Self::MenuDown => return cues.touch.map_or(Some(cues.down), |touch| touch.focus),
            Self::MenuLeft => return cues.touch.map_or(Some(cues.left), |touch| touch.focus),
            Self::MenuRight => return cues.touch.map_or(Some(cues.right), |touch| touch.focus),
            Self::MenuStepLeft => cues.step_left,
            Self::MenuStepRight => cues.step_right,
            Self::MenuAccept => cues.accept.name(fury),
            Self::MenuDecline => cues.decline.name(fury),
            Self::Touch(role) => {
                let touch = cues.touch?;
                match role {
                    TouchCue::Focus => return touch.focus,
                    TouchCue::Select => touch.select,
                    TouchCue::Confirm => touch.confirm,
                    TouchCue::Deny => touch.deny,
                    TouchCue::Step => touch.step,
                    TouchCue::Change => touch.change,
                    TouchCue::ProfileEnter => touch.profile_enter,
                    TouchCue::Reveal => touch.reveal,
                    TouchCue::Objective => touch.objective,
                    TouchCue::Summary => touch.summary,
                }
            }
            _ => return None,
        })
    }

    fn bank(self) -> BankName {
        match self {
            Self::SpeedupPad
            | Self::Message
            | Self::WrongWay
            | Self::Blowup
            | Self::LockOn
            | Self::Autopilot
            | Self::AirBrake => BankName::Hud,
            Self::Collision
            | Self::Grind
            | Self::CollisionShield
            | Self::GrindShield
            | Self::Engine
            | Self::Magstrip
            | Self::MagstripStop => BankName::Ship,
            Self::Absorb
            | Self::Shield
            | Self::MineLaunch
            | Self::Plasma
            | Self::PlasmaTravel
            | Self::PlasmaHitWall
            | Self::PlasmaHitShip
            | Self::Rocket
            | Self::RocketTravel
            | Self::RocketHitWall
            | Self::RocketHitShip
            | Self::Missile
            | Self::MissileTravel
            | Self::MissileHitWall
            | Self::MissileHitShip
            | Self::MissileExpire
            | Self::Cannon
            | Self::CannonHitWall
            | Self::CannonHitShip
            | Self::QuakeLaunch
            | Self::QuakeHit
            | Self::QuakeTravel
            | Self::Leach
            | Self::LeachFail
            | Self::LeachAttach
            | Self::LeachEnergy
            | Self::ShurikenLaunch
            | Self::ShurikenHit
            | Self::ShurikenTravel
            | Self::Repulsor
            | Self::RepulsorHit
            | Self::MineExplosion
            | Self::BombExplosion
            | Self::WeaponPickup
            | Self::ShipExplosionPlayer
            | Self::ShipExplosion
            | Self::ShipDestroyed
            | Self::ShipDestroyedStop
            | Self::ShipOnFire
            | Self::ShipOnFireStop
            | Self::Turbo
            | Self::PadRefused
            | Self::CannonHeavy
            | Self::WeaponPadActivate
            | Self::WeaponPadOffensive
            | Self::WeaponPadDefensive => BankName::Weapons,
            Self::ShipDestroy
            | Self::ShipExplosionSmall
            | Self::ShipExplosionSmallPlayer
            | Self::FlapLeft
            | Self::FlapRight
            | Self::SpeedupPadTeam
            | Self::SpeedupPadProto
            | Self::ZoneWave
            | Self::ZonePulse
            | Self::ZoneGearUp => BankName::Ship,
            Self::ShieldActive
            | Self::Engaging
            | Self::Disengaging
            | Self::Ready
            | Self::Go
            | Self::StartBeat
            | Self::ContElim
            | Self::PerfectLap
            | Self::EmpReady
            | Self::EmpFull
            | Self::NewLapRecord
            | Self::PickupVoice(_)
            | Self::PassVoice
            | Self::ElitePassVoice
            | Self::RaceVoice(_) => BankName::Speech,
            Self::MenuUp
            | Self::MenuDown
            | Self::MenuLeft
            | Self::MenuRight
            | Self::MenuStepLeft
            | Self::MenuStepRight
            | Self::MenuAccept
            | Self::MenuDecline
            | Self::MenuTeletype
            | Self::Touch(_) => BankName::Frontend,
            Self::ResultsFirst
            | Self::ResultsSecond
            | Self::ResultsThird
            | Self::MedalGold
            | Self::MedalSilver
            | Self::MedalBronze
            | Self::SpeedLapGold
            | Self::SpeedLapSilver
            | Self::SpeedLapBronze
            | Self::ShipDestroyedLine => BankName::SpeechResults,
        }
    }

    fn bus(self) -> Bus {
        match self.bank() {
            BankName::Speech | BankName::SpeechResults => Bus::Speech,
            BankName::Hud | BankName::Ship | BankName::Weapons | BankName::Frontend => Bus::Sfx,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::SpeedupPad => "SPEEDUPPAD",
            Self::Message => "MESSAGE",
            Self::WrongWay => "WRONGWAY",
            Self::Turbo => "TURBO",
            Self::Collision => ".COLLISIONS",
            Self::Grind => ".GRIND",
            Self::CollisionShield => ".COLLSHIELD",
            Self::GrindShield => ".GRINDSHIELD",
            Self::Absorb => "ABSORB",
            Self::Engine => "~ENGINE",
            Self::Shield => "~SHIELD",
            Self::ShieldActive => "shieldactive",
            Self::Autopilot => "~AUTOPILOT",
            Self::AirBrake => "~AIRBRAKE_MONO",
            Self::Engaging => "autopilot_eng",
            Self::Disengaging => "disengaging",
            Self::Ready => "ready",
            Self::Go => "go",
            Self::StartBeat => "HBEAT",
            Self::PadRefused => "NGP_DenyWeapon",
            Self::CannonHeavy => "NGP_CannonHeavy",
            Self::SpeedupPadTeam => "SPEEDUPPAD_TEAM",
            Self::SpeedupPadProto => "SPEEDUPPAD_PROTO",
            Self::ZoneWave => "ZONE_Wave",
            Self::ZonePulse => "ZONE_Pulse",
            Self::ZoneGearUp => "Ship_Gear_up_PirProto",
            Self::WeaponPadActivate => "WEAPONPAD_ACTIVATE",
            Self::WeaponPadOffensive => "WEAPONPAD_OFFENSIVE",
            Self::WeaponPadDefensive => "WEAPONPAD_DEFENSIVE",
            Self::PickupVoice(voice) => match voice {
                PickupVoice::Rockets => "PICKUP_ROCKETS",
                PickupVoice::Missile => "PICKUP_MISSILE",
                PickupVoice::Mines => "PICKUP_MINES",
                PickupVoice::Plasma => "PICKUP_PLASMA",
                PickupVoice::Cannon => "PICKUP_CANNON",
                PickupVoice::Quake => "PICKUP_QUAKE",
                PickupVoice::LeachBeam => "PICKUP_LEACHBEAM",
                PickupVoice::Shield => "PICKUP_SHIELD",
                PickupVoice::Turbo => "PICKUP_TURBO",
                PickupVoice::Autopilot => "PICKUP_AUTOPILOT",
                PickupVoice::Bomb => "PICKUP_BOMB",
            },
            Self::PassVoice => "PASS_VOICE",
            Self::ElitePassVoice => "ELITE_PASS_VOICE",
            Self::RaceVoice(line) => match line {
                RaceVoice::FinalLap => "FINAL_LAP_VOICE",
                RaceVoice::Complete => "RACE_COMPLETE_VOICE",
                RaceVoice::Place1 => "PLACE_1_VOICE",
                RaceVoice::Place2 => "PLACE_2_VOICE",
                RaceVoice::Place3 => "PLACE_3_VOICE",
                RaceVoice::Place4 => "PLACE_4_VOICE",
                RaceVoice::Place5 => "PLACE_5_VOICE",
                RaceVoice::Place6 => "PLACE_6_VOICE",
                RaceVoice::Place7 => "PLACE_7_VOICE",
                RaceVoice::Place8 => "PLACE_8_VOICE",
                RaceVoice::TournamentComplete => "TOURN_COMPLETE_VOICE",
            },
            Self::FlapLeft => "flaps_l",
            Self::FlapRight => "flaps_r",
            Self::ContElim => "cont_elim",
            Self::PerfectLap => "PERFECT_LAP",
            Self::NewLapRecord => "NEW_LAP_REC",
            Self::Blowup => "~BLOWUP",
            Self::LockOn => "~ROCKLOCK",
            Self::MineLaunch => "MINELAUNCH",
            Self::ShipExplosionPlayer => "EXPLBIG_PC",
            Self::ShipExplosion => "EXPLBIG",
            Self::ShipExplosionSmall => "EXPLSMALL",
            Self::ShipExplosionSmallPlayer => "EXPLSMALL_PC",
            Self::ShipDestroyedLine => "SHIP_DEST",
            Self::ShipDestroyed | Self::ShipDestroyedStop => "~SHIP_DESTROYED",
            Self::ShipDestroy => "shipdestroy",
            Self::ShipOnFire | Self::ShipOnFireStop => "~SHIP_ONFIRE",
            Self::MineExplosion => "MINEEXPL",
            Self::BombExplosion => "BOMBEXPL",
            Self::Plasma => "PLASMA",
            Self::PlasmaTravel => "~PLASMATVL",
            Self::PlasmaHitWall => "PLASMAHITWALL",
            Self::PlasmaHitShip => "PLASMAHITSHIP",
            Self::Rocket => "ROCKET",
            Self::RocketTravel => "~ROCKETTVL",
            Self::RocketHitWall => "ROCKEXPLWALL",
            Self::RocketHitShip => "ROCKEXPLSHIP",
            Self::Missile => "MISSILE",
            Self::MissileTravel => "~MISSILETVL",
            Self::MissileHitWall => "MISSILEEXPWALL",
            Self::MissileHitShip => "MISSILEEXPSHIP",
            Self::MissileExpire => "SHURIKENEXPL",
            Self::Cannon => "CANNON",
            Self::CannonHitWall => "CANNONEXPLWALL",
            Self::CannonHitShip => "CANNONEXPLSHIP",
            Self::QuakeLaunch => "QUAKELAUNCH",
            Self::WeaponPickup => "WEAPONPICKUP",
            Self::EmpReady => "EMPREADY",
            Self::EmpFull => "EMPFULL",
            Self::QuakeHit => "QUAKEHIT",
            Self::QuakeTravel => "~QUAKETRAVEL",
            Self::Leach => "LEACH",
            Self::LeachFail => "LEACHFAIL",
            Self::LeachAttach => "~LEACHATTACH",
            Self::LeachEnergy => "LEACHENERGY",
            Self::ShurikenLaunch => "SHURIKEN",
            Self::ShurikenHit => "SHURIKENHIT",
            Self::ShurikenTravel => "~SHURIKENTRAVEL",
            Self::Repulsor => "REPULSOR",
            Self::RepulsorHit => "REPULSORHIT",
            Self::Magstrip | Self::MagstripStop => "~magstrip01",
            Self::MenuUp | Self::MenuDown | Self::MenuLeft | Self::MenuRight => "UPDOWN",
            Self::MenuStepLeft | Self::MenuStepRight => "LEFTRIGHT",
            Self::MenuAccept => "ACCEPT",
            Self::MenuDecline => "DECLINE",
            Self::MenuTeletype => "TELETYPE",
            Self::Touch(_) => "touch",
            Self::ResultsFirst => "FIRST_PLACE",
            Self::ResultsSecond => "SECOND_PLACE",
            Self::ResultsThird => "THIRD_PLACE",
            Self::MedalGold => "gold_med",
            Self::MedalSilver => "silver_med",
            Self::MedalBronze => "bronze_med",
            Self::SpeedLapGold => "gold_med_shrt",
            Self::SpeedLapSilver => "silver_med_shrt",
            Self::SpeedLapBronze => "bronze_med_shrt",
        }
    }

    fn held(self) -> bool {
        matches!(
            self,
            Self::Engine
                | Self::Shield
                | Self::Blowup
                | Self::LockOn
                | Self::Autopilot
                | Self::AirBrake
                | Self::PlasmaTravel
                | Self::RocketTravel
                | Self::MissileTravel
                | Self::QuakeTravel
                | Self::LeachAttach
                | Self::ShurikenTravel
                | Self::Magstrip
                | Self::MagstripStop
                | Self::ShipDestroyed
                | Self::ShipDestroyedStop
                | Self::ShipOnFire
                | Self::ShipOnFireStop
        )
    }

    fn repeats(self) -> bool {
        matches!(self, Self::Blowup | Self::LockOn | Self::AirBrake)
    }

    fn plays_tail_on_psp(self) -> bool {
        matches!(self, Self::AirBrake | Self::Autopilot)
    }

    fn runs_hd_list(self) -> bool {
        matches!(
            self,
            Self::Autopilot
                | Self::PlasmaTravel
                | Self::RocketTravel
                | Self::ShurikenTravel
                | Self::QuakeTravel
                | Self::Shield
                | Self::MissileTravel
                | Self::LeachAttach
                | Self::ShipDestroyed
        )
    }

    fn walks_variables(self) -> bool {
        matches!(
            self.bank(),
            BankName::Hud | BankName::Ship | BankName::Weapons
        ) && !self.held()
            && self != Self::Engine
    }

    fn variables(self, player: bool) -> [i8; 4] {
        let perspective = match (self, self.placement(), player) {
            (Self::Plasma | Self::Rocket | Self::Missile, _, _) => 0,
            (_, Placement::CraftUnlessPlayer, true) => 0,
            (_, Placement::Craft, true) => 1,
            (_, Placement::Craft | Placement::CraftUnlessPlayer, false) => 2,
            _ => 0,
        };
        [0, 0, perspective, 0]
    }

    fn radius(self) -> f32 {
        match self {
            Self::RocketTravel
            | Self::RocketHitWall
            | Self::RocketHitShip
            | Self::MissileTravel
            | Self::MissileHitWall
            | Self::MissileHitShip
            | Self::MissileExpire
            | Self::QuakeTravel
            | Self::LeachAttach => 600.0,
            // Measured: `Shuriken_Init` and `Shuriken_Bounce` write `0x43960000` to
            // the blade's emitter `+0x38`.
            Self::ShurikenTravel | Self::ShurikenHit => 300.0,
            // `Repulser_HitCraft` writes `0x43960000` to the Repulser's emitter `+0x38`.
            Self::RepulsorHit => 300.0,
            // Measured, not reused from `LeachAttach`'s `600.0`: `LeachBeam_Advance`'s
            // pulse block writes its own emitter at `300.0`
            // (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`,
            // "Assets and cues - checked, not assumed").
            Self::LeachEnergy => 300.0,
            _ => oag_audio::Emitter::CRAFT_RADIUS,
        }
    }

    fn placement(self) -> Placement {
        match self {
            // `lw a0, 0x50(a0)` at `0x08924844` in `ShipCollisionFx_Trigger`: the
            // craft's emitter, unbranched, so the player's hull is positional too.
            Self::Collision => Placement::Craft,
            // The three HD-only contact cues ride the craft as `Collision` does.
            Self::Grind | Self::CollisionShield | Self::GrindShield => Placement::Craft,
            // `FUN_08840640`'s emitter argument was not disassembled, so this
            // rides `Collision`'s reading of the contact path.
            Self::Absorb => Placement::Craft,
            // `Sound_PlayLooping(1.0, entity->0x50, ...)`, the `+0x50` the
            // collision path uses.
            Self::Shield => Placement::Craft,
            // Two branches split on `racer+0x368`: `ExhaustFlare_OnSpeedupPad`
            // (`0x08904f74`) plays positionally off `craft+0x50` or dry at `0x400`
            // through `FUN_0883e9b0`. See [`Placement::CraftUnlessPlayer`].
            Self::SpeedupPad => Placement::CraftUnlessPlayer,
            // `ExhaustFlare_OnPerfectStart` (`0x08904fd4`): the same two-branch
            // dispatcher on `racer+0x368`, with `"TURBO"`.
            Self::Turbo => Placement::CraftUnlessPlayer,
            // `ExhaustFlare_Init` gives the note an emitter at a quarter of the
            // craft radius and [`Engine`] holds the voice, so never one-shot.
            Self::Engine => Placement::Engine,
            // `Sound_Play(entity, ..., "shieldactive", 0x400, 0)`: full volume,
            // pan zero, the non-emitter path. Left dry, as always. `Disengaging`
            // joins it on a stronger footing: `FUN_0883e9b0` -> `FUN_0893a768`,
            // which takes no emitter.
            Self::ShieldActive | Self::Disengaging => Placement::Unplaced,
            // `RaceMode_SetState` and `RaceMode_UpdateCountdown` call
            // `Sound_PlayNamedInSlot` with no emitter and `0x400`, as `Disengaging`.
            Self::Ready | Self::Go | Self::ContElim => Placement::Unplaced,
            // The front end has no emitter.
            Self::Touch(_) => Placement::Unplaced,
            // `RaceManager_SetPhase` plays it through `Sound_PlayBankCue` at `0x400`, dry.
            Self::StartBeat => Placement::Unplaced,
            // `Sound_Play` at full volume with no emitter (`0x811963c6`), the HUD's own call.
            Self::PadRefused => Placement::Unplaced,
            // Posted through the system, with no emitter (`FUN_811b58cc`).
            Self::FlapLeft | Self::FlapRight => Placement::Unplaced,
            // Posted to the manager with no emitter (`0x811b58cc`, `0x81263db8`), and for the
            // player's craft alone; the title's emitter table drops another craft's.
            Self::SpeedupPadTeam
            | Self::SpeedupPadProto
            | Self::WeaponPadActivate
            | Self::WeaponPadOffensive
            | Self::WeaponPadDefensive => Placement::Unplaced,
            // Posted to the manager with no emitter (`Zone_UpdateStage`, `0x81263db8`).
            Self::ZoneWave | Self::ZonePulse | Self::ZoneGearUp => Placement::Unplaced,
            // The speech manager's post (`0x812678c0`): no emitter.
            Self::PickupVoice(_) | Self::PassVoice | Self::ElitePassVoice | Self::RaceVoice(_) => {
                Placement::Unplaced
            }
            // `FUN_08829778` plays `PERFECT_LAP` through `Sound_PlayNamedInSlot` at
            // `0x400` with no emitter, as the start voice does.
            Self::PerfectLap | Self::NewLapRecord => Placement::Unplaced,
            // `Sound_QueueAnnouncerCue`, the announcer's queue, as the lap voices.
            Self::EmpReady | Self::EmpFull => Placement::Unplaced,
            // `Sound_PlayBankCue` at `0x400` with no emitter (`zone-destroy.md`, row Z5).
            Self::ShipDestroy => Placement::Unplaced,
            // Posted to the manager's speech slot with no emitter (`FUN_088407b0`).
            Self::ShipDestroyedLine => Placement::Unplaced,
            // `SoundEmitter_PlayCue` on the ship's emitter `ship+0x5ee0`.
            Self::WeaponPickup => Placement::Craft,
            // The emitter `Ship_PlayDestroyExplosion` makes rides the body matrix; `~SHIP_ONFIRE`
            // plays on the craft's own emitter `+0x5ee0` (`ship-destroy.md`, row 3).
            Self::ShipExplosionPlayer
            | Self::ShipExplosion
            | Self::ShipExplosionSmall
            | Self::ShipExplosionSmallPlayer
            | Self::ShipDestroyed
            | Self::ShipDestroyedStop
            | Self::ShipOnFire
            | Self::ShipOnFireStop => Placement::Craft,
            // Read: case 4 hands it to the path with no emitter at `0x400`.
            Self::Blowup | Self::Message | Self::WrongWay => Placement::Unplaced,
            // Both halves of `Ship_FireHeldWeapon`'s case 6 use `FUN_0883e9b0`, the
            // dry, no-emitter path of `Blowup` and `Disengaging`.
            Self::Autopilot | Self::Engaging => Placement::Unplaced,
            // The same path, with an angle (`air-brake-sound.md`).
            Self::AirBrake => Placement::Unplaced,
            // `HudSight_UpdateTone` opens it at `0x400` with no emitter: dry, a HUD
            // sound about the player's own reticle.
            Self::LockOn => Placement::Unplaced,
            // Traces to the firing craft's `+0x50`: rides the craft, not the mine.
            Self::MineLaunch => Placement::Craft,
            // `Plasma_Init` plays this off the firing craft's emitter, before it
            // constructs the bolt's own.
            Self::Plasma => Placement::Craft,
            // All three ride the bolt's emitter, which `Plasma_Init` points at the
            // bolt's matrix. None goes through this function's `craft` slice:
            // [`Self::PlasmaTravel`] is a per-tick tracker by projectile slot and
            // [`Self::PlasmaHitWall`]/[`Self::PlasmaHitShip`] carry their own point
            // on the [`CueEvent`].
            Self::PlasmaTravel | Self::PlasmaHitWall | Self::PlasmaHitShip => Placement::Point,
            // As the Plasma's three, on the Rocket's `600.0`-radius emitter
            // ([`Self::radius`]).
            Self::RocketTravel | Self::RocketHitWall | Self::RocketHitShip => Placement::Point,
            // `Sound_Play(1.0, *(param_1+0x50), weapons.bnk, 0, "ROCKET", 0)`: a
            // positional call with an explicit emitter, as [`Self::Shield`], not
            // the dry path.
            Self::Rocket => Placement::Craft,
            // Chosen, not measured; see each variant's doc.
            Self::Missile | Self::Cannon | Self::CannonHeavy => Placement::Craft,
            Self::MissileTravel
            | Self::MissileHitWall
            | Self::MissileHitShip
            | Self::MissileExpire => Placement::Point,
            Self::CannonHitWall | Self::CannonHitShip => Placement::Point,
            // Positioned at the object: `DetonatorMine_Explode` and `DetonatorBomb_Detonate` play
            // them at its own position.
            Self::MineExplosion | Self::BombExplosion => Placement::Point,
            // Same `Ship_FireHeldWeapon` switch and positional shape as `Rocket`.
            Self::QuakeLaunch => Placement::Craft,
            // Settled by the surrounding block's shield gate and pending-damage
            // fields, all the struck craft's.
            Self::QuakeHit => Placement::Craft,
            // The wave's road midpoint, tracked per tick by
            // [`super::super::travel::TravelVoices`].
            Self::QuakeTravel => Placement::Point,
            // `LeachBeam_InitLocked` plays `LEACH` on the shooter's emitter.
            Self::Leach | Self::LeachFail => Placement::Craft,
            // A per-tick tracker on the beam's `600.0`-radius emitter, as
            // [`Self::PlasmaTravel`] ([`super::leach::LeachVoices`],
            // [`Self::radius`]).
            Self::LeachAttach => Placement::Point,
            // Pushed with the ribbon's `energy_point` as a
            // [`super::CueEvent::at_point`]: the pulse block's re-spawn target
            // ([`Self::radius`]).
            Self::LeachEnergy => Placement::Point,
            // `SHURIKEN` rides the emitter `Shuriken_Init` is handed (the firing
            // craft's); the blade's two ride the emitter it allocates.
            Self::ShurikenLaunch => Placement::Craft,
            Self::ShurikenHit | Self::ShurikenTravel => Placement::Point,
            // `Repulser_Init` plays `REPULSOR` on the firer's emitter and
            // `Repulser_HitCraft` points the Repulser's at the struck craft's node.
            Self::Repulsor | Self::RepulsorHit => Placement::Craft,
            // Anchored to `ship+0x70c8 + 0x10`, the craft's transform.
            Self::Magstrip | Self::MagstripStop => Placement::Craft,
            // `Sound_PlayNamedInSlot` at `0x400` with no emitter: dry.
            Self::MenuUp
            | Self::MenuDown
            | Self::MenuLeft
            | Self::MenuRight
            | Self::MenuStepLeft
            | Self::MenuStepRight
            | Self::MenuAccept
            | Self::MenuDecline
            | Self::MenuTeletype
            | Self::ResultsFirst
            | Self::ResultsSecond
            | Self::ResultsThird
            | Self::MedalGold
            | Self::MedalSilver
            | Self::MedalBronze
            | Self::SpeedLapGold
            | Self::SpeedLapSilver
            | Self::SpeedLapBronze => Placement::Unplaced,
        }
    }
}
