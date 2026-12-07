//! Whether the pad's L1 is a flip or EMP button this tick, or the left airbrake.

use crate::app::stage::Stage;

/// Whether L1 reads as the race's flip or EMP button and not an airbrake.
///
/// Only for a race somebody is flying (`live_race`) whose rules put a flip or an EMP on L1
/// (`armed`, `oag_raceplay::RaceSim::l1_is_flip`): photo mode and the replay viewer page on L1,
/// and a finished race has no flip.
pub(super) fn l1_reads_as_flip(l1: L1Context) -> bool {
    !l1.photo_open && !l1.viewer_open && l1.live_race && l1.armed
}

/// What decides [`l1_reads_as_flip`].
#[derive(Clone, Copy, Debug)]
pub(super) struct L1Context {
    pub photo_open: bool,
    pub viewer_open: bool,
    pub live_race: bool,
    pub armed: bool,
}

impl super::Session {
    /// [`l1_reads_as_flip`] for the stage on screen.
    pub(super) fn l1_is_flip(&self) -> bool {
        let (live_race, armed) = match self.stack.top() {
            Stage::Race(stage) => (
                !stage.race.core.sim.finished(),
                stage.race.core.sim.l1_is_flip(),
            ),
            _ => (false, false),
        };
        l1_reads_as_flip(L1Context {
            photo_open: self.photo.is_some(),
            viewer_open: self.viewer.is_some(),
            live_race,
            armed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{L1Context, l1_reads_as_flip};

    #[test]
    fn l1_is_the_flip_in_a_live_race_that_arms_one() {
        assert!(l1_reads_as_flip(L1Context {
            photo_open: false,
            viewer_open: false,
            live_race: true,
            armed: true
        }));
    }

    #[test]
    fn l1_stays_an_airbrake_where_the_race_arms_no_flip() {
        assert!(!l1_reads_as_flip(L1Context {
            photo_open: false,
            viewer_open: false,
            live_race: true,
            armed: false
        }));
    }

    #[test]
    fn l1_pages_in_photo_mode_the_replay_viewer_a_finished_race_and_the_menus() {
        assert!(
            !l1_reads_as_flip(L1Context {
                photo_open: true,
                viewer_open: false,
                live_race: true,
                armed: true
            }),
            "photo mode"
        );
        assert!(
            !l1_reads_as_flip(L1Context {
                photo_open: false,
                viewer_open: true,
                live_race: true,
                armed: true
            }),
            "replay viewer"
        );
        assert!(
            !l1_reads_as_flip(L1Context {
                photo_open: false,
                viewer_open: false,
                live_race: false,
                armed: true
            }),
            "no live race"
        );
    }
}
