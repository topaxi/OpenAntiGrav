//! The cue edges a tick raises that a view used to decide: shield up, turbo payouts and the
//! magstrip's start and stop. All of them read the simulation alone, so a race without a view
//! raises them too. Each is called once, unconditionally, from [`Race::tick`].

use oag_gameplay::MAX_SHIPS;
use oag_gameplay::cue::{Cue, CueEvent};
#[cfg(feature = "fx")]
use oag_physics::launch::Grade;
#[cfg(feature = "sound")]
use oag_race::Mode;

use crate::{Race, SimRace};

/// What a race without a view knows about the cues only some titles have.
#[cfg(not(feature = "view"))]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Heard {
    flaps: bool,
    magstrip: bool,
    /// Whether the race box's announcer voices are the lineage's, which un-quiets a VITA
    /// Eliminator's `WRONGWAY` ([`Race::advance_wrong_way`](crate::Race)).
    #[cfg_attr(
        not(feature = "sound"),
        allow(dead_code, reason = "a server sounds nothing")
    )]
    lineage_voices: bool,
}

/// The previous tick's side of each edge.
#[derive(Debug, Clone)]
pub(crate) struct CueEdges {
    pub(crate) shield_was_up: bool,
    previous_blend: [f32; MAX_SHIPS],
    pub(crate) over_magstrip: [bool; MAX_SHIPS],
    /// The `~magstrip01` arming flag, set at construction.
    magstrip_armed: [bool; MAX_SHIPS],
    /// Each slot's tick of its newest Zone Battle ABSORB.
    zone_absorbs_seen: [Option<u64>; MAX_SHIPS],
}

impl Default for CueEdges {
    fn default() -> Self {
        Self {
            shield_was_up: false,
            previous_blend: [0.0; MAX_SHIPS],
            over_magstrip: [false; MAX_SHIPS],
            magstrip_armed: [true; MAX_SHIPS],
            zone_absorbs_seen: [None; MAX_SHIPS],
        }
    }
}

/// What the sound does on a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SoundEdge {
    /// Start the cue.
    Start,
    /// Stop the cue.
    Stop,
}

/// `FUN_01762e80`'s arming law, pure so a test can feed it a sequence.
///
/// `armed` starts `true`. Returns the edge to raise and the new `armed`:
///
/// - over the strip and armed: [`SoundEdge::Start`], disarmed;
/// - not over it, having been: [`SoundEdge::Stop`], re-armed;
/// - anything else: nothing, `armed` unchanged.
#[must_use]
pub(crate) fn sound_edge(armed: bool, was_over: bool, over: bool) -> (Option<SoundEdge>, bool) {
    if over && armed {
        (Some(SoundEdge::Start), false)
    } else if !over && was_over {
        (Some(SoundEdge::Stop), true)
    } else {
        (None, armed)
    }
}

impl SimRace {
    /// The announcer on the shield coming up, not on its being up. `Shield_Activate` plays
    /// `"shieldactive"` one line above the `Sound_PlayLooping` that opens `~SHIELD`; the held
    /// half is the level [`Self::shield_is_up`], read by the audio layer.
    fn shield_up_cue(&self, slot: usize, was_up: &mut bool) -> Option<CueEvent> {
        let shielded = self.sim.world.ships[slot].physics.shield_pickup_timer > 0.0;
        let heard = self.shield_is_up(slot);
        let cue = (heard && !*was_up).then(|| CueEvent::new(Cue::ShieldActive, slot));
        *was_up = shielded;
        cue
    }

    #[cfg(feature = "fx")]
    /// `TURBO` for each craft whose perfect start or roll payout was armed this tick.
    pub(crate) fn raise_turbo_payouts(
        &mut self,
        grades: &[Grade; oag_gameplay::MAX_SHIPS],
        rolls: &[f32; oag_gameplay::MAX_SHIPS],
    ) {
        let slots: Vec<usize> = self
            .sim
            .perfect_starts_since(grades)
            .chain(self.sim.roll_payouts_since(rolls))
            .collect();
        for slot in slots {
            self.sim.cues.push(CueEvent::new(Cue::Turbo, slot));
        }
    }
}

