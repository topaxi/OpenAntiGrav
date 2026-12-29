//! Sound effects: the cues a race emits, and the banks they are read out of.
//!
//! [`super`] owns music and movie audio (streams with one source each). This
//! owns short sounds fired from *edges* in the simulation, addressed as the
//! original does: a cue string looked up in a `.bnk` sound bank.
//!
//! # Nothing here is fired on a guess
//!
//! As for particle effects (`CLAUDE.md`), a cue whose **trigger** is not
//! recovered stays unwired. Every [`Cue`] variant names the page that recovered
//! its trigger; the banks hold many cues this does not fire (`WEAPONPICKUP`,
//! `WRONGWAY`, `EXPLBIG` and more), listed by `oag-wad sounds <archive>`. The
//! race's wired cues are `Cue::ALL` plus the countdown's three; the front end's
//! are `Cue::FRONT_END` ([`MenuSfx`]). A cue with a recovered trigger and no
//! wiring is named on its variant (`Cue::MenuTeletype`) or in
//! `docs/ghidra/functions/psp-pulse-usa/menu-sounds.md` (the place and medal
//! lines, the name voices).
//!
//! # One caveat, per title
//!
//! Every trigger was read out of a **PSP Wipeout Pulse** executable. Cue names
//! and banks are each title's own data (Pure spells them as Pulse does, HD
//! keeps two elsewhere, see [`oag_title::SoundBanks`]). Eight of the nine now
//! cite an independently decompiled Pure trigger, structurally corroborated
//! against Pulse's, confidence 78-82; only [`Cue::Blowup`] is unconfirmed on
//! Pure, and all nine are unconfirmed on HD. That is a bet that games in one
//! series with the same cue names and middleware fire them at the same moments:
//! confidence 50, below this project's naming threshold, so written down
//! rather than implied.
//!
//! # What is approximated
//!
//! Each waveform plays at [`oag_formats::sblk::Sound::sample_rate`], the rate
//! the original's note-to-pitch arithmetic hands `sceSasSetPitch` for an
//! unmodulated play (decoded from the descriptor's centre note, confirmed live
//! against 190 breakpoint hits; a placeholder 44,100 Hz until 2026-09-16). The
//! game's own pitch modulation on top (the engine note rising with speed) is a
//! per-play offset from the caller, a separate reading
//! (`Scream_UpdateVoicePitch`'s inputs) not done here yet.
//!
//! **Which waveform of a cue sounds.** `.COLLISIONS` binds fifteen impact
//! samples and the opcode that chooses between them, `0x19`, is decoded on
//! Wipeout HD's binary and corroborated on PSP (confidence 88 both sides; PS2
//! grouped with PSP/Pure by operand byte layout, not independently checked).
//! [`Banks::pick`] matches it with a uniform draw that never repeats the
//! previous pick for a cue. The fifteen alternates are the disc's own audio,
//! within a tenth of a second of each other, so playing all at once (the only
//! choice-free reading) is certainly wrong. See
//! [`sound.md`](../../../../docs/ghidra/functions/ps3-hdfury-eu/sound.md#0x19---alternate-selection-decoded).
//!
//! On HD, `.COLLISIONS` plays `c_CShipShip` and `c_CShipWall`, each with
//! `S`/`M`/`L` children (112 waveforms walking the tree). The split is visible
//! and not wired: the child choice is guarded by opcode `0x22`, whose operand is
//! not decoded, and pairing ship-against-wall or a severity band with a suffix
//! off the names would be invented here (the refusal already made about
//! `oag_fx::sparks::severity`).
//!
//! # Positional audio
//!
//! Every craft is audible from where it is. The law (linear falloff to a
//! `200`-unit radius, a hard gate past it, the gamma volume curve, the
//! equal-power pan the disc tabulates) lives in [`oag_audio::spatial`]; the
//! listener is the **camera**, which the original copies into its sound
//! manager once a frame.
//!
//! This module adds only the wiring: which slot raised a cue ([`CueEvent`]),
//! which emitter it belongs on ([`Cue::placement`]), where each craft is this
//! tick. Not placed: [`Cue::ShieldActive`] (full volume, pan zero) and music.

use oag_audio::{Bus, Mixer, Play, VoiceId};
use oag_core::Rng;
use oag_core::math::Vec3;
use oag_gameplay::cue::{ContactCue, ContactSurface, Cue, CueEvent};

use super::{Audio, TICK_HZ};

mod frame;
pub use frame::RaceFrame;

mod air_brake;
mod announcer;
mod bank_name;
mod banks;
mod compose;
mod copies;
mod cue;
mod engine;
mod flaps;
mod gearbox;
mod hashed_cues;
mod hd;
mod layers;
mod leach;
mod lineage;
pub use lineage::LineageMode;
mod menu;
mod mod_sound;
mod modulated;
mod name_voice;
pub mod pcm_memo;
mod ranges;
mod repeating;
mod shots;
mod slot_held;
mod speech_queue;
mod streamed;
mod track;
mod travel;
mod wwise_cues;
mod wwise_start;
mod xfade;
pub use announcer::{Announcer, ClassAnnouncer};
pub use bank_name::BankName;
use banks::load_named_cue;

/// The gain a voice of `bank` takes from its cue's and waveform's volume bytes, by the law the
/// loader set on the bank ([`oag_title::SoundBanks::cue_level_law`]).
fn voice_level(bank: &oag_formats::sblk::Bank, cue_volume: i8, sound_volume: i8) -> f32 {
    if bank.linear_levels {
        oag_audio::spatial::linear_level_gain(cue_volume, sound_volume)
    } else {
        oag_audio::spatial::pan_volume_gain(cue_volume, sound_volume)
    }
}
pub use banks::{Banks, Loaded};
pub use copies::{HandlerLimit, Limits};
pub use cue::CueTables;
pub use engine::Engine;
pub use flaps::Set as FlapSet;
pub use gearbox::landing as gearbox_landing;
pub use gearbox::zone::{Cue as GearboxZoneCue, Phase as GearboxZonePhase};
pub use gearbox::{
    Action as GearboxAction, Band as GearboxBand, Craft as GearboxCraft, Inputs as GearboxInputs,
    Machine as GearboxMachine, Place as GearboxPlace, REVERSE_SPEED, Set as GearboxSet,
    Shot as GearboxShot, ship_number as gearbox_ship_number,
};
pub use layers::{CueVoice, Where as VoicePlace, start as start_voices};
use leach::LeachVoices;
pub use menu::MenuSfx;
pub use mod_sound::ModSounds;
pub use modulated::Modulated;
pub use name_voice::NameVoices;
use ranges::Reach;
pub use ranges::{Range, Ranges};
pub use repeating::Playing;
use shots::Shots;
pub use track::TrackEmitters;
pub use track::circuit_manifest;
use travel::TravelVoices;
pub use xfade::{
    Craft as XfadeCraft, Inputs as XfadeInputs, Law as XfadeLaw, Source as XfadeSource,
    Team as XfadeTeam,
};

