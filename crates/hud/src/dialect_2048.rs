//! Wipeout 2048's own naming quirks: the widgets it names differently from
//! the shared Pulse/HD dialect [`super::draw`] otherwise assumes, and the
//! `EnergyBg`/`EnergyBar`/`EnergyBarDelay` trio decompiled off this title's
//! own `Hud_UpdateEnergyBar` (`0x811957a2`, `/2048/eboot-vita-2048-eu-v104.elf`),
//! a different address on a different binary from Pulse's own function of
//! the same name.
//!
//! Split out of [`super::draw`] under the 1,000-line rule in
//! `scripts/check-file-size.py`, the same seam [`super::shield_bar`] and
//! [`super::lap_splits`] already used.

use super::draw::Context;
use super::widget::Label;
use super::{Layout, Readout, Sprite, argb_to_rgba};

/// One widget for the whole `1/3`, where Pulse/HD split lap and lap count
/// into `Lap`/`LapOf`/`Lap Outof`. `Arcade_HUD.xml` authors `Laps` alone,
/// with no `Lap`/`Lap Outof` companions anywhere in the composed layout
/// (`vita_2048_hud_dump` against `data/extracted/vita/PCSF00007`), and
/// `11-load-8.png` (`docs/formats/2048-hud.md`) reads `1/3` as one string
/// under the `LAP` caption. A race with no lap total writes the lap alone
/// (`docs/formats/2048-hud.md`, "LAP with no lap total"). `Laps` names nothing
/// on Pulse/HD, so this needs no title flag to stay out of their way.
pub(super) fn laps_text(readout: &Readout) -> Option<String> {
    (readout.lap > 0).then(|| match readout.laps {
        0 => readout.lap.to_string(),
        laps => format!("{}/{laps}", readout.lap),
    })
}

/// `Position`'s text, combined (`8/8`) when `combined` is set - 2048's own
/// shape, one widget and no `PositionOf`/`Position Outof` companions
/// (`vita_2048_hud_dump`, same evidence as [`laps_text`]) - and the bare
/// place digit otherwise, Pulse/HD's own split reading. `11-load-8.png`
/// reads `8/8` under the `POS` caption.
pub(super) fn position_text(readout: &Readout, combined: bool) -> Option<String> {
    (readout.place > 0).then(|| match combined {
        true if readout.ships > 0 => format!("{}/{}", readout.place, readout.ships),
        _ => readout.place.to_string(),
    })
}

/// Which vertical-crop fraction a widget's height tracks -
/// [`super::draw::bar_fraction`]'s counterpart for the one dialect that
/// fills bottom-up. `EnergyBar` is the immediate fill, cropped straight to
/// [`Readout::shield_fraction`]; `EnergyBarDelay` is the lagging trail
/// behind it, cropped to [`Readout::energy_bar_delay_fraction`] instead -
/// both confirmed by the same decompile this module's own doc comment
/// names: `Hud_UpdateEnergyBar` applies the identical rect-plus-uv crop
/// twice, once per widget, differing only in which fraction feeds it. See
/// [`super::draw::crop_vertically`] for the crop itself and
/// `crate::race::telemetry::Race::advance_energy_bar_delay` for how the
/// lagging fraction is kept.
pub(super) fn vertical_bar_fraction(name: &str, readout: &Readout) -> Option<f32> {
    match name {
        "EnergyBar" => Some(readout.shield_fraction()),
        "EnergyBarDelay" => Some(readout.energy_bar_delay_fraction),
        _ => None,
    }
}

/// What `EnergyBar` is drawn in: opaque white, where the layout authors green at half alpha.
///
/// Read off the original's frames (`docs/formats/2048-hud.md`, "The shield fill is white"): the
/// Zone Altima pair's 31 % fill is white to the pixel and no widget above it is lit; the write
/// that does it is not located (`Hud_UpdateEnergyBar` has none), so only the colour is known.
pub(super) const ENERGY_BAR_RUNTIME_COLOUR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// [`ENERGY_BAR_RUNTIME_COLOUR`] for `EnergyBar` itself.
pub(super) fn energy_bar_colour(name: &str) -> Option<[f32; 4]> {
    (name == "EnergyBar").then_some(ENERGY_BAR_RUNTIME_COLOUR)
}

