//! Which screen edges each HUD widget hangs from, and the layout moved toward them or toward
//! the middle (`docs/ui/hud.md`, "The HUD on a screen taller than its grid" and "HUD WIDTH and
//! HUD HEIGHT").
//!
//! The grid is fitted into the screen, so a screen of another shape has a band beside it or
//! above and below. Each widget moves across and down by a margin, or stays. **Position only.**
//!
//! # Groups
//!
//! Each axis is judged alone, by the same rule: across, read left for top. The unit is the authored group: an element carrying `OffsetX`/`OffsetY` and everything under
//! it, or one widget under no such element. A group hangs from the top when its highest widget
//! centre is in the grid's top quarter (a column may run down to four fifths), from the bottom
//! when its lowest is in the bottom quarter and none is in the top one, and otherwise stays - a
//! group reaching from the top quarter to the bottom fifth included. A group is never torn.
//!
//! What stays whatever its place: a widget wholly off the grid or parked at its origin (a
//! placeholder the runtime places), and the indicators that ring the player's craft
//! ([`around_craft`]). An element with no `<Values>` of its own only holds its children and
//! takes no part in a group's extent.

use std::collections::HashMap;

use oag_display::space::{Space, letterbox_in};
use oag_tables::fexml::Node;
use oag_title::hud::span::SpanLimits;

use crate::Layout;

/// The tree a layout was read from, kept for [`Anchors::read`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Authored(Node);

impl Authored {
    /// Keeps `tree`.
    #[must_use]
    pub fn keep(tree: Node) -> Self {
        Self(tree)
    }
}

/// The screen edge a widget keeps its distance from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edge {
    /// The top.
    Top,
    /// Neither: it stays where the grid puts it.
    #[default]
    Middle,
    /// The bottom.
    Bottom,
}

impl Edge {
    /// The way [`reflow`] moves a widget of this edge: `-1` up, `1` down.
    #[must_use]
    pub fn direction(self) -> f32 {
        match self {
            Self::Top => -1.0,
            Self::Middle => 0.0,
            Self::Bottom => 1.0,
        }
    }
}

/// The side of the screen a widget keeps its distance from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    /// The left.
    Left,
    /// Neither.
    #[default]
    Middle,
    /// The right.
    Right,
}

impl Side {
    /// The way [`Anchors::reflow`] moves a widget of this side: `-1` left, `1` right.
    #[must_use]
    pub fn direction(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Middle => 0.0,
            Self::Right => 1.0,
        }
    }
}

/// The two edges a widget hangs from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hang {
    /// Up and down.
    pub edge: Edge,
    /// Left and right.
    pub side: Side,
    /// A top group reaching past the middle of the screen where its list is drawn (an
    /// Eliminator's score list): while the race draws it, the group goes out to the edge and
    /// does not come down into what hangs from the bottom.
    pub column: bool,
    /// Part of the lap-line time gap box, which may stop short of its side
    /// ([`SpanLimits::gap_box_stops`]).
    pub gap_box: bool,
}

impl Hang {
    /// How far a widget of these edges moves, `[across, down]`, for [`Span::margins`].
    /// `listed` says the race draws its list of craft.
    #[must_use]
    pub fn shift(self, margins: [f32; 2], listed: bool) -> [f32; 2] {
        let down = if self.column && listed && margins[1] < 0.0 {
            0.0
        } else {
            self.edge.direction() * margins[1]
        };
        [self.side.direction() * margins[0], down]
    }
}

/// The lowest HUD HEIGHT: below it an Eliminator's score list meets the speed bar.
pub const MIN_HEIGHT: u8 = 70;
/// Where HUD HEIGHT stops while the race draws its list of craft: 2048's eighth Eliminator row
/// meets the speed bar below it.
pub const MIN_HEIGHT_LISTED: u8 = 80;

/// How much of HUD WIDTH's pull a view narrowed by a vertical split takes; at its lowest it
/// spans at least 95 %.
const NARROWED_SHARE: f32 = 0.15;

/// How much of the screen the HUD's groups span, the player's HUD WIDTH and HUD HEIGHT in
/// percent. `None` is the untouched row: across, the HUD stays on its grid; down, it reaches
/// the screen's edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Span {
    /// HUD WIDTH.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hud_width: Option<u8>,
    /// HUD HEIGHT.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hud_height: Option<u8>,
}

