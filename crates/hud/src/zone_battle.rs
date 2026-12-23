//! Zone Battle's HUD: the zone counter, the target board and the BOOST/ABSORB bar.
//!
//! The layout is the disc's own: HD's and Omega's `Duel_HUD.xml` (`Duel_HUD_Damage.xml`,
//! `Duel_HUD_AttackBar.xml`, `Duel_HUD_positions.xml`). Which widget reads which value is
//! `docs/formats/hd-hud.md`, "Zone Battle". The formats are the original's frames
//! (`docs/reverse-engineering/rpcs3-capture.md`, "Zone Battle"): the zone and each row's zone
//! `%.1f`, the target `/30` and `TARGET ( 30 )`, the two spend labels `+%.1f`.
//!
//! **Chosen, not measured:** each row's `ZoneBar` is cropped to its zone over the live target,
//! and `HighlightBar` sits on the player's row at its authored width; their writers are unread and
//! the frames agree. The bar's strip is placed and tinted by [`effects::Effects::strip`]
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-hud-effects.md`, "The update").

pub mod effects;

use super::draw::{Context, crop_geometry, lit_draw, sprite_draw_from};
use super::{Draw, Readout, Sprite};

/// The hex emblem at the middle of the bar, up while there is a spend in it.
pub const TRIGGER_MODEL: &str = "AttackBarTriggerEffect";

/// The white glow over a full bar and its rays.
pub const FULL_MODELS: [&str; 2] = ["AttackBarFullEffect", "AttackBarFullEffectRays"];

/// The effect at the BOOST end after a boost, and its rays.
pub const BOOST_MODELS: [&str; 2] = ["AttackBarBoostEffect", "AttackBarBoostEffectRays"];

/// The effect at the ABSORB end after an absorb, and its rays.
pub const ABSORB_MODELS: [&str; 2] = ["AttackBarAbsorbEffect", "AttackBarAbsorbEffectRays"];

/// Every `<ImageModel>` `Duel_HUD_AttackBar.xml` authors.
pub const MODELS: [&str; 7] = [
    TRIGGER_MODEL,
    FULL_MODELS[0],
    FULL_MODELS[1],
    BOOST_MODELS[0],
    BOOST_MODELS[1],
    ABSORB_MODELS[0],
    ABSORB_MODELS[1],
];

/// One row of the target board, in standings order.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The team id the craft flies, which the string table names.
    pub team: String,
    /// The craft's zone.
    pub zone: f32,
    /// Whether this is the player's own craft.
    pub player: bool,
}

/// What a Zone Battle race's HUD shows this frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ZoneBattle {
    /// The player's zone.
    pub zone: f32,
    /// The live target.
    pub target: u16,
    /// Whether the race has started: before it the counter keeps its authored `0`.
    pub started: bool,
    /// The bar's strip this tick.
    pub strip: effects::Strip,
    /// The BOOST label: the zones a spend now would add.
    pub boost: f32,
    /// The ABSORB label: the energy a spend now would add, in percent.
    pub absorb: f32,
    /// The speed-class name's language id at the player's zone.
    pub class_id: Option<&'static str>,
    /// The board, leader first.
    pub rows: Vec<Row>,
}

impl ZoneBattle {
    /// The id of the class named over the zone.
    ///
    /// A title whose class-name walker reads the zone itself (2048, Omega) takes that ladder:
    /// 2048's [`Self::class_id`] is its circuit-grade ladder (`D_CLASS`), which no string table
    /// names. **Inferred** for Zone Battle: the walker is gated on the `SpeedClass` widget alone
    /// (`docs/ghidra/functions/vita-2048-eu-v104/zone-speed-class-text.md`, "Zone Battle").
    fn class_name_id(&self, classes: Option<&oag_title::ZoneSpeedClasses>) -> Option<&'static str> {
        match classes.filter(|classes| classes.rung_zones.is_some()) {
            Some(classes) => classes.id_for(classes.rung(0, self.zone.max(0.0) as u32)),
            None => self.class_id,
        }
    }

    /// How full a row's bar is: its zone out of the target.
    fn share(&self, row: &Row) -> f32 {
        if self.target == 0 {
            1.0
        } else {
            (row.zone / f32::from(self.target)).clamp(0.0, 1.0)
        }
    }
}

/// The row index a numbered widget names, below eight.
fn row_of(name: &str, prefix: &str) -> Option<usize> {
    let digit = name.strip_prefix(prefix)?;
    (digit.len() == 1)
        .then(|| digit.parse::<usize>().ok())
        .flatten()
        .filter(|&row| row < 8)
}

/// The text of a Zone Battle widget, or `None` when `name` is not one of them or the race is
/// not a Zone Battle. `Some(None)` is a widget that draws nothing this frame.
pub(super) fn text(
    name: &str,
    authored: Option<&str>,
    classes: Option<&oag_title::ZoneSpeedClasses>,
    readout: &Readout,
    strings: &oag_ui::language::StringTable,
) -> Option<Option<String>> {
    let shown = readout.zone_battle.as_ref()?;
    let row = |prefix| row_of(name, prefix).and_then(|row| shown.rows.get(row));
    Some(match name {
        "Score" if shown.started => Some(format!("{:.1}", shown.zone)),
        "Score" => authored.map(str::to_string),
        "ShieldZoneTarget" => Some(format!("/{}", shown.target)),
        "SpeedClass" => shown
            .class_name_id(classes)
            .map(|id| strings.get_or_id(id).to_string()),
        "ZoneTarget" => {
            let caption = strings.get("IG_HUD_TARGET").unwrap_or("TARGET");
            Some(format!("{caption} ( {} )", shown.target))
        }
        "DuelZoneAttackIncrease" => Some(format!("+{:.1}", shown.boost)),
        "DuelShieldAbsorbIncrease" => Some(format!("+{:.1}", shown.absorb)),
        _ if name.starts_with("PosTag") => {
            row("PosTag").map(|row| strings.get_or_id(&row.team).to_uppercase())
        }
        _ if name.starts_with("ZoneString") => {
            row("ZoneString").map(|row| format!("{:.1}", row.zone))
        }
        _ if name.starts_with("PlaceString") => {
            row("PlaceString").and(authored).map(str::to_string)
        }
        _ => return None,
    })
}

/// How far a board row's name moves left of its authored `x`: its right edge short of the row's
/// zone box, where HD's frames show it (the original's runtime moves it; the move is unread).
pub(super) fn dx(cx: &Context<'_>, readout: &Readout, label: &super::Label) -> f32 {
    if readout.zone_battle.is_none() {
        return 0.0;
    }
    row_of(&label.name, "PosTag")
        .and_then(|row| zone_box(cx.layout, &format!("ZoneBarBg{row}")))
        .map_or(0.0, |(rect, gap)| rect[0] - gap - label.x)
}

/// The gap between a row's name and its zone box, on HD's 1920x1080 grid.
const NAME_GAP: f32 = 20.0;

/// The same on 2048's 960x544 grid, where the box is an untextured fill: **chosen, not
/// measured**.
const NAME_GAP_960: f32 = 10.0;

/// The rectangle of a row's zone box and the name's gap to it. HD authors `ZoneBarBg` as a
/// textured `<Image>`, 2048 as a colour alone.
fn zone_box(layout: &super::Layout, name: &str) -> Option<([f32; 4], f32)> {
    let sprite = layout.sprites.iter().find(|s| s.name == name);
    sprite.map(|s| (s.rect, NAME_GAP)).or_else(|| {
        let fill = layout.fill(name)?;
        Some((fill.rect, NAME_GAP_960))
    })
}

/// Each row's box and bar where the layout authors them as colours alone (2048). The
/// original's `Vertices="6"` outline is unread; the rectangle is **chosen, not measured**.
fn row_fills(cx: &Context<'_>, shown: &ZoneBattle) -> Vec<Draw> {
    let mut out = Vec::new();
    for (index, row) in shown.rows.iter().enumerate().take(8) {
        if let Some(back) = cx.layout.fill(&format!("ZoneBarBg{index}")) {
            out.push(Draw::Fill {
                rect: back.rect,
                color: back.color,
            });
        }
        if let Some(bar) = cx.layout.fill(&format!("ZoneBar{index}")) {
            let [x, y, width, height] = bar.rect;
            let width = width * shown.share(row);
            if width > 0.0 {
                out.push(Draw::Fill {
                    rect: [x, y, width, height],
                    color: bar.color,
                });
            }
        }
    }
    out
}

/// The bar's backing, its strip's two bodies and their caps, the target's panel and each row's
/// zone bar, plus the player's highlight.
pub(super) fn sprites(cx: &Context<'_>, readout: &Readout) -> Vec<Draw> {
    let Some(shown) = readout.zone_battle.as_ref() else {
        return Vec::new();
    };
    let layout = cx.layout;
    // A crop drops the widget's `src`, so each sprite travels with it.
    let mut out: Vec<(&str, Sprite)> = Vec::new();
    for name in ["NitroBarLeft", "NitroBarRight", "ZoneTargetBG"] {
        if let Some(sprite) = layout.sprites.iter().find(|s| s.name == name) {
            out.push((&sprite.src, sprite.clone()));
        }
    }
    out.extend(bar_halves(layout, &shown.strip));
    for (index, row) in shown.rows.iter().enumerate().take(8) {
        if let Some(back) = layout
            .sprites
            .iter()
            .find(|s| s.name == format!("ZoneBarBg{index}"))
        {
            out.push((&back.src, back.clone()));
        }
        let share = shown.share(row);
        if share > 0.0
            && let Some(bar) = layout
                .sprites
                .iter()
                .find(|s| s.name == format!("ZoneBar{index}"))
        {
            out.push((&bar.src, crop_geometry(bar, share)));
        }
    }
    if let Some(row) = shown.rows.iter().position(|row| row.player)
        && let Some(label) = layout.label(&format!("PosTag{row}"))
        && let Some(bar) = layout.sprites.iter().find(|s| s.name == "HighlightBar")
    {
        let mut highlight = bar.clone();
        highlight.rect[1] = label.y - highlight.rect[3] / 2.0;
        let right =
            zone_box(layout, &format!("ZoneBarBg{row}")).map_or(label.x, |(rect, _)| rect[0]);
        highlight.rect[0] = right - highlight.rect[2];
        out.insert(0, (&bar.src, highlight));
    }
    let textured = out
        .iter()
        .filter_map(|(src, sprite)| sprite_draw_from(src, sprite, cx.sheet))
        .map(|draw| lit_draw(cx, draw));
    row_fills(cx, shown).into_iter().chain(textured).collect()
}

/// `AttackBarRight` and `AttackBarLeft` (mirrored) meeting at the strip's joint, each closed
/// at its tip by its `End` cap (the pointed cell beside the body in `nitro_hud.gtf`). A body is
/// resized whole; a part-width cap keeps the tip end of its cell, as the original writes it.
fn bar_halves<'a>(layout: &'a super::Layout, strip: &effects::Strip) -> Vec<(&'a str, Sprite)> {
    let find = |name: &str| layout.sprites.iter().find(|s| s.name == name);
    let (Some(right), Some(left)) = (find("AttackBarRight"), find("AttackBarLeft")) else {
        return Vec::new();
    };
    let joint = right.rect[0] + strip.joint;
    let [left_width, right_width] = strip.bodies;
    let [alpha, red, green, blue] = strip.tint.to_be_bytes().map(|b| f32::from(b) / 255.0);
    let placed = |sprite: &Sprite, x: f32, width: f32| {
        let mut out = sprite.clone();
        out.rect[0] = x;
        out.rect[2] = width;
        out.color = [red, green, blue, alpha];
        out
    };
    let mut out: Vec<(&str, Sprite)> = Vec::new();
    if right_width > 0.0 {
        out.push((&right.src, placed(right, joint, right_width)));
    }
    if left_width > 0.0 {
        let body = turned(left.clone(), right.rect[1]);
        out.push((&left.src, placed(&body, joint - left_width, left_width)));
    }
    let tip_of = |cap: &Sprite| {
        let mut end = cap.clone();
        let shown = end.uv[2] * (strip.cap / cap.rect[2]).min(1.0);
        end.uv[0] += end.uv[2] - shown;
        end.uv[2] = shown;
        end
    };
    if strip.cap > 0.0 {
        if let Some(cap) = find("AttackBarRightEnd") {
            let end = placed(&tip_of(cap), joint + right_width, strip.cap);
            out.push((&cap.src, end));
        }
        if let Some(cap) = find("AttackBarLeftEnd") {
            let end = turned(tip_of(cap), right.rect[1]);
            let x = joint - left_width - strip.cap;
            out.push((&cap.src, placed(&end, x, strip.cap)));
        }
    }
    out
}

/// `sprite` at row `y`, with the pi turn it authors (`RotationTheta`) written as flipped
/// texture coordinates.
fn turned(mut sprite: Sprite, y: f32) -> Sprite {
    sprite.rotation = 0.0;
    sprite.rect[1] = y;
    sprite.uv[0] += sprite.uv[2];
    sprite.uv[2] = -sprite.uv[2];
    sprite.uv[1] += sprite.uv[3];
    sprite.uv[3] = -sprite.uv[3];
    sprite
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_numbered_widget_is_one_digit_below_eight() {
        assert_eq!(row_of("PosTag0", "PosTag"), Some(0));
        assert_eq!(row_of("ZoneString7", "ZoneString"), Some(7));
        assert_eq!(row_of("PosTag8", "PosTag"), None);
        assert_eq!(row_of("PosTag10", "PosTag"), None);
    }

    fn readout() -> Readout {
        Readout {
            zone_battle: Some(ZoneBattle {
                zone: 2.46,
                target: 30,
                started: true,
                strip: effects::Strip::default(),
                boost: 2.2,
                absorb: 52.9,
                class_id: Some("Venom"),
                rows: vec![
                    Row {
                        team: "goteki45".to_string(),
                        zone: 12.5,
                        player: false,
                    },
                    Row {
                        team: "feisar".to_string(),
                        zone: 2.46,
                        player: true,
                    },
                ],
            }),
            ..Readout::default()
        }
    }

    /// The captured frame's figures: `2.5 /30`, `TARGET ( 30 )`, `+2.2`, `+52.9`, `12.5`.
    #[test]
    fn the_widgets_print_the_frames_formats() {
        let strings = oag_ui::language::StringTable::default();
        let r = readout();
        let t = |name, authored| text(name, authored, None, &r, &strings).flatten();
        assert_eq!(t("Score", Some("0")).as_deref(), Some("2.5"));
        assert_eq!(t("ShieldZoneTarget", None).as_deref(), Some("/30"));
        assert_eq!(t("ZoneTarget", None).as_deref(), Some("TARGET ( 30 )"));
        assert_eq!(t("DuelZoneAttackIncrease", None).as_deref(), Some("+2.2"));
        assert_eq!(
            t("DuelShieldAbsorbIncrease", None).as_deref(),
            Some("+52.9")
        );
        assert_eq!(t("ZoneString0", None).as_deref(), Some("12.5"));
        assert_eq!(t("PlaceString1", Some("2")).as_deref(), Some("2"));
        assert_eq!(t("PlaceString2", Some("3")), None, "no third craft");
        assert_eq!(t("PosTag2", None), None);
        let mut before = r.clone();
        before.zone_battle.as_mut().unwrap().started = false;
        assert_eq!(
            text("Score", Some("0"), None, &before, &strings)
                .flatten()
                .as_deref(),
            Some("0")
        );
        assert!(text("Score", Some("0"), None, &Readout::default(), &strings).is_none());
    }
}