/// Opaque, unblended light grey - `Hud_UpdateEnergyBar`'s own
/// `0xffa7a5a7`, the colour it writes onto `EnergyBg` every tick the pool is
/// not critical.
const NORMAL_ARGB: u32 = 0xffa7_a5a7;

/// Opaque red - the same function's `0xffff0000`, written instead at or
/// under the critical threshold or during the shared post-hit flash.
const CRITICAL_ARGB: u32 = 0xffff_0000;

/// `EnergyBg`'s runtime tint, or `None` for any other widget.
///
/// **Read straight off the decompile, not recalled from a frame.**
/// `Hud_UpdateEnergyBar` calls `FUN_8109cfae(energyBg, 0xffff0000, 0)` when
/// the shield percentage is at or under `20.0` - literally
/// [`oag_physics::damage::CRITICAL_PERCENT`] - **or** a second timer
/// (`hud+0x260`) is still running from the tick the truncated integer
/// percentage last dropped, and `FUN_8109cfae(energyBg, 0xffa7a5a7, 0)`
/// otherwise. That second timer is structurally
/// [`Readout::shield_flashing`]'s own ~1 s arm-on-drop shape (count up by
/// `dt`, reset past `1.0`), already computed every tick for every title, so
/// this reuses it rather than re-deriving a parallel one from a truncated
/// comparison the size of the difference does not justify. Confidence 85 on
/// the whole function (`docs/ghidra/functions/vita-2048-eu-v104/pickup-icon-uv-table.md`);
/// the fixed-point colour draw call, the two literal ARGB words and the
/// `20.0` threshold are read directly off `eboot.elf` (`0x811957a2`), not
/// inferred.
///
/// **Left out**: a third, separate 8 Hz blink this same branch drives on an
/// unidentified widget (`hud+8`, not `EnergyBg` or `EnergyBar`) - the target
/// of that write was not chased past the offset, so it is not reproduced
/// here rather than guessed at. See `docs/formats/2048-hud.md`.
pub(super) fn energy_bg_tint(sprite: &Sprite, readout: &Readout) -> Option<Sprite> {
    if sprite.name != "EnergyBg" {
        return None;
    }
    let critical = readout.shield_fraction() * 100.0 <= oag_physics::damage::CRITICAL_PERCENT;
    let argb = if critical || readout.shield_flashing {
        CRITICAL_ARGB
    } else {
        NORMAL_ARGB
    };
    Some(Sprite {
        color: argb_to_rgba(argb),
        ..sprite.clone()
    })
}

/// The name of 2048's one pickup-icon widget, rewritten per weapon rather
/// than selected by name. See [`oag_title::HudArt::pickup_icon_uv`].
pub(super) const PICKUP_ICON_2048: &str = "PickupIcon";

/// The backdrop the held pickup's icon sits inside, on 2048's dialect.
///
/// Not `PICKUP_BACKGROUND`: `HUD_pickups.xml`'s `PickupBackground` authors
/// no `<Values>` at all on this title (see `oag_2048::hud::ART`'s own doc
/// comment), and the visible arc round the icon is a different, separately
/// named widget instead.
pub(super) const PICKUP_BG_FRAME_2048: &str = "PickupBgFrame";