impl Span {
    /// The rows as a race takes them, `listed` saying it draws its list of craft.
    #[must_use]
    pub fn for_list(self, listed: bool) -> Self {
        Self {
            hud_height: self
                .hud_height
                .map(|p| if listed { p.max(MIN_HEIGHT_LISTED) } else { p }),
            ..self
        }
    }

    /// The rows as a screen of `screen` pixels draws them: a value under the screen's lowest
    /// ([`lowest_width`], [`MIN_HEIGHT`]) is drawn at that.
    #[must_use]
    pub fn on_screen(self, limits: SpanLimits, space: Space, screen: (f32, f32)) -> Self {
        let lowest = lowest_width(limits, space, screen);
        Self {
            hud_width: self.hud_width.map(|p| p.clamp(lowest, 100)),
            hud_height: self.hud_height.map(|p| p.clamp(MIN_HEIGHT, 100)),
        }
    }

    /// The rows as a split view of `view` pixels on a screen of `screen` takes them. A view of
    /// half the height takes half the height row's pull towards the middle. A view of half the
    /// width takes [`NARROWED_SHARE`] of the width row's: its bottom groups start close together
    /// (`docs/ui/hud.md`, "HUD WIDTH and HUD HEIGHT").
    #[must_use]
    pub fn in_view(self, view: (f32, f32), screen: (f32, f32)) -> Self {
        let squeeze = (view.0 / view.1) / (screen.0 / screen.1);
        let taken = |percent: Option<u8>, share: f32| {
            percent.map(|p| 100 - (f32::from(100 - p.min(100)) * share).round() as u8)
        };
        let across = if squeeze < 1.0 { NARROWED_SHARE } else { 1.0 };
        Self {
            hud_width: taken(self.hud_width, across),
            hud_height: taken(self.hud_height, squeeze.recip().min(1.0)),
        }
    }

    /// How far a right and a bottom widget move out (negative: in) on a screen of `target`
    /// pixels, `[across, down]` in grid units.
    #[must_use]
    pub fn margins(self, limits: SpanLimits, space: Space, target: (f32, f32)) -> [f32; 2] {
        let [scale_x, scale_y] =
            letterbox_in((target.0 as u32, target.1 as u32), space.display_aspect);
        let of = |percent: u8, lowest: u8, size: f32, share: f32| {
            (f32::from(percent.clamp(lowest, 100)) / 100.0 * (size / share) - size) * 0.5
        };
        [
            self.hud_width.map_or(0.0, |p| {
                of(
                    p,
                    lowest_width(limits, space, target),
                    space.size.0,
                    scale_x,
                )
            }),
            self.hud_height.map_or_else(
                || vertical_margin(space, target),
                |p| of(p, MIN_HEIGHT, space.size.1, scale_y),
            ),
        ]
    }
}

/// The lowest HUD WIDTH on a screen of `target` pixels: the width that the title's
/// [`SpanLimits::lowest_width`] percent
/// spans on a screen of the grid's own shape, as a share of this one, rounded up to the row's
/// step of 2. A wider screen goes lower.
#[must_use]
pub fn lowest_width(limits: SpanLimits, space: Space, target: (f32, f32)) -> u8 {
    let [scale_x, _] = letterbox_in((target.0 as u32, target.1 as u32), space.display_aspect);
    (f32::from(limits.lowest_width) / 2.0 * scale_x).ceil() as u8 * 2
}

/// What the HUD WIDTH row shows untouched on a screen of `target` pixels: the grid's share of
/// its width, to the row's nearest step of 2.
#[must_use]
pub fn default_width(limits: SpanLimits, space: Space, target: (f32, f32)) -> u8 {
    let [scale_x, _] = letterbox_in((target.0 as u32, target.1 as u32), space.display_aspect);
    ((scale_x * 50.0).round() as u8 * 2).clamp(lowest_width(limits, space, target), 100)
}

