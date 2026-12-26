//! The medal message and the standing medal line, driven off
//! [`crate::medal_watch`] - see there for what is chosen and what is not.

use oag_tables::race_campaign::Mode;

use super::RaceStage;

impl RaceStage {
    /// One tick of the medal watch for a campaign Zone or Speed Lap race.
    /// Called straight after `Race::tick`, so a lap or a zone that lands on
    /// this tick is announced on it. Time Trial earns its medal at the finish
    /// and stays silent here; its live pace caption already tells the player
    /// where they stand.
    pub(crate) fn tick_messages(&mut self) {
        let Some(cell) = self.run.campaign_cell.as_ref() else {
            return;
        };
        let detonator =
            cell.mode == Mode::Other(oag_raceplay::campaign::DETONATOR_CELL_MODE.to_string());
        if !detonator && !matches!(cell.mode, Mode::Zone | Mode::SpeedLap) {
            return;
        }
        let difficulty = self
            .run
            .campaign_difficulty
            .unwrap_or(oag_tables::race_campaign::Difficulty::Medium);
        crate::medal_watch::tick(
            cell,
            difficulty,
            self.title.campaign.counting_modes,
            &mut self.earned_medal,
            &mut self.race,
        );
    }
}

#[cfg(test)]
mod tests {
    /// The windowed session and the headless capture are the two places a race
    /// ticks, and a GPU scene keeps either from running under a unit test, so
    /// this is the one guard that dropping the call from either fails a test:
    /// each source must still reach `crate::medal_watch::tick`, the function
    /// the disc-backed `medal_message_ground_truth` drives through a real lap.
    #[test]
    fn both_tick_loops_still_call_the_medal_watch() {
        let session = include_str!("../session/frame.rs");
        assert!(
            session.contains("stage.tick_messages()"),
            "the windowed loop must call RaceStage::tick_messages after Race::tick"
        );
        let watcher = include_str!("medal_message.rs");
        assert!(
            watcher.contains("crate::medal_watch::tick("),
            "RaceStage::tick_messages must run the shared medal watch"
        );
        let capture = include_str!("../../race_capture/tick.rs");
        assert!(
            capture.contains("crate::medal_watch::tick("),
            "the headless capture's tick must run the shared medal watch"
        );
    }

    /// The HUD's pace reads the cell's flat targets, so the campaign launch must
    /// hand the race the cell at its rung; a windowed session is out of a unit
    /// test's reach, hence the source.
    #[test]
    fn the_campaign_launch_hands_the_race_the_cell_at_its_rung() {
        let launch = include_str!("../session/campaign.rs");
        assert!(launch.contains("oag_raceplay::campaign::cell::raced_cell("));
        let raced = include_str!("../../../../raceplay/src/campaign/cell.rs");
        assert!(raced.contains("cell.at_difficulty(rung)"));
    }

    /// Detonator's medal models: a cell's targets reach the race through the shared watch, from
    /// both tick loops, and both draw sites (the window and the headless capture) draw the model.
    /// Source-level for the same reason as above; the disc-backed
    /// `detonator_hud_ground_truth` holds the readout and the decode.
    #[test]
    fn the_detonator_medal_is_still_fed_and_drawn_in_both_places() {
        let watch = include_str!("../../medal_watch.rs");
        assert!(
            watch.contains("race.set_medal_targets("),
            "medal_watch::tick must hand a Detonator cell's targets to the race"
        );
        let watcher = include_str!("medal_message.rs");
        assert!(
            watcher.contains("DETONATOR_CELL_MODE"),
            "RaceStage::tick_messages must run the watch for a Detonator cell"
        );
        let stage = include_str!("../race_stage.rs");
        assert!(
            stage.contains("medals.draw("),
            "RaceStage::draw_window_hud must draw the medal"
        );
        let capture = include_str!("../../race_capture/overlays.rs");
        assert!(
            capture.contains("race.hud_models_shown()"),
            "the headless capture must draw the medal"
        );
    }

    /// The race stage can not be built under a unit test (it owns a GPU scene), so this fails
    /// when `campaign_tier` stops taking its value from the shared law, which
    /// `oag_raceplay::campaign::value`'s tests hold.
    #[test]
    fn the_campaign_tier_takes_its_value_from_the_shared_law() {
        let stage = include_str!("../race_stage.rs");
        assert!(
            stage.contains("oag_raceplay::campaign::value::cell_value("),
            "campaign_tier must take a cell's value from oag_raceplay"
        );
        assert!(
            stage.contains("oag_raceplay::campaign::filing::cell_tier("),
            "a disc cell is judged the way a port judges it"
        );
        assert!(
            stage.contains("tournament_rank: self.tournament_final_rank"),
            "a Tournament cell is judged on the standings"
        );
    }
}
