//! The player's records on a console: which row of the file a race is, what its HUD chases
//! from there, and the text to write once it ends. Reading and writing the card is the port's,
//! through [`oag_records::copies`].

use oag_hud::RecordTarget;
use oag_records::copies::{self, Card};
use oag_records::{Counted, Key, Store};

use crate::field::{Choice, Field};

/// One race's part in the records file.
pub(crate) struct Filing {
    key: Key,
    mode: oag_race::Mode,
    class: String,
    title: &'static oag_title::Title,
    team: String,
    counted: Counted,
    filed: bool,
    /// A run nobody drives: a test's autopilot, script or handed-over weapon.
    unattended: bool,
}

impl Filing {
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

    /// The records as they stand, for the RECORDS page.
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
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

    /// Files `field`'s race, once: called at its finish and where the player leaves it. The
    /// text to write to the card, `None` with nothing to write.
    pub fn file(&mut self, field: &mut Field) -> Option<String> {
        if field.filing.filed || field.filing.unattended {
            return None;
        }
        field.filing.filed = true;
        let key = field.filing.key.clone();
        field
            .race
            .core
            .file_record(&mut self.store, key, &mut field.filing.counted, None);
        if field.race.core.sim.finished() {
            oag_raceplay::campaign::loyalty::bank_endrace(
                &mut self.store,
                field.filing.title,
                &field.filing.team,
                &field.race.core,
            );
        }
        if self.locked {
            return None;
        }
        self.store.to_text().ok()
    }
}
