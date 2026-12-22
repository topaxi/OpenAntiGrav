//! A title's race cues read out of one `SBlk` version 5 bank under names of their own:
//! [`oag_title::HashedCues`], one row per cue of this port (2048's `Weapons_NGP.bnk`).
//!
//! A cue the table lists is loaded here and nowhere else ([`super::Banks::load`] leaves it
//! out); one it does not list stays silent. Nothing falls back to another bank.

use oag_assets::source::Archives;
use oag_title::{CueEmitter, EmitterRanges, HashedCue, HashedCues};

use super::layers::Timeline;
use super::{BankName, Banks, Cue, CueTables};

impl Banks {
    /// Loads every cue `table` plays, by the name it gives, and reports every cue it does not
    /// play and every row that names no cue of this port. Never fails.
    pub fn load_hashed_cues(&mut self, archives: &mut Archives, table: &oag_title::HashedCues) {
        let mut named: Vec<(Cue, &str)> = Vec::new();
        for cue in Self::hashed_candidates() {
            match table.get(cue.name()) {
                Some(HashedCue::Plays(name)) => named.push((cue, name)),
                Some(HashedCue::Unplayed { why }) => self
                    .report
                    .push(format!("sfx: {} not played: {why}", cue.name())),
                None => {}
            }
        }
        for (row, _) in table.cues {
            if !Self::hashed_candidates().any(|cue| cue.name() == *row) {
                self.report.push(format!(
                    "sfx: {row} is a row of {} but no cue of this port",
                    table.bank
                ));
            }
        }
        let reading = (true, false, table.emitters);
        self.load_named_in(archives, table.bank, table.list_tick, reading, &named);
        // A held cue whose list keys several voices holds them all.
        if table.list_tick.vita_handlers() {
            let layered: Vec<Cue> = self
                .timelines
                .iter()
                .filter(|(cue, variants)| {
                    cue.held() && variants.iter().any(|variant| variant.layers.len() > 1)
                })
                .map(|(cue, _)| *cue)
                .collect();
            self.layered_holds.extend(layered);
        }
    }

    /// Loads the speed pad's second post for the player's `team` out of the crossfade's ship
    /// bank ([`Cue::SpeedupPadTeam`]), or in a `zone` race the Zone cue out of its Zone bank in
    /// place of both. The lists count in `tick` and are posted on `emitters`. A team the table
    /// does not list, or a cue its bank lacks, is a report line and silence.
    pub fn load_speed_pad_team(
        &mut self,
        archives: &mut Archives,
        banks: &oag_title::Crossfade,
        (team, zone): (Option<&str>, bool),
        tick: oag_title::SequenceTick,
        emitters: Option<&EmitterRanges>,
    ) {
        let Some(layer) = banks.speed_pad else {
            return;
        };
        let reading = (true, false, emitters);
        if zone {
            self.forget(Cue::SpeedupPad);
            self.forget(Cue::SpeedupPadTeam);
            if let Some(cue) = layer.proto {
                let named = [(Cue::SpeedupPadProto, cue)];
                self.load_named_in(archives, banks.ship_zone, tick, reading, &named);
            }
            if let Some(cue) = layer.zone {
                let named = [(Cue::SpeedupPad, cue)];
                self.load_named_in(archives, banks.ship_zone, tick, reading, &named);
            }
            return;
        }
        if let Some(cue) = layer.proto {
            let named = [(Cue::SpeedupPadProto, cue)];
            self.load_named_in(archives, banks.ship, tick, reading, &named);
        }
        let Some(name) = team.and_then(|team| layer.cue_for(team)) else {
            self.report.push(format!(
                "sfx: {} not played: the team {team:?} posts no cue of the table",
                Cue::SpeedupPadTeam.name()
            ));
            return;
        };
        let named = [(Cue::SpeedupPadTeam, name)];
        self.load_named_in(archives, banks.ship, tick, reading, &named);
    }

    /// Makes the player's [`Cue::Turbo`] in a Zone race the posts `banks` names for it, out
    /// of its Zone bank, each at its own level and started together. Another craft keeps the
    /// Turbo cue. A cue the bank lacks is a report line and silence.
    pub fn load_zone_turbo(
        &mut self,
        archives: &mut Archives,
        banks: &oag_title::Crossfade,
        tick: oag_title::SequenceTick,
        emitters: Option<&EmitterRanges>,
    ) {
        if banks.zone_turbo.is_empty() {
            return;
        }
        let reading = (true, false, emitters);
        // These cues walk to one timeline each, the same from inside the craft and outside.
        let mut combined = Timeline::default();
        for &(cue, level) in banks.zone_turbo {
            // Each post is loaded beside the race's own banks, so none replaces another.
            let mut post = Banks {
                levels: self.levels,
                ..Banks::default()
            };
            let named = [(Cue::Turbo, cue)];
            post.load_named_in(archives, banks.ship_zone, tick, reading, &named);
            self.report.append(&mut post.report);
            let variants = (post.player_timelines.get(&Cue::Turbo))
                .or_else(|| post.timelines.get(&Cue::Turbo));
            if let Some(timeline) = variants.and_then(|variants| variants.first()) {
                combined.append(timeline, f32::from(level) / 100.0);
            }
        }
        self.cockpit_timelines.remove(&Cue::Turbo);
        self.player_timelines.insert(Cue::Turbo, vec![combined]);
    }