impl Race {
    /// The seat's shield edge, on a tick `seat` stepped.
    pub(crate) fn raise_shield_up(&mut self, seat: usize) {
        if let Some(cue) = self.core.shield_up_cue(seat, &mut self.edges.shield_was_up) {
            self.core.sim.cues.push(cue);
        }
    }

    /// Every Zone Battle ABSORB made since the last call: the cue, and in a view the feedback
    /// `ZoneBattle_ApplyAbsorb` (`0x000d9cf8`) gives the craft and the raised shell. No hull
    /// overlay: the call stamps no pickup. By the spend's own tick, because a person's is made
    /// before the tick counts up and an AI craft's after it.
    pub(crate) fn advance_zone_absorbs(&mut self) {
        for slot in 0..oag_gameplay::MAX_SHIPS {
            let absorb = oag_race::zone_battle::ai::Spend::Absorb;
            let made = self.core.sim.zone_spends[slot][absorb as usize];
            let seen = std::mem::replace(&mut self.edges.zone_absorbs_seen[slot], made);
            if made != seen
                && self
                    .core
                    .zone_battle_spend_age(slot, absorb)
                    .is_some_and(|age| age < 1.0)
            {
                self.core.sim.cues.push(CueEvent::new(Cue::Absorb, slot));
                #[cfg(feature = "view")]
                {
                    self.view.shield[slot].activate();
                    self.view.play_absorb_feedback(slot, false);
                }
                #[cfg(all(feature = "fx", not(feature = "view")))]
                if !self.quiet {
                    self.fx.weapons.schedule_absorb(slot);
                }
            }
        }
    }

    /// Whether the loaded banks hold the air-brake cues, which only some titles' do.
    pub(crate) fn has_flap_cues(&self) -> bool {
        #[cfg(feature = "view")]
        {
            !self.view.sounds.flaps().is_empty()
        }
        #[cfg(not(feature = "view"))]
        self.heard.flaps
    }

    /// Tells a race without a view which cues its loaded banks hold. A build with a view has
    /// loaded its own and takes nothing from this.
    #[cfg(feature = "sound")]
    pub fn hear(&mut self, sounds: &crate::sound::RaceSounds) {
        #[cfg(not(feature = "view"))]
        {
            self.heard = Heard {
                flaps: !sounds.banks.flaps().is_empty(),
                magstrip: sounds.magstrip,
                lineage_voices: sounds.banks.lineage_voices.is_some(),
            };
        }
        #[cfg(feature = "view")]
        let _ = sounds;
    }

    /// Whether this race raises the magstrip pair: a build with a view only where it loaded a
    /// wake for the title.
    fn raises_magstrip(&self) -> bool {
        #[cfg(feature = "view")]
        {
            self.view.magstrip_wake.is_some()
        }
        #[cfg(not(feature = "view"))]
        self.heard.magstrip
    }

    /// Every craft's magstrip edge for this tick, and the wake a view draws from the same
    /// predicate (`docs/ghidra/functions/ps4-omega-eu/ships-effects.md`, the sound arming law).
    /// After the simulation; a frozen world freezes it.
    pub(crate) fn advance_magstrip(&mut self) {
        if !self.raises_magstrip() {
            return;
        }
        for slot in 0..usize::from(self.core.sim.world.ship_count).min(MAX_SHIPS) {
            let blend = self.core.sim.world.ships[slot].physics.mag_lock_blend;
            let edges = &mut self.edges;
            let was_over = edges.over_magstrip[slot];
            let over = crate::cues::contact_this_tick(edges.previous_blend[slot], blend);
            edges.previous_blend[slot] = blend;
            edges.over_magstrip[slot] = over;
            let (edge, armed) = sound_edge(edges.magstrip_armed[slot], was_over, over);
            edges.magstrip_armed[slot] = armed;
            match edge {
                Some(SoundEdge::Start) => {
                    self.core.sim.cues.push(CueEvent::new(Cue::Magstrip, slot));
                }
                Some(SoundEdge::Stop) => {
                    self.core
                        .sim
                        .cues
                        .push(CueEvent::new(Cue::MagstripStop, slot));
                }
                None => {}
            }
        }
        #[cfg(feature = "view")]
        {
            let over = self.edges.over_magstrip;
            self.view.advance_magstrip_wake(&self.core, &over);
        }
    }
}