/// [`super::draw::pickup_sprites`]'s branch for 2048's dialect: one
/// `PickupIcon` widget, UV rewritten per weapon from `art.pickup_icon_uv`,
/// drawn centred on [`PICKUP_SLOT_NUDGE_X`] right of `PickupBgFrame`'s centre.
///
/// **While [`Readout::pickup_announcing`] the icon is the grant announcement**: `PickupIcon` at
/// its own authored top-centre rect with no frame (`Hud_UpdatePickupIcon` keeps `PickupBgFrame`
/// at zero size until the announcement ends), the caption being [`pickup_caption_id`].
///
/// **Then it flies** ([`Readout::pickup_fly`], `docs/ghidra/functions/vita-2048-eu-v104/
/// pickup-icon-uv-table.md`, "The grant announcement"): the centre moves along the straight line
/// from the authored rect's to the slot's, and `PickupBgFrame` draws at `progress` of its width,
/// `progress` being the icon's `y` over the slot's `y` (the original divides the absolute
/// coordinate, not the distance flown). The frame stays pinned at its left edge: it is authored
/// `Centred="false"`; the original writes only its width, and nothing was measured on which edge
/// holds (**chosen, not measured**).
///
/// **The slot is decompiled.** `Hud_BindWidgets` (`0x81192cd0`) stores the destination at
/// `hud+0x20c`/`+0x210` as the frame's centre, `2.0` right of it in x, and the icon is centred on
/// `PickupParent`'s origin, so it settles at `(frame centre + (2, 0)) - size / 2`. That agrees
/// with the frame the old measurement came from (icon pixels `x: 102-186`, `y: 405-488`).
pub(super) fn pickup_sprites_uv_rewrite(
    layout: &Layout,
    weapon: Option<oag_tables::weapons::Weapon>,
    backdrop: bool,
    uv_table: [Option<[u16; 4]>; 14],
    announcing: bool,
    fly: Option<f32>,
) -> Vec<Sprite> {
    let uv_of = |weapon: Option<oag_tables::weapons::Weapon>| {
        weapon.and_then(|weapon| uv_table.get(weapon.index()).copied().flatten())
    };
    if announcing {
        return match (uv_of(weapon), layout.sprite(PICKUP_ICON_2048)) {
            (Some(uv), Some(icon)) => {
                let mut icon = icon.clone();
                icon.uv = uv.map(f32::from);
                vec![icon]
            }
            _ => Vec::new(),
        };
    }
    let frame = layout.sprite(PICKUP_BG_FRAME_2048).filter(|_| backdrop);

    let mut sprites = Vec::new();
    let mut flown = None;
    if let (Some(uv), Some(icon)) = (uv_of(weapon), layout.sprite(PICKUP_ICON_2048)) {
        let mut icon = icon.clone();
        icon.uv = uv.map(f32::from);
        if let Some(frame) = frame {
            let from = centre_of(&icon);
            let flight = pickup_flight(from, slot_centre(frame), fly.unwrap_or(f32::INFINITY));
            icon.rect[0] = flight.centre[0] - icon.rect[2] * 0.5;
            icon.rect[1] = flight.centre[1] - icon.rect[3] * 0.5;
            flown = Some(flight.progress);
        }
        sprites.push(icon);
    }
    // The backdrop draws whenever a weapon is held, whether or not this title
    // has an icon for it - the same "backdrop alone, rather than nothing or a
    // panic" rule `pickup_sprites`' Pulse/HD branch already keeps for a name
    // the layout does not author. It goes first: the icon sits on it.
    if let Some(frame) = frame {
        let mut frame = frame.clone();
        frame.rect[2] *= flown.unwrap_or(1.0);
        sprites.insert(0, frame);
    }
    sprites
}

/// `PickupBgFrame`'s runtime colour while a weapon is held: `FUN_8109cfae(frame, 0xffa7a5a7)`
/// every frame of `Hud_UpdatePickupIcon`'s held branch (`pickup-backdrop.md`).
const PICKUP_FRAME_TINT: [f32; 4] = [167.0 / 255.0, 165.0 / 255.0, 167.0 / 255.0, 1.0];

/// What the frame blinks to after the icon arrives.
const PICKUP_FRAME_BLINK: [f32; 4] = [1.0; 4];

/// The blink: 8 Hz for the first second after the icon reaches the slot, white on the odd eighths
/// (`(t + dt) * 8` truncated, `t` the time since arrival).
const PICKUP_BLINK_SECONDS: f32 = 1.0;
const PICKUP_BLINK_HZ: f32 = 8.0;

