//! One page's draws split by what a page change may move, and the shape of
//! that change.
//!
//! Moved out of `menu.rs` whole on 2026-09-14, no behaviour change: that
//! file is baselined by `scripts/check-file-size.py` and the blocks' focus
//! state had pushed it past its ceiling. This was the seam it already had -
//! two types and one helper that [`super::draw_list`] hands back and
//! `oag_game`'s menu stage animates, touching nothing else here.

use super::{Frame, Picture, Skin};
use crate::frontend::Draw;
use oag_title::PageZoom;

/// One page's draws, split by what a page change is allowed to move.
///
/// **The split is the original's, not a convenience.** A capture of Pulse
/// changing pages shows the row block scaling up and fading while the top bar
/// and the footer crossfade in place, so a flat list cannot express the
/// transition: something has to say which draws zoom. See
/// `docs/ui/menus-original.md`.
///
/// [`Self::flatten`] puts them back together for a caller that is not
/// animating, in paint order.
#[derive(Debug, Default, Clone)]
pub struct Layers {
    /// The looping movie behind everything. Never moves, never fades.
    pub backdrop: Vec<Draw>,
    /// Framing that stays put across a page change: the screen title.
    pub chrome: Vec<Draw>,
    /// The rows, which are what a page change animates.
    pub body: Vec<Draw>,
    /// How far the window reaches past the grid, applied once by [`Self::flatten`] or
    /// [`Self::zoomed`], whichever comes first. See [`crate::bands`].
    pub reach: crate::bands::Reach,
    /// Whether [`Self::body`] also holds the screen's footer prompts (the widgets of an XML
    /// screen), which then move down with the footer on a taller window.
    pub footer_in_body: bool,
}

impl Layers {
    /// A page's layers with only its backdrop in place: [`Frame::backdrops`]'s
    /// clear, picture and marks, in that function's order, or just the marks
    /// that stay when a parked race shows through (`race_behind`).
    #[must_use]
    pub fn behind(
        skin: &Skin,
        frame: &Frame,
        backdrop: Option<Picture>,
        race_behind: bool,
    ) -> Self {
        Self {
            backdrop: frame.backdrops(
                skin.space(),
                skin.background(),
                backdrop.map(Picture::draw),
                race_behind,
            ),
            reach: skin.reach(),
            ..Self::default()
        }
    }

    /// Moves the chrome to the window's edges, once.
    fn reached(mut self) -> Self {
        let reach = std::mem::take(&mut self.reach);
        reach.layers(self)
    }

    /// Pushes the screen title onto [`Self::chrome`]: the disc's own declared
    /// position, scale, colour and face when the skin has them, the frame's
    /// ink and this build's substitute otherwise.
    pub fn push_title(&mut self, skin: &Skin, frame: &Frame, title: String) {
        self.push_scaled_title(skin, frame, None, title);
    }

    /// [`Self::push_title`] for a page of the menu tree: its heading takes the scale the disc
    /// authors for `page` ([`Frame::heading_scale`]), where it authors one.
    pub fn push_page_title(&mut self, skin: &Skin, frame: &Frame, page: &str, title: String) {
        self.push_scaled_title(skin, frame, frame.heading_scale(page), title);
    }

    fn push_scaled_title(
        &mut self,
        skin: &Skin,
        frame: &Frame,
        authored: Option<f32>,
        title: String,
    ) {
        let (x, y, scale) = skin.title_at();
        let scale = authored.unwrap_or(scale);
        self.chrome.push(Draw::title(
            skin.title_font(),
            x,
            y,
            scale,
            skin.title_color(frame.ink),
            title,
        ));
    }

    /// Every draw, back to front.
    #[must_use]
    pub fn flatten(self) -> Vec<Draw> {
        let reached = self.reached();
        let mut out = reached.backdrop;
        out.extend(reached.chrome);
        out.extend(reached.body);
        out
    }