#[cfg(feature = "sound")]
impl Race {
    fn hears_lineage_voices(&self) -> bool {
        #[cfg(feature = "view")]
        {
            self.view.sounds.lineage_voices.is_some()
        }
        #[cfg(not(feature = "view"))]
        self.heard.lineage_voices
    }

    /// The `WrongWay` warning of every slot a HUD is drawn for or a person flies, one tick on:
    /// `Cue::WrongWay` for each one heard on this machine that lit ([`oag_race::wrong_way`]).
    pub(crate) fn advance_wrong_way(&mut self) {
        let mode = self.core.sim.world.mode();
        let lineage = self.hears_lineage_voices();
        #[cfg(feature = "view")]
        let viewed = self.view.viewport_count();
        #[cfg(not(feature = "view"))]
        let viewed = 1;
        let art = self.wrong_way_art;
        let delay = self.wrong_way_delay();
        let quiet = mode == Mode::Eliminator && art.quiet_eliminator && !lineage;
        for slot in 0..MAX_SHIPS {
            let flown = self.core.sim.world.person_flown(slot);
            if !flown && slot != self.core.player_slot() && slot >= viewed {
                continue;
            }
            let facing_back = self.core.sim.facing_back(slot);
            let dt = self.core.sim.dt;
            let lit = self.wrong_way[slot].advance(facing_back, delay, dt);
            if lit && !quiet && self.core.heard_here(slot) {
                let cue = CueEvent::new(oag_gameplay::cue::Cue::WrongWay, slot);
                self.core.sim.cues.push(cue);
            }
        }
    }

    /// Rebuilds slot 0's `WrongWay` warning as if its craft had stood on the pose it has now
    /// since the race started, with no cue.
    ///
    /// A posed capture runs the clock while its craft slides and turns, then puts the pose
    /// back: the warning would otherwise still tell of the craft that drifted
    /// (`docs/gameplay/wrong-way.md`, "A held pose").
    pub fn rest_wrong_way_on_pose(&mut self) {
        let facing_back = self.core.sim.facing_back(0);
        let delay = self.wrong_way_delay();
        let dt = self.core.sim.dt;
        let mut warning = oag_race::wrong_way::Warning::default();
        for _ in 0..self.core.sim.world.tick {
            warning.advance(facing_back, delay, dt);
        }
        self.wrong_way[0] = warning;
    }

    /// The race on screen was moved back to `tick`, to be played on from there. From the
    /// race's start (or a frame with no ticks played into it) no warning is up; later the ticks played before the frame outlast the
    /// delay, and the warnings follow them.
    #[cfg(feature = "view")]
    pub(crate) fn rewound_to(&mut self, tick: u64) {
        if tick == 0 {
            self.wrong_way = Default::default();
        }
    }

    /// How long a craft must face back before its warning comes up.
    fn wrong_way_delay(&self) -> f32 {
        let zone = matches!(
            self.core.sim.world.mode(),
            Mode::Zone | Mode::ZoneBattle | Mode::Detonator
        );
        if zone && self.wrong_way_art.slow_in_zone {
            oag_race::wrong_way::ZONE_DELAY
        } else {
            oag_race::wrong_way::DELAY
        }
    }
}