/// The grant's look beyond its position, on the sprites [`pickup_sprites_uv_rewrite`] returned
/// (`docs/ghidra/functions/vita-2048-eu-v104/pickup-icon-uv-table.md`, "The grant announcement"):
/// the icon is its authored `width` x `height` scaled by [`Readout::pickup_pop`] about its centre
/// (2048's table `w x h` equals them; Omega's UV rect is twice its quad), and the frame wears
/// [`PICKUP_FRAME_TINT`], blinking [`PICKUP_FRAME_BLINK`] after arrival. The arrival time is read
/// off [`Readout::pickup_fly`] (the fly runs at 1800 px a second), so the blink phase is
/// quantised to the frame the icon lands on, at most one tick off the original's counter.
pub(super) fn grant_look(sprites: &mut [Sprite], layout: &Layout, readout: &Readout) {
    for sprite in sprites.iter_mut() {
        match sprite.name.as_str() {
            PICKUP_ICON_2048 => {
                if let Some([wide, high]) = readout.pickup_pop {
                    let centre = [
                        sprite.rect[0] + sprite.rect[2] * 0.5,
                        sprite.rect[1] + sprite.rect[3] * 0.5,
                    ];
                    let authored = layout
                        .sprite(PICKUP_ICON_2048)
                        .map_or([0.0; 4], |icon| icon.rect);
                    sprite.rect[2] = authored[2] * wide;
                    sprite.rect[3] = authored[3] * high;
                    sprite.rect[0] = centre[0] - sprite.rect[2] * 0.5;
                    sprite.rect[1] = centre[1] - sprite.rect[3] * 0.5;
                }
            }
            PICKUP_BG_FRAME_2048 if !readout.pickup_announcing => {
                sprite.color = PICKUP_FRAME_TINT;
                let (Some(icon), Some(frame), Some(flown)) = (
                    layout.sprite(PICKUP_ICON_2048),
                    layout.sprite(PICKUP_BG_FRAME_2048),
                    readout.pickup_fly,
                ) else {
                    continue;
                };
                let distance =
                    frame.rect[1] + frame.rect[3] * 0.5 - (icon.rect[1] + icon.rect[3] * 0.5);
                let since = (flown - distance) / PICKUP_FLY_SPEED;
                if distance > 0.0
                    && (0.0..PICKUP_BLINK_SECONDS).contains(&since)
                    && (since * PICKUP_BLINK_HZ) as u32 % 2 == 1
                {
                    sprite.color = PICKUP_FRAME_BLINK;
                }
            }
            _ => {}
        }
    }
}

/// The layout's widget for a weapon pad that refused the craft.
const DENY_PICKUP: &str = "DenyPickup";

/// `DenyPickup` while [`Readout::pad_refused`] runs: white, dimmed to alpha `0x64` on the odd
/// eighths of the time left, over the rect of the refused pad's class (`0x811963c6` and the tail
/// of `Hud_UpdatePickupIcon`).
pub(super) fn refused_pad(
    layout: &Layout,
    art: &oag_title::HudArt,
    readout: &Readout,
) -> Option<Sprite> {
    let refused = readout.pad_refused?;
    let uv = art.pad_refused_uv?[usize::from(!refused.offensive)];
    let mut sprite = layout.sprite(DENY_PICKUP)?.clone();
    sprite.uv = uv.map(f32::from);
    let dim = (refused.left * PICKUP_BLINK_HZ) as u32 % 2 == 1;
    sprite.color = [1.0, 1.0, 1.0, if dim { 100.0 / 255.0 } else { 1.0 }];
    Some(sprite)
}

/// The weapon whose icon is still collapsing after release, on a title whose art carries the
/// uv-rewrite table: [`Readout::pickup_releasing`] while nothing is held. The icon stays at the
/// slot (the flight is over) and [`grant_look`] scales its height by [`Readout::pickup_pop`].
pub(super) fn releasing_icon(
    art: &oag_title::HudArt,
    readout: &Readout,
) -> Option<oag_tables::weapons::Weapon> {
    art.pickup_icon_uv?;
    readout
        .pickup
        .is_none()
        .then_some(readout.pickup_releasing)?
}

/// `Hud_UpdatePickupIcon`'s fly speed, pixels a second.
const PICKUP_FLY_SPEED: f32 = 1800.0;

/// How far right of `PickupBgFrame`'s centre the held icon settles: the `2.0` `Hud_BindWidgets`
/// (`0x81192cd0`) adds to the slot's x.
const PICKUP_SLOT_NUDGE_X: f32 = 2.0;

/// The shift that takes `PickupParent`'s children from their authored top-centre rect to the
/// pickup slot, and the slot's frame: the same two points the grant's fly runs between
/// ([`pickup_sprites_uv_rewrite`]).
pub(super) fn pickup_slot_shift(layout: &Layout) -> Option<([f32; 2], &Sprite)> {
    let icon = layout.sprite(PICKUP_ICON_2048)?;
    let frame = layout.sprite(PICKUP_BG_FRAME_2048)?;
    let from = centre_of(icon);
    let to = slot_centre(frame);
    Some(([to[0] - from[0], to[1] - from[1]], frame))
}