/// What a pause keeps of each craft's continuous voices: the gearbox's state and where its voices
/// stood, the engine's volume rise and the generator that draws the gearboxes' alternates, which
/// the voices the resume creates take back, and the handles the pause holds.
#[derive(Default)]
pub(crate) struct Parked {
    gearbox: [Option<gearbox::Kept>; oag_gameplay::MAX_SHIPS],
    intensity: [Option<f32>; oag_gameplay::MAX_SHIPS],
    gearbox_rng: Option<Rng>,
    /// The one-shots that sound on through a pause and follow their emitters after it.
    shots: Shots,
    /// The handles a pause mutes and keeps, so the resume starts none of them afresh.
    handles: HeldHandles,
}

/// The air brakes' handles and the Autopilot's (its list, its `autopilot_eng` voices and whether
/// it is running), with the flaps' generator, held through a pause on a title whose pause was
/// read to hold them ([`oag_title::SoundBanks::pause_holds_loops`];
/// `docs/ui/pause-menu.md`, "Sound"). Empty on any other.
#[derive(Default)]
struct HeldHandles {
    air_brakes: air_brake::Handles,
    list: Option<repeating::Playing>,
    engaging: Vec<VoiceId>,
    engaged: bool,
    flap_rng: Option<Rng>,
}

impl std::fmt::Debug for HeldHandles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeldHandles").finish_non_exhaustive()
    }
}

impl HeldHandles {
    fn take(voices: &mut SfxVoices, mixer: &mut Mixer) -> Self {
        let held = Self {
            air_brakes: std::mem::take(&mut voices.air_brakes),
            list: voices.repeating.take_autopilot(),
            engaging: std::mem::take(&mut voices.autopilot),
            engaged: std::mem::take(&mut voices.autopilot_open),
            flap_rng: Some(voices.flap_rng.clone()),
        };
        for id in held.ids() {
            mixer.hold(id);
        }
        held
    }

    /// Ends every held handle without its release, and takes it out of its cue's count: a
    /// held voice nobody owns would loop for ever once the mixer lets its held voices go.
    fn stop(mut self, mixer: &mut Mixer) {
        self.air_brakes.stop_all(mixer);
        if let Some(playing) = self.list.take() {
            playing.stop(mixer);
        }
        for id in self.engaging {
            mixer.stop(id);
        }
    }

    fn ids(&self) -> impl Iterator<Item = VoiceId> {
        self.air_brakes
            .ids()
            .chain(self.list.iter().flat_map(repeating::Playing::ids))
            .chain(self.engaging.iter().copied())
    }
}

impl Parked {
    /// A seek's: every craft's box in the gear a cruising craft's pair starts from, the engines
    /// from the ticks the seek ran.
    fn at_seek() -> Self {
        Self {
            gearbox: std::array::from_fn(|_| Some(gearbox::Kept::at_seek())),
            ..Self::default()
        }
    }

    /// Takes what `voices` hands over; the rest of it ends with the pause.
    fn of(voices: &mut SfxVoices, mixer: &mut Mixer) -> Self {
        let handles = if voices.holds_loops {
            HeldHandles::take(voices, mixer)
        } else {
            HeldHandles::default()
        };
        Self {
            handles,
            shots: std::mem::take(&mut voices.shots),
            gearbox: std::array::from_fn(|slot| {
                voices.gearbox[slot].as_ref().map(|craft| craft.keep(mixer))
            }),
            intensity: std::array::from_fn(|slot| Some(voices.engines[slot].intensity())),
            gearbox_rng: Some(voices.gearbox_rng.clone()),
        }
    }
}

/// The seed the effects generator starts from.
///
/// Fixed, not drawn from a clock, so two `--dump-audio` captures of one run
/// choose the same collision alternates. Not the race seed: the simulation's
/// generator must not be advanced by anything audio does
/// (`docs/architecture/determinism.md`).
const SFX_SEED: u64 = 0x0aa9_5f10_0000_5f58;
/// The seed of the gearboxes' own generator.
const GEARBOX_SEED: u64 = SFX_SEED ^ 0x6ea5_b0c5;
/// The trackside ambience's own draws: how many emitters open changes no race cue's pick.
const AMBIENCE_SEED: u64 = SFX_SEED ^ 0x0a3b_1e5c;

/// The race's held voices and the generator that chooses a cue's alternate.
///
/// Split from [`Banks`] (decoded data), as `oag_fx::sparks` splits its pipeline
/// from particle state.
pub(super) struct SfxVoices {
    /// One per grid slot, each with its own random note and emitter. The
    /// original builds one in every craft's `ExhaustFlare_Init`, `base` being
    /// `rand(-127, 127) - 1143`, audible as eight engines. Drawn in slot order
    /// from one generator so a capture is reproducible.
    engines: [Engine; oag_gameplay::MAX_SHIPS],
    /// HD's crossfaded engine, one per grid slot whose team has a table, built
    /// on the first tick from [`Banks::xfade_team`]; empty on a title that plays
    /// `~ENGINE`. See [`xfade`].
    xfade: [Option<XfadeCraft>; oag_gameplay::MAX_SHIPS],
    /// Each craft's 2048 gearbox, beside its crossfade. See [`gearbox`].
    gearbox: [Option<GearboxCraft>; oag_gameplay::MAX_SHIPS],
    /// The gearboxes' alternate draws, apart from [`Self::rng`] so that how many
    /// pairs a box has started changes no other cue's pick.
    gearbox_rng: Rng,
    /// The air-brake cues' alternate draws, apart for the same reason.
    flap_rng: Rng,
    /// The trackside emitters' alternate draws, apart for the same reason.
    ambience_rng: Rng,
    /// Where the ear was last tick (`mgr+0x70`): the doppler term is held off
    /// when the listener jumped more than `oag_audio::LISTENER_JUMP`, a camera
    /// cut and not a velocity.
    last_listener: Option<oag_audio::Listener>,
    /// The explosion's and the lock-on tone's repeating handles, on a title
    /// whose bank plays them as the list runs. See [`repeating::Held`].
    repeating: repeating::Held,
    /// The air brakes' handles.
    air_brakes: air_brake::Handles,
    /// Whether a pause mutes and keeps [`Self::air_brakes`] and the Autopilot's loop
    /// ([`Banks::pause_holds_loops`]).
    holds_loops: bool,
    /// The shield's held voice, while one is up and the alternate drawn was a
    /// loop. See [`Cue::Shield`].
    shield: Vec<VoiceId>,
    /// Whether the shield has been responded to for this activation: "a voice
    /// is held" and "this activation is handled" differ, and only the second
    /// may gate the trigger.
    shield_open: bool,
    /// `~BLOWUP`'s held voice, while the player's craft is mid-explosion.
    blowup: Vec<VoiceId>,
    /// Whether this explosion has been responded to, as [`Self::shield_open`].
    blowup_open: bool,
    /// `~AUTOPILOT`'s held voice, while the player's Autopilot is active. See
    /// [`Cue::Autopilot`].
    autopilot: Vec<VoiceId>,
    /// Whether this activation has opened [`Self::autopilot`] (and played
    /// [`Cue::Engaging`]), the latch shape of [`Self::blowup_open`].
    autopilot_open: bool,
    /// The circuit's ambience: one held voice per authored emitter in range. See
    /// [`TrackEmitters`].
    ambience: track::Ambience,
    /// `~PLASMATVL`'s held voice, one per **projectile** slot: a bolt is not
    /// the craft and several can be in the air, unlike the one-activation
    /// `Option<VoiceId>` of [`Self::shield`] (see [`Cue::PlasmaTravel`]). Driven
    /// directly off `race.core.sim.world.projectiles.slots` in [`Audio::race_tick`],
    /// as [`Engine`] reads craft position: a moving voice needs this tick's
    /// position. See [`TravelVoices`] for the shape the fields below share.
    plasma_travel: TravelVoices,
    /// `~ROCKETTVL`'s held voice, as [`Self::plasma_travel`]. See [`Cue::RocketTravel`].
    rocket_travel: TravelVoices,
    /// `~MISSILETVL`'s held voice, as above. See [`Cue::MissileTravel`].
    missile_travel: TravelVoices,
    /// `~SHURIKENTRAVEL`'s held voice, one per **projectile** slot: several
    /// Shurikens can be in flight and a slot index is each one's only stable
    /// handle. See [`Cue::ShurikenTravel`].
    shuriken_travel: TravelVoices,
    /// `~QUAKETRAVEL`'s held voices, one slot of a [`TravelVoices`] per front of the race's
    /// one wave. See [`Cue::QuakeTravel`].
    quake_travel: TravelVoices,
    /// `~LEACHATTACH`'s voices, one set per LeachBeam pool entry ([`LeachVoices`]),
    /// driven off `race.core.sim.world.leach_beams` for this tick's positions.
    leach: LeachVoices,
    /// The held voices that ride a craft, per grid slot: [`Cue::Magstrip`], [`Cue::ShipDestroyed`]
    /// and [`Cue::ShipOnFire`].
    slot_held: slot_held::Set,
    /// Cue variable 0 as each craft's emitter holds it: the severity of the last
    /// collision cue another craft raised, which `~LEACHATTACH`'s list reads.
    /// The player's collision cue hands its variables with the request and writes
    /// none (`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`).
    contact_severity: [i8; oag_gameplay::MAX_SHIPS],
    /// The one-shots that follow their emitter, on a title with authored ranges.
    shots: Shots,
    /// The mods' own sounds that are held, as loops.
    mod_sounds: mod_sound::Voices,
    /// 2048's one-line-at-a-time speech manager; unused on a title without one.
    speech: speech_queue::Queue,
    rng: Rng,
}

