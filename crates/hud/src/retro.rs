//! What the original's per-tick HUD update writes over a retro `HUD Style` layout
//! (`2097_hud`, `wo3_hud`).
//!
//! **Keyed on the layout's own marker, not on a title.** Both skins author an empty
//! `<Item name="2097HUDType">` or `<Item name="wo3HUDType">`, and the executable looks
//! those names up and branches on them (`Hud_LoadDefinition`, `hud+0xac`/`+0xad`), so a
//! title that ships the file gets the rules and one that does not never reaches them.
//! Evidence: `docs/ghidra/functions/ps3-hdfury-eu/hud-readouts.md`, "The retro skins".

use super::draw::sprite_draw;
use super::{Context, Draw, Label, Precision, Readout, Sprite, argb_to_rgba, format_lap_time};
use crate::widget::Font;

/// Which retro skin a layout says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetroHud {
    /// `2097HUDType`.
    Wipeout2097,
    /// `wo3HUDType`.
    Wipeout3,
}

impl RetroHud {
    /// The marker an `<Item>` of this name is.
    pub(crate) fn from_marker(name: &str) -> Option<Self> {
        match name {
            "2097HUDType" => Some(Self::Wipeout2097),
            "wo3HUDType" => Some(Self::Wipeout3),
            _ => None,
        }
    }
}

/// The gap the lap and place chains leave between two captions.
const GAP: f32 = 10.0;
/// The scale the `wo3` branch writes on `Lap` and `Lap Outof`.
const WO3_LAP_SCALE: f32 = 1.2;
/// The scale the `2097` branch writes on them.
const LAP_SCALE_2097: f32 = 1.5;
/// `2097`'s tenths digit: this far right of the clock's own width, from their parent.
const TENTHS_GAP_2097: f32 = 95.0;
/// `2097`'s `PositionOfTxt` sits this far left of `Position Outof`, less its width.
const PLACE_GAP: f32 = 10.0;
/// The percentage at or under which the energy bar goes red.
const CRITICAL_PERCENT: f32 = 20.0;
/// Flash phases per second.
const PHASES_PER_SECOND: f32 = 8.0;
/// `wo3`'s bar: the full width it crops in.
const WO3_BAR_WIDTH: f32 = 356.0;
/// A lap history row not yet set, and its placeholder time.
const LAP_ROW_PENDING_ARGB: u32 = 0x4CFF_FFFF;
const LAP_ROW_SET_ARGB: u32 = 0xFF8A_C0CA;
const PENDING_TIME: &str = "--.--.--";
/// `wo3`'s tenths, half black (`CurrentTimeTenths` `color="0x7f000000"`).
const WO3_TENTHS_ARGB: u32 = 0x7F00_0000;
/// The lap total the original prints in a Speed Lap
/// (`docs/ghidra/functions/ps3-hdfury-eu/hud-readouts.md`, "The retro skins").
pub const SPEED_LAP_TOTAL: u32 = 99;

/// The total the lap chain prints, zero when it prints none.
fn lap_total(readout: &Readout) -> u32 {
    if readout.speed_lap {
        SPEED_LAP_TOTAL
    } else {
        readout.laps
    }
}

/// Where and how large this label is drawn once the runtime has moved it, or `None`
/// for a widget the skin leaves where the layout authors it.
pub(super) fn placed(cx: &Context<'_>, readout: &Readout, label: &Label) -> Option<Label> {
    let kind = cx.layout.retro?;
    match label.name.as_str() {
        "Lap" | "Lap Outof" | "OfTxt" => lap(cx, readout, kind, label),
        "Position" | "PositionOfTxt" if kind == RetroHud::Wipeout2097 => place(cx, readout, label),
        "CurrentTimeTenths" => tenths(cx, readout, kind, label),
        _ => None,
    }
}

/// The width the original's text widget reports for `label` reading `text`.
fn width(cx: &Context<'_>, label: &Label, text: &str, scale: f32) -> f32 {
    match (label.font, cx.skin_atlas) {
        (Font::Skin, Some(atlas)) => oag_ui::font::ink_width(atlas, text, scale, false),
        _ => 0.0,
    }
}

