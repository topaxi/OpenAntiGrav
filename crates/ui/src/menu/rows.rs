//! A page drawn as a column of rows: the vertical `<Menu>` idiom.
//!
//! **A move out of [`super::draw_list`], not a new arrangement.** Every number,
//! colour and comment here is the one that was in that function; what changed is
//! that it now sits beside [`super::strip`], because a title whose main menu is a
//! `<HorizMenu>` draws the same page a different way and one function cannot be
//! both. [`super::draw_list`] picks between them and does nothing else.
//!
//! This is the idiom both PSP titles use everywhere, and the one Wipeout HD uses
//! for every page that has a value column - so it is still what almost every
//! page in `assets/ui/menu.toml` is drawn as. See [`super::Menu::is_strip_page`].
//!
//! # Two idioms in one column
//!
//! A PSP title's row is bare text, selected by brightening - measured on
//! Pulse, and [`draw_text_rows`] draws it. Wipeout HD's settings row is a
//! `<List>`: a label box, a value box that grows when the row is focused, and
//! a pair of step arrows, every one of them the executable's rather than the
//! XML's - `List_Item.cpp`, read on 2026-09-14 and drawn by
//! [`draw_list_rows`]. Which one a title gets is decided by whether its skin
//! carries blocks ([`super::Skin::blocks`]) and the frame decoded their art,
//! never by the title's name, so a PSP title's rows are exactly what they
//! measured and an HD title's are exactly what its code draws.

use oag_core::buttons::Button;

use crate::frontend::{Align, Draw};

use super::{DIMMED, Entry, Menu, Skin, WARNING};

/// How far a value's first glyph sits in from its block's left edge, in the
/// title's own units. **Measured**, off `hd-settings-screenshot-2/01.png`:
/// `13.0` on both rows read, at a `0.639` ruler. `List_Item.cpp`'s own text
/// placement was not read, so this is the capture's number rather than the
/// executable's - the same status the strip's `TAB_TOP_PAD` has.
const VALUE_TEXT_INSET: f32 = 13.0;

/// The rows of `menu`'s current page, top to bottom.
///
/// Returns the body layer alone: the screen title is chrome and stays with the
/// caller, because a page change moves the two differently. See
/// [`super::Layers`].
///
/// `frame` carries the block art and the two fill colours an HD row box
/// needs; a PSP title's frame has none of them and reaches
/// [`draw_text_rows`] the way it always did.
pub(super) fn draw(
    menu: &Menu,
    skin: &Skin,
    bindings: &dyn Fn(Button) -> Vec<&'static str>,
    measure: &dyn Fn(&str) -> f32,
    frame: &super::Frame,
) -> Vec<Draw> {
    match (skin.blocks(), skin.list(), frame.blocks) {
        (Some(blocks), Some(list), Some(art)) => {
            draw_list_rows(menu, skin, bindings, measure, frame, (blocks, list, art))
        }
        _ => draw_text_rows(menu, skin, bindings, measure, frame),
    }
}

