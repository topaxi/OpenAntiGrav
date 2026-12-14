//! Scrolling a menu row's value when it is too wide to read.
//!
//! Every other title with a PC-shaped options screen does this for a device
//! name or a resolution string too long for its column - Pulse never had to,
//! because it never had a value column at all (see `menu::VALUE_RIGHT`). So
//! this is entirely ours, and it is a post-process over [`menu::draw_list`]'s
//! finished [`Draw`] list rather than a change to that function: identifying
//! the one row to scroll needs nothing [`Menu`] does not already expose
//! through its own public API (`page`, `selected`, `scroll`), and keeping
//! this separate keeps `menu.rs` and `frontend.rs` - both already at the
//! ceiling `scripts/check-file-size.py` freezes them at - untouched by a
//! feature the disc's own menus never needed.
//!
//! [`Timer`] is the clock; [`focus`] says which row it is timing; [`apply`]
//! slides that row's text and reports where to clip it. The clip itself is
//! `Renderer::push_text`'s job, not this module's: sliding a whole glyph past
//! the box edge is only half-visible for part of a frame, and drawing that
//! honestly needs the glyph's own quad trimmed, which needs the font atlas
//! this module deliberately never touches. See `crate::render`.

use oag_ui::frontend::{Align, Draw};
use oag_ui::menu::{Menu, Skin};

/// The least room a row's value gets before it starts scrolling; on the bare-text rows a
/// value also has the room its own label leaves free (see [`apply`]).
///
/// **Ours**, picked the same way `menu::VALUE_RIGHT` was: nothing on the disc
/// states a value column's width, because the disc has no value column.
pub const MIN_WIDTH: f32 = 200.0;

/// Which row's value is being scrolled, and for how long it has been.
///
/// Lives on the stage that owns the tick (`MenuStage`), not on [`Menu`]
/// itself: `Menu` is a pure input-in, events-out state machine with no clock
/// of any kind - see its own module docs - and this is a clock, for the same
/// reason `anim::Tween` lives beside the page-change code that drives it
/// rather than inside `Menu`.
#[derive(Debug, Default)]
pub struct Timer {
    on: Option<(String, usize, String)>,
    elapsed: f32,
}

impl Timer {
    /// Advances the clock by `dt`, resetting it to zero whenever `focus`
    /// names a different row - or the same row holding a different value,
    /// which happens every time a player adjusts the very row they are
    /// reading. Without the value in the key, cycling to a new adapter would
    /// carry on scrolling mid-string instead of starting the new name from
    /// the beginning.
    pub fn tick(&mut self, dt: f32, focus: Option<(String, usize, String)>) {
        if focus != self.on {
            self.on = focus;
            self.elapsed = 0.0;
        }
        self.elapsed += dt.max(0.0);
    }

    /// How long the current row has held focus.
    #[must_use]
    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }
}

/// The row a value marquee should be scrolling, if any: the selected row,
/// keyed by its page, index and current value so a change to any of the
/// three restarts [`Timer`]. `None` for a row with nothing adjustable to
/// show - a submenu, a disabled row, a binding - which is exactly the set
/// `menu::draw_list` itself declines to draw in the selected colour.
#[must_use]
pub fn focus(menu: &Menu) -> Option<(String, usize, String)> {
    let page = menu.page();
    let row = menu.selected();
    let entry = page.entries.get(row)?;
    if !entry.is_adjustable() || menu.is_disabled(entry) {
        return None;
    }
    Some((page.id.clone(), row, entry.value()?.to_string()))
}

/// The clock's key for the selected row of any page: unlike [`focus`] it names a row with
/// nothing adjustable too, because a label scrolls whatever the row is.
#[must_use]
pub fn row_key(menu: &Menu) -> Option<(String, usize, String)> {
    let page = menu.page();
    let row = menu.selected();
    let entry = page.entries.get(row)?;
    Some((
        page.id.clone(),
        row,
        entry.value().map(|v| v.to_string()).unwrap_or_default(),
    ))
}