const DT: f32 = 1.0 / TICK_HZ as f32;

impl Audio {
    /// How many stereo frames the dump holds so far, or `None` without one.
    /// A log line that carries it names the WAV sample its cue starts at.
    #[must_use]
    pub fn dump_frames(&self) -> Option<usize> {
        self.dump.as_ref().map(|dump| dump.samples.len() / 2)
    }

    /// Plays one tick's worth of a race's sound effects.
    ///
    /// Called inside the fixed-timestep loop immediately after `Race::tick`, so a
    /// `--dump-audio` capture puts a cue on the same tick a window does; per
    /// frame, a slow frame would merge two ticks' cues.
    ///
    /// Also called on a finished race, where nothing is stepped: the engine is a
    /// held voice with a spin-down law, and skipping this would leave `~ENGINE`
    /// at racing pitch under the results table (see [`Engine::tick`]).
    ///
    /// Everything device-shaped lives here, not on `Race`; see
    /// `docs/architecture/adr/0018-audio-mixer-architecture.md`.
    pub fn race_tick(&mut self, frame: RaceFrame<'_>) {
        let RaceFrame {
            banks,
            emitters,
            announcer,
            class_announcer,
            cues,
            mod_sounds,
            mod_loops,
            announcements,
            class_announcements,
            listener,
            craft,
            mod_craft,
            slot_teams,
            player_slot,
            local_seats,
            throttle,
            thrusts,
            leans,
            zones,
            reversing,
            ground_heights,
            landing_cue,
            speed_class,
            internal_view,
            projectiles,
            running,
            shielded,
            exploding,
            energy,
            autopilot_active,
            air_brakes,
            thrust_gated,
            sight,
            quake_points,
            leach_beams,
        } = frame;
        let player_shielded = shielded.get(player_slot).copied().unwrap_or(false);
        self.hd_race_mix(banks, thrust_gated, energy, !running);
        // The step that voices `go` is the first the race is not gated: the held song starts on it.
        if !thrust_gated {
            self.release_race_song();
        }
        if banks.is_empty()
            && banks.mod_sounds.is_empty()
            && announcer.is_empty()
            && class_announcer.is_empty()
            && emitters.omni.is_empty()
            && emitters.directional.is_empty()
        {
            return;
        }
        let warm = std::mem::take(&mut self.engine_warm_ticks);
        let mut parked = std::mem::take(&mut self.parked);
        let wav_frame = self.dump_frames();
        let voices = self.sfx.get_or_insert_with(|| {
            let mut rng = Rng::new(SFX_SEED);
            SfxVoices {
                engines: std::array::from_fn(|slot| {
                    let engine = Engine::new(&mut rng).running_for(warm);
                    match parked.intensity[slot].take() {
                        Some(intensity) => engine.with_intensity(intensity),
                        None => engine,
                    }
                }),
                xfade: std::array::from_fn(|slot| {
                    slot_teams[slot]
                        .and_then(|team| banks.xfade_team(team))
                        .map(|t| XfadeCraft::new(t).on_bus(banks.group_bus(7)))
                }),
                gearbox: std::array::from_fn(|slot| {
                    slot_teams[slot]
                        .and_then(gearbox_ship_number)
                        .and_then(|n| GearboxCraft::new(banks.gearbox(), n))
                        .map(|craft| match parked.gearbox[slot].take() {
                            Some(kept) => craft.with_kept(kept),
                            None => craft,
                        })
                }),
                gearbox_rng: parked
                    .gearbox_rng
                    .take()
                    .unwrap_or_else(|| Rng::new(GEARBOX_SEED)),
                flap_rng: parked
                    .handles
                    .flap_rng
                    .take()
                    .unwrap_or_else(|| Rng::new(GEARBOX_SEED)),
                ambience_rng: Rng::new(AMBIENCE_SEED),
                last_listener: None,
                repeating: repeating::Held::with_autopilot(parked.handles.list.take()),
                air_brakes: std::mem::take(&mut parked.handles.air_brakes),
                holds_loops: banks.pause_holds_loops,
                shield: Vec::new(),
                shield_open: false,
                blowup: Vec::new(),
                blowup_open: false,
                autopilot: std::mem::take(&mut parked.handles.engaging),
                autopilot_open: std::mem::take(&mut parked.handles.engaged),
                ambience: track::Ambience::default().on_bus(banks.group_bus(8)),
                plasma_travel: TravelVoices::new(),
                rocket_travel: TravelVoices::new(),
                missile_travel: TravelVoices::new(),
                shuriken_travel: TravelVoices::new(),
                quake_travel: TravelVoices::new(),
                leach: LeachVoices::default(),
                slot_held: slot_held::Set::default(),
                contact_severity: Default::default(),
                shots: std::mem::take(&mut parked.shots),
                mod_sounds: mod_sound::Voices::default(),
                speech: speech_queue::Queue::default(),
                rng: Rng::new(SFX_SEED),
            }
        });
        // `SoundManager_Update`'s camera-cut guard, one answer for every voice
        // this tick; the first tick is treated as a cut, which it is.
        let doppler_enabled = voices
            .last_listener
            .replace(listener)
            .is_some_and(|previous| !listener.jumped_from(&previous));
        let scene = shots::Scene {
            listener: &listener,
            craft: &craft,
            projectiles: &projectiles.slots,
            ship_exponent: banks.ship_exponent(&listener, &craft),
        };
        self.output.with_mixer(|mixer| {
            voices.speech.tick(mixer);
            for event in cues {
                let slot = usize::from(event.slot);
                let event = CueEvent {
                    cue: banks.heard_shot(event.cue, event.point.is_none() && slot == player_slot),
                    ..event
                };
                // The player's own air brakes, posted dry while the race runs.
                if matches!(event.cue, Cue::FlapLeft | Cue::FlapRight) {
                    let craft = craft.get(slot).and_then(Option::as_ref);
                    if slot == player_slot
                        && running
                        && let Some(&(_, speed)) = craft
                    {
                        banks.flaps().play(
                            mixer,
                            &mut voices.flap_rng,
                            event.cue,
                            speed * oag_core::math::SPEED_TO_KMH,
                        );
                    }
                    continue;
                }
                if voices.slot_held.handle(
                    event,
                    mixer,
                    banks,
                    &mut voices.rng,
                    &listener,
                    &craft,
                ) {
                    continue;
                }
                // A speech line goes through the manager: the countdown cuts the one playing,
                // the others wait their turn.
                if let Some(ttl) = banks.speech_queue
                    && let Some(priority) = speech_queue::priority_of(event.cue)
                {
                    let player = slot == player_slot;
                    if let (Some(line), _) =
                        voices_of(event, player, internal_view, banks, &mut voices.rng)
                    {
                        log::debug!(
                            "sfx: speech {:?} posted at wav frame {wav_frame:?}",
                            event.cue
                        );
                        voices.speech.post(mixer, line, event.cue.bus(), priority, ttl);
                    }
                    continue;
                }
                // A held cue is not a one-shot: `~ENGINE` here would start a second
                // engine each time it was raised.
                if event.cue.held() {
                    continue;
                }
                // The original writes it whether or not the cue is in range.
                if event.cue == Cue::Collision
                    && slot != player_slot
                    && let Some(contact) = event.contact
                    && let Some(held) = voices.contact_severity.get_mut(slot)
                {
                    *held = i8::try_from(contact.severity).unwrap_or(i8::MAX);
                }
                let player = event.point.is_none() && slot == player_slot;
                // The player's own contact and pad cues have no emitter there.
                let dry = player
                    && (event.contact.is_some()
                        || event.cue.placement() == Placement::CraftUnlessPlayer);
                let carrier = banks.carrier(event.cue);
                // A person at this machine neither cuts nor is counted against by their own
                // play of a cue the title limits outside its weapons bank.
                let spared = event.point.is_none()
                    && (player || local_seats.get(slot).copied().unwrap_or(false))
                    && banks.spares_player_shot(event.cue);
                // A cue the title posts for the player's craft alone.
                if !player && matches!(carrier, Some(ranges::Carrier::PlayerManager)) {
                    continue;
                }
                let manager = matches!(
                    carrier,
                    Some(ranges::Carrier::Manager | ranges::Carrier::PlayerManager)
                ) || (player && matches!(carrier, Some(ranges::Carrier::CraftUnlessPlayer(_))));
                if let Some(carrier) = carrier.filter(|_| !dry && !manager) {
                    let (started, volume) =
                        voices_of(event, player, internal_view, banks, &mut voices.rng);
                    if let Some(mut started) = started {
                        if spared {
                            started = copies::unlimited(started);
                        }
                        let start = shots::Start {
                            event,
                            voices: &started,
                            bus: event.cue.bus(),
                            volume,
                        };
                        voices.shots.start(mixer, &start, carrier, &scene);
                    }
                    continue;
                }
                let placed = if manager {
                    Some(Placed {
                        gain: 1.0,
                        pan: None,
                        front: 1.0,
                    })
                } else {
                    place(event, &listener, &craft, player_slot)
                };
                let Some(pan) = placed else {
                    // Out of range: the original's `Sound_Play` refuses a voice on an
                    // emitter whose out-of-range bit is latched, so it is not started
                    // rather than started silent.
                    continue;
                };
                let (started, request_volume) =
                    voices_of(event, player, internal_view, banks, &mut voices.rng);
                let Some(mut started) = started else {
                    continue;
                };
                if spared {
                    started = copies::unlimited(started);
                }
                log::trace!(
                    "sfx: {:?} on slot {slot}, {} voice(s)",
                    event.cue,
                    started.len()
                );
                // Handles dropped: a one-shot is fire-and-forget, and a refused
                // voice is counted by `Mixer::starved`.
                let _ = layers::start(
                    mixer,
                    &started,
                    event.cue.bus(),
                    VoicePlace {
                        gain: pan.gain * request_volume,
                        pan: pan.pan,
                        front: pan.front,
                    },
                );
            }

            // After the posts, as the original's manager runs after the game's.
            voices.shots.follow(mixer, &scene);

            // The Zone announcer: one voice line per milestone raised this tick,
            // dry at full volume like `ShieldActive` (a line in the player's ear,
            // no emitter). `None` covers no announcer on this title and a ladder
            // that does not name this zone number, the silent degrade of
            // `Banks::pick`.
            for milestone in announcements {
                // The class line goes first, as `0x81186862` posts it.
                if let Some(line) = announcer.class_voices(milestone, &mut voices.rng) {
                    log::debug!("sfx: class line posted at zone {milestone}");
                    match banks.speech_queue {
                        Some(ttl) => {
                            let priority = speech_queue::WAITS;
                            voices
                                .speech
                                .post(mixer, line, Bus::Speech, priority, ttl);
                        }
                        None => {
                            let _ = layers::start(mixer, &line, Bus::Speech, layers::Where::DRY);
                        }
                    }
                }
                if let Some(line) = announcer.line_voices(milestone, &mut voices.rng) {
                    match banks.speech_queue {
                        Some(ttl) => {
                            let priority = speech_queue::WAITS;
                            voices
                                .speech
                                .post(mixer, line, Bus::Speech, priority, ttl);
                        }
                        None => {
                            let _ = layers::start(mixer, &line, Bus::Speech, layers::Where::DRY);
                        }
                    }
                    continue;
                }
                let Some((sound, looping)) = announcer.pick(milestone, &mut voices.rng) else {
                    continue;
                };
                let play = if looping {
                    Play::looping(sound, Bus::Speech)
                } else {
                    Play::once(sound, Bus::Speech)
                };
                let _ = mixer.play(Play {
                    gain: 1.0,
                    pan: None,
                    ..play
                });
            }

            // The Zone speed-class announcer: per stage raised this tick (see
            // `oag_raceplay::tick`), the stage-blend tone and the class line.
            // Both are timelines played dry, the line on its own authored
            // lead-in (`oag_title::ZoneClassAnnouncer`).
            for stage in class_announcements {
                let tone = class_announcer.tone_voices(&mut voices.rng);
                let line = class_announcer.line_voices(stage, &mut voices.rng);
                log::trace!(
                    "sfx: class step to stage {stage} at wav frame {wav_frame:?}: tone {} voice(s), line {} voice(s)",
                    tone.as_ref().map_or(0, Vec::len),
                    line.as_ref().map_or(0, Vec::len)
                );
                if let Some(tone) = tone {
                    let _ = layers::start(mixer, &tone, Bus::Sfx, layers::Where::DRY);
                }
                match (line, banks.speech_queue) {
                    (Some(line), Some(ttl)) => {
                        let priority = speech_queue::WAITS;
                        voices
                            .speech
                            .post(mixer, line, Bus::Speech, priority, ttl);
                    }
                    (Some(line), None) => {
                        let _ = layers::start(mixer, &line, Bus::Speech, layers::Where::DRY);
                    }
                    (None, _) => {}
                }
            }

            // `Shield_Activate` opens `~SHIELD` with a handle and the shield's drop
            // releases it, so this is a level, not an edge. A title whose list runs
            // plays it through the held driver instead of the picked voices. Latched on
            // `shield_open`, not the voice handle, so it fires once per
            // activation: keying on `Option<VoiceId>` would re-enter every tick
            // when no handle came back (a full pool, a non-looping alternate)
            // and repeat the sound sixty times a second.
            let shield_played =
                voices
                    .repeating
                    .drive_shield(
                        player_shielded,
                        banks,
                        mixer,
                        &mut voices.rng,
                        internal_view,
                    );
            match (player_shielded && !shield_played, voices.shield_open) {
                (true, false) => {
                    voices.shield_open = true;
                    // The alternate's own loop flag decides, not the cue's: Pulse's
                    // `~SHIELD` is two waveforms and both loop, Pure's four of which
                    // two do, so forcing `Play::looping` would loop a one-shot.
                    // The player's own shield: Omega posts `_SHIELD_PC`, another tree.
                    let shield = if internal_view {
                        banks.cockpit_voices(Cue::Shield, &mut voices.rng)
                    } else {
                        banks.voices_for(Cue::Shield, true, &mut voices.rng)
                    };
                    if let Some(mut started) = shield {
                        if banks.spares_player_loops() {
                            started = copies::unlimited(started);
                        }
                        voices.shield =
                            layers::start(mixer, &started, Cue::Shield.bus(), VoicePlace::DRY);
                        log::trace!("sfx: held Shield opened, {} voice(s)", voices.shield.len());
                    }
                }
                (false, true) => {
                    voices.shield_open = false;
                    log::trace!(
                        "sfx: held Shield released, {} voice(s)",
                        voices.shield.len()
                    );
                    for id in voices.shield.drain(..) {
                        mixer.stop(id);
                    }
                }
                _ => {}
            }

            voices
                .repeating
                .drive_sight(sight, banks, mixer, &mut voices.rng);

            // The explosion, level-and-latch like the shield: case 4 opens a
            // handle, so this is a voice's lifetime. Dry: the player's own craft
            // goes to the no-emitter path.
            let blowup_played =
                voices
                    .repeating
                    .drive_blowup(exploding, banks, mixer, &mut voices.rng);
            match (exploding && !blowup_played, voices.blowup_open) {
                (true, false) => {
                    voices.blowup_open = true;
                    if let Some(started) = banks.voices(Cue::Blowup, &mut voices.rng) {
                        voices.blowup =
                            layers::start(mixer, &started, Cue::Blowup.bus(), VoicePlace::DRY);
                    }
                }
                (false, true) => {
                    voices.blowup_open = false;
                    for id in voices.blowup.drain(..) {
                        mixer.stop(id);
                    }
                }
                _ => {}
            }

            // The Autopilot, level-and-latch like the explosion:
            // `Ship_FireHeldWeapon`'s case 6 opens a handle on `~AUTOPILOT`, and
            // `autopilot_eng` plays once on the same rising edge ([`Cue::Autopilot`],
            // [`Cue::Engaging`]). Both dry. A title whose list runs plays it
            // through the held driver instead of the picked voices.
            let autopilot_played = voices.repeating.drive_autopilot(
                autopilot_active,
                banks,
                mixer,
                &mut voices.rng,
            );
            match (autopilot_active, voices.autopilot_open) {
                (true, false) => {
                    voices.autopilot_open = true;
                    if !autopilot_played
                        && let Some(started) =
                            banks.voices_for(Cue::Autopilot, true, &mut voices.rng)
                    {
                        voices.autopilot =
                            layers::start(mixer, &started, Cue::Autopilot.bus(), VoicePlace::DRY);
                        log::trace!(
                            "sfx: held Autopilot opened, {} voice(s)",
                            voices.autopilot.len()
                        );
                    }
                    if let Some(started) = banks.voices(Cue::Engaging, &mut voices.rng) {
                        let _ =
                            layers::start(mixer, &started, Cue::Engaging.bus(), VoicePlace::DRY);
                    }
                }
                (false, true) => {
                    voices.autopilot_open = false;
                    if !autopilot_played {
                        log::trace!(
                            "sfx: held Autopilot released, {} voice(s)",
                            voices.autopilot.len()
                        );
                    }
                    for id in voices.autopilot.drain(..) {
                        mixer.stop(id);
                    }
                }
                _ => {}
            }

            voices
                .air_brakes
                .drive(&air_brakes, banks, mixer, &mut voices.rng);

            // Every held travel voice, one call per weapon ([`TravelVoices`]; not
            // the shield/blowup shape, see [`SfxVoices::plasma_travel`]). Each reads
            // this tick's projectile array, not a queued `CueEvent`, as the craft's
            // engines below do. The one-shot endings (`*HITWALL`/`*HITSHIP`, never
            // both) are separate `CueEvent`s with their impact point, pushed from
            // `crates/raceplay/src/tick.rs`.
            let flying = projectiles.occupied();
            voices.plasma_travel.tick(
                mixer,
                banks,
                &mut voices.rng,
                &listener,
                (projectiles, flying),
                Cue::PlasmaTravel,
                banks.reach(Cue::PlasmaTravel),
                // The rising edge: charge reached zero this tick
                // (`Projectiles::advance`'s charging branch holds the release edge).
                |p| p.kind == Some(oag_tables::weapons::Weapon::Plasma) && p.charge <= 0.0,
                |p| Some(p.position),
            );
            voices.rocket_travel.tick(
                mixer,
                banks,
                &mut voices.rng,
                &listener,
                (projectiles, flying),
                Cue::RocketTravel,
                banks.reach(Cue::RocketTravel),
                |p| p.kind == Some(oag_tables::weapons::Weapon::Rocket),
                |p| Some(p.position),
            );
            voices.missile_travel.tick(
                mixer,
                banks,
                &mut voices.rng,
                &listener,
                (projectiles, flying),
                Cue::MissileTravel,
                banks.reach(Cue::MissileTravel),
                |p| p.kind == Some(oag_tables::weapons::Weapon::Missile),
                |p| Some(p.position),
            );
            // On the blade's own emitter, `300.0` radius ([`Cue::ShurikenTravel`]).
            voices.shuriken_travel.tick(
                mixer,
                banks,
                &mut voices.rng,
                &listener,
                (projectiles, flying),
                Cue::ShurikenTravel,
                banks.reach(Cue::ShurikenTravel),
                |p| p.kind == Some(oag_tables::weapons::Weapon::Shuriken),
                |p| Some(p.position),
            );
            // `~QUAKETRAVEL`: one held voice at each front's road midpoint ([`Cue::QuakeTravel`]).
            for (front, point) in quake_points.into_iter().enumerate() {
                voices.quake_travel.follow(
                    front,
                    point,
                    mixer,
                    banks,
                    &mut voices.rng,
                    &listener,
                    Cue::QuakeTravel,
                    banks.reach(Cue::QuakeTravel),
                );
            }

            // `~LEACHATTACH`, one held loop per **locked** beam, which outlives
            // `Beam::connected` through the disconnect linger ([`Cue::LeachAttach`]).
            // Heard where the title puts it ([`oag_title::LeachAttachEmitter`]).
            let severity = voices.contact_severity;
            voices.leach.tick(
                mixer,
                (banks, player_slot),
                &mut voices.rng,
                &listener,
                &leach_beams,
                |beam| {
                    leach_attach_point(
                        banks.leach_attach,
                        &craft,
                        beam,
                        banks.reach(Cue::LeachAttach).under(scene.ship_exponent),
                    )
                },
                // A beam's own emitter is made with its variables zero, and nothing writes them
                // (`docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md`, "The eight
                // cues").
                |owner| match banks.leach_attach {
                    oag_title::LeachAttachEmitter::BeamMidpoint => 0,
                    oag_title::LeachAttachEmitter::OwnerCraft => severity
                        .get(usize::from(owner))
                        .copied()
                        .unwrap_or_default(),
                },
            );

            // Every craft's engine, each off its own emitter. A craft with no pose
            // was never spawned and is skipped, not placed at the origin (eight
            // engines in a heap under the start line).
            for (slot, engine) in voices.engines.iter_mut().enumerate() {
                let Some(&(position, speed)) = craft.get(slot).and_then(Option::as_ref) else {
                    engine.stop(mixer);
                    continue;
                };
                engine.tick(
                    mixer,
                    banks,
                    &mut voices.rng,
                    speed * oag_core::math::SPEED_TO_KMH,
                    running,
                    position.to_array(),
                    &listener,
                    slot != player_slot,
                    doppler_enabled,
                    DT,
                );
            }

            // HD's engine: same craft and ears, a table instead of a held pitch
            // law ([`xfade`]). Its layers stay resident, beyond the PSP's 32 voices.
            // A Wwise title's held cues are layered events (a magstrip is six voices
            // a craft): the PSP's pool would starve the grid, so it takes HD's.
            if voices.xfade.iter().any(Option::is_some) || banks.has_wwise_cues() {
                mixer.grow_pool(oag_audio::mixer::HD_VOICES);
            }
            for (slot, craft_xfade) in voices.xfade.iter_mut().enumerate() {
                let Some(xfade) = craft_xfade else {
                    continue;
                };
                let Some(&(position, speed)) = craft.get(slot).and_then(Option::as_ref) else {
                    xfade.stop(mixer);
                    continue;
                };
                let player = slot == player_slot;
                xfade.tick(
                    mixer,
                    XfadeInputs {
                        speed_field: speed
                            * oag_core::math::SPEED_TO_KMH
                            * oag_core::math::SPEED_FIELD_GAIN,
                        throttle: player.then_some(throttle),
                        lean: leans[slot],
                        class: speed_class,
                    },
                    running,
                    position.to_array(),
                    &listener,
                    doppler_enabled,
                    DT,
                );
            }

            // 2048's gearbox cues beside the crossfade, every craft off its own
            // pedal ([`gearbox`]).
            for (slot, craft_gearbox) in voices.gearbox.iter_mut().enumerate() {
                let Some(gearbox) = craft_gearbox else {
                    continue;
                };
                let Some(&(position, speed)) = craft.get(slot).and_then(Option::as_ref) else {
                    gearbox.stop(mixer);
                    continue;
                };
                let player = slot == player_slot;
                gearbox.tick(
                    mixer,
                    &mut voices.gearbox_rng,
                    GearboxInputs {
                        speed_field: speed
                            * oag_core::math::SPEED_TO_KMH
                            * oag_core::math::SPEED_FIELD_GAIN,
                        pedal: thrusts[slot],
                        lean: leans[slot],
                        player,
                        racing: running && !thrust_gated,
                        finished: !running,
                        zone: zones[slot],
                        internal: player && internal_view,
                        reversing: player && reversing,
                        height: ground_heights[slot],
                        lands: landing_cue,
                        accel_over: false,
                        decel_over: false,
                    },
                    running,
                    GearboxPlace {
                        position: position.to_array(),
                        bus: banks.group_bus(7).unwrap_or_else(|| Cue::Engine.bus()),
                        range: banks.engine_range(),
                    },
                    &listener,
                );
            }

            // After the engines, so a starved pool serves them first.
            voices.slot_held.shields(
                shielded,
                player_slot,
                mixer,
                banks,
                &mut voices.rng,
                &listener,
                &craft,
            );
            voices
                .slot_held
                .follow(mixer, &mut voices.rng, banks, &listener, &craft);
            voices.mod_sounds.play(
                (&mod_sounds, &mod_loops),
                &banks.mod_sounds,
                mixer,
                (&listener, &mod_craft, player_slot),
                running,
            );

            // The circuit's ambience, same ears and law, after the craft so a
            // starved pool serves the race's cues first: the original's pool is
            // hardware, so the order is chosen, not measured. The peak on the two
            // circuits `track_audio_ground_truth` flies is eight against
            // `oag_audio::mixer::MAX_VOICES`, so it has not yet mattered.
            voices.ambience.tick(
                mixer,
                emitters,
                &listener,
                &mut voices.ambience_rng,
                doppler_enabled,
                DT,
            );
        });
    }