/// The rows as `List_CreateWidgets` builds them and `List_Update` keeps
/// them: a 520-wide label block, a value block ten units right of it that
/// eases from 280 to 340 wide as the row takes focus, both `HD_Blue` on the
/// focused row and `HD_Grey` on the rest, and the step arrows at the label
/// block's right end.
///
/// The column's anchor and pitch are the screens' own (`<Item OffsetX="160"
/// OffsetY="170">`, rows fifty apart - [`super::Skin::list`]), the widths
/// and heights the executable's ([`oag_title::ListBlocks`]).
///
/// Three things are this build's, each marked below: which rows carry a
/// value block, the text's inset inside each block, and how a value with no
/// block behind it - a binding's key names, which HD has no row for - is
/// still shown.
fn draw_list_rows(
    menu: &Menu,
    skin: &Skin,
    bindings: &dyn Fn(Button) -> Vec<&'static str>,
    measure: &dyn Fn(&str) -> f32,
    frame: &super::Frame,
    (blocks, list, art): (
        oag_title::MenuBlocks,
        super::skin::List,
        super::block::BlockArt,
    ),
) -> Vec<Draw> {
    let page = menu.page();
    let (sx, sy) = skin.theirs_scale();
    let numbers = blocks.list;
    let row_scale = skin.row_scale() * list.text_scale;
    let (_, tab_top_pad) = skin.tab_pad();
    let label_width = numbers.label_width * sx;
    let value_x = list.x + label_width + numbers.gap * sx;
    let visible = menu.visible_rows();
    let first = menu.scroll();

    let mut out = Vec::new();
    let mut noted: Option<String> = None;
    let mut shown = 0usize;
    for (row, entry) in page.entries.iter().enumerate().skip(first).take(visible) {
        let geometry = list_row(&list, &numbers, (sx, sy), first, row, menu.focus_of(row));
        let y = geometry.y;
        shown += 1;
        let selected = row == menu.selected();
        let inert = matches!(entry, Entry::Binding { .. }) || menu.is_disabled(entry);
        let off = menu.is_off(entry);
        let ink = |color: [f32; 4]| {
            if off {
                skin.faded(color, selected)
            } else {
                color
            }
        };

        // `HD_Blue` while the row has focus, `HD_Grey` otherwise - both
        // switch outright; the width is what eases. A served archive whose
        // globals carry neither draws no boxes, and the row is its text.
        let fill = if selected {
            frame.tab_selected
        } else {
            frame.ink
        };

        if let Some(color) = fill {
            super::block::draw(
                &super::block::Block {
                    x: geometry.label[0],
                    y,
                    width: geometry.label[2],
                    height: geometry.label[3],
                    color,
                    landing: false,
                },
                &art,
                (sx, sy),
                &mut out,
            );
        }

        let note = menu
            .warning(entry)
            .map(|warning| warning.message.clone())
            .or_else(|| {
                menu.restart_note(entry)
                    .map(|restart| restart.message.clone())
            })
            .or_else(|| menu.unavailable(entry).map(str::to_string));
        if let Some(message) = note {
            noted.get_or_insert(message);
            out.push(Draw::Text {
                x: list.x - 18.0 * sx,
                y: y + geometry.lift + tab_top_pad,
                scale: row_scale,
                color: WARNING,
                border: None,
                align: Align::Left,
                text: "!".to_string(),
                wrap_width: None,
            });
        }

        // The label sits past the marker image's slot: `List_CreateWidgets`
        // puts a 32-wide marker at `x + 8`, and the capture puts the first
        // glyph at `x + 40.7`. The vertical placement is the strip's
        // measured pad, for the same atlas reason `strip.rs` gives.
        out.push(Draw::Text {
            x: list.x + (numbers.marker_offset.0 + numbers.arrow_size) * sx,
            y: y + geometry.lift + tab_top_pad,
            scale: row_scale,
            color: ink(if inert { DIMMED } else { skin.normal() }),
            border: None,
            align: Align::Left,
            text: entry.label().to_string(),
            wrap_width: None,
        });

        // The value block and the arrows, on the rows that have a value.
        // **Ours**: HD's `<List>` always has both, but this build's tree
        // has submenu and action rows in the same column, and a value box
        // with nothing in it would be a box for its own sake.
        let value = match entry {
            Entry::Binding { button, .. } => {
                let keys = bindings(*button);
                if keys.is_empty() {
                    Some("UNBOUND".to_string())
                } else {
                    Some(keys.join(" / "))
                }
            }
            other => menu.shown(other).map(|value| value.to_string()),
        };
        if let Some(text) = value {
            if let Some(color) = fill {
                super::block::draw(
                    &super::block::Block {
                        x: geometry.value[0],
                        y,
                        width: geometry.value[2],
                        height: geometry.value[3],
                        color,
                        landing: true,
                    },
                    &art,
                    (sx, sy),
                    &mut out,
                );
            }
            // The value's inset is the capture's - see `VALUE_TEXT_INSET`. A value wider than
            // its resting box is scaled down to fit it (ours: the original's lists only hold
            // short values); the resting width, so the text does not change size as the
            // focused box eases.
            let room = (numbers.value_width - 2.0 * VALUE_TEXT_INSET) * sx;
            let wide = measure(&text) * row_scale;
            let value_scale = if wide > room && wide > 0.0 {
                row_scale * room / wide
            } else {
                row_scale
            };
            out.push(Draw::Text {
                x: value_x + VALUE_TEXT_INSET * sx,
                y: y + geometry.lift + tab_top_pad,
                scale: value_scale,
                color: ink(if inert { DIMMED } else { skin.normal() }),
                border: None,
                align: Align::Left,
                text,
                wrap_width: None,
            });

            // The arrows, for a row that steps. This build's choices wrap,
            // so a step is always possible both ways and both arrows are
            // lit; the original dims the one at a list's end, and dims
            // both on a disabled row, which is the case kept here.
            if menu.offers_arrows(row, entry)
                && let Some(arrow) = art.arrow
            {
                let color = ink(if inert {
                    super::skin::argb(numbers.arrow_inert)
                } else {
                    skin.normal()
                });
                let [left_rect, right_rect] =
                    arrow_rects(&numbers, list.x, label_width, y + geometry.lift, (sx, sy));
                let uv = arrow.sheet_rect([0.0, 0.0, arrow.width as f32, arrow.height as f32]);
                // The left arrow is the right one drawn with a negative
                // width from its anchor, so it extends leftward, mirrored.
                out.push(Draw::Sprite {
                    rect: left_rect,
                    uv: [uv[0] + uv[2], uv[1], -uv[2], uv[3]],
                    color,
                });
                out.push(Draw::Sprite {
                    rect: right_rect,
                    uv,
                    color,
                });
            }
        }
    }

    // The help line under the detail lines, in a box of its own so it reads on any
    // backdrop.
    if let Some(help) = help_under_lines(menu, skin, measure) {
        if let Some(color) = frame.ink {
            super::block::draw(
                &super::block::Block {
                    x: skin.menu_x() - HELP_BOX_INSET * sx,
                    y: help.y,
                    width: skin.value_right() - skin.menu_x() + 2.0 * HELP_BOX_INSET * sx,
                    height: skin.row_pitch() * 0.8,
                    color,
                    landing: false,
                },
                &art,
                (sx, sy),
                &mut out,
            );
        }
        out.push(help.text(skin.menu_x(), skin.row_pitch() * 0.15));
    }

    if let Some(message) = noted.filter(|_| !menu.is_solo()) {
        let at = [
            list.x - 18.0 * sx,
            list.y + shown as f32 * list.pitch + skin.message_gap(),
        ];
        out.push(message_note(menu, skin, at, row_scale, &message, measure));
    }

    out
}

