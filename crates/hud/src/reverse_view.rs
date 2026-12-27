//! The look-back HUD: what the HUD draws while its view is looking back.
//!
//! Every title takes its ordinary HUD off. Pulse and Pure clear the HUD's visible bit; HD,
//! Omega and 2048 hide the `ForwardHUD` group, which wraps every ordinary widget, and show
//! `ReverseHUD` (`HUD_reverse_view.xml`) instead: for every craft **behind** the viewer on the
//! circuit, a box over it (`ReverseShipPos<i>`), its distance as `"<n> M"`
//! (`ReverseShipPosDistance<i>`) and, while it holds a weapon, an icon beside it
//! (`ReverseShipPosWeapon<i>`), all faded by distance. A layout without those widgets (Pulse,
//! Pure) draws nothing.
//!
//! The law is Omega's `Hud_ShowLookBackLayer` (`0x01276d20`, read in full; HD's
//! `Hud_SetLookBackLayer` `0x0008fb18` swaps the same two groups):
//! `docs/ghidra/functions/psp-pulse-usa/look-back.md`, "Other titles".

use crate::draw::{Context, Frame};
use crate::sprite::DecodedImage;
use crate::{Readout, Sprite, VertAlign};
use oag_ui::frontend::Draw;

/// The distance over which a marker fades out, world units: `alpha = 1 - min(d * 0.0013333, 1)`
/// (`0x01276fd4`), so gone at 750.
pub const FADE_DISTANCE: f32 = 750.0;
/// How far left of the box the weapon icon sits, in the HUD grid (`x - 19.2`).
pub const WEAPON_DX: f32 = -19.2;
/// How far below the box's top the weapon icon sits (`y + 16.0`).
pub const WEAPON_DY: f32 = 16.0;

/// One craft behind the viewer, projected into the view's sight grid.
#[derive(Debug, Clone, PartialEq)]
pub struct RearMarker {
    /// Which of the eight widget rows draws it: the craft's grid slot.
    pub slot: usize,
    /// Where the craft lands, in the view's sight grid, `y` down.
    pub screen: [f32; 2],
    /// Its distance from the camera, world units.
    pub distance: f32,
    /// Whether it holds a weapon, which shows the icon. Never which one.
    pub armed: bool,
}

/// Whether the craft `other` along the lap is behind `viewer`, both in world units along the
/// circuit of `length`: the difference wrapped into half a lap either side, negative behind.
/// A craft or a circuit with no progress is never behind (the original takes a whole lap then).
#[must_use]
pub fn behind(viewer: Option<f32>, other: Option<f32>, length: Option<f32>) -> bool {
    let (Some(viewer), Some(other), Some(length)) = (viewer, other, length) else {
        return false;
    };
    if length <= 0.0 {
        return false;
    }
    let mut gap = other - viewer;
    while gap > length * 0.5 {
        gap -= length;
    }
    while gap < -length * 0.5 {
        gap += length;
    }
    gap < 0.0
}

/// The marker's alpha at `distance`.
#[must_use]
pub fn alpha(distance: f32) -> f32 {
    1.0 - (distance / FADE_DISTANCE).clamp(0.0, 1.0)
}

/// The distance text: the whole number of units, then `" M"`.
#[must_use]
pub fn distance_text(distance: f32) -> String {
    format!("{} M", distance.max(0.0) as u32)
}

fn sprite_named<'a>(cx: &'a Context<'_>, name: &str) -> Option<&'a Sprite> {
    cx.layout.sprites.iter().find(|sprite| sprite.name == name)
}