fn centre_of(sprite: &Sprite) -> [f32; 2] {
    [
        sprite.rect[0] + sprite.rect[2] * 0.5,
        sprite.rect[1] + sprite.rect[3] * 0.5,
    ]
}

/// The text widget under the pickup icon: the Cannon's rounds or the Autopilot's seconds.
const SUB_WEAPON: &str = "SubWeapon";

/// `SubWeapon` where `PickupParent`, its container, is this frame, on the uv-rewrite dialect;
/// `None` leaves it at its authored top-centre rect.
///
/// `Hud_UpdatePickupIcon` moves the parent, not the icon alone, so the line rides it: at the
/// authored rect during the grant announcement, along the fly, then at the slot, where a gifted
/// craft's parent sits from the bind on (`docs/ghidra/functions/psp-pulse-usa/sub-weapon.md`,
/// "2048's line rides `PickupParent`").
pub(super) fn placed_sub_weapon(
    cx: &Context<'_>,
    readout: &Readout,
    label: &Label,
) -> Option<Label> {
    cx.art.pickup_icon_uv?;
    if label.name != SUB_WEAPON {
        return None;
    }
    let shift = if super::gift_cannon::bar(cx.layout, readout).is_some() {
        pickup_slot_shift(cx.layout)?.0
    } else if readout.pickup_announcing {
        return None;
    } else {
        let from = centre_of(cx.layout.sprite(PICKUP_ICON_2048)?);
        let to = slot_centre(cx.layout.sprite(PICKUP_BG_FRAME_2048)?);
        let centre = pickup_flight(from, to, readout.pickup_fly.unwrap_or(f32::INFINITY)).centre;
        [centre[0] - from[0], centre[1] - from[1]]
    };
    Some(Label {
        x: label.x + shift[0],
        y: label.y + shift[1],
        ..label.clone()
    })
}

/// Where the held icon settles on `frame`.
fn slot_centre(frame: &Sprite) -> [f32; 2] {
    [
        frame.rect[0] + frame.rect[2] * 0.5 + PICKUP_SLOT_NUDGE_X,
        frame.rect[1] + frame.rect[3] * 0.5,
    ]
}

/// Where the grant's fly has put the icon's centre, and how far along the frame's width is.
struct PickupFlight {
    centre: [f32; 2],
    progress: f32,
}

/// `Hud_UpdatePickupIcon`'s fly from `from` to `to` (icon centres, layout pixels) after the icon
/// has flown `travelled` pixels along y.
///
/// y advances at the flight's speed and x along the straight line to the slot, the original's
/// `x -= dy * (x0 - x1) / (y1 - y0)` clamped at the slot (it assumes the slot is left of the
/// start, as 2048's is). `progress` is `y / y1`: **the absolute coordinate over the slot's, so
/// the frame is already about 13% wide when the fly starts** at `y0 = 60`, `y1 = 447.5`. A slot
/// not below the start is arrival.
fn pickup_flight(from: [f32; 2], to: [f32; 2], travelled: f32) -> PickupFlight {
    let distance = to[1] - from[1];
    if distance <= 0.0 || travelled >= distance {
        return PickupFlight {
            centre: to,
            progress: 1.0,
        };
    }
    let along = travelled.max(0.0) / distance;
    let centre = [
        from[0] + (to[0] - from[0]) * along,
        from[1] + distance * along,
    ];
    PickupFlight {
        centre,
        progress: centre[1] / to[1],
    }
}

/// The widget that names the weapon during the grant announcement.
pub(super) const PICKUP_TEXT_2048: &str = "PickupText";