/// Fixes up every overflowing value and label (only the selected row's label moves), and says where
/// to clip each one that is scrolling - `(draw index, left, right)`, for `Renderer::render`.
///
/// **Every overflowing value is fixed, not only the selected one.** The bug
/// this module exists for - a long adapter name burying its own label - is
/// there whether or not the cursor happens to be on that row; a marquee that
/// only ever touched the focused row would leave every *other* row exactly
/// as broken as before the moment a player looked away from it. So a row
/// that overflows but is not focused gets a static excerpt instead of
/// motion: its tail, cut to the value's room the same way the scrolling row
/// eventually reads at rest, just never animated - nothing here should catch
/// a player's eye that they are not currently adjusting.
///
/// **A value overflows only past its room**: on the bare-text rows, the value column's edge
/// back to [`label_gap`] after the row's own label, and never less than [`MIN_WIDTH`] (a
/// long label gives way to the value's floor). A skin with row blocks (Wipeout HD's list)
/// keeps [`MIN_WIDTH`], its values sitting in boxes of their own.
///
/// **A label is different: only the selected row's moves.** Every label
/// that is too wide is clipped to the room between the margin and its row's
/// value ([`label_gap`] short of it), or the value column's edge on a row
/// with no value; the selected one also slides along that room. A label
/// that fits is left exactly as `menu::draw_list` drew it. Only the bare-text idiom has such a label: a title whose
/// skin carries row blocks (Wipeout HD's list) is left alone.
///
/// Every row whose value already fits is left exactly as `menu::draw_list`
/// drew it - `Align::Right` against the same edge it always drew against -
/// which is what makes a row that stops overflowing (a shorter adapter name
/// chosen, a narrower language picked) look identical to one that never did.
///
/// `measure` is `font::measure` behind the same closure indirection
/// `menu::draw_list`'s own `bindings` argument already uses, so this module
/// never has to know what a font atlas is.
#[must_use]
pub fn apply(
    mut list: Vec<Draw>,
    menu: &Menu,
    skin: &Skin,
    measure: &dyn Fn(&str) -> f32,
    elapsed: f32,
) -> (Vec<Draw>, Vec<(usize, f32, f32)>) {
    let selected_in_window = (menu.scroll()..menu.scroll() + menu.visible_rows())
        .contains(&menu.selected())
        .then(|| {
            skin.first_row_y()
                + menu.selected().saturating_sub(menu.scroll()) as f32 * skin.row_pitch()
        });
    let focused_y = focus(menu).and(selected_in_window);
    let label_y = selected_in_window.filter(|_| skin.blocks().is_none());
    let label_ends: Vec<(f32, f32)> = if skin.blocks().is_none() {
        list.iter()
            .filter_map(|draw| row_label(draw, skin))
            .map(|(x, y, scale, text)| (y, x + measure(text) * scale))
            .collect()
    } else {
        Vec::new()
    };
    let mut value_left: Vec<(f32, f32)> = Vec::new();
    let mut clips = Vec::new();
    for (index, draw) in list.iter_mut().enumerate() {
        let Draw::Text {
            x,
            y,
            scale,
            align,
            text,
            ..
        } = draw
        else {
            continue;
        };
        if *align != Align::Right {
            continue;
        }
        let width = measure(text) * *scale;
        let room = label_ends
            .iter()
            .find(|(row_y, _)| *row_y == *y)
            .map_or(MIN_WIDTH, |(_, end)| {
                (*x - (end + label_gap(skin))).max(MIN_WIDTH)
            });
        let overflow = width - room;
        if overflow <= 0.0 {
            value_left.push((*y, *x - width));
            continue;
        }
        let right = *x;
        let left = right - room;
        value_left.push((*y, left));
        if focused_y == Some(*y) {
            // A continuous pixel offset, not a character count: the clip in
            // `Renderer::push_text` trims a glyph's own quad at the box
            // edge, so nothing here needs to land on a character boundary.
            *x = left - oag_ui::anim::marquee_offset(elapsed, overflow);
            *align = Align::Left;
            // The list's own index, not `y`: the label shares this row's
            // `y` with its value, and a clip keyed on `y` alone would have
            // culled every one of the label's glyphs right along with the
            // value's overflow - which is `RENDERER` disappearing outright,
            // not just crowded. `menu_stage.rs` hands this `Vec` straight to
            // `Renderer::render` with nothing in between that would reorder
            // it, so the index still names this same entry there.
            clips.push((index, left, right));
        } else {
            *text = fit_right(text, measure, room / *scale).to_string();
        }
    }
    if skin.blocks().is_none() {
        fit_labels(
            &mut list,
            (label_y, &value_left),
            skin,
            measure,
            elapsed,
            &mut clips,
        );
    }
    (list, clips)
}