    /// Loads the post a Zone race makes beside an event's `go` ([`Cue::ZoneGearUp`]) into the
    /// event start held back by [`Self::load_countdown`], so a named mode never has it and an
    /// event does once [`Self::use_event_start`] swaps it in. A title with no event start or no
    /// such cue loads nothing; a cue the bank lacks is a report line and silence.
    pub fn load_zone_event_go(
        &mut self,
        archives: &mut Archives,
        banks: &oag_title::Crossfade,
        tick: oag_title::SequenceTick,
        emitters: Option<&EmitterRanges>,
    ) {
        let Some(cue) = banks.zone_event_go else {
            return;
        };
        let Some(staged) = self.event_start.as_mut() else {
            return;
        };
        // Loaded beside the race's own banks, so it replaces none of them.
        let mut post = Banks {
            levels: self.levels,
            ..Banks::default()
        };
        let reading = (true, false, emitters);
        let named = [(Cue::ZoneGearUp, cue)];
        post.load_named_in(archives, banks.ship_zone, tick, reading, &named);
        self.report.append(&mut post.report);
        staged.sounds.append(&mut post.sounds);
        staged.timelines.append(&mut post.timelines);
    }

    /// Drops everything loaded for `cue`.
    pub(super) fn forget(&mut self, cue: Cue) {
        self.sounds.remove(&cue);
        self.timelines.remove(&cue);
        self.programs.remove(&cue);
        self.player_timelines.remove(&cue);
        self.cockpit_timelines.remove(&cue);
        self.cockpit_programs.remove(&cue);
    }

    /// Loads the Zone stage wave's and pulse's cues ([`Cue::ZoneWave`], [`Cue::ZonePulse`])
    /// by the names `pulse` gives, out of the crossfade's Zone ship bank, posted as the
    /// title's `table` posts its cues (`tick` without one). A cue the bank lacks is a report
    /// line and silence.
    pub fn load_zone_waves(
        &mut self,
        archives: &mut Archives,
        banks: &oag_title::Crossfade,
        pulse: &oag_title::ZonePulse,
        tick: oag_title::SequenceTick,
        table: Option<&HashedCues>,
    ) {
        let tick = table.map_or(tick, |table| table.list_tick);
        let reading = (true, false, table.and_then(|table| table.emitters));
        let named = [
            (Cue::ZoneWave, pulse.wave_cue),
            (Cue::ZonePulse, pulse.pulse_cue),
        ];
        self.load_named_in(archives, banks.ship_zone, tick, reading, &named);
    }

    /// Whether `table` lists `cue`, one way or the other.
    pub(super) fn hashed_covers(table: Option<&oag_title::HashedCues>, cue: Cue) -> bool {
        table.is_some_and(|table| table.get(cue.name()).is_some())
    }

    /// The cues a table may name: [`Cue::ALL`] and those a title loads only where it names them.
    fn hashed_candidates() -> impl Iterator<Item = Cue> {
        Cue::ALL
            .into_iter()
            .chain([
                Cue::PadRefused,
                Cue::CannonHeavy,
                Cue::WeaponPadActivate,
                Cue::WeaponPadOffensive,
                Cue::WeaponPadDefensive,
            ])
            // Loaded by the Detonator's own pass where a table does not name them.
            .chain(Cue::DETONATOR)
            .chain(Cue::HD_DESTROYED)
    }
}

/// 2048's weapon cues, whose lists branch on the cue variables to key the voices that sound
/// together (`docs/formats/2048-audio.md`, "Weapon cues' voices"), the Zone wave's and
/// pulse's and the speed pad's posts, each a pair at 90 and 270 degrees, which the front-half
/// pan law would refuse (`docs/rendering/2048-zone-growing.md`, "The cues";
/// `docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`, "Voices").
pub(super) fn switches_on_perspective(cue: Cue) -> bool {
    cue.bank() == BankName::Weapons
        || matches!(
            cue,
            Cue::PadRefused
                | Cue::ZoneWave
                | Cue::ZonePulse
                | Cue::ZoneGearUp
                | Cue::SpeedupPad
                | Cue::SpeedupPadTeam
        )
}

/// The cue variables 2048 hands `cue`'s list: `craft`'s, but none for the absorb, which goes to
/// the manager with no emitter and no variables
/// (`docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md`, "The eight cues").
pub(super) fn handed(cue: Cue, craft: [i8; 4]) -> [i8; 4] {
    if cue == Cue::Absorb { [0; 4] } else { craft }
}

/// Whose craft a cue's list is being heard from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    /// Another craft.
    Other,
    /// The player's own, from any camera outside it.
    Player,
    /// The player's own, from the camera inside it.
    Cockpit,
}

/// The four cue variables `cue`'s list is handed. Where the title says which emitter it posts the
/// cue on, variable 2 is that emitter's: a craft's own is written every frame, `0` from the
/// cockpit, `1` for the player from outside and `2` for another craft, and every other emitter
/// (a projectile's, an explosion's) and every post without one holds `0`
/// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-cue-sites.md`, "Which emitter"). Elsewhere
/// they are [`CueTables::variables`]'s, which knows no cockpit.
pub(super) fn variables(table: Option<&EmitterRanges>, cue: Cue, view: View) -> [i8; 4] {
    let emitter = table.and_then(|table| table.cues.iter().find(|(name, _)| *name == cue.name()));
    let Some(&(_, emitter)) = emitter else {
        return cue.variables(view != View::Other);
    };
    let perspective = match (emitter, view) {
        (CueEmitter::Craft | CueEmitter::CraftUnlessPlayer, View::Other) => 2,
        (CueEmitter::Craft, View::Player) => 1,
        _ => 0,
    };
    [0, 0, perspective, 0]
}
