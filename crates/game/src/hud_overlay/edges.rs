//! The overlay's layouts moved to the edges of a screen, or a split view, taller than the
//! title's grid, and by the HUD WIDTH and HUD HEIGHT rows (`oag_hud::anchor`, `docs/ui/hud.md`,
//! "The HUD on a screen taller than its grid" and "HUD WIDTH and HUD HEIGHT"). Redone when a
//! shape or a row changes, always from the authored layout.

use oag_hud::anchor::{self, Anchors, Span};
use oag_hud::{Context, Frame, Layout, Placement};
use oag_render::viewport::Cut;

use super::{Overlay, ViewDraw};

/// What a split view's layouts were moved for: seat count, cut, viewport, which of the two
/// layouts it has, and the rows.
type FitKey = (usize, Cut, (f32, f32, f32, f32), [bool; 2], Span);

/// One view's layouts at its edges, and the screen they were moved for.
pub(super) struct SplitFit {
    key: FitKey,
    views: Vec<ViewFit>,
}

struct ViewFit {
    /// The share of its view a pinned piece spans, `[across, down]`.
    spread: [f32; 2],
    /// The whole-screen layout, and how far it moved.
    whole: Option<(Layout, [f32; 2])>,
    /// This slot's authored split layout, and how far it moved.
    authored: Option<(Layout, [f32; 2])>,
}

impl Overlay {
    /// Moves the layout's widgets for a screen showing `viewport`, when its shape or a row has
    /// changed them. Before the safe area, which scales about the centre: a move out past the
    /// grid is divided by it here, so the widget moves by the screen's own margin, and a move
    /// in is not, so the safe area shrinks the pulled-in HUD whole and no two groups meet.
    pub(crate) fn fit(&mut self, viewport: (f32, f32, f32, f32)) {
        let target = (viewport.2, viewport.3);
        let [x, y] = self.span.for_list(self.listed).margins(self.space, target);
        // The warp runs over the screen, or over a HUD spread wider than the grid.
        self.screen = [x.max(0.0), anchor::vertical_margin(self.space, target)];
        let out = |m: f32| {
            if m > 0.0 { m / self.safe_area_scale } else { m }
        };
        self.fit_to([out(x), out(y)]);
    }

    fn fit_to(&mut self, margin: [f32; 2]) {
        if margin == self.margin && self.listed == self.fitted_listed {
            return;
        }
        self.margin = margin;
        self.fitted_listed = self.listed;
        self.layout = if margin == [0.0; 2] {
            self.authored.clone()
        } else {
            self.anchors
                .reflow(&self.authored, whole(self.space.size), margin, self.listed)
        };
    }

    /// How far the warp's screen reaches beyond the grid, `[across, down]` in grid units.
    pub(super) fn screen_margin(&self) -> [f32; 2] {
        self.screen
    }

    /// The move [`Self::fit`] gave the widgets of the edge `rect` hangs from, for what the HUD
    /// draws outside its layout.
    pub(super) fn edge_shift(&self, rect: [f32; 4]) -> Placement {
        shift(
            self.anchors
                .hang("", rect, whole(self.space.size))
                .shift(self.margin, self.listed),
        )
    }