    /// How many loops of the mods' own sounds are running (`play-mod-sound`'s `Loop`).
    #[must_use]
    pub fn mod_sound_loops(&self) -> usize {
        self.sfx
            .as_ref()
            .map_or(0, |voices| voices.mod_sounds.count())
    }

    /// How many craft engines are audible now: open with a gain above zero (a craft out of the
    /// listener's range holds its voice at zero).
    #[must_use]
    pub fn audible_engines(&self) -> usize {
        self.sfx.as_ref().map_or(0, |voices| {
            self.output.with_mixer(|mixer| {
                voices
                    .engines
                    .iter()
                    .filter(|engine| engine.audible(mixer))
                    .count()
            })
        })
    }

    /// Where another craft's held `~SHIELD` is heard from, gain and pan, and how
    /// many of its voices sound; `None` for the player's slot and while that craft
    /// holds no shield list.
    #[must_use]
    pub fn opponent_shield_at(&self, slot: usize) -> Option<(f32, Option<f32>, usize)> {
        let voices = self.sfx.as_ref()?;
        self.output
            .with_mixer(|mixer| voices.slot_held.shield_at(slot, mixer))
    }

    /// Where the beam pool's `entry` hears its running `~LEACHATTACH` list from,
    /// gain and pan; `None` while it holds none.
    #[must_use]
    pub fn leach_attach_at(&self, entry: usize) -> Option<(f32, Option<f32>)> {
        self.sfx.as_ref()?.leach.at(entry)
    }

