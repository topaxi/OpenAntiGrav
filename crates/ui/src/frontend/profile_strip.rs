//! The badge strip at the top right of the campaign map: the profile's craft (class and team
//! emblems), its rank with the XP bar towards the next one, and the avatar square. A tap or a
//! press of the pad's cursor opens `Profile` (`<TouchHomeButton>`'s `ProfileRedirect`).
//!
//! Draw `0x810fa8e0`, update `0x810fb68c`; `docs/formats/2048-frontend.md`, "The map's badge
//! strip". The avatar is the PSN account's picture, which this build has no source for, so its
//! square stays empty, as the original's does on the captured frame.

use oag_gameplay::cue::TouchCue;

use super::wipeout2048::w2048;

use super::team_info;
use super::*;
use crate::pointer::contains;

/// The rank shield.
pub(super) const RANK_ICON: &str = r"Data\FE\NewImages\Icon_Rank.gtf";
/// The tap region: `x + 750`, `y - 10`, `44 + 200` by 64 off the widget's `(16, 16)`.
const TAP: [f32; 4] = [766.0, 6.0, 244.0, 64.0];
/// The class and team emblems, 64 square as `FUN_81061808` draws them, the class one 40 left.
const CLASS: [f32; 4] = [748.0, 6.0, 64.0, 64.0];
const TEAM: [f32; 4] = [788.0, 6.0, 64.0, 64.0];
/// The rank square, the XP bar under its foot and the avatar square.
const RANK: [f32; 4] = [854.0, 16.0, 44.0, 44.0];
const BAR: [f32; 4] = [854.0, 54.0, 44.0, 6.0];
const AVATAR: [f32; 4] = [900.0, 16.0, 44.0, 44.0];
/// The rank number's anchor, `x + 860, y + 8`.
const NUMBER_AT: [f32; 2] = [876.0, 24.0];
const NUMBER_SCALE: f32 = 0.8;
/// The bar's empty part, `0xffae948d` as the draw call packs it (ABGR).
const BAR_EMPTY: [f32; 4] = [141.0 / 255.0, 148.0 / 255.0, 174.0 / 255.0, 1.0];
/// The strip fades in with the widget's `+0x170`, which climbs 3 a second on screen.
const FADE_PER_SECOND: f64 = 3.0;

/// The profile's standing: its rank and how far it is to the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileRank {
    pub rank: u32,
    /// `0.0..=1.0` of the way from this rank's XP threshold to the next's.
    pub towards_next: f32,
    /// The XP total.
    pub xp: u32,
    /// XP still missing for the next rank; `0` at the highest.
    pub xp_to_next: u32,
}

impl Frontend {
    /// The rank the map's badge strip shows. Until it is given, there is no strip.
    pub fn set_profile_rank(&mut self, rank: ProfileRank) {
        self.touch.profile_rank = Some(rank);
    }

    /// The strip's tap region while it is on screen: not on a hosted map, and not without a
    /// `Profile` screen to open.
    pub(super) fn profile_strip_region(&self) -> Option<[f32; 4]> {
        (self.map_host.is_none()
            && self.touch.profile_rank.is_some()
            && self.machine.contains(w2048::PROFILE))
        .then_some(TAP)
    }

    pub(super) fn profile_strip_holds(&self, at: (f32, f32)) -> bool {
        self.profile_strip_region()
            .is_some_and(|region| contains(region, at))
    }

    /// Opens `Profile` from the map, to come back to it.
    pub(super) fn open_profile(&mut self) {
        self.touch_sound(TouchCue::Select);
        self.notes.push(format!(
            "{}: badge strip pressed, firing {}",
            w2048::NEW_FE_SHELL,
            w2048::PROFILE
        ));
        self.touch.history.push(w2048::NEW_FE_SHELL.to_string());
        self.reset_touch_cursor();
        self.on_screen_for = 0.0;
        self.machine.fire(w2048::PROFILE);
    }

    pub(super) fn draw_profile_strip(&self, scale: (f32, f32), out: &mut Vec<Draw>) {
        if self.profile_strip_region().is_none() {
            return;
        }
        let Some(rank) = self.touch.profile_rank else {
            return;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a fade in seconds; f32 holds it"
        )]
        let age = (self.on_screen_for * FADE_PER_SECOND) as f32;
        let fade = |from: f32, rate: f32| ((age - from) * rate).clamp(0.0, 1.0);
        let on_screen =
            |[x, y, w, h]: [f32; 4]| [x * scale.0, y * scale.1, w * scale.0, h * scale.1];
        let tint =
            |colour: [f32; 4], alpha: f32| [colour[0], colour[1], colour[2], colour[3] * alpha];
        let (white, blue) = (
            self.global_colour("White2048"),
            self.global_colour("Blue2048"),
        );
        out.push(Draw::Fill {
            rect: on_screen(AVATAR),
            color: tint(white, fade(0.0, 1.0)),
        });
        // The craft Select Team stands on: the profile's, else its own starting cell. The team
        // emblem is drawn first, the class one over its left edge.
        let (team, craft) = self.team_chosen();
        // A downloadable campaign's map shows the craft it flies.
        let emblems = self
            .campaign
            .emblems
            .unwrap_or_else(|| team_info::emblems(team, craft));
        for (name, at) in emblems.into_iter().zip([TEAM, CLASS]) {
            if let Some(placed) = self.placed(name) {
                out.push(Self::sprite_at(
                    on_screen(at),
                    placed,
                    [1.0, 1.0, 1.0, fade(1.5, 0.67)],
                ));
            }
        }
        out.push(Draw::Fill {
            rect: on_screen(RANK),
            color: tint(blue, fade(0.0, 1.0)),
        });
        if let Some(icon) = self.placed(RANK_ICON) {
            out.push(Self::sprite_at(
                super::campaign_map::header_glyph(on_screen(RANK), icon, scale),
                icon,
                tint(white, fade(1.0, 1.0)),
            ));
        }
        out.push(Draw::Fill {
            rect: on_screen(BAR),
            color: tint(BAR_EMPTY, fade(1.0, 1.0)),
        });
        let filled = BAR[2] * rank.towards_next.clamp(0.0, 1.0);
        out.push(Draw::Fill {
            rect: on_screen([BAR[0], BAR[1], filled, BAR[3]]),
            color: tint(self.global_colour("Orange2048"), fade(1.8, 1.0)),
        });
        let (x, y) = (NUMBER_AT[0] * scale.0, NUMBER_AT[1] * scale.1);
        let color = tint(blue, fade(1.0, 1.0));
        let text = rank.rank.to_string();
        out.push(match self.label_face {
            Some(role) => Draw::FacedText {
                role,
                x,
                y,
                scale: NUMBER_SCALE,
                color,
                border: None,
                align: Align::Centre,
                text,
                wrap_width: None,
            },
            None => Draw::Text {
                x,
                y,
                scale: super::touch::LABEL_SCALE * NUMBER_SCALE,
                color,
                border: None,
                align: Align::Centre,
                text,
                wrap_width: None,
            },
        });
    }
}
