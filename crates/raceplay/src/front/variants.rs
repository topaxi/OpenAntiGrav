//! The RACE page's VARIANT row: which of a title's hull variants a team has open. The desktop
//! and the ports ask the same question here.

use oag_records::Store;

use crate::campaign::unlock::{gates_variants, loyalty_unlocked};
use crate::catalogue::Team;

/// Whether `records` has opened the hull `stem` of the team `declared`, by its `<Unlock>`
/// rows. Every hull is open on a title that gates none.
#[must_use]
pub fn open_hull(title: &oag_title::Title, declared: &Team, stem: &str, records: &Store) -> bool {
    !gates_variants(title)
        || declared
            .hull_unlocks
            .iter()
            .filter(|(own, _)| own.eq_ignore_ascii_case(stem))
            .all(|(_, rows)| loyalty_unlocked(rows, records, title))
}
