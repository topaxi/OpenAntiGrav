//! The medal model an end-of-race page places: which one a race shows and how it turns.
//! Plain poses, so a build without a GPU pass of ours draws the same.

use oag_tables::race_campaign::Medal;

use oag_ui::screen::Mode3dModel;

use super::{Layout, Rewards};

/// Radians a second `EndRaceRewards_Update` (`0x088dd2b8`) turns Pulse's three trophies about
/// their vertical axis (`docs/ui/endrace-screens.md`, "The trophy").
pub const TURN_RATE: f32 = 3.0;

/// The model as one frame draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct TrophyPose {
    /// The page's own `<Mode3D>` placement, turned.
    pub model: oag_ui::screen::Model,
    /// Seconds into the model's own animation.
    pub seconds: f32,
    /// The camera's vertical field of view, radians.
    pub fov_y: f32,
}

/// The medal models a page places, in the file's order. Which medal one is comes off its widget
/// name, the switch `EndRaceRewards_OnEnter` (`0x088dbbd4`) makes on the medal ordinal: `0`
/// shows `g_trophy`, `1` `s_trophy`, `2` `b_trophy`
/// (`docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`, confidence 80).
pub fn placed(page: &Layout) -> impl Iterator<Item = (Medal, &Mode3dModel)> {
    page.screen.models.iter().filter_map(|placed| {
        let medal = match placed.name.as_deref()? {
            "g_trophy" | "gold_trophy" => Medal::Gold,
            "s_trophy" | "silver_trophy" => Medal::Silver,
            "b_trophy" | "bronze_trophy" => Medal::Bronze,
            _ => return None,
        };
        Some((medal, placed))
    })
}

/// The trophy a race shows, as an index into the medals the disc places: the one whose
/// medal a campaign cell awarded, `None` on a race with no cell or no medal, as
/// `EndRaceRewards_OnEnter`'s own two branches have it
/// (`docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`). Over the medals alone so it
/// tests without a decoded mesh.
#[must_use]
pub fn index(rewards: Option<&Rewards>, medals: impl IntoIterator<Item = Medal>) -> Option<usize> {
    let rewards = rewards.filter(|rewards| rewards.campaign)?;
    let medal = rewards.medal?;
    medals.into_iter().position(|candidate| candidate == medal)
}

/// Where the trophy placed at `model` stands on Pulse's `EndRace Rewards`, `ticks` after the
/// page opened. Its model carries no animation, so only the turn moves it.
#[must_use]
pub fn pose(model: &oag_ui::screen::Model, ticks: u32) -> TrophyPose {
    let mut model = model.clone();
    #[expect(clippy::cast_precision_loss, reason = "an end screen's age in ticks")]
    let turned = ticks as f32 / 60.0 * TURN_RATE;
    model.rotation[1] += turned % std::f32::consts::TAU;
    TrophyPose {
        model,
        seconds: 0.0,
        fov_y: FOV_Y,
    }
}

/// The `<Mode3D>` camera's vertical field of view on Pulse, radians
/// (`docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`).
const FOV_Y: f32 = 1.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// A campaign medal picks its own trophy; no cell, or no medal, picks
    /// none - `EndRaceRewards_OnEnter`'s two branches.
    #[test]
    fn a_campaign_medal_picks_its_own_trophy_and_nothing_else_picks_one() {
        let rewards = |medal, campaign| Rewards {
            tier: None,
            medal,
            campaign,
            loyalty: None,
        };
        let loaded = [Medal::Gold, Medal::Silver, Medal::Bronze];
        let pick = |r: &Rewards| index(Some(r), loaded);
        assert_eq!(pick(&rewards(Some(Medal::Bronze), true)), Some(2));
        assert_eq!(pick(&rewards(Some(Medal::Gold), true)), Some(0));
        assert_eq!(pick(&rewards(Some(Medal::Gold), false)), None);
        assert_eq!(pick(&rewards(None, true)), None);
        assert_eq!(index(None, loaded), None);
        let silver = rewards(Some(Medal::Silver), true);
        assert_eq!(index(Some(&silver), [Medal::Gold]), None);
    }

    #[test]
    fn a_trophy_turns_three_radians_a_second_from_where_the_file_places_it() {
        let placed = oag_ui::screen::Model {
            src: String::new(),
            position: [0.0, 0.0, -75.0],
            rotation: [0.1, 0.25],
            depth: [20.0, 100.0],
            origin: [145.0, 60.0],
        };
        assert_eq!(pose(&placed, 0).model, placed);
        let turn = |ticks| pose(&placed, ticks).model.rotation;
        assert!((turn(60)[1] - 3.25).abs() < 1e-4, "{:?}", turn(60));
        assert_eq!(turn(60)[0], 0.1, "about the vertical axis alone");
        // 2.094 s a turn: past it, the angle starts over.
        assert!(turn(126)[1] < 0.3 && turn(125)[1] > 6.2);
    }
}