/// The string id `Hud_UpdatePickupIcon` (`0x81194f9c`, its `switch` on the held id) writes into
/// `PickupText`, for the weapons it has a case for. Cannon, Turbo and Bomb and Mine are in this
/// title's own id order there, not [`oag_tables::weapons::Weapon::ALL`]'s.
pub(super) const fn pickup_caption_id(weapon: oag_tables::weapons::Weapon) -> Option<&'static str> {
    use oag_tables::weapons::Weapon;
    Some(match weapon {
        Weapon::Rocket => "FE_ROCKETS",
        Weapon::Missile => "FE_MISSILE",
        Weapon::Quake => "FE_QUAKE",
        Weapon::Turbo => "FE_TURBO",
        Weapon::Shield => "FE_SHIELD",
        Weapon::Autopilot => "FE_AUTOPILOT",
        Weapon::Plasma => "FE_PLASMA",
        Weapon::Mine => "FE_MINES",
        Weapon::Bomb => "FE_BOMB",
        Weapon::Cannon => "FE_CANNON",
        Weapon::LeachBeam => "FE_LEECHBEAM",
        Weapon::Repulser | Weapon::Shuriken | Weapon::Disruptor | Weapon::Extension(_) => {
            return None;
        }
    })
}

/// What one `SpeedBarN` segment is worth: the `0x430c0000` (140.0) that
/// `Hud_BindWidgets` (`0x81192cd0`) stores at `hud+0x1d0` and the HUD update
/// (`0x81195cdc`, dirty bit `1`) multiplies by `N + 1`.
const SPEED_BAR_STEP_KMH: f32 = 140.0;

/// The dashes of the two Zone layouts' rings: the native `Zone_HUD.xml` and `Zone_HUD_HD.xml`,
/// which `Hud_UpdateZoneSpeedClassText` (`0x81153912`) lights by the same law.
const ZONE_RINGS: [(&str, u32); 2] = [("ZoneLight", 10), ("ZonePlusLight", 11)];

/// Frames a second the original's HUD counts the blink at.
const FRAMES_PER_SECOND: f32 = 30.0;

/// Whether the dashes are up in the blink after a zone step, or `None` once it is over: 90
/// frames after a `Perfect Zone` and 20 after any other, down for six of every ten and up for four.
fn zone_blink(readout: &Readout) -> Option<bool> {
    let frames = if readout.last_zone_perfect { 90 } else { 20 };
    let left = frames - (readout.zone_seconds * FRAMES_PER_SECOND) as i32;
    (readout.zone > 0 && left > 0).then_some(left % 10 >= 6)
}

/// The zone each speed class begins at and its cell's corner on `zone_hud_2048`: the records at
/// `0x8151faf8`, first class first. The last is drawn from zone 90 as well, by a second record.
const ZONE_CLASS_CELLS: [(u32, [f32; 2]); 16] = [
    (0, [83.0, 0.0]),
    (2, [166.0, 0.0]),
    (9, [249.0, 0.0]),
    (17, [332.0, 0.0]),
    (33, [415.0, 0.0]),
    (40, [0.0, 83.0]),
    (45, [83.0, 83.0]),
    (50, [166.0, 83.0]),
    (55, [249.0, 83.0]),
    (60, [332.0, 83.0]),
    (65, [415.0, 83.0]),
    (70, [0.0, 166.0]),
    (75, [83.0, 166.0]),
    (80, [166.0, 166.0]),
    (85, [249.0, 166.0]),
    (90, [332.0, 166.0]),
];

/// The class logo fades by this much of itself a second, out and then in.
const ZONE_LOGO_FADE: f32 = 2.5;

fn zone_logo(layout: &Layout, readout: &Readout) -> Option<Sprite> {
    let cell = |zone: u32| {
        let reached = ZONE_CLASS_CELLS
            .iter()
            .rev()
            .find(|(from, _)| zone >= *from);
        reached.map_or(ZONE_CLASS_CELLS[0].1, |&(_, cell)| cell)
    };
    let (new, old) = (cell(readout.zone), cell(readout.zone.saturating_sub(1)));
    let faded = readout.zone_seconds * ZONE_LOGO_FADE;
    let (corner, alpha) = if new == old {
        (new, 1.0)
    } else if faded < 1.0 {
        (old, 1.0 - faded)
    } else {
        (new, (faded - 1.0).min(1.0))
    };
    let mut logo = layout.sprite("ZoneSpeedLogo")?.clone();
    logo.uv[0] = corner[0];
    logo.uv[1] = corner[1];
    logo.color[3] *= alpha;
    Some(logo)
}

