//! The start's two word widgets, `ReadyText` and `GoText`: authored in the layout
//! with no string of their own, written by the title's countdown
//! (`docs/ghidra/functions/psp-pure-usa/ready-go.md`).

use oag_ui::frontend::{Align, Draw};

use crate::draw::{Context, Frame, lit_colour, outline_colour, text_shadow};
use crate::text_rules::top_edge;
use crate::{Font, Label};

/// What one of the words says this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartWord<'a> {
    /// The widget's name.
    pub widget: &'a str,
    /// The glyphs shown so far.
    pub text: &'a str,
    /// The whole word's width at scale 1, for a word typed in place: the glyphs
    /// shown start where the finished word does. `None` centres `text`.
    pub typed_width: Option<f32>,
    /// Over the widget's own colour.
    pub alpha: f32,
    /// Replaces the layout's `Scale`.
    pub scale: f32,
}

/// Where a word is placed: `x` and `y` of the widget and the scale of the view
/// it is in, all over the layout's own grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordPlace {
    pub x: f32,
    pub y: f32,
    pub fit: f32,
}

/// Appends `word` to `frame` in the widget's own face, colour and border, at
/// `place` (given the widget). Draws nothing where the layout lacks the widget.
pub fn append(
    frame: &mut Frame,
    cx: &Context<'_>,
    word: &StartWord<'_>,
    place: impl FnOnce(&Label) -> WordPlace,
) {
    let Some(label) = cx.layout.label(word.widget) else {
        return;
    };
    let at = place(label);
    let scale = word.scale * at.fit;
    let line_height = match label.font {
        Font::Small => cx.small_line_height,
        Font::Default => cx.default_line_height,
        Font::Skin => cx.skin_line_height,
        Font::Hud => cx.hud_line_height,
    };
    let sized = Label {
        y: at.y,
        scale,
        ..label.clone()
    };
    let (x, align) = match word.typed_width {
        Some(width) => (at.x - width * scale * 0.5, Align::Left),
        None => (at.x, Align::Centre),
    };
    let mut color = lit_colour(cx, label.color);
    color[3] *= word.alpha;
    let mut border = outline_colour(cx, label.border.unwrap_or(cx.default_border));
    border[3] *= word.alpha;
    let draw = Draw::Text {
        x,
        y: top_edge(cx.art, &sized, line_height),
        scale,
        color,
        border: Some(border),
        align,
        text: word.text.to_string(),
        wrap_width: None,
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