/// How much too long a note may be and still be shrunk to one line. **Chosen, not measured.**
const NOTE_SHRINK: f32 = 1.15;

/// The noted row's message under the rows, at `at`. One a little too long for the line is
/// shrunk to it. A longer one breaks at the value column's edge and starts that much higher, so
/// its last line ends where a single one would and clears the frame's footer. On a page with
/// detail lines ([`Menu::set_lines_below`]) the next of them stands right under it: any length
/// is shrunk there.
fn message_note(
    menu: &Menu,
    skin: &Skin,
    at: [f32; 2],
    row_scale: f32,
    message: &str,
    measure: &dyn Fn(&str) -> f32,
) -> Draw {
    let [x, y] = at;
    let text = format!("! {message}");
    let scale = row_scale * skin.message_scale();
    let width = skin.value_right() - x;
    // Short of the full width: a face drawn on whole pixels runs up to 7 % wider than `measure`.
    let over = measure(&text) * scale / (width * 0.92);
    let one_line = over <= NOTE_SHRINK || menu.lines_below() > 0;
    let raised = if one_line { 0.0 } else { over.ceil() - 1.0 };
    Draw::Text {
        x,
        y: y - raised * skin.message_line() * row_scale,
        scale: if one_line {
            scale / over.max(1.0)
        } else {
            scale
        },
        color: WARNING,
        border: None,
        align: Align::Left,
        text,
        wrap_width: (!one_line).then_some(width),
    }
}

/// The help line of a page with detail lines under its rows, placed and sized.
struct Help<'a> {
    y: f32,
    scale: f32,
    color: [f32; 4],
    text: &'a str,
}

impl Help<'_> {
    fn text(&self, x: f32, drop: f32) -> Draw {
        Draw::in_role(
            Some(crate::language::roles::DEFAULT),
            x,
            self.y + drop,
            self.scale,
            self.color,
            Align::Left,
            self.text.to_string(),
        )
    }
}

/// The help line under the detail lines (`Menu::set_lines_below`), one line shrunk to fit
/// between the lines' columns (`docs/ui/mods-page.md`, "The order"). A title with a
/// measured help line shows the selected row's; the others have nowhere else to say it,
/// so they show the page's first at all times. `None` on a page with no detail lines.
fn help_under_lines<'a>(
    menu: &'a Menu,
    skin: &Skin,
    measure: &dyn Fn(&str) -> f32,
) -> Option<Help<'a>> {
    let lines = menu.lines_below();
    let (first, visible) = (menu.scroll(), menu.visible_rows());
    if lines == 0 {
        return None;
    }
    let shown = menu.page().entries.len().saturating_sub(first).min(visible);
    let measured = skin.help_text();
    let text = if measured.is_some() {
        let selected = menu.selected();
        (first..first + visible)
            .contains(&selected)
            .then(|| menu.page().subtitles.get(selected))??
            .as_deref()?
    } else {
        menu.page().subtitles.iter().flatten().next()?
    };
    let drop = if measured.is_some() {
        HELP_UNDER_MEASURED
    } else {
        HELP_UNDER_LINE
    };
    let subtitle = measured.unwrap_or_else(|| skin.help_under_lines());
    // Short of the full width: `measure` reads the row face, and the help face is wider.
    let room = (skin.value_right() - skin.menu_x()) * 0.9;
    let wide = measure(text) * subtitle.scale;
    Some(Help {
        y: skin.first_row_y() + ((shown + lines - 1) as f32 + drop) * skin.row_pitch(),
        scale: subtitle.scale * (room / wide).min(1.0),
        color: subtitle.color,
        text,
    })
}