/// How far a selected label stops short of its row's value, in the units the rows are laid
/// out in: half a row, so the two never touch.
fn label_gap(skin: &Skin) -> f32 {
    skin.row_pitch() * 0.5
}

/// A bare-text row's label - left-aligned at the menu's margin - as `(x, y, scale, text)`.
fn row_label<'a>(draw: &'a Draw, skin: &Skin) -> Option<(f32, f32, f32, &'a str)> {
    match draw {
        Draw::Text {
            x,
            y,
            scale,
            align: Align::Left,
            text,
            ..
        } if (*x - skin.menu_x()).abs() < 0.5 => Some((*x, *y, *scale, text)),
        _ => None,
    }
}

/// Keeps every bare-text label inside its room, the margin to [`label_gap`] short of its
/// row's value (or the value column's edge on a row with no value): the selected row's label
/// slides along that room when it is wider, every other label is clipped to it at rest, so a
/// long label never runs into its value. `values` holds where each row's value now starts,
/// by row `y`.
fn fit_labels(
    list: &mut [Draw],
    (selected_y, values): (Option<f32>, &[(f32, f32)]),
    skin: &Skin,
    measure: &dyn Fn(&str) -> f32,
    elapsed: f32,
    clips: &mut Vec<(usize, f32, f32)>,
) {
    let left = skin.menu_x();
    for (index, draw) in list.iter_mut().enumerate() {
        let Some((_, row_y, scale, text)) = row_label(draw, skin) else {
            continue;
        };
        let text_width = measure(text) * scale;
        let right = values
            .iter()
            .find(|(y, _)| *y == row_y)
            .map_or(skin.value_right(), |(_, start)| *start - label_gap(skin));
        if right <= left {
            continue;
        }
        // A value that fills its room ends exactly `label_gap` after this label, so allow for
        // rounding there.
        let overflow = text_width - (right - left);
        if overflow <= 0.01 {
            continue;
        }
        if selected_y == Some(row_y)
            && let Draw::Text { x, .. } = draw
        {
            *x = left - oag_ui::anim::marquee_offset(elapsed, overflow);
        }
        clips.push((index, left, right));
    }
}

/// The marquee for the page `menu` is on, in whichever idiom `frame` draws it: the disc's settings
/// layout ([`apply_settings`]) where it covers the page, else the bare rows ([`apply`]).
///
/// `faced` measures a string in a face by role, `plain` in the rows' own face, both at scale 1.
/// The live menus and a still of them both go through here, so they cannot draw different pictures.
#[must_use]
pub fn apply_page(
    list: Vec<Draw>,
    menu: &Menu,
    skin: &Skin,
    frame: &oag_ui::menu::Frame,
    faced: &dyn Fn(Option<&str>, &str) -> f32,
    plain: &dyn Fn(&str) -> f32,
    elapsed: f32,
) -> (Vec<Draw>, Vec<(usize, f32, f32)>) {
    match frame
        .settings
        .as_ref()
        .filter(|layout| layout.draws(&menu.page().id))
    {
        Some(layout) => apply_settings(list, menu, skin, layout, faced, elapsed),
        None => apply(list, menu, skin, plain, elapsed),
    }
}