/// The look-back frame: the markers alone, and nothing of the ordinary HUD.
#[must_use]
pub fn frame(cx: &Context<'_>, readout: &Readout) -> Frame {
    let mut frame = Frame::default();
    for marker in &readout.rear_markers {
        let alpha = alpha(marker.distance);
        if alpha <= 0.0 {
            continue;
        }
        let Some(boxed) = sprite_named(cx, &format!("ReverseShipPos{}", marker.slot)) else {
            bracket_marker(&mut frame, cx, marker, alpha);
            continue;
        };
        let [x, y] = marker.screen;
        let (width, height) = (boxed.rect[2], boxed.rect[3]);
        let top = y - height;
        let placed = Sprite {
            rect: [x, top, width, height],
            color: [
                boxed.color[0],
                boxed.color[1],
                boxed.color[2],
                boxed.color[3] * alpha,
            ],
            ..boxed.clone()
        };
        frame
            .sprites
            .extend(crate::draw::sprite_draw(&placed, cx.sheet));
        if marker.armed
            && let Some(icon) = sprite_named(cx, &format!("ReverseShipPosWeapon{}", marker.slot))
        {
            let placed = Sprite {
                rect: [x + WEAPON_DX, top + WEAPON_DY, icon.rect[2], icon.rect[3]],
                color: [
                    icon.color[0],
                    icon.color[1],
                    icon.color[2],
                    icon.color[3] * alpha,
                ],
                ..icon.clone()
            };
            frame
                .sprites
                .extend(crate::draw::sprite_draw(&placed, cx.sheet));
        }
        let name = format!("ReverseShipPosDistance{}", marker.slot);
        let Some(label) = cx.layout.labels.iter().find(|label| label.name == name) else {
            continue;
        };
        // At the box's right edge and top, in the label's own alignment (`0x01277160`).
        let sitting = crate::Label {
            x: x + width,
            y: top,
            vertalign: VertAlign::Bottom,
            ..label.clone()
        };
        let line_height = match label.font {
            crate::Font::Small => cx.small_line_height,
            crate::Font::Default => cx.default_line_height,
            crate::Font::Skin => cx.skin_line_height,
            crate::Font::Hud => cx.hud_line_height,
        };
        let color = [
            label.color[0],
            label.color[1],
            label.color[2],
            label.color[3] * alpha,
        ];
        let mut border = crate::draw::outline_colour(cx, label.border.unwrap_or(cx.default_border));
        border[3] *= alpha;
        let draw = Draw::Text {
            x: sitting.x,
            y: crate::text_rules::top_edge(cx.art, &sitting, line_height),
            scale: label.scale,
            color: crate::draw::lit_colour(cx, color),
            border: Some(border),
            align: label.align,
            text: distance_text(marker.distance),
            wrap_width: None,
        };
        let shadow = crate::draw::text_shadow(cx, &draw);
        let list = match label.font {
            crate::Font::Small => &mut frame.small_text,
            crate::Font::Default => &mut frame.default_text,
            crate::Font::Skin => &mut frame.skin_text,
            crate::Font::Hud => &mut frame.hud_text,
        };
        list.extend(shadow);
        list.push(draw);
    }
    frame
}

/// Half the side of the bracket box, the icon's side and the gap beside the box, in the
/// PSP's 480x272 grid.
const BOX_HALF: f32 = 11.0;
const ICON_SIDE: f32 = 16.0;
const GAP: f32 = 3.0;
/// The bracket marker's white, a little see-through.
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 0.75];
/// Pulse's empty pickup slot, the hexagon under every `<Type>Icon`.
const EMPTY_SLOT: &str = "PickupBackground";

/// The marker on a title with no `ReverseHUD`: its own lock-on brackets as the box, the
/// distance over it, and its own empty pickup slot under it while the craft holds a weapon.
/// **Ours**: these titles' originals draw none.
fn bracket_marker(frame: &mut Frame, cx: &Context<'_>, marker: &RearMarker, alpha: f32) {
    let oag_title::hud::Sights::Brackets { brackets, .. } = cx.art.sights else {
        return;
    };
    let color = [WHITE[0], WHITE[1], WHITE[2], WHITE[3] * alpha];
    let [x, y] = marker.screen;
    let corners = [
        [x - BOX_HALF, y - BOX_HALF],
        [x + BOX_HALF, y - BOX_HALF],
        [x - BOX_HALF, y + BOX_HALF],
        [x + BOX_HALF, y + BOX_HALF],
    ];
    // The box's blend class, which Pulse's hexagon takes too: the same white over the same road.
    let mut blend = None;
    for (i, name) in brackets.iter().enumerate() {
        let Some(placed) = model_art(cx, name) else {
            continue;
        };
        let [w, h] = placed.quad_extent.unwrap_or([8.0, 8.0]);
        frame.sprites.push(Draw::BlendedSprite {
            rect: [corners[i][0] - w * 0.5, corners[i][1] - h * 0.5, w, h],
            uv: uv_of(placed),
            color,
            rotation: oag_race::sight::BRACKET_ROTATIONS[i],
            blend: placed.blend,
        });
        blend = placed.blend;
    }
    if marker.armed {
        // Under the box: beside it, a rival's marker can stand on either side.
        let slot = [
            x - ICON_SIDE * 0.5,
            y + BOX_HALF + GAP,
            ICON_SIDE,
            ICON_SIDE,
        ];
        armed_icon(frame, cx, slot, color, blend);
    }
    let Some(label) = cx.tag_label else {
        return;
    };
    let sitting = crate::Label {
        x,
        y: y - BOX_HALF - GAP,
        vertalign: VertAlign::Bottom,
        ..label.clone()
    };
    let line_height = match label.font {
        crate::Font::Small => cx.small_line_height,
        crate::Font::Default => cx.default_line_height,
        crate::Font::Skin => cx.skin_line_height,
        crate::Font::Hud => cx.hud_line_height,
    };
    let mut border = crate::draw::outline_colour(cx, label.border.unwrap_or(cx.default_border));
    border[3] *= alpha;
    let draw = Draw::Text {
        x: sitting.x,
        y: crate::text_rules::top_edge(cx.art, &sitting, line_height),
        scale: label.scale * 0.8,
        color: crate::draw::lit_colour(cx, color),
        border: Some(border),
        align: label.align,
        text: distance_text(marker.distance),
        wrap_width: None,
    };
    let shadow = crate::draw::text_shadow(cx, &draw);
    let list = match label.font {
        crate::Font::Small => &mut frame.small_text,
        crate::Font::Default => &mut frame.default_text,
        crate::Font::Skin => &mut frame.skin_text,
        crate::Font::Hud => &mut frame.hud_text,
    };
    list.extend(shadow);
    list.push(draw);
}