/// The `LapTxt` `Lap` `OfTxt` `Lap Outof` chain. `2097` moves only the total; `wo3`
/// chains all four off each other's widths.
fn lap(cx: &Context<'_>, readout: &Readout, kind: RetroHud, label: &Label) -> Option<Label> {
    if readout.lap == 0 || lap_total(readout) == 0 {
        return None;
    }
    let of = cx.layout.label("OfTxt")?;
    let of_text = cx.strings.get(of.idstring.as_deref()?)?;
    let scale = match kind {
        RetroHud::Wipeout2097 => LAP_SCALE_2097,
        RetroHud::Wipeout3 => WO3_LAP_SCALE,
    };
    let of_x = match kind {
        RetroHud::Wipeout2097 => of.x,
        RetroHud::Wipeout3 => {
            let caption = cx.layout.label("LapTxt")?;
            let caption_text = cx.strings.get(caption.idstring.as_deref()?)?;
            let lap = cx.layout.label("Lap")?;
            let lap_x = caption.x + width(cx, caption, caption_text, caption.scale) + GAP;
            if label.name == "Lap" {
                return Some(Label {
                    x: lap_x,
                    scale,
                    ..label.clone()
                });
            }
            lap_x + width(cx, lap, &readout.lap.to_string(), scale) + GAP
        }
    };
    let x = match label.name.as_str() {
        "OfTxt" => of_x,
        "Lap Outof" => of_x + width(cx, of, of_text, of.scale) + GAP,
        _ => label.x,
    };
    let scale = if label.name == "OfTxt" {
        label.scale
    } else {
        scale
    };
    Some(Label {
        x,
        scale,
        ..label.clone()
    })
}

/// `2097`'s place counter: `OF` backs off from `Position Outof` by its own width.
fn place(cx: &Context<'_>, readout: &Readout, label: &Label) -> Option<Label> {
    if readout.place == 0 || readout.ships == 0 {
        return None;
    }
    let outof = cx.layout.label("Position Outof")?;
    let of = cx.layout.label("PositionOfTxt")?;
    let of_text = cx.strings.get(of.idstring.as_deref()?)?;
    let of_x = outof.x - PLACE_GAP - width(cx, of, of_text, of.scale);
    let x = if label.name == "PositionOfTxt" {
        of_x
    } else {
        of_x - PLACE_GAP
    };
    Some(Label { x, ..label.clone() })
}

/// The tenths widget: `2097` follows the clock's width, `wo3` keeps the authored spot.
fn tenths(cx: &Context<'_>, readout: &Readout, kind: RetroHud, label: &Label) -> Option<Label> {
    match kind {
        RetroHud::Wipeout3 => Some(Label {
            color: argb_to_rgba(WO3_TENTHS_ARGB),
            ..label.clone()
        }),
        RetroHud::Wipeout2097 => {
            let clock = cx.layout.label("CurrentTime")?;
            let text = time_parts(kind, readout.lap_ticks.get()).0;
            Some(Label {
                x: label.x - cx.layout.tenths_local_x
                    + width(cx, clock, &text, clock.scale)
                    + TENTHS_GAP_2097,
                ..label.clone()
            })
        }
    }
}

/// The clock and its fraction as the retro skins split them: `M:SS.` and one tenth
/// digit on `2097`, `M:SS` and two hundredths digits on `wo3`. Past ten minutes the
/// original pins `9:59`.
fn time_parts(kind: RetroHud, ticks: u64) -> (String, String) {
    let centiseconds = ticks.saturating_mul(100) / 60;
    let minutes = centiseconds / 6000;
    let (minutes, seconds, hundredths) = if minutes > 9 {
        (9, 59, 99)
    } else {
        (minutes, centiseconds / 100 % 60, centiseconds % 100)
    };
    match kind {
        RetroHud::Wipeout2097 => (
            format!("{minutes}:{seconds:02}."),
            format!("{}", hundredths / 10),
        ),
        RetroHud::Wipeout3 => (
            format!("{minutes}:{seconds:02}"),
            format!("{hundredths:02}"),
        ),
    }
}