/// The edges of every widget of a layout, read off its authored groups.
///
/// A widget added after the parse (a spliced indicator, a tier's copy of a badge) has no entry
/// and takes the edge its own place gives it.
#[derive(Debug, Clone, Default)]
pub struct Anchors {
    /// By name, then by the authored point's bits: looked up every frame, without allocating.
    edges: HashMap<String, Vec<(u32, u32, Hang)>>,
    /// Name prefixes of the widgets that stay ([`around_craft`]).
    staying: Vec<&'static str>,
    /// [`SpanLimits::gap_box_stops`].
    gap_box_stops: Option<u8>,
}

/// The name prefixes of the widgets `art` draws as a ring round the player's craft, which the
/// screen's edges must not pull off it: the proximity arc with the assist indicator inside it,
/// and 2048's radar.
#[must_use]
pub fn around_craft(art: &oag_title::HudArt) -> Vec<&'static str> {
    let mut out = Vec::new();
    if let Some(arc) = art.runtime.and_then(|runtime| runtime.proximity) {
        out.extend([arc.bar, arc.background, arc.rule.segment_prefix]);
        if let Some(assist) = art.assist {
            out.extend([assist.background, assist.main]);
            out.extend(assist.left);
            out.extend(assist.right);
        }
    }
    if art.always_on.contains(&"Radar") {
        out.extend(["Radar", "PlayerDot"]);
    }
    out
}

/// The grid of one split view's `region` of `space`'s screen, for [`vertical_margin`].
#[must_use]
pub fn region(space: Space, region: [f32; 4]) -> Space {
    let [_, _, width, height] = region;
    let unit = space.display_aspect * space.size.1 / space.size.0;
    Space {
        size: (width, height),
        display_aspect: width / height * unit,
    }
}

/// How far beyond each of the grid's top and bottom edges a screen of `target` pixels reaches,
/// in grid units; `0.0` for a screen of the grid's own shape or wider.
#[must_use]
pub fn vertical_margin(space: Space, target: (f32, f32)) -> f32 {
    let [_, scale_y] = letterbox_in((target.0 as u32, target.1 as u32), space.display_aspect);
    (space.size.1 / scale_y - space.size.1).max(0.0) * 0.5
}

/// One widget's centre, or `None` for one wholly off `area` (`[x, y, width, height]`).
fn centre(rect: [f32; 4], area: [f32; 4]) -> Option<[f32; 2]> {
    let [x, y, w, h] = rect;
    let [left, top, width, height] = area;
    let parked = w == 0.0 && h == 0.0 && x == left && y == top;
    // A baseline or an origin authored a few units outside is still on the screen; the
    // placeholders are parked far off it.
    let off = parked || x + w <= left - width * 0.1 || y + h <= top - height * 0.1;
    (!off && x < left + width && y < top + height).then_some([x + w * 0.5, y + h * 0.5])
}

/// The centres of every widget `layout` places on the grid.
fn centres(layout: &Layout, area: [f32; 4]) -> impl Iterator<Item = [f32; 2]> {
    let sprites = layout
        .sprites
        .iter()
        .filter_map(move |s| centre(s.rect, area));
    let fills = layout
        .fills
        .iter()
        .filter_map(move |f| centre(f.rect, area));
    let labels = layout
        .labels
        .iter()
        .filter_map(move |l| centre([l.x, l.y, 0.0, 0.0], area));
    let images = layout
        .image_models
        .iter()
        .filter_map(move |m| centre(m.rect, area));
    let models = layout.models.iter().filter_map(move |m| {
        m.orthographic
            .then(|| centre([m.position[0], m.position[1], 0.0, 0.0], area))
            .flatten()
    });
    sprites
        .chain(fills)
        .chain(labels)
        .chain(images)
        .chain(models)
}

/// Which end a group spanning centres `first..=last` hangs from, `-1` the near one and `1` the
/// far one, along an axis `length` long from `start`. One reaching both ends of the screen
/// (HD's Zone ladder) stays where it is.
fn end_of(first: f32, last: f32, start: f32, length: f32) -> i8 {
    let at = |share: f32| start + length * share;
    if first <= at(0.25) {
        if last <= at(0.8) { -1 } else { 0 }
    } else if last >= at(0.75) {
        1
    } else {
        0
    }
}