/// Clips every overflowing label and value on a settings-layout page to its
/// column and scrolls the focused row's overflowing text with [`marquee_offset`].
///
/// A label's room ends at its row's left step arrow; on a row that draws none it ends
/// [`label_gap`] short of the value, or at the value column's edge with no value either. Only the
/// rows' own text is touched: a line drawn between rows (the row's help text) keeps its width.
#[must_use]
pub fn apply_settings(
    mut list: Vec<Draw>,
    menu: &Menu,
    skin: &Skin,
    layout: &oag_ui::menu::SettingsLayout,
    measure: &dyn Fn(Option<&str>, &str) -> f32,
    elapsed: f32,
) -> (Vec<Draw>, Vec<(usize, f32, f32)>) {
    let selected_row = menu.selected();
    let focused_y = (menu.scroll()..menu.scroll() + menu.visible_rows())
        .contains(&selected_row)
        .then(|| layout.first_y + selected_row.saturating_sub(menu.scroll()) as f32 * layout.pitch);
    let focused_adjustable = focus(menu).is_some();
    let label_left = layout.label_x;
    let label_right = layout.arrow_rects(layout.first_y)[0][0] + layout.spec.glow_inset.0;
    let value_left = layout.value_x;
    let value_right = skin.value_right();

    let valued: Vec<f32> = list
        .iter()
        .filter_map(|draw| match draw {
            Draw::FacedText { x, y, .. } if (*x - value_left).abs() < 0.5 => Some(*y),
            _ => None,
        })
        .collect();
    let page = menu.page();
    let shown = menu.scroll()..(menu.scroll() + menu.visible_rows()).min(page.entries.len());
    let row_at = |y: f32| {
        shown.clone().find(|row| {
            let top = layout.first_y + (row - menu.scroll()) as f32 * layout.pitch;
            (top - y).abs() < 0.5
        })
    };

    let mut clips = Vec::new();
    for (index, draw) in list.iter_mut().enumerate() {
        let Draw::FacedText {
            role,
            x,
            y,
            scale,
            align: Align::Left,
            text,
            ..
        } = draw
        else {
            continue;
        };
        let Some(row) = row_at(*y) else {
            continue;
        };
        let (left, right, can_scroll) = if (*x - label_left).abs() < 0.5 {
            let entry = &page.entries[row];
            let arrows = layout.arrows.is_some()
                && menu.offers_arrows(row, entry)
                && !menu.is_disabled(entry);
            let right = if arrows {
                label_right
            } else if valued.contains(y) {
                value_left - label_gap(skin)
            } else {
                value_right
            };
            (label_left, right, focused_y == Some(*y))
        } else if (*x - value_left).abs() < 0.5 {
            (
                value_left,
                value_right,
                focused_y == Some(*y) && focused_adjustable,
            )
        } else {
            continue;
        };
        let budget = right - left;
        if budget <= 0.0 {
            continue;
        }
        let overflow = measure(Some(role), text) * *scale - budget;
        if overflow <= 0.0 {
            continue;
        }
        clips.push((index, left, right));
        if can_scroll {
            *x = left - oag_ui::anim::marquee_offset(elapsed, overflow);
        }
    }
    (list, clips)
}

/// The longest suffix of `text` whose measured width (at `measure`'s scale of
/// 1) is no more than `budget`.
///
/// Static, not scrolled - a row nobody is reading right now shows its tail
/// and stops there, exactly where the scrolling row rests at the end of its
/// own cycle. `O(n^2)` in `measure` calls, which is fine for a menu row: this
/// runs on at most a handful of characters, once a frame, for rows that are
/// not the one actually animating.
fn fit_right<'a>(text: &'a str, measure: &dyn Fn(&str) -> f32, budget: f32) -> &'a str {
    text.char_indices()
        .find(|(i, _)| measure(&text[*i..]) <= budget)
        .map_or("", |(i, _)| &text[i..])
}

#[cfg(test)]
mod tests;
