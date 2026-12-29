//! One widget of a layout as the draws it is this frame: what [`super::draw`]'s list does for
//! each sprite and each label.
//!
//! Apart from the list so that [`super::kept`] can lay out one widget alone.

use oag_ui::frontend::Draw;

use super::draw::*;
use super::text_rules::{TextRules, top_edge};
use super::*;

/// What every widget of one list is laid out from.
pub(super) struct Pass<'a> {
    pub cx: &'a Context<'a>,
    pub readout: &'a Readout,
    /// [`super::ext_draws::Outputs::styles`] of the readout.
    pub styles: bool,
}

/// What the sprites leave for the boost's smear.
#[derive(Default)]
pub(super) struct Marks {
    /// The rectangles of the speed bar's fill.
    pub stamped: Vec<[f32; 4]>,
    /// The shield fill's, while the shield absorbs.
    pub absorbed: Vec<super::boost_smear::GlowStamp>,
}

/// What is decided once a list for all of its labels.
#[derive(Clone, Copy)]
pub(super) struct LabelRules {
    /// [`zone_next_row`].
    pub next_row: Option<([f32; 2], [f32; 2])>,
    pub place_shown: bool,
    pub speed_unit: bool,
    pub position_combined: bool,
    pub ghost_rows: bool,
    /// Head2Head's own readout stands in for the place widgets.
    pub head_to_head: bool,
}