    /// Readies the layouts of a split of `count` views, the rows applied inside each view. With
    /// HUD HEIGHT untouched, a screen no taller than the grid moves nothing down or up,
    /// whatever its views' own shapes.
    pub(super) fn fit_views(&mut self, count: usize, cut: Cut, viewport: (f32, f32, f32, f32)) {
        self.fit_to([0.0; 2]);
        self.screen = [0.0; 2];
        let columns = oag_hud::split_family(
            self.split.as_ref(),
            self.split_columns.as_ref(),
            cut == Cut::Vertical,
        );
        let listed = self.listed;
        let key = (count, cut, viewport, [columns.is_some(), listed], self.span);
        if self.split_fit.as_ref().is_some_and(|fit| fit.key == key) {
            return;
        }
        let tall = anchor::vertical_margin(self.space, (viewport.2, viewport.3)) > 0.0;
        let views = oag_render::viewport::layout(count, viewport, cut)
            .into_iter()
            .enumerate()
            .map(|(slot, (_, _, w, h))| {
                let span = self
                    .span
                    .for_list(listed)
                    .in_view((w, h), (viewport.2, viewport.3));
                let moved = |layout: &Layout, anchors: &Anchors, area: [f32; 4]| {
                    let mut margin = span.margins(anchor::region(self.space, area), (w, h));
                    if span.hud_height.is_none() && !tall {
                        margin[1] = 0.0;
                    }
                    (margin != [0.0; 2])
                        .then(|| (anchors.reflow(layout, area, margin, listed), margin))
                };
                let share = |percent: Option<u8>, lowest: u8| {
                    percent.map_or(1.0, |p| f32::from(p.clamp(lowest, 100)) / 100.0)
                };
                ViewFit {
                    spread: [
                        share(span.hud_width, anchor::MIN_WIDTH),
                        share(span.hud_height, anchor::MIN_HEIGHT),
                    ],
                    whole: moved(&self.authored, &self.anchors, whole(self.space.size)),
                    authored: columns.filter(|_| slot < 2).and_then(|split| {
                        moved(
                            &split.layouts[slot],
                            &split.anchors[slot],
                            split.region(slot),
                        )
                    }),
                }
            })
            .collect();
        self.split_fit = Some(SplitFit { key, views });
    }

    /// Hands each view of `views` its moved layout. A piece of a split-HUD file is pinned to
    /// its view's edges already and is left alone.
    pub(super) fn move_views<'a>(
        &'a self,
        views: &mut [ViewDraw<'a>],
        viewport: (f32, f32, f32, f32),
    ) {
        let Some(fit) = self.split_fit.as_ref().filter(|fit| fit.key.2 == viewport) else {
            return;
        };
        let columns = oag_hud::split_family(
            self.split.as_ref(),
            self.split_columns.as_ref(),
            fit.key.1 == Cut::Vertical,
        );
        for view in views {
            let slot = view.slot;
            let Some(fitted) = fit.views.get(slot) else {
                continue;
            };
            // A split-HUD file's piece is pinned to its view: the rows move its pin.
            for axis in 0..2 {
                view.placement.offset[axis] += (fitted.spread[axis] - 1.0) * view.pinned[axis];
            }
            let shown: &Layout = view.cx.layout;
            let moved = if std::ptr::eq(shown, &self.layout) {
                fitted.whole.as_ref()
            } else if columns
                .and_then(|split| split.layouts.get(slot))
                .is_some_and(|layout| std::ptr::eq(shown, layout))
            {
                fitted.authored.as_ref()
            } else {
                None
            };
            let Some((layout, margin)) = moved else {
                continue;
            };
            if let Some(grid) = view.items.as_mut() {
                grid.0 += 2.0 * margin[0];
                grid.1 += 2.0 * margin[1];
                view.placement.offset[0] -= margin[0] * view.placement.scale;
                view.placement.offset[1] -= margin[1] * view.placement.scale;
            } else {
                view.cx = Context { layout, ..view.cx };
            }
        }
    }
}

/// The slot's `hud-text` and `hud-icon` items, anchored to a HUD reaching `margin` beyond
/// the `grid` on each side.
pub(super) fn append_items(
    frame: &mut Frame,
    cx: &Context<'_>,
    items: &oag_hud::ext_draws::Outputs,
    grid: (f32, f32),
    margin: [f32; 2],
) {
    if margin == [0.0; 2] {
        oag_hud::ext_draws::append(frame, cx, items, grid);
        return;
    }
    let mut mine = Frame::default();
    let spread = (grid.0 + 2.0 * margin[0], grid.1 + 2.0 * margin[1]);
    oag_hud::ext_draws::append(&mut mine, cx, items, spread);
    let mut mine = mine.into_placed(&shift([-margin[0], -margin[1]]));
    mine.spans.clear();
    frame.extend(mine);
}

fn whole(size: (f32, f32)) -> [f32; 4] {
    [0.0, 0.0, size.0, size.1]
}

fn shift(offset: [f32; 2]) -> Placement {
    Placement {
        scale: 1.0,
        offset,
        clip: [-1.0e9, -1.0e9, 2.0e9, 2.0e9],
    }
}