/// The widget [`oag_title::HudArt::shield_drain_widget`] names, cropped to the running Shield's
/// remaining fraction ([`Readout::shield_drain_fraction`]) with its bottom edge fixed.
pub(super) fn shield_drain(
    layout: &Layout,
    art: &oag_title::HudArt,
    readout: &Readout,
) -> Option<Sprite> {
    let fraction = readout.shield_drain_fraction.min(1.0);
    if fraction <= 0.0 {
        return None;
    }
    let bar = layout.sprite(art.shield_drain_widget?)?;
    Some(super::draw::crop_vertically(bar, fraction))
}

/// Whether the pad meter takes `name`'s place: the original hides `ThrustBarBG`, and every
/// bar under it, for a craft with the meter.
pub(super) fn replaced_by_pad_meter(
    art: &oag_title::HudArt,
    name: &str,
    readout: &Readout,
) -> bool {
    art.state_widgets_2048 && readout.pad_meter.is_some() && name == "ThrustBarBG"
}

/// The widgets 2048 draws off race state rather than always: the lit speed
/// segments, the thrust swoosh, the Pilot Assist icon and the Zone arc's
/// lit dashes. Empty on every other title and outside the layouts that
/// author them.
///
/// - **`SpeedBar0`-`4`** are discrete: segment `i` is up while
///   `speed >= (i + 1) * 140` km/h, `speed` being the player's `|v| * 3.6`
///   (`0x811b1ee2`, `player+0x48`). Read off the disassembly of `0x81195cdc`
///   (`vcmpe`/`bmi`), not a recalled frame.
/// - **`ThrustBar`** is the horizontal crop [`super::draw::crop_horizontally`]
///   already does, to [`Readout::thrust_chase_percent`] of its width.
/// - **`PilotAssist`** is up while [`Readout::pilot_assist`] is. The original
///   also pulses its scale by `1 + 0.1 * sin(phase)`; that is not drawn.
/// - **`ZoneLight0`-`9`** (`ZonePlusLight0`-`10` on the HD layout) fill within a zone: `GameMode_ZoneRace`'s update (`0x812c4052`)
///   writes the seconds into the zone to the HUD, and `Hud_UpdateZoneSpeedClassWidget`
///   (`0x81197d6c`) shows one more than the whole seconds, from the last index backwards, and
///   all ten at exactly zero. After a step all ten blink instead ([`zone_blink`]).
/// - **`ZoneSpeedLogo`** is the cell of the speed class the zone has reached
///   ([`ZONE_CLASS_CELLS`]), faded out and back in when the class changes.
///
/// - **`SpeedPad*` and `ProtoTypeShipLogo`** (`proto_HUD.gxt`) are chosen once
///   from the craft, not from touching a pad: [`Readout::pad_meter`] and
///   [`Readout::craft`].
pub(super) fn state_sprites(
    layout: &Layout,
    art: &oag_title::HudArt,
    readout: &Readout,
) -> Vec<Sprite> {
    if !art.state_widgets_2048 {
        return Vec::new();
    }
    let mut out = Vec::new();
    // A craft with a pad meter binds `SpeedPadThrustBar` in the thrust bar's place and lights
    // the pad segments instead of the speed bars
    // (`docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md`).
    let thrust_bar = match readout.pad_meter {
        Some(_) => "SpeedPadThrustBar",
        None => "ThrustBar",
    };
    if readout.pad_meter.is_some()
        && let Some(backdrop) = layout.sprite("SpeedPadThrustBarBG")
    {
        out.push(backdrop.clone());
    }
    if readout.pad_meter.is_none() {
        for i in 0..5u32 {
            let lit = readout.speed_kmh.get() >= (i + 1) as f32 * SPEED_BAR_STEP_KMH;
            if let (true, Some(bar)) = (lit, layout.sprite(&format!("SpeedBar{i}"))) {
                out.push(bar.clone());
            }
        }
    }
    let thrust = (readout.thrust_chase_percent * 0.01).clamp(0.0, 1.0);
    if thrust > 0.0
        && let Some(bar) = layout.sprite(thrust_bar)
    {
        out.push(super::draw::crop_horizontally(bar, thrust));
    }
    if let Some(lit) = readout.pad_meter {
        // `SpeedPadBar10` is authored and never bound by the original, so it is never hidden.
        for i in (0..lit.min(10)).chain([10]) {
            if let Some(bar) = layout.sprite(&format!("SpeedPadBar{i}")) {
                out.push(bar.clone());
            }
        }
    }
    let row = readout.craft.as_deref().and_then(|craft| {
        art.ship_logos
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(craft))
    });
    if let Some(&(_, row)) = row
        && let Some(logo) = layout.sprite("ProtoTypeShipLogo")
    {
        let mut logo = logo.clone();
        logo.uv[1] = f32::from(row);
        out.push(logo);
    }
    if readout.pilot_assist
        && let Some(icon) = layout.sprite("PilotAssist")
    {
        out.push(icon.clone());
    }
    if readout.mode == oag_race::Mode::Zone {
        out.extend(zone_logo(layout, readout));
        for (name, count) in ZONE_RINGS {
            let hidden = match zone_blink(readout) {
                Some(shown) => count * u32::from(!shown),
                None if readout.zone_seconds == 0.0 => 0,
                None => (count - 1).saturating_sub(readout.zone_seconds as u32),
            };
            for i in hidden..count {
                out.extend(layout.sprite(&format!("{name}{i}")).cloned());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn energy_bg() -> Sprite {
        Sprite {
            name: "EnergyBg".to_string(),
            rect: [27.0, 372.0, 50.0, 110.0],
            uv: [270.0, 16.0, 52.0, 110.0],
            color: [1.0, 1.0, 1.0, 1.0],
            src: "Data\\XML\\2048_hud\\Texture\\hud_2048.gxt".to_string(),
            rotation: 0.0,
            gradient: None,
            rotation_pivot_y: 0.0,
            centred: false,
        }
    }

    fn readout(shield: f32, shield_max: f32, shield_flashing: bool) -> Readout {
        Readout {
            shield,
            shield_max,
            shield_flashing,
            ..Readout::blank()
        }
    }

    /// A healthy, untouched pool tints light grey - `Hud_UpdateEnergyBar`'s
    /// own `0xffa7a5a7` - matching a Vita3K frame of the running original at
    /// full shield, not left at the layout's own authored opaque white.
    #[test]
    fn a_healthy_pool_tints_light_grey() {
        let tinted = energy_bg_tint(&energy_bg(), &readout(100.0, 100.0, false)).unwrap();
        assert_eq!(tinted.color, argb_to_rgba(NORMAL_ARGB));
    }

    /// At or under the critical threshold, red - `36-w-15.png`'s red silhouette.
    #[test]
    fn a_critical_pool_tints_red() {
        let tinted = energy_bg_tint(&energy_bg(), &readout(20.0, 100.0, false)).unwrap();
        assert_eq!(tinted.color, argb_to_rgba(CRITICAL_ARGB));
    }

    /// The shared post-hit flash window also forces red, above the floor -
    /// `Hud_UpdateEnergyBar`'s second, independent `hud+0x260` condition.
    #[test]
    fn a_healthy_but_flashing_pool_also_tints_red() {
        let tinted = energy_bg_tint(&energy_bg(), &readout(90.0, 100.0, true)).unwrap();
        assert_eq!(tinted.color, argb_to_rgba(CRITICAL_ARGB));
    }

    /// Any other widget's name is untouched - this is `EnergyBg`'s own tint,
    /// not a blanket shield-critical override.
    #[test]
    fn any_other_widget_is_left_alone() {
        let mut other = energy_bg();
        other.name = "EnergyBar".to_string();
        assert!(energy_bg_tint(&other, &readout(5.0, 100.0, false)).is_none());
    }

    /// `Laps`/`Position` combine only when asked to, and stay `None` with no
    /// place or laps to report - the same "nothing means nothing" rule every
    /// other arm in `draw::text_for` follows.
    #[test]
    fn laps_and_position_combine_and_omit_the_same_as_every_other_arm() {
        let full = Readout {
            lap: 2,
            laps: 3,
            place: 3,
            ships: 8,
            ..Readout::blank()
        };
        assert_eq!(laps_text(&full), Some("2/3".to_string()));
        let endless = Readout {
            laps: 0,
            ..full.clone()
        };
        assert_eq!(laps_text(&endless), Some("2".to_string()));
        assert_eq!(position_text(&full, true), Some("3/8".to_string()));
        assert_eq!(position_text(&full, false), Some("3".to_string()));
        assert_eq!(laps_text(&Readout::blank()), None);
        assert_eq!(position_text(&Readout::blank(), true), None);
    }
}