fn model_art(cx: &Context<'_>, name: &str) -> Option<crate::sprite::Placed> {
    cx.layout
        .models
        .iter()
        .find(|model| model.name == name)
        .and_then(|model| cx.sheet.get(&model.src))
}

fn uv_of(placed: crate::sprite::Placed) -> [f32; 4] {
    [
        placed.x as f32,
        placed.y as f32,
        placed.width as f32,
        placed.height as f32,
    ]
}

/// Where the sheet holds `src`'s shape in white.
fn mask_src(src: &str) -> String {
    format!("{src}#white")
}

/// `rgba`'s alpha as a white shape, its most opaque texel full. A dark translucent slot
/// picture (Pure's) cannot be tinted white.
#[must_use]
pub fn white_mask(src: &str, width: u32, height: u32, rgba: &[u8]) -> DecodedImage {
    let texels = rgba.as_chunks::<4>().0;
    let peak = u32::from(texels.iter().map(|p| p[3]).max().unwrap_or(0).max(1));
    let rgba = texels
        .iter()
        .flat_map(|p| {
            let alpha = u32::from(p[3]) * 255 / peak;
            [255, 255, 255, u8::try_from(alpha).unwrap_or(u8::MAX)]
        })
        .collect();
    DecodedImage {
        src: mask_src(src),
        width,
        height,
        rgba,
        quad_extent: None,
        quad_centre: None,
        blend: None,
    }
}

/// The title's own empty pickup slot fitted into `slot`: the grid model behind Pure's icons,
/// or Pulse's [`EMPTY_SLOT`] sprite. It says that a craft is armed and not with what.
fn armed_icon(
    frame: &mut Frame,
    cx: &Context<'_>,
    slot: [f32; 4],
    color: [f32; 4],
    blend: Option<oag_vex::vex::BlendClass>,
) {
    let (uv, rect, blend) = if let Some(name) = cx.art.pickup_icon_backdrop_model {
        let Some(placed) = cx
            .layout
            .models
            .iter()
            .find(|model| model.name == name)
            .and_then(|model| cx.sheet.get(&mask_src(&model.src)))
        else {
            return;
        };
        // As wide as the slot, at the picture's own shape, and source-over.
        let [x, y, side, _] = slot;
        let height = side * placed.height as f32 / placed.width.max(1) as f32;
        (
            uv_of(placed),
            [x, y + (side - height) * 0.5, side, height],
            None,
        )
    } else {
        let Some(sprite) = sprite_named(cx, EMPTY_SLOT) else {
            return;
        };
        let Some(placed) = cx.sheet.get(&sprite.src) else {
            return;
        };
        (placed.sheet_rect(sprite.uv), slot, blend)
    };
    frame.sprites.push(Draw::BlendedSprite {
        rect,
        uv,
        color,
        rotation: 0.0,
        blend,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_craft_just_behind_is_behind_and_one_ahead_is_not() {
        assert!(behind(Some(100.0), Some(90.0), Some(1000.0)));
        assert!(!behind(Some(100.0), Some(110.0), Some(1000.0)));
    }

    #[test]
    fn the_gap_wraps_at_half_a_lap() {
        // 950 along a 1000 lap is 150 behind a viewer at 100, the other way round.
        assert!(behind(Some(100.0), Some(950.0), Some(1000.0)));
        assert!(!behind(Some(900.0), Some(50.0), Some(1000.0)));
    }

    #[test]
    fn no_progress_is_never_behind() {
        assert!(!behind(None, Some(1.0), Some(1000.0)));
        assert!(!behind(Some(1.0), Some(0.0), None));
    }

    #[test]
    fn the_fade_is_gone_at_seven_hundred_and_fifty() {
        assert_eq!(alpha(0.0), 1.0);
        assert!((alpha(375.0) - 0.5).abs() < 1e-6);
        assert_eq!(alpha(750.0), 0.0);
        assert_eq!(alpha(2000.0), 0.0);
    }

    #[test]
    fn the_text_is_whole_units_and_m() {
        assert_eq!(distance_text(42.9), "42 M");
        assert_eq!(distance_text(1234.0), "1234 M");
    }
}