/// Where a group whose centres run from `first` to `last` hangs.
fn hang_of(first: [f32; 2], last: [f32; 2], area: [f32; 4]) -> Hang {
    Hang {
        edge: match end_of(first[1], last[1], area[1], area[3]) {
            -1 => Edge::Top,
            1 => Edge::Bottom,
            _ => Edge::Middle,
        },
        side: match end_of(first[0], last[0], area[0], area[2]) {
            -1 => Side::Left,
            1 => Side::Right,
            _ => Side::Middle,
        },
        column: first[1] <= area[1] + area[3] * 0.25 && last[1] > area[1] + area[3] * 0.5,
        gap_box: false,
    }
}

/// `node` with each widget element that authors no `<Values>` turned into a plain `<Item>`.
fn without_holders(node: &Node) -> Node {
    let drawn = node
        .children
        .iter()
        .any(|child| child.name.eq_ignore_ascii_case("Values"));
    let widget = node.name.eq_ignore_ascii_case("Text") || node.name.eq_ignore_ascii_case("Image");
    Node {
        name: if widget && !drawn {
            "Item".to_string()
        } else {
            node.name.clone()
        },
        attrs: node.attrs.clone(),
        children: node.children.iter().map(without_holders).collect(),
    }
}

/// An element's own translation, as a node the parser reads and draws nothing for.
fn translation(node: &Node) -> Node {
    Node {
        name: "Item".to_string(),
        attrs: node
            .attrs
            .iter()
            .filter(|(name, _)| {
                name.eq_ignore_ascii_case("OffsetX") || name.eq_ignore_ascii_case("OffsetY")
            })
            .cloned()
            .collect(),
        children: Vec::new(),
    }
}

/// `node` parsed alone, inside the translations of its `parents` (outermost last).
fn alone(node: Node, parents: &[Node]) -> Layout {
    let tree = parents.iter().fold(node, |inner, parent| {
        let mut outer = parent.clone();
        outer.children = vec![inner];
        outer
    });
    Layout::from_tree(&Node {
        name: "Screen".to_string(),
        attrs: Vec::new(),
        children: vec![tree],
    })
}

impl Anchors {
    /// Reads the groups of a layout's composed tree, authored to fill `area`
    /// (`[x, y, width, height]`): the whole grid, or a split view's part of it.
    #[must_use]
    pub fn read(
        authored: &Authored,
        area: [f32; 4],
        staying: Vec<&'static str>,
        limits: SpanLimits,
    ) -> Self {
        let mut out = Self {
            staying,
            gap_box_stops: limits.gap_box_stops,
            ..Self::default()
        };
        out.walk(&authored.0, &mut Vec::new(), area);
        out
    }

    /// `parents` holds the translations above `node`, innermost first.
    fn walk(&mut self, node: &Node, parents: &mut Vec<Node>, area: [f32; 4]) {
        for child in &node.children {
            let group = child.attr("OffsetX").is_some() || child.attr("OffsetY").is_some();
            if group {
                let whole = alone(child.clone(), parents);
                let drawn = alone(without_holders(child), parents);
                let (mut first, mut last) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
                for at in centres(&drawn, area) {
                    first = [first[0].min(at[0]), first[1].min(at[1])];
                    last = [last[0].max(at[0]), last[1].max(at[1])];
                }
                if first[0] <= last[0] {
                    let gap_box = whole.labels.iter().any(|l| l.name == "TimeDiffText");
                    let hang = Hang {
                        gap_box,
                        ..hang_of(first, last, area)
                    };
                    self.record(&whole, hang, area);
                    continue;
                }
            }
            let mut own = child.clone();
            own.children
                .retain(|c| c.name.eq_ignore_ascii_case("Values"));
            let own = alone(own, parents);
            if let Some(at) = centres(&own, area).next() {
                self.record(&own, hang_of(at, at, area), area);
            }
            parents.insert(0, translation(child));
            self.walk(child, parents, area);
            parents.remove(0);
        }
    }