    /// How many LeachBeams are heard through a sounding attach loop now.
    #[must_use]
    pub fn leach_attach_voices(&self) -> usize {
        self.sfx.as_ref().map_or(0, |voices| {
            self.output.with_mixer(|mixer| voices.leach.playing(mixer))
        })
    }

    /// How many of the circuit's own emitters are sounding now ("is the circuit
    /// audible"), apart from `Mixer::active_voices`, which counts cues too; the
    /// claim of `crates/game/tests/track_audio_ground_truth.rs`.
    #[must_use]
    pub fn ambient_voices(&self) -> usize {
        self.sfx.as_ref().map_or(0, |voices| {
            self.output
                .with_mixer(|mixer| voices.ambience.playing(mixer))
        })
    }

    /// Puts the race's sound where `frame` says it stands `tick` ticks in, after a seek: every
    /// effect voice is stopped and the continuous ones are rebuilt from the state, not from the
    /// cues the skipped ticks raised (ADR-0087, decision 6).
    ///
    /// Rebuilt: the engine note of every slot (its pitch lag at the note the craft's speed
    /// settles on, its volume as far up as `tick` ticks of running put it), the shield,
    /// Autopilot and exploding loops, the lock-on beeps, the quake wave, the circuit's ambience,
    /// every LeachBeam and every projectile's travel loop. Not replayed: a one-shot whose tick is
    /// already past, which is the caller's to have dropped (`frame.cues` is what the target tick
    /// itself raised, and plays). The engines' notes are the ones the first race tick drew
    /// (`SFX_SEED`), so a rebuild is the engines the race had.
    pub fn rebuild_race_sfx(&mut self, frame: RaceFrame<'_>, tick: u64) {
        // The voices a pause holds are not the seek's to end.
        self.stop_pre_race_voice();
        self.stop_continuous_race_sfx();
        self.sfx = None;
        let dropped = std::mem::replace(&mut self.parked, Parked::at_seek());
        self.output.with_mixer(|mixer| dropped.handles.stop(mixer));
        self.engine_warm_ticks = tick;
        self.race_tick(frame);
        self.engine_warm_ticks = 0;
    }