/// The rows as bare text, selected by brightening: both PSP titles'
/// measured idiom, and every title's before 2026-09-14.
fn draw_text_rows(
    menu: &Menu,
    skin: &Skin,
    bindings: &dyn Fn(Button) -> Vec<&'static str>,
    measure: &dyn Fn(&str) -> f32,
    frame: &super::Frame,
) -> Vec<Draw> {
    let page = menu.page();
    // A page the original draws as a settings screen takes that screen's
    // columns and pitch, its own face and its rules - see
    // [`super::frame::settings`]. Every other page is the bare-text column
    // this function always drew.
    let settings = settings_for(menu, frame);
    let margin_x = settings.map_or_else(|| skin.menu_x(), |layout| layout.label_x);
    let row_height = settings.map_or_else(|| skin.row_pitch(), |layout| layout.pitch);
    let row_scale = if settings.is_some() {
        1.0
    } else {
        skin.row_scale()
    };
    let first_row_y = settings.map_or_else(|| skin.first_row_y(), |layout| layout.first_y);
    let face = settings.and_then(|layout| face_role(skin, layout));
    // The cached figure `Menu::scroll`'s own window math already used to
    // place this window, not a fresh recompute off `skin` alone: the two
    // disagreeing is how a row `Menu::scroll` counted as on screen could
    // still go undrawn. Whoever is driving the menu is responsible for
    // keeping it fresh - see `menu::visible_rows`'s own doc for who that is
    // and why it takes `reserve_note`.
    let visible = menu.visible_rows();

    let mut out = Vec::new();
    let first = menu.scroll();
    let shown = page.entries.len().saturating_sub(first).min(visible);
    if let Some(layout) = settings {
        push_settings_rules(layout, shown, &mut out);
    }

    // The first noted row's message, shown once under the rows however many
    // rows are marked: two lines of small text competing for the same corner
    // would be less readable than one, and the markers already say which rows.
    // A restart note and a warning share the slot and the first row in page
    // order wins, because they are the same kind of thing to a player - "this
    // row is not doing what it says" - and ranking them would mean deciding
    // which of two true sentences to hide.
    //
    // Only the rows on screen are considered, markers and message alike: the
    // message sits under the rows and the markers say which of them, so a note
    // belonging to a row that has scrolled away would be a sentence about
    // nothing the player can see.
    let mut noted: Option<String> = None;
    for (row, entry) in page.entries.iter().enumerate().skip(first).take(visible) {
        let y = first_row_y + (row - first) as f32 * row_height;
        let selected = row == menu.selected();

        // **No fill behind the selected row.** The original marks selection by
        // brightening the row's own text toward white - a capture of its main
        // menu shows no bar, and none of the pink `MenuHighLightArrowColor` the
        // palette declares appears anywhere on that screen. This build used to
        // draw a translucent bar here; it was invented, and it is gone.

        // A binding cannot be changed yet and a disabled row cannot be changed
        // now; both read as "this does nothing if you press it", which is what
        // the dim colour says. A disabled row can still be selected and read
        // rather than being unreachable.
        let inert = matches!(entry, Entry::Binding { .. }) || menu.is_disabled(entry);
        let off = menu.is_off(entry);
        let ink = |color: [f32; 4]| {
            if off {
                skin.faded(color, selected)
            } else {
                color
            }
        };
        // Marked in the margin rather than by recolouring the row: the colour
        // already means selected, normal or inert, and a fourth meaning on the
        // same channel would collide with those three. See `WARNING`.
        let note = menu
            .warning(entry)
            .map(|warning| warning.message.clone())
            .or_else(|| {
                menu.restart_note(entry)
                    .map(|restart| restart.message.clone())
            })
            .or_else(|| menu.unavailable(entry).map(str::to_string));
        if let Some(message) = note {
            noted.get_or_insert(message);
            out.push(Draw::Text {
                x: margin_x - 18.0,
                y,
                scale: row_scale,
                color: WARNING,
                border: None,
                align: Align::Left,
                text: "!".to_string(),
                wrap_width: None,
            });
        }
        // On a settings screen the focused row's *value* is what whitens, the
        // label staying in the page's ink (a capture of `Single Player`); a
        // row with no value to whiten - START, BACK - whitens its label, **ours**.
        let label_color = if inert {
            DIMMED
        } else if selected && (settings.is_none() || !has_value(entry, menu)) {
            skin.selected()
        } else {
            skin.normal()
        };
        out.push(Draw::in_role(
            face,
            margin_x,
            y,
            row_scale,
            ink(label_color),
            Align::Left,
            entry.label().to_string(),
        ));
        // `Text_Draw`'s stamp over the label's glyph quads: the selected row rides the pulse, the
        // rest sit at the `Menu` widget's constant. Only the bare-text column the original's
        // `Main Menu` is drawn by, not a settings page (unmeasured).
        if settings.is_none()
            && let Some(glow) = skin.glow()
        {
            let value = if selected {
                skin.selected_stamp().unwrap_or(glow.row)
            } else {
                glow.row
            };
            out.push(Draw::GlowText { value });
        }

        // The right-hand column: a setting's value, or what a button is bound
        // to. `Align::Right` anchors at `x - width`, so both kinds land on the
        // same edge whatever they say.
        let value = match entry {
            Entry::Binding { button, .. } => {
                let keys = bindings(*button);
                if keys.is_empty() {
                    Some("UNBOUND".to_string())
                } else {
                    Some(keys.join(" / "))
                }
            }
            other => menu.shown(other).map(|value| value.to_string()),
        };
        if let (Some(layout), Some(text)) = (settings, value.clone()) {
            out.push(Draw::in_role(
                face,
                layout.value_x,
                y,
                row_scale,
                ink(if inert || menu.unavailable(entry).is_some() {
                    DIMMED
                } else if selected && entry.is_adjustable() {
                    skin.selected()
                } else {
                    skin.normal()
                }),
                Align::Left,
                text,
            ));
            // The focused value blooms, the label and the other rows' values do not: the glow stamp
            // rides the value's own glyphs and the row's colour pulse (`docs/tools/compare-page.md`,
            // "Pulse list screens and the pause menu": the haze round `SINGLE RACE`).
            if selected
                && entry.is_adjustable()
                && !inert
                && menu.unavailable(entry).is_none()
                && let Some(glow) = skin.glow()
            {
                out.push(Draw::GlowText {
                    value: skin.selected_stamp().unwrap_or(glow.row),
                });
            }
            if menu.offers_arrows(row, entry) && !inert {
                step_arrows(layout, y, selected, ink(skin.normal()), &mut out);
            }
        } else if let Some(text) = value {
            out.push(Draw::Text {
                x: skin.value_right(),
                y,
                scale: row_scale,
                // A switched-off row fades from the row's ink, not from the value's own dim,
                // so its name and its value read the same.
                color: if off {
                    ink(if selected {
                        skin.selected()
                    } else {
                        skin.normal()
                    })
                } else if selected
                    && entry.is_adjustable()
                    && !inert
                    && menu.unavailable(entry).is_none()
                {
                    skin.selected()
                } else {
                    DIMMED
                },
                border: None,
                align: Align::Right,
                text,
                wrap_width: None,
            });
        }
    }

    // The selected row's own subtitle, where a title's skin measured where one
    // goes - `Skin::help_text` is `None` on every title but Pulse. Only drawn
    // when the selected row is actually on screen: it always is in practice,
    // since `Menu::scroll` keeps the selection inside the window, but this is the
    // same defensive bound the rows above and the note below already apply to
    // their own row.
    //
    // A settings screen authors no help line and its rows are closer than the
    // offset, so there it goes under the rows, wrapped between the margins, and
    // gives way to a note (`docs/ui/menus-original.md`, "Where the help line
    // goes on a settings page").
    //
    // A page with detail lines under its rows (`Menu::set_lines_below`) draws it
    // on every title, under the last of them ([`help_under_lines`]).
    let selected_row = menu.selected();
    if menu.is_solo() {
        return out;
    }
    if let Some(help) = help_under_lines(menu, skin, measure) {
        out.push(help.text(margin_x, 0.0));
        if let Some(glow) = skin.glow() {
            out.push(Draw::GlowText { value: glow.help });
        }
    } else if menu.lines_below() == 0
        && let (Some(subtitle), Some(Some(text))) =
            (skin.help_text(), page.subtitles.get(selected_row))
        && (first..first + visible).contains(&selected_row)
        && !(settings.is_some() && noted.is_some())
    {
        let (y, width) = match settings {
            Some(_) => (
                column(menu, skin, frame).below(skin),
                Some(skin.space().size.0 - 2.0 * margin_x),
            ),
            None => (
                first_row_y + (selected_row - first) as f32 * row_height + subtitle.offset_y,
                None,
            ),
        };
        // `Default`-role, not the row face this column otherwise draws in -
        // see `oag_title::HelpText::scale`'s own doc for why the atlas
        // changed under this widget rather than its scale.
        out.push(
            Draw::in_role(
                Some(crate::language::roles::DEFAULT),
                margin_x,
                y,
                subtitle.scale,
                subtitle.color,
                Align::Left,
                text.clone(),
            )
            .wrapped_within(width),
        );
        if let Some(glow) = skin.glow() {
            out.push(Draw::GlowText { value: glow.help });
        }
    }

    // Under the last row *drawn* rather than at a fixed height, so it sits with
    // the page it belongs to instead of floating away from a short one - and so
    // a scrolled page puts it under the window rather than off the bottom.
    if let Some(message) = noted {
        let at = [margin_x - 18.0, column(menu, skin, frame).below(skin)];
        out.push(message_note(menu, skin, at, row_scale, &message, measure));
    }

    out
}