/// `sprite`'s draws, onto `frame`.
pub(super) fn sprite(pass: &Pass<'_>, sprite: &Sprite, frame: &mut Frame, marks: &mut Marks) {
    let &Pass { cx, readout, .. } = pass;
    // `EnergyBg`'s critical-threshold tint, 2048 only - see
    // `dialect_2048::energy_bg_tint`. Tried after HD's own runtime
    // mechanism so a title with both never has one silently mask the
    // other; only one of the two ever answers `Some` for a given name.
    let tinted = super::retro::tinted(cx, readout, sprite)
        .or_else(|| super::runtime::tinted(cx, readout, sprite))
        .or_else(|| super::dialect_2048::energy_bg_tint(sprite, readout));
    let fill = super::runtime::shield_fill(cx, readout, sprite);
    let backing = super::runtime::countdown_backing(cx, readout, sprite);
    let sprite = tinted.as_ref().unwrap_or(sprite);
    let tip_dx = super::bar_tip::dx(cx, readout, &sprite.name);
    let marked;
    let sprite = if tip_dx == 0.0 {
        sprite
    } else {
        marked = Sprite {
            rect: [
                sprite.rect[0] + tip_dx,
                sprite.rect[1],
                sprite.rect[2],
                sprite.rect[3],
            ],
            ..sprite.clone()
        };
        &marked
    };
    // `ShieldBar`'s absorb flash, painted *under* the bar - see
    // `shield_bar::tint`. `None` outside the absorb window.
    let mut flash = None;
    let mut added = None;
    let bar = bar_fraction(&sprite.name, readout, cx.art);
    let drawn = match bar {
        // A bar at zero is not drawn at all: a zero-width quad is a
        // degenerate triangle pair, and asking the rasteriser to do nothing
        // is worse than not asking.
        Some(fraction) if fraction <= 0.0 => None,
        Some(fraction) => {
            let tipped = cx
                .art
                .bar_tip
                .is_some_and(|law| law.bars.iter().any(|bar| bar.fill == sprite.name));
            let extra = super::ext_draws::bar_extra(&readout.ext, &sprite.name);
            // A tipped bar's cropped fill ends in the art's pointed tip, so the added
            // share is split off that fill whole.
            // The fill is cropped without its strings and drawn from the widget's own
            // `src`; only a bar with an added share splits a whole copy.
            let mut cropped = if let Some(extra) = extra {
                let (base, tail) = if tipped {
                    let whole = super::bar_tip::crop(sprite, fraction);
                    super::ext_draws::split_bar(&whole, 1.0, extra)
                } else {
                    super::ext_draws::split_bar(sprite, fraction, extra)
                };
                added = tail.and_then(|tail| sprite_draw(&tail, cx.sheet));
                base
            } else if let Some(cropped) = super::retro::cropped(cx, sprite, fraction) {
                cropped
            } else if tipped {
                super::bar_tip::crop_geometry(sprite, fraction)
            } else {
                crop_geometry(sprite, fraction)
            };
            // `ShieldBar` alone: confirmed against the digits this
            // function formats, `"%"` and not `"kmh"`. See
            // `shield_bar::tint` for the three rules it applies.
            if sprite.name == "ShieldBar" {
                flash =
                    super::shield_bar::tint(&mut cropped, &sprite.src, readout, cx.art, cx.sheet);
            }
            sprite_draw_from(&sprite.src, &cropped, cx.sheet)
        }
        // `EnergyBar`/`EnergyBarDelay`, 2048 only - see
        // `dialect_2048::vertical_bar_fraction`. The frames show `EnergyBar` live as
        // opaque white rather than its authored green at half alpha
        // (`dialect_2048::ENERGY_BAR_RUNTIME_COLOUR`); `EnergyBarDelay` is authored white.
        None => match super::dialect_2048::vertical_bar_fraction(&sprite.name, readout) {
            Some(fraction) if fraction <= 0.0 => None,
            Some(fraction) => {
                let mut cropped = crop_vertically(sprite, fraction);
                if let Some(colour) = super::dialect_2048::energy_bar_colour(&sprite.name) {
                    cropped.color = colour;
                }
                sprite_draw(&cropped, cx.sheet)
            }
            None => sprite_draw(sprite, cx.sheet),
        },
    };
    let element = pass
        .styles
        .then(|| super::ext_draws::element_of(&sprite.name));
    let element = element.flatten();
    let recolour = !sprite.name.ends_with("Bg") && !sprite.name.ends_with("BG");
    let styled = |draw: Draw, recolour: bool| match element {
        Some(element) => super::ext_draws::style(&readout.ext, element, recolour, draw),
        None => draw,
    };
    frame.sprites.extend(flash.map(|draw| styled(draw, false)));
    if cx
        .art
        .boost_smear
        .is_some_and(|law| law.stamp == sprite.name)
        && let Some(Draw::Sprite { rect, .. }) = &drawn
    {
        marks.stamped.push(*rect);
    }
    if super::concave::COLUMNED.contains(&sprite.name.as_str())
        && let Some(Draw::Sprite { rect, .. }) = &drawn
    {
        frame.columns.push(*rect);
    }
    if let Some(law) = cx.art.absorb_glow.filter(|law| law.fill == sprite.name)
        && readout.shield_absorbing
        && let Some(Draw::Sprite { rect, .. }) = &drawn
    {
        marks.absorbed.push(super::boost_smear::GlowStamp {
            rect: *rect,
            value: law.value,
            view: None,
        });
    }
    // A bar's fill keeps its own alpha, as does the shield fill; every other lit panel scales.
    frame.sprites.extend(
        drawn
            .map(|draw| {
                if bar.is_some() {
                    draw
                } else {
                    lit_draw(cx, draw)
                }
            })
            .map(|draw| styled(draw, recolour)),
    );
    frame.sprites.extend(added.map(|draw| styled(draw, false)));
    frame
        .sprites
        .extend(backing.map(|draw| styled(lit_draw(cx, draw), recolour)));
    frame
        .sprites
        .extend(fill.map(|draw| styled(draw, recolour)));
}