    /// Parks the race's sound for a pause screen that keeps the race: the continuous voices
    /// (engines, shield, ambience) end, to be rebuilt from the state on resume, the air brakes'
    /// and the Autopilot's handles are held silent and given back, a cue's words
    /// that have not begun (the countdown's `ready` and `go`, an announcer line) wait with their
    /// delays, and the word already sounding plays out, as in the original. The flyby's
    /// voice-over, which belongs to the music player, freezes. A sound started after this call,
    /// such as the pause screen's own, plays (`docs/ui/pause-menu.md`, "Sound").
    pub fn park_race_sfx(&mut self) {
        // The voices are made again from the state on the resume. A gearbox made from nothing
        // sits in no gear until the craft next stands still with the pedal up, so a cruising
        // craft would stay silent; an engine made from nothing rises from its floor again.
        if let Some(voices) = &mut self.sfx {
            self.parked = self.output.with_mixer(|mixer| Parked::of(voices, mixer));
        }
        self.stop_continuous_race_sfx();
        self.hold_race_voices();
    }

    /// Holds what [`Self::park_race_sfx`] holds and ends nothing: for a pause that stops the
    /// race's ticks and leaves the continuous voices sounding.
    pub fn hold_race_voices(&mut self) {
        let flyby = self.pre_race_voice_id();
        self.output.with_mixer(|mixer| {
            mixer.hold_unstarted();
            if let Some(id) = flyby {
                mixer.hold(id);
            }
        });
    }

