//! The campaign map's ship button: the count of craft opened and not looked at, beside the home
//! button, and the callout that points at it while none of them has been looked at.
//!
//! Evidence page: `docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`, "The
//! campaign map's ship button" (`TouchHomeButton_Item.cpp`, draw `0x810fa8e0`, update
//! `0x810fb68c`). It is part of the home button: one tap region, one destination (`Home`).
//!
//! **Chosen, not measured:** the original steps the callout's bob and the button's fade per
//! frame; this front end takes the Vita's 60 a second.

use super::callout::Plate;
use super::campaign_map::header_glyph;
use super::*;

/// The button's glyph and the count's circle, which no screen names.
const GLYPH: &str = r"Data\FE\NewImages\Icon_Team_Canvas.gtf";
const CIRCLE: &str = r"Data\FE\NewImages\Popup_New_Canvas.gtf";
/// The home square's right edge plus the 4 between the two (`x + 48`), and its size.
const BUTTON: [f32; 4] = [64.0, 16.0, 44.0, 44.0];
/// The circle (`button + (22, 28)`, 32 square) and the count centred at `+(16, 6)` in it.
const CIRCLE_RECT: [f32; 4] = [86.0, 44.0, 32.0, 32.0];
const COUNT_AT: [f32; 2] = [102.0, 50.0];
const COUNT_SCALE: f32 = 0.7;
/// The callout's apex: the button's centre, `y + 44` and a bob of up to [`BOB`] on top.
const TIP: [f32; 2] = [88.0, 60.0];
const BOB: f32 = 10.0;
/// The bob's angle steps 3 degrees a frame and snaps back to 0 past 90.
const BOB_STEPS: u64 = 31;
const FRAMES_A_SECOND: f64 = 60.0;
/// The button fades in at 3 alpha a second.
const FADE_RATE: f64 = 3.0;
const CALLOUT_LABEL: &str = "FE_UNLOCKED_SHIP";

/// The textures the map header draws that no widget names.
#[must_use]
pub fn map_ship_textures() -> Vec<&'static str> {
    vec![GLYPH, CIRCLE, super::profile_strip::RANK_ICON]
}

impl Frontend {
    /// The count the map's ship button carries: `None` when there is no button, which is when
    /// nothing is new, and on the downloadable and hosted maps (the original draws none).
    #[must_use]
    pub fn map_ship_count(&self) -> Option<usize> {
        if self.map_host.is_some() || self.campaign.tile.is_some() {
            return None;
        }
        Some(self.team_new_count()).filter(|&count| count > 0)
    }

    /// Whether the "unlocked a new ship" callout is up: more than one craft is open and every
    /// one but the starting craft is still unlooked-at, and no event card is over the map.
    #[must_use]
    pub fn map_ship_callout(&self) -> bool {
        let open = self.team_open_count();
        open > 1 && self.map_ship_count() == Some(open - 1) && self.campaign.card.is_none()
    }

    /// How far right the home button's tap region reaches: the button and a 10-unit margin,
    /// twice as wide while the ship button stands beside it.
    pub(super) fn home_tap_rect(&self) -> [f32; 4] {
        let width = if self.map_ship_count().is_some() {
            92.0
        } else {
            44.0
        };
        [6.0, 6.0, width + 20.0, 64.0]
    }

    pub(super) fn draw_map_ships(&self, scale: (f32, f32), out: &mut Vec<Draw>) {
        let Some(count) = self.map_ship_count() else {
            return;
        };
        let on_screen = |rect: [f32; 4]| {
            [
                rect[0] * scale.0,
                rect[1] * scale.1,
                rect[2] * scale.0,
                rect[3] * scale.1,
            ]
        };
        #[expect(clippy::cast_possible_truncation, reason = "an alpha in 0 to 1")]
        let alpha = (self.on_screen_for * FADE_RATE).clamp(0.0, 1.0) as f32;
        let fade = |colour: [f32; 4]| [colour[0], colour[1], colour[2], colour[3] * alpha];
        let white = self.global_colour("White2048");
        out.push(Draw::Fill {
            rect: on_screen(BUTTON),
            color: fade(white),
        });
        if let Some(glyph) = self.placed(GLYPH) {
            out.push(Self::sprite_at(
                header_glyph(on_screen(BUTTON), glyph, scale),
                glyph,
                fade(self.global_colour("Blue2048")),
            ));
        }
        if let Some(circle) = self.placed(CIRCLE) {
            out.push(Self::sprite_at(
                on_screen(CIRCLE_RECT),
                circle,
                fade(self.global_colour("Orange2048")),
            ));
        }
        out.push(Draw::Text {
            x: COUNT_AT[0] * scale.0,
            y: COUNT_AT[1] * scale.1,
            scale: COUNT_SCALE * self.face_scale("NEOSANS_BOLD") * scale.1,
            color: fade(white),
            border: None,
            align: Align::Centre,
            text: count.to_string(),
            wrap_width: None,
        });
        if !self.map_ship_callout() {
            return;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a frame count of a screen's life"
        )]
        let frame = (self.on_screen_for.max(0.0) * FRAMES_A_SECOND) as u64;
        let angle = (frame % BOB_STEPS) as f32 * 3.0;
        let tip = [
            TIP[0],
            TIP[1] + oag_core::math::sin(angle.to_radians()) * BOB,
        ];
        let text = self.strings.get_or_id(CALLOUT_LABEL).to_string();
        self.draw_callout(tip, Plate::Below, text, scale, out);
    }
}