    fn record(&mut self, layout: &Layout, hang: Hang, area: [f32; 4]) {
        let on = |rect: [f32; 4]| centre(rect, area).is_some();
        let mut put = |name: &str, x: f32, y: f32, shown: bool| {
            let hang = if shown { hang } else { Hang::default() };
            let at = (x.to_bits(), y.to_bits());
            let same = self.edges.entry(name.to_string()).or_default();
            match same.iter_mut().find(|(x, y, _)| (*x, *y) == at) {
                Some(held) => held.2 = hang,
                None => same.push((at.0, at.1, hang)),
            }
        };
        for s in &layout.sprites {
            put(&s.name, s.rect[0], s.rect[1], on(s.rect));
        }
        for f in &layout.fills {
            put(&f.name, f.rect[0], f.rect[1], on(f.rect));
        }
        for l in &layout.labels {
            put(&l.name, l.x, l.y, on([l.x, l.y, 0.0, 0.0]));
        }
        for m in &layout.image_models {
            put(&m.name, m.rect[0], m.rect[1], on(m.rect));
        }
        for m in layout.models.iter().filter(|m| m.orthographic) {
            let [x, y, _] = m.position;
            put(&m.name, x, y, on([x, y, 0.0, 0.0]));
        }
    }

    /// Gives every widget also named in `whole` the top or bottom edge it has there. A split
    /// screen's layout holds the whole screen's widgets in a region half as tall, where its own
    /// thresholds would sort them differently and take a group apart. Left and right stay its
    /// own: a split layout moves widgets sideways (HD's weapon box sits by the position panel).
    pub fn inherit(&mut self, whole: &Self) {
        for (name, held) in &mut self.edges {
            if let Some(&(_, _, hang)) = whole.edges.get(name).and_then(|same| same.first()) {
                held.iter_mut().for_each(|at| {
                    at.2 = Hang {
                        side: at.2.side,
                        gap_box: at.2.gap_box,
                        ..hang
                    };
                });
            }
        }
    }

    /// The edges of the widget `name` whose rectangle is `rect` (a label's point has no size).
    #[must_use]
    pub fn hang(&self, name: &str, rect: [f32; 4], area: [f32; 4]) -> Hang {
        if self.staying.iter().any(|prefix| name.starts_with(prefix)) {
            return Hang::default();
        }
        let at = (rect[0].to_bits(), rect[1].to_bits());
        if let Some(&(_, _, hang)) = self
            .edges
            .get(name)
            .and_then(|same| same.iter().find(|(x, y, _)| (*x, *y) == at))
        {
            return hang;
        }
        centre(rect, area)
            .map(|at| hang_of(at, at, area))
            .unwrap_or_default()
    }

    /// The top or bottom edge of [`Self::hang`].
    #[must_use]
    pub fn edge(&self, name: &str, rect: [f32; 4], area: [f32; 4]) -> Edge {
        self.hang(name, rect, area).edge
    }

    /// `layout` with each widget moved `[across, down]` grid units toward its edges, or away
    /// from them where negative. Sizes, and the models a perspective camera draws, are as they
    /// were.
    #[must_use]
    pub fn reflow(
        &self,
        layout: &Layout,
        area: [f32; 4],
        margins: [f32; 2],
        listed: bool,
    ) -> Layout {
        let mut out = layout.clone();
        let shift = |name: &str, rect: [f32; 4]| {
            let hang = self.hang(name, rect, area);
            let mut margins = margins;
            if let Some(stop) = self.gap_box_stops.filter(|_| hang.gap_box) {
                // Grid units, so the same place on every shape of screen.
                margins[0] = margins[0].max(-f32::from(100 - stop) / 200.0 * area[2]);
            }
            hang.shift(margins, listed)
        };
        for s in &mut out.sprites {
            let [x, y] = shift(&s.name, s.rect);
            s.rect[0] += x;
            s.rect[1] += y;
        }
        for f in &mut out.fills {
            let [x, y] = shift(&f.name, f.rect);
            f.rect[0] += x;
            f.rect[1] += y;
            f.origin_y += y;
        }
        for l in &mut out.labels {
            let [x, y] = shift(&l.name, [l.x, l.y, 0.0, 0.0]);
            l.x += x;
            l.y += y;
        }
        for m in &mut out.image_models {
            let [x, y] = shift(&m.name, m.rect);
            m.rect[0] += x;
            m.rect[1] += y;
        }
        for m in out.models.iter_mut().filter(|m| m.orthographic) {
            let [x, y, _] = m.position;
            let [dx, dy] = shift(&m.name, [x, y, 0.0, 0.0]);
            m.position[0] += dx;
            m.position[1] += dy;
        }
        out
    }
}

#[cfg(test)]
mod tests;