    /// Lets the voices [`Self::park_race_sfx`] froze run on from where they stood.
    pub fn resume_race_voices(&mut self) {
        self.output.with_mixer(Mixer::release_held);
    }

    /// Ends the voices [`Self::park_race_sfx`] froze, for a pause that is not resumed.
    pub fn stop_held_race_voices(&mut self) {
        self.output.with_mixer(Mixer::stop_held);
    }

    /// How many voices a pause holds.
    #[must_use]
    pub fn held_race_voices(&self) -> usize {
        self.output.with_mixer(|mixer| mixer.held_voices())
    }

    /// Releases the held race voices, on leaving a race and on launching one: a
    /// relaunch replaces the `RaceStage` without the back-out path, and a
    /// carried-over [`SfxVoices`] would hold a `VoiceId` into a reused pool and
    /// an engine past its rising-edge snap.
    pub fn stop_race_sfx(&mut self) {
        let dropped = std::mem::take(&mut self.parked);
        self.output.with_mixer(|mixer| dropped.handles.stop(mixer));
        self.stop_held_race_voices();
        // The flyby's voice-over is a race voice too: quitting from the pause menu mid-flyby
        // must not leave it over the front end.
        self.stop_pre_race_voice();
        self.stop_continuous_race_sfx();
    }

    /// [`Self::stop_race_sfx`] without the voices a pause holds and the flyby's voice-over.
    fn stop_continuous_race_sfx(&mut self) {
        self.set_circuit_low_pass_off(false);
        self.release_sfx_fade();
        if let Some(voices) = &mut self.sfx {
            self.output.with_mixer(|mixer| {
                for engine in &mut voices.engines {
                    engine.stop(mixer);
                }
                for xfade in voices.xfade.iter_mut().flatten() {
                    xfade.stop(mixer);
                }
                for gearbox in voices.gearbox.iter_mut().flatten() {
                    gearbox.stop(mixer);
                }
                for id in voices.shield.drain(..) {
                    mixer.stop(id);
                }
                voices.shield_open = false;
                for id in voices.blowup.drain(..) {
                    mixer.stop(id);
                }
                voices.blowup_open = false;
                voices.repeating.stop_all(mixer);
                voices.air_brakes.stop_all(mixer);
                for id in voices.autopilot.drain(..) {
                    mixer.stop(id);
                }
                voices.autopilot_open = false;
                voices.plasma_travel.stop_all(mixer);
                voices.rocket_travel.stop_all(mixer);
                voices.missile_travel.stop_all(mixer);
                voices.shuriken_travel.stop_all(mixer);
                voices.quake_travel.stop_all(mixer);
                voices.leach.stop_all(mixer);
                voices.slot_held.stop_all(mixer);
                voices.mod_sounds.stop_all(mixer);
                voices.ambience.stop(mixer);
            });
        }
        self.sfx = None;
        self.hd.state = super::hd_mix::State::FrontEnd;
    }
}

