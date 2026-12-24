//! `Profile`'s statistics panel (`<ProfileTouchMain x="68" y="94">`): the player's name, rank,
//! XP to the next rank, total XP, and the craft the profile flies.
//!
//! Draw `0x810c8286`; the law, the offsets and what is left out are on
//! `docs/ghidra/functions/vita-2048-eu-v104/profile-panel.md`. The panel is drawn settled: the
//! original grows its boxes and fades its text in over the first half second.

use super::team::{NATIVE_TEAMS, SHIP_TYPE_LABELS};
use super::team_info;
use super::*;

/// `<ProfileTouchMain>`'s authored position, which every offset below is from.
const ANCHOR: [f32; 2] = [68.0, 94.0];
/// The avatar square, left empty: the PSN picture has no source here.
const AVATAR: [f32; 4] = [0.0, 0.0, 130.0, 130.0];
const NAME_BOX: [f32; 4] = [134.0, 0.0, 222.0, 46.0];
const RANK_BOX: [f32; 4] = [134.0, 50.0, 222.0, 80.0];
/// The XP bar over the foot of the rank box: a `White2048` track, filled `Orange2048`.
const BAR: [f32; 4] = [134.0, 104.0, 222.0, 26.0];
const NEXT_BOX: [f32; 4] = [0.0, 134.0, 356.0, 62.0];
const TOTAL_BOX: [f32; 4] = [0.0, 200.0, 356.0, 130.0];
/// Text anchors, the top of each line.
const NAME_AT: [f32; 2] = [150.0, 10.0];
const RANK_AT: [f32; 2] = [150.0, 60.0];
const NEXT_AT: [f32; 2] = [178.0, 152.0];
const TOTAL_LABEL_AT: [f32; 2] = [178.0, 230.0];
const TOTAL_AT: [f32; 2] = [178.0, 258.0];
/// The craft card: the team emblem at `(396, -22)` from the anchor, the class one 40 left of
/// it (`0x81061808`), and the name plate.
const TEAM_ICON_AT: [f32; 2] = [396.0, -22.0];
const CLASS_ICON_DX: f32 = -40.0;
const ICON: f32 = 64.0;
const PLATE: [f32; 4] = [460.0, -12.0, 362.0, 44.0];
const PLATE_TEXT_AT: [f32; 2] = [480.0, -9.0];
/// The `default` face's scale in the rank and craft lines.
const DEFAULT_SMALL: f32 = 0.82;

impl Frontend {
    /// The name the `Profile` panel prints; empty prints the disc's `ONL_CRJ_PLAYER`, as the
    /// original does with no account signed in.
    pub fn set_player_name(&mut self, name: &str) {
        self.touch.player_name = name.to_string();
    }

    /// The panel, over `Profile`'s own header. Draws nothing until the profile's rank is given:
    /// a title with no rank table shows no numbers.
    pub(super) fn draw_profile_panel(&self, out: &mut Vec<Draw>) {
        let Some(profile) = self.touch.profile_rank else {
            return;
        };
        let at = |[x, y]: [f32; 2]| [ANCHOR[0] + x, ANCHOR[1] + y];
        let rect = |[x, y, w, h]: [f32; 4]| [ANCHOR[0] + x, ANCHOR[1] + y, w, h];
        let veil = self.global_colour("Transparent2048");
        let white = self.global_colour("White2048");
        let blue = self.global_colour("Blue2048");
        let orange = self.global_colour("Orange2048");

        for panel in [AVATAR, NAME_BOX, RANK_BOX, NEXT_BOX] {
            out.push(Draw::Fill {
                rect: rect(panel),
                color: veil,
            });
        }
        out.push(Draw::Fill {
            rect: rect(TOTAL_BOX),
            color: orange,
        });
        out.push(Draw::Fill {
            rect: rect(BAR),
            color: white,
        });
        let filled = BAR[2] * profile.towards_next.clamp(0.0, 1.0);
        out.push(Draw::Fill {
            rect: rect([BAR[0], BAR[1], filled, BAR[3]]),
            color: orange,
        });

        let name = if self.touch.player_name.is_empty() {
            self.strings.get_or_id("ONL_CRJ_PLAYER").to_string()
        } else {
            self.touch.player_name.clone()
        };
        out.push(self.bold_line(at(NAME_AT), 1.0, blue, Align::Left, name));
        let rank = format!("{} {}", self.strings.get_or_id("CO_RANK"), profile.rank);
        out.push(Self::default_line(
            at(RANK_AT),
            DEFAULT_SMALL,
            blue,
            Align::Left,
            rank,
        ));
        let next = format!(
            "{} = +{} {}",
            self.strings.get_or_id("CO_NEXT_RANK"),
            profile.xp_to_next,
            self.strings.get_or_id("FE_XP")
        );
        out.push(self.bold_line(at(NEXT_AT), 1.0, blue, Align::Centre, next));
        let label = self.strings.get_or_id("CO_TOTAL_XP").to_string();
        out.push(self.bold_line(at(TOTAL_LABEL_AT), 1.0, white, Align::Centre, label));
        out.push(Self::default_line(
            at(TOTAL_AT),
            1.0,
            white,
            Align::Centre,
            profile.xp.to_string(),
        ));

        self.draw_profile_craft(out);
    }

    /// The craft the profile flies: its two emblems and its name.
    fn draw_profile_craft(&self, out: &mut Vec<Draw>) {
        let at = |[x, y]: [f32; 2]| [ANCHOR[0] + x, ANCHOR[1] + y];
        let (team, craft) = self.team_chosen();
        let [icon_x, icon_y] = at(TEAM_ICON_AT);
        for (name, dx) in team_info::emblems(team, craft)
            .into_iter()
            .zip([0.0, CLASS_ICON_DX])
        {
            if let Some(placed) = self.placed(name) {
                out.push(Self::sprite_at(
                    [icon_x + dx, icon_y, ICON, ICON],
                    placed,
                    [1.0; 4],
                ));
            }
        }
        let [x, y] = at([PLATE[0], PLATE[1]]);
        out.push(Draw::Fill {
            rect: [x, y, PLATE[2], PLATE[3]],
            color: self.global_colour("Transparent2048"),
        });
        // The original sets the craft word in a lighter face after the team's measured width;
        // this front end has no glyph advances, so both are one line.
        let craft_name = format!(
            "{} {}",
            self.strings.get_or_id(NATIVE_TEAMS[team]),
            self.strings.get_or_id(SHIP_TYPE_LABELS[craft])
        );
        out.push(Self::default_line(
            at(PLATE_TEXT_AT),
            DEFAULT_SMALL,
            self.global_colour("Blue2048"),
            Align::Left,
            craft_name,
        ));
    }

    fn default_line(
        [x, y]: [f32; 2],
        scale: f32,
        color: [f32; 4],
        align: Align,
        text: String,
    ) -> Draw {
        Draw::Text {
            x,
            y,
            scale,
            color,
            border: None,
            align,
            text,
            wrap_width: None,
        }
    }

    /// A line in the disc's `NEOSANS_BOLD`, or the default atlas at that face's size where
    /// the face did not load.
    fn bold_line(
        &self,
        [x, y]: [f32; 2],
        scale: f32,
        color: [f32; 4],
        align: Align,
        text: String,
    ) -> Draw {
        match self.label_face {
            Some(role) => Draw::FacedText {
                role,
                x,
                y,
                scale,
                color,
                border: None,
                align,
                text,
                wrap_width: None,
            },
            None => Self::default_line(
                [x, y],
                scale * self.face_scale("NEOSANS_BOLD"),
                color,
                align,
                text,
            ),
        }
    }
}