/// `label`'s draws, onto `frame`.
pub(super) fn label(pass: &Pass<'_>, rules: &LabelRules, label: &Label, frame: &mut Frame) {
    let &Pass { cx, readout, .. } = pass;
    if !is_screen_positioned(&label.name)
        || (rules.head_to_head && super::head_to_head::owns(&label.name))
    {
        return;
    }
    let placed = super::retro::placed(cx, readout, label)
        .or_else(|| super::dialect_2048::placed_sub_weapon(cx, readout, label));
    let label = placed.as_ref().unwrap_or(label);
    let tipped = super::retro::text(cx, readout, label)
        .or_else(|| super::bar_tip::text(cx.art, readout, &label.name, rules.speed_unit))
        .or_else(|| super::runtime::countdown_text(cx, readout, &label.name))
        .or_else(|| {
            super::time_trial_pace::ladder_caption(cx.art, readout, &label.name, cx.strings)
        })
        .or_else(|| super::pickup_figures::text(cx.art, readout, label, cx.strings));
    // A score-over-target layout writes its own widgets over every other rule.
    let ruled = super::score_over::text(cx.layout, readout, &label.name, cx.strings);
    let generic = || {
        tipped.or_else(|| {
            text_for(
                label,
                readout,
                cx.strings,
                TextRules {
                    place_shown: rules.place_shown,
                    speed_unit: rules.speed_unit,
                    classes: cx.art.zone_speed_classes,
                    shield_percent: cx.art.shield_percent,
                    position_combined: rules.position_combined,
                    ghost_rows: rules.ghost_rows,
                    total_precision: if cx.art.total_time_hundredths {
                        Precision::Hundredths
                    } else {
                        Precision::Tenths
                    },
                },
            )
        })
    };
    let Some(text) = ruled.unwrap_or_else(generic) else {
        return;
    };
    if text.is_empty() {
        return;
    }
    // The kill column's rows are drawn at the size the row's own craft
    // gets: the player's larger. Everything downstream reads `label`.
    let scaled;
    let factor = super::score_over::scale(cx.layout, readout, label)
        .or_else(|| super::kill_tags::scale(readout, &label.name))
        .or_else(|| super::xp_popup::scale(readout, &label.name));
    let label = match factor {
        Some(factor) => {
            scaled = Label {
                scale: label.scale * factor,
                ..label.clone()
            };
            &scaled
        }
        None => label,
    };
    let line_height = match label.font {
        Font::Small => cx.small_line_height,
        Font::Default => cx.default_line_height,
        Font::Skin => cx.skin_line_height,
        Font::Hud => cx.hud_line_height,
    };
    // The next class's name is the one widget in any layout whose authored
    // position this build overrides, because the layout authors it as a
    // placeholder - `zone_next_row` carries the whole reasoning.
    let placed = rules
        .next_row
        .filter(|_| label.name == NEXT_CLASS_WIDGETS[1]);
    let (score_dx, align) = super::zone_score::place(cx, readout, label, &text);
    let draw = Draw::Text {
        x: placed.map_or(
            label.x
                + lap_one_dx(cx, readout, &label.name)
                + super::time_trial_pace::trailing_one_dx(cx.art, &label.name, &text)
                + super::bar_tip::dx(cx, readout, &label.name)
                + super::zone_battle::dx(cx, readout, label)
                + score_dx,
            |(_, text)| text[0],
        ),
        // The row's `y` is a **top** edge - every `ZonePlus1`-`ZonePlus10`
        // is `vertalign="top"` - and this label rides that line directly,
        // so it takes it unconverted rather than through `top_edge`.
        y: placed.map_or_else(|| top_edge(cx.art, label, line_height), |(_, text)| text[1])
            - super::xp_popup::rise(readout, &label.name),
        scale: label.scale,
        color: super::retro::colour(cx, readout, &label.name)
            .or_else(|| super::score_over::colour(cx.layout, readout, &label.name))
            .or_else(|| super::messages::colour(readout, &label.name))
            .or_else(|| super::detonator::colour(readout, &label.name))
            .or_else(|| super::time_gap::colour(readout, &label.name))
            .or_else(|| super::time_trial_pace::time_trial_colour(readout, &label.name))
            .or_else(|| super::runtime::colour(cx, readout, &label.name))
            .map_or_else(
                || lit_colour(cx, label.color),
                |colour| lit_colour(cx, colour),
            ),
        // The layout's own `BorderColor`, which is what makes the HUD fonts'
        // baked outline visible as an outline rather than as more glyph. The
        // 57 widgets that name none still get one - the original draws it -
        // from the layout's `HudBGColour`. See `oag_ui::font::Atlas::luma`.
        border: Some(super::messages::fade_border(
            readout,
            &label.name,
            outline_colour(cx, label.border.unwrap_or(cx.default_border)),
        )),
        align,
        text,
        wrap_width: None,
    };
    let element = pass
        .styles
        .then(|| super::ext_draws::element_of(&label.name));
    let draw = match element.flatten() {
        Some(element) => super::ext_draws::style(&readout.ext, element, true, draw),
        None => draw,
    };
    let shadow = text_shadow(cx, &draw);
    let list = match label.font {
        Font::Small => &mut frame.small_text,
        Font::Default => &mut frame.default_text,
        Font::Skin => &mut frame.skin_text,
        Font::Hud => &mut frame.hud_text,
    };
    list.extend(shadow.map(|draw| draw.stretched(label.stretch)));
    list.push(draw.stretched(label.stretch));
}