/// How far below the last detail line's top a help line under the lines starts, in row
/// pitches. **Chosen, not measured.**
const HELP_UNDER_LINE: f32 = 1.2;

/// [`HELP_UNDER_LINE`] on a title whose own help line is measured (Pulse), where the
/// ticker stands closer under the lines. **Chosen, not measured.**
const HELP_UNDER_MEASURED: f32 = 0.85;

/// How far a help line's box reaches past the lines' columns, in the title's own units.
/// **Chosen, not measured.**
const HELP_BOX_INSET: f32 = 12.0;

/// Where [`draw`] lays the rows of the page on screen.
pub(super) struct Column {
    first_y: f32,
    pitch: f32,
    shown: usize,
}

impl Column {
    /// The last row on screen's line top, `None` on a page with no rows.
    pub(super) fn last_top(&self) -> Option<f32> {
        let last = self.shown.checked_sub(1)?;
        Some(self.first_y + last as f32 * self.pitch)
    }

    /// Where a line that belongs under the rows starts.
    pub(super) fn below(&self, skin: &Skin) -> f32 {
        self.first_y + self.shown as f32 * self.pitch + skin.message_gap()
    }
}

/// The [`Column`] of `menu`'s page, off the same figures [`draw`] reads.
pub(super) fn column(menu: &Menu, skin: &Skin, frame: &super::Frame) -> Column {
    let settings = settings_for(menu, frame);
    Column {
        first_y: settings.map_or_else(|| skin.first_row_y(), |layout| layout.first_y),
        pitch: settings.map_or_else(|| skin.row_pitch(), |layout| layout.pitch),
        shown: menu
            .page()
            .entries
            .len()
            .saturating_sub(menu.scroll())
            .min(menu.visible_rows()),
    }
}