/// What a retro skin writes into `name` instead of the generic rule's text. `Some` of an
/// empty string is a widget it leaves blank.
pub(super) fn text(cx: &Context<'_>, readout: &Readout, label: &Label) -> Option<String> {
    let kind = cx.layout.retro?;
    match label.name.as_str() {
        name if row_of(name, "Time").is_some() => {
            let lap = lap_in_row(cx, readout, row_of(name, "Time")?)?;
            Some(lap.map_or_else(String::new, |lap| {
                split(readout, lap).map_or_else(
                    || PENDING_TIME.to_string(),
                    |ticks| format_lap_time(u64::from(ticks), Precision::Hundredths),
                )
            }))
        }
        // The retro rows carry no lap number.
        name if row_of(name, "Text").is_some() => {
            lap_in_row(cx, readout, row_of(name, "Text")?).map(|_| String::new())
        }
        // The place counter's `0` padding is a literal on a nameless widget.
        "" => label.string.clone(),
        // The skins author the unit as a label of their own, or not at all.
        "SpeedBarText" => Some(format!("{:.0}", readout.speed_kmh.get().max(0.0))),
        "Lap Outof" if readout.speed_lap && readout.lap > 0 => Some(SPEED_LAP_TOTAL.to_string()),
        "CurrentTime" => Some(time_parts(kind, readout.lap_ticks.get()).0),
        "CurrentTimeTenths" => Some(time_parts(kind, readout.lap_ticks.get()).1),
        // `wo3` prints the percentage; `2097` never writes the widget.
        "ShieldBarText" => Some(match kind {
            RetroHud::Wipeout3 => super::runtime::shield_digits(readout),
            RetroHud::Wipeout2097 => String::new(),
        }),
        _ => None,
    }
}

/// Whether a retro layout's widget is drawn though the title's allow-list, read off
/// the default skin, does not name it: `wo3`'s panel under the clock's fraction, and
/// `2097`'s nameless shade behind the energy bar.
pub(super) fn shows(cx: &Context<'_>, sprite: &Sprite) -> bool {
    match cx.layout.retro {
        Some(RetroHud::Wipeout3) => sprite.name == "ProximityBlock",
        Some(RetroHud::Wipeout2097) => sprite.name.is_empty(),
        None => false,
    }
}

/// `wo3`'s lap history, shown from the grid on: the 0-based row and the 0-based lap it
/// holds. `3` laps use the bottom two rows of the four, `4` and `5` the first `laps - 1`
/// (`Hud_BindWidgets`, `0x0009bb30`, calling `0x00090608`); any other total leaves the
/// rows to the generic rule.
fn lap_rows(cx: &Context<'_>, readout: &Readout) -> Option<impl Iterator<Item = (usize, usize)>> {
    let (first, count) = match (cx.layout.retro?, readout.laps) {
        (RetroHud::Wipeout3, 3) => (2, 2),
        (RetroHud::Wipeout3, laps @ 4..=5) => (0, laps as usize - 1),
        _ => return None,
    };
    Some((0..count).map(move |lap| (first + lap, lap)))
}

/// The lap whose history row `number` (1-based) is, when the rows are the retro ones.
fn lap_in_row(cx: &Context<'_>, readout: &Readout, number: usize) -> Option<Option<usize>> {
    let row = number.checked_sub(1)?;
    lap_rows(cx, readout).map(|mut rows| rows.find(|(at, _)| *at == row).map(|(_, lap)| lap))
}

/// The row images of the retro lap history, tinted as set or as still to come, or `None`
/// where the generic rule draws them.
pub(super) fn lap_row_sprites(cx: &Context<'_>, readout: &Readout) -> Option<Vec<Draw>> {
    let draws = lap_rows(cx, readout)?
        .filter_map(|(row, lap)| {
            let sprite = cx
                .layout
                .sprite(super::lap_splits::LAP_SPLIT_IMAGES.get(row)?)?;
            let color = if split(readout, lap).is_some() {
                LAP_ROW_SET_ARGB
            } else {
                LAP_ROW_PENDING_ARGB
            };
            sprite_draw(
                &Sprite {
                    color: argb_to_rgba(color),
                    ..sprite.clone()
                },
                cx.sheet,
            )
        })
        .collect();
    Some(draws)
}

