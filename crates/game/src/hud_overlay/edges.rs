//! The overlay's layouts moved to the edges of a screen, or a split view, taller than the
//! title's grid (`oag_hud::anchor`, `docs/ui/hud.md`, "The HUD on a screen taller than its
//! grid"). Redone when a shape changes, always from the authored layout.

use oag_hud::anchor::{self, Anchors};
use oag_hud::{Context, Frame, Layout, Placement};
use oag_render::viewport::Cut;

use super::{Overlay, ViewDraw};

/// One view's layouts at its edges, and the screen they were moved for.
pub(super) struct SplitFit {
    key: (usize, Cut, (f32, f32, f32, f32), bool),
    views: Vec<ViewFit>,
}

struct ViewFit {
    /// The view in the layouts' grid, what its `Placement` clips to.
    clip: [f32; 4],
    /// The whole-screen layout, and how far it moved.
    whole: Option<(Layout, f32)>,
    /// This slot's authored split layout, and how far it moved.
    authored: Option<(Layout, f32)>,
}

impl Overlay {
    /// Moves the layout's top and bottom widgets to the edges of a screen showing `viewport`,
    /// when its shape has changed them. Before the safe area, which scales about the centre:
    /// divided by it here, so the widget moves by the screen's own margin.
    pub(crate) fn fit(&mut self, viewport: (f32, f32, f32, f32)) {
        let margin = anchor::margin(self.space, (viewport.2, viewport.3)) / self.safe_area_scale;
        self.fit_to(margin);
    }

    fn fit_to(&mut self, margin: f32) {
        if margin == self.margin {
            return;
        }
        self.margin = margin;
        self.layout = if margin > 0.0 {
            self.anchors
                .reflow(&self.authored, whole(self.space.size), margin)
        } else {
            self.authored.clone()
        };
    }

    /// How far the screen reaches beyond the grid, in the grid's units.
    pub(super) fn screen_margin(&self) -> f32 {
        self.margin * self.safe_area_scale
    }

    /// The move [`Self::fit`] gave the widgets of the edge `rect` hangs from, for what the HUD
    /// draws outside its layout.
    pub(super) fn edge_shift(&self, rect: [f32; 4]) -> Placement {
        let edge = self.anchors.edge("", rect, whole(self.space.size));
        shift(edge.direction() * self.margin)
    }

    /// Readies the layouts of a split of `count` views. A screen no taller than the grid moves
    /// nothing, whatever its views' own shapes.
    pub(super) fn fit_views(&mut self, count: usize, cut: Cut, viewport: (f32, f32, f32, f32)) {
        self.fit_to(0.0);
        let columns = oag_hud::split_family(
            self.split.as_ref(),
            self.split_columns.as_ref(),
            cut == Cut::Vertical,
        );
        let key = (count, cut, viewport, columns.is_some());
        if self.split_fit.as_ref().is_some_and(|fit| fit.key == key) {
            return;
        }
        let tall = anchor::margin(self.space, (viewport.2, viewport.3)) > 0.0;
        let covering = self.space.covering((viewport.2 as u32, viewport.3 as u32));
        let per = (viewport.2 / covering[2], viewport.3 / covering[3]);
        let origin = (
            viewport.0 - covering[0] * per.0,
            viewport.1 - covering[1] * per.1,
        );
        let views = oag_render::viewport::layout(count, viewport, cut)
            .into_iter()
            .enumerate()
            .filter(|_| tall)
            .map(|(slot, (x, y, w, h))| {
                let moved = |layout: &Layout, anchors: &Anchors, area: [f32; 4]| {
                    let margin = anchor::margin(anchor::region(self.space, area), (w, h));
                    (margin > 0.0).then(|| (anchors.reflow(layout, area, margin), margin))
                };
                ViewFit {
                    clip: [
                        (x - origin.0) / per.0,
                        (y - origin.1) / per.1,
                        w / per.0,
                        h / per.1,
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
            let near = |a: f32, b: f32| (a - b).abs() < 0.5;
            let Some((slot, fitted)) = fit.views.iter().enumerate().find(|(_, fitted)| {
                fitted
                    .clip
                    .iter()
                    .zip(view.placement.clip)
                    .all(|(a, b)| near(*a, b))
            }) else {
                continue;
            };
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
                grid.1 += 2.0 * margin;
                view.placement.offset[1] -= margin * view.placement.scale;
            } else {
                view.cx = Context { layout, ..view.cx };
            }
        }
    }
}

/// The slot's `hud-text` and `hud-icon` items, anchored to a screen reaching `margin` beyond
/// the `grid` above and below.
pub(super) fn append_items(
    frame: &mut Frame,
    cx: &Context<'_>,
    items: &oag_hud::ext_draws::Outputs,
    grid: (f32, f32),
    margin: f32,
) {
    if margin <= 0.0 {
        oag_hud::ext_draws::append(frame, cx, items, grid);
        return;
    }
    let mut mine = Frame::default();
    oag_hud::ext_draws::append(&mut mine, cx, items, (grid.0, grid.1 + 2.0 * margin));
    let mut mine = mine.into_placed(&shift(-margin));
    mine.spans.clear();
    frame.extend(mine);
}

fn whole(size: (f32, f32)) -> [f32; 4] {
    [0.0, 0.0, size.0, size.1]
}

fn shift(down: f32) -> Placement {
    Placement {
        scale: 1.0,
        offset: [0.0, down],
        clip: [-1.0e9, -1.0e9, 2.0e9, 2.0e9],
    }
}