/// The settings layout in force for `menu`'s current page, when the page is
/// one the title draws that way.
fn settings_for<'a>(
    menu: &Menu,
    frame: &'a super::Frame,
) -> Option<&'a super::frame::settings::Layout> {
    frame
        .settings
        .as_ref()
        .filter(|layout| layout.draws(&menu.page().id))
}

/// The font role a settings page's text draws in - the role its title names,
/// which is where [`super::frame::settings::Layout::spec`]'s font lives.
fn face_role(skin: &Skin, layout: &super::frame::settings::Layout) -> Option<&'static str> {
    skin.title_font()
        .filter(|role| role.eq_ignore_ascii_case(layout.spec.font))
}

fn rule_y(draw: &Draw) -> Option<f32> {
    match draw {
        Draw::GradientFill { rect, .. } | Draw::Fill { rect, .. } => Some(rect[1]),
        _ => None,
    }
}

fn shift_rule_y(draw: &Draw, dy: f32) -> Draw {
    match draw.clone() {
        Draw::GradientFill {
            mut rect,
            left,
            right,
        } => {
            rect[1] += dy;
            Draw::GradientFill { rect, left, right }
        }
        Draw::Fill { mut rect, color } => {
            rect[1] += dy;
            Draw::Fill { rect, color }
        }
        other => other,
    }
}

