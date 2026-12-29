//! The player's records on a console: which row of the file a race is, what its HUD chases
//! from there, and the text to write once it ends. Reading and writing the card is the port's,
//! through [`oag_records::copies`].

use oag_hud::RecordTarget;
use oag_raceplay::campaign::filing::CellRun;
use oag_raceplay::campaign::{loyalty, unlock};
use oag_records::copies::{self, Card};
use oag_records::{Counted, Key, Store};
use oag_ui_screens::endrace::reveal::Reveal;
use oag_ui_screens::endrace::{Loyalty, Rewards};

use crate::field::{Choice, Field};

/// A campaign cell, the rung it is raced at and its campaign's name in the records.
pub(crate) type RacedCell = (
    oag_tables::race_campaign::Cell,
    oag_tables::race_campaign::Difficulty,
    String,
);

/// What a campaign cell's medal is judged from, `tournament_rank` the person's place in a
/// finished series. `None` outside a campaign.
pub(crate) fn cell_run<'a>(
    cell: &'a Option<RacedCell>,
    title: &'static oag_title::Title,
    tournament_rank: Option<u8>,
) -> Option<CellRun<'a>> {
    cell.as_ref().map(|(cell, difficulty, campaign)| CellRun {
        cell,
        difficulty: *difficulty,
        title: campaign,
        counting: title.campaign.counting_modes,
        tournament_rank,
    })
}

/// One race's part in the records file.
pub(crate) struct Filing {
    key: Key,
    mode: oag_race::Mode,
    class: String,
    title: &'static oag_title::Title,
    team: String,
    /// The campaign cell raced, and the records' name for its campaign.
    pub(crate) cell: Option<RacedCell>,
    /// What `EndRace Rewards` says of a finished cell, from when it was filed.
    pub(crate) rewards: Option<Rewards>,
    counted: Counted,
    filed: bool,
    /// A run nobody drives: a test's autopilot, script or handed-over weapon.
    unattended: bool,
}

impl Filing {
    /// The speed class the race was flown at.
    pub(crate) fn class(&self) -> &str {
        &self.class
    }

    /// Whether the race is a campaign cell's, so its end screens have `EndRace Rewards`.
    pub(crate) fn campaign(&self) -> bool {
        self.cell.is_some()
    }

    pub(crate) fn new(title: &'static oag_title::Title, choice: &Choice, circuit: &str) -> Self {
        Self {
            key: Key::raced(
                title.name,
                Some(&choice.track),
                circuit,
                choice.mode.name(),
                &choice.class,
            ),
            mode: choice.mode,
            class: choice.class.clone(),
            title,
            team: choice.team.clone(),
            cell: choice.cell.as_ref().map(|race| {
                (
                    race.cell.clone(),
                    race.difficulty,
                    oag_records::campaign_title(title, oag_assets::Platform::Psp),
                )
            }),
            rewards: None,
            counted: Counted::default(),
            filed: false,
            unattended: false,
        }
    }
}

impl Field {
    /// This race leaves no record.
    pub fn leave_no_record(&mut self) {
        self.filing.unattended = true;
    }
}

/// The records as the card holds them.
#[derive(Default)]
pub struct Records {
    store: Store,
    /// Why the card's files are left alone, where they are.
    locked: bool,
}

impl Records {
    /// The records on `card`, with the lines to log. A card whose file cannot be used gives
    /// no records and is not written this run.
    pub fn open(card: &mut impl Card) -> (Self, Vec<String>) {
        match copies::open(card) {
            Ok((store, notes)) => (
                Self {
                    store,
                    locked: false,
                },
                notes,
            ),
            Err(why) => (
                Self {
                    store: Store::default(),
                    locked: true,
                },
                vec![format!("no records are kept: {why}")],
            ),
        }
    }

    /// [`Records::open`], or the records of `held`, the text handed to the writing thread
    /// which the card may not hold yet.
    pub fn open_or(held: Option<String>, card: &mut impl Card) -> (Self, Vec<String>) {
        match held.and_then(|text| oag_records::parse(&text).ok()) {
            Some((store, _)) => (
                Self {
                    store,
                    locked: false,
                },
                Vec::new(),
            ),
            None => Self::open(card),
        }
    }

    /// Whether the card gave no records, so nothing is written this run.
    #[must_use]
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// Gives `field`'s HUD the player's own best to chase, as the desktop does at a load.
    pub fn chase(&self, field: &mut Field) {
        let row = self.store.get(&field.filing.key);
        let target = RecordTarget::new(
            field.filing.mode,
            &field.filing.class,
            field.stats.as_ref(),
            row.and_then(|row| row.best_total_ticks),
            row.and_then(|row| row.best_lap_ticks),
        );
        field.record = target.map(|mut target| {
            target.total_counts_up = field.hud.art.total_counts_up;
            target
        });
    }

    /// What the card holds, for the campaign's screens.
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Lets `change` write on the records and returns the text to write to the card, `None`
    /// with nothing to write.
    pub fn edit(&mut self, change: impl FnOnce(&mut Store)) -> Option<String> {
        change(&mut self.store);
        if self.locked {
            return None;
        }
        self.store.to_text().ok()
    }

    /// Whether [`Records::file`] has yet to file `field`'s race.
    #[must_use]
    pub fn owes(&self, field: &Field) -> bool {
        !field.filing.filed && !field.filing.unattended
    }

    /// Files `field`'s race, once: called at its finish and where the player leaves it. The
    /// text to write to the card, `None` with nothing to write.
    pub fn file(&mut self, field: &mut Field) -> Option<String> {
        if field.filing.filed || field.filing.unattended {
            return None;
        }
        field.filing.filed = true;
        let key = field.filing.key.clone();
        let tournament_rank = field
            .standings()
            .and_then(|standings| standings.final_rank(field.race.core.player_slot()));
        let run = cell_run(&field.filing.cell, field.filing.title, tournament_rank);
        field.race.core.file_record(
            &mut self.store,
            key,
            &mut field.filing.counted,
            run.as_ref(),
        );
        if field.race.core.sim.finished() {
            let core = &field.race.core;
            let banked = loyalty::bank_endrace(
                &mut self.store,
                field.filing.title,
                &field.filing.team,
                core,
            );
            field.filing.rewards = run.as_ref().map(|run| {
                let observed = core.cell_observation(run);
                let medal = observed.campaign_medal.map(unlock::to_campaign_medal);
                Rewards {
                    medal,
                    tier: None,
                    campaign: true,
                    loyalty: banked.map(|(award, total)| {
                        let inputs = loyalty::inputs(core, loyalty::laps_flown(core, &observed));
                        Loyalty {
                            team_name: field.filing.team.clone(),
                            award,
                            total,
                            reveal: Reveal::new(loyalty::loyalty_reasons(inputs), medal.is_some()),
                        }
                    }),
                }
            });
        }
        if self.locked {
            return None;
        }
        self.store.to_text().ok()
    }
}