fn split(readout: &Readout, lap: usize) -> Option<u32> {
    readout.lap_splits.get(lap).copied().flatten()
}

/// `n` of a `Lap{n}Time` or `Lap{n}Text` widget.
fn row_of(name: &str, suffix: &str) -> Option<usize> {
    name.strip_prefix("Lap")?.strip_suffix(suffix)?.parse().ok()
}

/// The energy bar's state this frame: white, or red while critical or just hit, or green
/// while absorbing, the two colours only on a flash's "on" phase.
fn energy_rgb(readout: &Readout) -> u32 {
    let percent = readout.shield_fraction() * 100.0;
    let flashing =
        readout.shield_absorbing || readout.shield_flashing_whole || percent <= CRITICAL_PERCENT;
    let on = (readout.shield_blink_phase_whole.get() * PHASES_PER_SECOND).floor() as i64 % 2 == 0;
    if !(flashing && on) {
        0x00FF_FFFF
    } else if readout.shield_absorbing {
        0x0000_FF00
    } else {
        0x00FF_0000
    }
}

/// The colour the runtime writes over this label, or `None` to keep the layout's.
pub(super) fn colour(cx: &Context<'_>, readout: &Readout, name: &str) -> Option<[f32; 4]> {
    cx.layout.retro?;
    if let Some(number) = row_of(name, "Time") {
        let lap = lap_in_row(cx, readout, number)??;
        return Some(argb_to_rgba(if split(readout, lap).is_some() {
            0xFFFF_FFFF
        } else {
            LAP_ROW_PENDING_ARGB
        }));
    }
    (name == "ShieldBarText" && has_energy_bar(cx))
        .then(|| argb_to_rgba(0xFF00_0000 | energy_rgb(readout)))
}

fn has_energy_bar(cx: &Context<'_>) -> bool {
    cx.layout.sprite(super::draw::RETRO_ENERGY_BAR).is_some()
}

/// `sprite` as the runtime draws it, or `None` for a sprite it leaves alone.
///
/// With `nrgBarWo3` bound the shield hexagon (`DamageBarBg`, `DamageBar`) is hidden and
/// the bar is tinted over its own texture's colours: `0xBF` alpha on `2097`, `0x4C` on
/// `wo3`. The `wo3` bar also crops from its **left** texture edge, keeping the right end
/// of the artwork, never under a tenth of its width.
pub(super) fn tinted(cx: &Context<'_>, readout: &Readout, sprite: &Sprite) -> Option<Sprite> {
    let kind = cx.layout.retro?;
    if !has_energy_bar(cx) {
        return None;
    }
    let color = match sprite.name.as_str() {
        "DamageBar" | "DamageBarBg" => [0.0; 4],
        super::draw::RETRO_ENERGY_BAR => {
            let alpha = match kind {
                RetroHud::Wipeout2097 => 0xBF00_0000,
                RetroHud::Wipeout3 => 0x4C00_0000,
            };
            argb_to_rgba(alpha | energy_rgb(readout))
        }
        _ => return None,
    };
    Some(Sprite {
        color,
        ..sprite.clone()
    })
}

/// The `wo3` energy bar cropped as the original crops it, or `None` for any other bar.
pub(super) fn cropped(cx: &Context<'_>, sprite: &Sprite, fraction: f32) -> Option<Sprite> {
    if cx.layout.retro != Some(RetroHud::Wipeout3) || sprite.name != super::draw::RETRO_ENERGY_BAR {
        return None;
    }
    let width = (fraction * 0.9 + 0.1) * WO3_BAR_WIDTH;
    let mut out = sprite.clone();
    out.rect[2] = width;
    out.uv[0] += WO3_BAR_WIDTH - width + 1.0;
    out.uv[2] = width;
    Some(out)
}