/// Emits the screen's authored rules down to the one under the last of `shown` rows, and
/// extends them at `layout.pitch` when the rows reach past the last authored rule.
fn push_settings_rules(layout: &super::frame::settings::Layout, shown: usize, out: &mut Vec<Draw>) {
    let Some(first_y) = layout.rules.iter().filter_map(rule_y).reduce(f32::min) else {
        return;
    };
    let Some(last_y) = layout.rules.iter().filter_map(rule_y).reduce(f32::max) else {
        return;
    };
    let template: Vec<&Draw> = layout
        .rules
        .iter()
        .filter(|d| rule_y(d).is_some_and(|y| (y - first_y).abs() < 0.5))
        .collect();
    let needed_end = first_y + shown as f32 * layout.pitch;
    let under_rows = |rule: &&Draw| rule_y(rule).is_none_or(|y| y <= needed_end + 0.5);
    out.extend(layout.rules.iter().filter(under_rows).cloned());
    let mut y = last_y + layout.pitch;
    while y <= needed_end + 0.5 {
        for draw in &template {
            out.push(shift_rule_y(draw, y - first_y));
        }
        y += layout.pitch;
    }
}

/// Whether `entry` draws something in the value column.
fn has_value(entry: &Entry, menu: &Menu) -> bool {
    matches!(entry, Entry::Binding { .. }) || menu.shown(entry).is_some()
}

/// A stepping row's two arrows: the lit halo first on the focused row, then
/// the plain pair, left and right, in the page's ink. Nothing when the sheet
/// did not carry the texture.
fn step_arrows(
    layout: &super::frame::settings::Layout,
    y: f32,
    focused: bool,
    ink: [f32; 4],
    out: &mut Vec<Draw>,
) {
    let Some(art) = layout.arrows else {
        return;
    };
    let rects = layout.arrow_rects(y);
    if focused {
        let (dx, dy) = layout.spec.glow_inset;
        for ((rect, glow), drawn) in rects.iter().zip(art.glow).zip(layout.spec.arrow_glow) {
            out.push(Draw::Sprite {
                rect: [rect[0] + dx, rect[1] + dy, drawn[2], drawn[3]],
                uv: glow,
                color: ink,
            });
        }
    }
    for (rect, uv) in rects.into_iter().zip(art.plain) {
        out.push(Draw::Sprite {
            rect,
            uv,
            color: ink,
        });
    }
}

/// The two blocks of one HD list row, at the row's own focus: `[x, y,
/// width, height]` each, in the grid being drawn in.
///
/// **The one place the row's geometry is written**, read by
/// [`draw_list_rows`] for the boxes it paints and by [`regions`] for the
/// rects a pointer is tested against - so the two cannot disagree about
/// where a row is, which is the drift `rows.rs` already guards against
/// between `Menu::scroll` and the skin.
struct ListRow {
    /// The row's top, the label block's and the value block's alike.
    y: f32,
    label: [f32; 4],
    /// The value block, grown by `focus` toward its focused width.
    value: [f32; 4],
    /// How far the row's text and arrows drop to stay centred in a block
    /// taller than the authored one; `0.0` at the authored height.
    lift: f32,
}

fn list_row(
    list: &super::skin::List,
    numbers: &oag_title::ListBlocks,
    (sx, sy): (f32, f32),
    first: usize,
    row: usize,
    focus: f32,
) -> ListRow {
    let y = list.y + (row - first) as f32 * list.pitch;
    let height = numbers.height * sy * list.height_scale;
    let lift = (height - numbers.height * sy) * 0.5;
    let label_width = numbers.label_width * sx;
    let value_x = list.x + label_width + numbers.gap * sx;
    let grown = numbers.value_width + (numbers.value_focus_width - numbers.value_width) * focus;
    ListRow {
        y,
        label: [list.x, y, label_width, height],
        value: [value_x, y, grown * sx, height],
        lift,
    }
}

/// Where a list row's two step arrows are drawn: [`super::block::list_arrow_rects`] for the
/// label block at `list_x`.
fn arrow_rects(
    numbers: &oag_title::ListBlocks,
    list_x: f32,
    label_width: f32,
    y: f32,
    scale: (f32, f32),
) -> [[f32; 4]; 2] {
    super::block::list_arrow_rects(numbers, [list_x, y, label_width, 0.0], scale)
}