/// [`Cue::LeachAttach`]'s position and radius under the title's `emitter`, or
/// [`None`] if a craft it reads has gone from the grid.
fn leach_attach_point(
    emitter: oag_title::LeachAttachEmitter,
    craft: &[Option<(Vec3, f32)>; oag_gameplay::MAX_SHIPS],
    beam: oag_weapons::projectile::leach_beam::Beam,
    reach: Reach,
) -> Option<(Vec3, Reach)> {
    let (owner, _) = (*craft.get(usize::from(beam.owner))?)?;
    match emitter {
        oag_title::LeachAttachEmitter::OwnerCraft => match reach {
            Reach::Authored(_) => Some((owner, reach)),
            Reach::Radius(_) => Some((owner, Reach::Radius(oag_audio::Emitter::CRAFT_RADIUS))),
        },
        oag_title::LeachAttachEmitter::BeamMidpoint => {
            let (target, _) = (*craft.get(usize::from(beam.target))?)?;
            Some(((owner + target) * 0.5, reach))
        }
    }
}

/// What `event` starts and the level its game posts it at. A contact cue plays the list the game
/// hands its variables, at the request's volume; an event with none plays as every other cue does.
fn voices_of(
    event: CueEvent,
    player: bool,
    cockpit: bool,
    banks: &Banks,
    rng: &mut Rng,
) -> (Option<Vec<CueVoice>>, f32) {
    match event.contact {
        Some(contact) => (
            banks.contact_voices(
                event.cue,
                contact_variables(event.cue, contact, player),
                rng,
            ),
            contact.volume,
        ),
        None if player && cockpit => (banks.cockpit_voices(event.cue, rng), 1.0),
        None => (banks.voices_for(event.cue, player, rng), 1.0),
    }
}

/// The four cue variables `Ship_UpdateCollisionCues` hands a contact cue's list:
/// `[severity, surface, perspective, 0]`, the perspective being 0 for the grind pair, 1 for the
/// player's craft and 2 for another's
/// (`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`, "`Ship_UpdateCollisionCues`").
fn contact_variables(cue: Cue, contact: ContactCue, player: bool) -> [i8; 4] {
    let perspective = match (cue, player) {
        (Cue::Grind | Cue::GrindShield, _) => 0,
        (_, true) => 1,
        (_, false) => 2,
    };
    let surface = match contact.surface {
        ContactSurface::Craft => 0,
        ContactSurface::Track => 1,
    };
    [
        i8::try_from(contact.severity).unwrap_or(i8::MAX),
        surface,
        perspective,
        0,
    ]
}

/// Where one cue is heard from, or [`None`] if out of range entirely.
///
/// The inner `Option<f32>` is the mixer's "no position" ([`oag_audio::mixer::Play::pan`]),
/// so there are three answers: placed, placed without position, refused.
fn place(
    event: CueEvent,
    listener: &oag_audio::Listener,
    craft: &[Option<(Vec3, f32)>],
    player_slot: usize,
) -> Option<Placed> {
    if event.cue.placement() == Placement::Point {
        // An arbitrary world point ([`Placement::Point`]). `None` means the event
        // was built wrong (no [`CueEvent::at_point`]), not out of range; that
        // refusal comes from `place` below as for a craft.
        let point = event.point?;
        // Not `Emitter::craft` (always [`oag_audio::Emitter::CRAFT_RADIUS`]): some
        // cues carry a bolt- or beam-owned emitter with its own radius ([`Cue::radius`]).
        let placed = oag_audio::Emitter {
            position: point.to_array(),
            radius: event.cue.radius(),
            cone: None,
        }
        .place(listener, 1.0)?;
        return Some(Placed {
            gain: placed.gain,
            pan: Some(placed.pan),
            front: placed.front,
        });
    }
    place_on_craft(
        event.cue.placement(),
        usize::from(event.slot),
        listener,
        craft,
        player_slot,
    )
}

/// Where a sound on a craft's emitter is heard from: `placement` is one of the craft
/// placements, never [`Placement::Point`].
fn place_on_craft(
    placement: Placement,
    slot: usize,
    listener: &oag_audio::Listener,
    craft: &[Option<(Vec3, f32)>],
    player_slot: usize,
) -> Option<Placed> {
    let dry = Placed {
        gain: 1.0,
        pan: None,
        front: 1.0,
    };
    let emitter = match placement {
        Placement::Unplaced => return Some(dry),
        // The player's own branch, on a hypothesis the type documents.
        Placement::CraftUnlessPlayer if slot == player_slot => return Some(dry),
        Placement::Craft | Placement::CraftUnlessPlayer => oag_audio::Emitter::craft,
        Placement::Engine => oag_audio::Emitter::engine,
        Placement::Point => unreachable!("handled by the caller"),
    };
    // A cue from a slot with no craft is dropped, not played dry: a rival's
    // collision would arrive at full volume the moment a slot is emptied.
    let (position, _) = (*craft.get(slot)?)?;
    let placed = emitter(position.to_array()).place(listener, 1.0)?;
    Some(Placed {
        gain: placed.gain,
        pan: Some(placed.pan),
        front: placed.front,
    })
}

/// A gain and an optional stereo position, in the shape [`Play`] wants.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placed {
    gain: f32,
    pan: Option<f32>,
    front: f32,
}

/// Which emitter a cue is heard from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// The craft's own emitter, [`oag_audio::Emitter::CRAFT_RADIUS`] wide.
    /// The craft's own emitter, [`oag_audio::Emitter::CRAFT_RADIUS`] wide.
    ///
    /// `Craft_Construct_q` allocates it and never overrides the default radius,
    /// so this is every craft including the player's.
    Craft,
    /// The engine flare's emitter, a quarter as wide.
    Engine,
    /// The craft's emitter for an opponent; dry at full volume for the player.
    /// A hypothesis, stated: the original branches on `racer+0x368`, which
    /// [`pads.md`](../../../../docs/ghidra/functions/psp-pulse-usa/pads.md)
    /// records at confidence **45** as probably "is the local player", below the
    /// naming threshold, on three converging uses. Two more from positional
    /// audio: the non-positional branch plays at volume `0x400` (maximum), pan
    /// zero, which is what a player's own sound wants, and
    /// `Exhaust_UpdateEngineSound` scales the engine by `0.85` when the field is
    /// set, as a mix does to everybody else. If the field means something else,
    /// this is the line that moves.
    CraftUnlessPlayer,
    /// No emitter has been read for this cue, so it is played dry.
    Unplaced,
    /// An arbitrary world point carried on the [`CueEvent`], rather than read off
    /// a craft.
    ///
    /// Ours, not read off any call site: the original always names an emitter
    /// (an object with a scene node), never a bare position. For a noise-maker
    /// that is not a craft and has no modelled emitter: the Plasma bolt, which
    /// `Plasma_Init` gives its own emitter at the bolt's matrix ([`Cue::PlasmaTravel`],
    /// [`Cue::PlasmaHitWall`]). [`CueEvent::at_point`] is the entry point;
    /// [`Cue::PlasmaTravel`]'s held voice is placed the same way by its own
    /// tracker ([`SfxVoices::plasma_travel`]). Radius is
    /// [`oag_audio::Emitter::CRAFT_RADIUS`]: neither `Plasma_Init` nor
    /// `Plasma_Launch` writes the emitter's `+0x38`, so it keeps
    /// `SoundEmitter_Init`'s default, as the craft's does.
    Point,
}

#[cfg(test)]
mod tests;