    /// The body scaled about `origin` and faded to `alpha`.
    ///
    /// This is the whole of the page-change effect. A capture of the original
    /// shows the outgoing page growing and fading while the incoming one grows
    /// into place from smaller and fades in, with the chrome crossfading where
    /// it stands - so one function, called twice with different arguments,
    /// covers both halves.
    ///
    /// Only [`Self::body`] moves. The backdrop is a looping movie that runs
    /// across page changes untouched, and the chrome is what the capture shows
    /// staying put.
    #[must_use]
    pub fn zoomed(self, origin: (f32, f32), scale: f32, alpha: f32) -> Self {
        let mut this = self.reached();
        for draw in &mut this.body {
            // Text keeps the resting page's layout and is scaled once laid out
            // ([`Draw::Magnified`]); everything else scales as it stands.
            if draw.is_text() {
                draw.fade(alpha);
                *draw = draw.clone().magnified(origin, scale);
            } else {
                draw.zoom(origin, scale, alpha);
            }
        }
        for draw in &mut this.chrome {
            // Faded but not moved, which is the split the capture shows.
            fade(draw, alpha);
        }
        this
    }
}

/// Multiplies one draw's alpha, leaving it where it is.
fn fade(draw: &mut Draw, alpha: f32) {
    draw.fade(alpha);
}

/// How a page change looks, in the terms [`Layers::zoomed`] takes.
///
/// **Measured, then rounded.** A capture of Pulse going from `Main Menu` to
/// `Grid Selection` puts the outgoing page at scale 1.19 six frames into a
/// thirteen-frame transition and gone by the end, so it is still growing when
/// it disappears; extrapolating the measured steps to the full duration gives
/// roughly 1.5. The incoming page comes *from* smaller by the same argument
/// run backwards. Alpha holds for the first two frames and then falls.
///
/// See `docs/ui/menus-original.md` for the frame-by-frame table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    /// Where the zoom is centred, in the 480x272 space.
    ///
    /// Solving the measured positions puts this near the content block's own
    /// centre rather than the screen's - confidence 55, so it is deliberately
    /// approximate. See the doc page.
    pub origin: (f32, f32),
    /// What the outgoing page has grown to by the time it is gone.
    pub out_scale: f32,
    /// What the incoming page grows from.
    pub in_scale: f32,
}

/// Which way through the tree a page change went.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    /// Into a page, or across to another.
    #[default]
    Forward,
    /// Back to the page under.
    Back,
}

/// Where one half of a page change stands: the zoom about [`Transition::origin`] and the alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub scale: f32,
    pub alpha: f32,
}

impl Transition {
    /// The page being left and the page arriving, in that order, as a draw `back` seconds short of
    /// `tween`'s last step shows them.
    ///
    /// Under [`PageZoom::Measured`] a [`Step::Back`] plays the zoom in reverse: the page left is
    /// the deeper one and the one arriving comes down from past the screen. The alpha follows the
    /// role (left fades out, arriving fades in) either way.
    #[must_use]
    pub fn poses(
        &self,
        tween: &crate::anim::Tween,
        back: f32,
        step: Step,
        zoom: PageZoom,
    ) -> (Pose, Pose) {
        let t = tween.eased_back(back);
        let (leaving, arriving) = match zoom {
            PageZoom::None => (1.0, 1.0),
            PageZoom::Assumed => (
                1.0 + (self.out_scale - 1.0) * t,
                self.in_scale + (1.0 - self.in_scale) * t,
            ),
            PageZoom::Measured {
                leaving,
                arriving_from,
            } => {
                let progress = tween.progress_back(back);
                let at = |progress: f32| {
                    (
                        sample(leaving, progress),
                        arriving_from + (1.0 - arriving_from) * progress,
                    )
                };
                match step {
                    Step::Forward => at(progress),
                    Step::Back => {
                        let (shallow, deep) = at(1.0 - progress);
                        (deep, shallow)
                    }
                }
            }
        };
        (
            Pose {
                scale: leaving,
                alpha: 1.0 - t,
            },
            Pose {
                scale: arriving,
                alpha: t,
            },
        )
    }
}

/// `curve` at `progress`, its knots at each multiple of `1 / curve.len()` and held after the
/// last: the page it describes is gone by the end of the change.
fn sample(curve: &[f32], progress: f32) -> f32 {
    let at = (progress * curve.len() as f32).clamp(0.0, curve.len() as f32 - 1.0);
    let index = at as usize;
    let next = curve.get(index + 1).unwrap_or(&curve[index]);
    curve[index] + (next - curve[index]) * (at - index as f32)
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            origin: (150.0, 127.0),
            out_scale: 1.5,
            in_scale: 0.7,
        }
    }
}