/// The rects a pointer can land on, for the rows on screen - the same
/// rows, at the same places, [`draw`] just painted them. See
/// [`super::pointer`].
///
/// A text row (both PSP titles) is one band the width of the column, from
/// the margin's marker slot to the value's right edge: there are no arrows
/// to aim at, so the whole row is the target and a click activates it,
/// which on an adjustable row steps it forward the way cross does. An HD
/// list row is its label block and its value block, both activating, plus
/// the two step arrows on a row that has them - the natural target for a
/// `choice` that the original draws them for. The value block is tested
/// at the width it has *right now*, mid-ease included, because that is the
/// box the player sees.
pub(super) fn regions(
    menu: &Menu,
    skin: &Skin,
    frame: &super::Frame,
) -> Vec<super::pointer::Region> {
    use super::pointer::{Part, Region};
    let page = menu.page();
    let visible = menu.visible_rows();
    let first = menu.scroll();
    let mut out = Vec::new();
    if let Some(layout) = settings_for(menu, frame) {
        let band = layout.band_offset();
        let right = skin.value_right();
        for (row, entry) in page.entries.iter().enumerate().skip(first).take(visible) {
            let y = layout.first_y + (row - first) as f32 * layout.pitch;
            out.push(Region {
                row,
                part: Part::Row,
                rect: [
                    layout.label_x,
                    y + band,
                    right - layout.label_x,
                    layout.pitch,
                ],
            });
            if menu.can_toggle(row) {
                out.push(toggle_region(
                    row,
                    right,
                    layout.label_x,
                    y + band,
                    layout.pitch,
                ));
            }
            // The arrows step the way they point, over the whole band's
            // height and a little past the arrow itself - 9 by 10 is a poor
            // target for a finger. Only on a row that steps.
            if menu.offers_arrows(row, entry) && !menu.is_disabled(entry) && layout.arrows.is_some()
            {
                let [left, forward] = layout.arrow_rects(y);
                for (part, arrow) in [(Part::StepBack, left), (Part::StepForward, forward)] {
                    out.push(Region {
                        row,
                        part,
                        rect: [arrow[0], y + band, arrow[2], layout.pitch],
                    });
                }
            }
        }
        return out;
    }
    match (skin.blocks(), skin.list(), frame.blocks) {
        (Some(blocks), Some(list), Some(art)) => {
            let (sx, sy) = skin.theirs_scale();
            let numbers = blocks.list;
            for (row, entry) in page.entries.iter().enumerate().skip(first).take(visible) {
                let geometry = list_row(&list, &numbers, (sx, sy), first, row, menu.focus_of(row));
                out.push(Region {
                    row,
                    part: Part::Row,
                    rect: geometry.label,
                });
                // A value block only where a value is drawn - the same rows
                // `draw_list_rows` gives one, which is every row with
                // something to show in it.
                let has_value = matches!(entry, Entry::Binding { .. }) || entry.value().is_some();
                if has_value {
                    out.push(Region {
                        row,
                        part: if menu.can_toggle(row) {
                            Part::StepForward
                        } else {
                            Part::Row
                        },
                        rect: geometry.value,
                    });
                }
                if has_value && menu.offers_arrows(row, entry) && art.arrow.is_some() {
                    let [left, right] = arrow_rects(
                        &numbers,
                        list.x,
                        geometry.label[2],
                        geometry.y + geometry.lift,
                        (sx, sy),
                    );
                    out.push(Region {
                        row,
                        part: Part::StepBack,
                        rect: left,
                    });
                    out.push(Region {
                        row,
                        part: Part::StepForward,
                        rect: right,
                    });
                }
            }
        }
        _ => {
            let margin_x = skin.menu_x();
            let row_height = skin.row_pitch();
            let first_row_y = skin.first_row_y();
            // From the marker's slot (`margin_x - 18.0`, where a `!` goes) to
            // the value column's right edge - the same two x's the text is
            // drawn between.
            let left = margin_x - 18.0;
            let width = (skin.value_right() - left).max(0.0);
            for row in (first..page.entries.len()).take(visible) {
                let y = first_row_y + (row - first) as f32 * row_height;
                out.push(Region {
                    row,
                    part: Part::Row,
                    rect: [left, y, width, row_height],
                });
                if menu.can_toggle(row) {
                    out.push(toggle_region(row, skin.value_right(), left, y, row_height));
                }
            }
        }
    }
    out
}

/// The share of a bare-text row its right-hand ON/OFF column takes: a click there toggles a
/// list item, a click on the rest of the row opens it (see `items.rs`).
const TOGGLE_COLUMN: f32 = 0.22;

/// The toggle target of list item `row`, whose row spans `left` to `right` from `y`, `height`
/// tall.
fn toggle_region(row: usize, right: f32, left: f32, y: f32, height: f32) -> super::pointer::Region {
    let width = (right - left).max(0.0) * TOGGLE_COLUMN;
    super::pointer::Region {
        row,
        part: super::pointer::Part::StepForward,
        rect: [right - width, y, width, height],
    }
}
