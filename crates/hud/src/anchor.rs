//! Which screen edge each HUD widget hangs from, and the layout moved to the edges of a screen
//! taller than its grid (`docs/ui/hud.md`, "The HUD on a screen taller than its grid").
//!
//! The grid is fitted to the screen's width there, so it sits in the middle with a band above
//! and below. Each widget moves up or down by that band, or stays. **Position only.**
//!
//! # Groups
//!
//! The unit is the authored group: an element carrying `OffsetX`/`OffsetY` and everything under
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

/// The edge of every widget of a layout, read off its authored groups.
///
/// A widget added after the parse (a spliced indicator, a tier's copy of a badge) has no entry
/// and takes the edge its own place gives it.
#[derive(Debug, Clone, Default)]
pub struct Anchors {
    /// By name, then by the authored point's bits: looked up every frame, without allocating.
    edges: HashMap<String, Vec<(u32, u32, Edge)>>,
    /// Name prefixes of the widgets that stay ([`around_craft`]).
    staying: Vec<&'static str>,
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
fn centre(rect: [f32; 4], area: [f32; 4]) -> Option<f32> {
    let [x, y, w, h] = rect;
    let [left, top, width, height] = area;
    let parked = w == 0.0 && h == 0.0 && x == left && y == top;
    // A baseline or an origin authored a few units outside is still on the screen; the
    // placeholders are parked far off it.
    let off = parked || x + w <= left - width * 0.1 || y + h <= top - height * 0.1;
    (!off && x < left + width && y < top + height).then_some(y + h * 0.5)
}

/// The centres of every widget `layout` places on the grid.
fn centres(layout: &Layout, area: [f32; 4]) -> impl Iterator<Item = f32> {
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

/// The edge a group spanning centres `first..=last` hangs from. One reaching both ends of the
/// screen (HD's Zone ladder) stays where it is.
fn edge_of(first: f32, last: f32, area: [f32; 4]) -> Edge {
    let at = |share: f32| area[1] + area[3] * share;
    if first <= at(0.25) {
        if last <= at(0.8) {
            Edge::Top
        } else {
            Edge::Middle
        }
    } else if last >= at(0.75) {
        Edge::Bottom
    } else {
        Edge::Middle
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
    pub fn read(authored: &Authored, area: [f32; 4], staying: Vec<&'static str>) -> Self {
        let mut out = Self {
            staying,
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
                let (mut first, mut last) = (f32::INFINITY, f32::NEG_INFINITY);
                for at in centres(&drawn, area) {
                    (first, last) = (first.min(at), last.max(at));
                }
                if first <= last {
                    self.record(&whole, edge_of(first, last, area), area);
                    continue;
                }
            }
            let mut own = child.clone();
            own.children
                .retain(|c| c.name.eq_ignore_ascii_case("Values"));
            let own = alone(own, parents);
            if let Some(at) = centres(&own, area).next() {
                self.record(&own, edge_of(at, at, area), area);
            }
            parents.insert(0, translation(child));
            self.walk(child, parents, area);
            parents.remove(0);
        }
    }

    fn record(&mut self, layout: &Layout, edge: Edge, area: [f32; 4]) {
        let on = |rect: [f32; 4]| centre(rect, area).is_some();
        let mut put = |name: &str, x: f32, y: f32, shown: bool| {
            let edge = if shown { edge } else { Edge::Middle };
            let at = (x.to_bits(), y.to_bits());
            let same = self.edges.entry(name.to_string()).or_default();
            match same.iter_mut().find(|(x, y, _)| (*x, *y) == at) {
                Some(held) => held.2 = edge,
                None => same.push((at.0, at.1, edge)),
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

    /// Gives every widget also named in `whole` the edge it has there. A split screen's layout
    /// holds the whole screen's widgets in a region half as tall, where its own thresholds would
    /// sort them differently and take a group apart.
    pub fn inherit(&mut self, whole: &Self) {
        for (name, held) in &mut self.edges {
            if let Some(&(_, _, edge)) = whole.edges.get(name).and_then(|same| same.first()) {
                held.iter_mut().for_each(|at| at.2 = edge);
            }
        }
    }

    /// The edge of the widget `name` whose rectangle is `rect` (a label's point has no size).
    #[must_use]
    pub fn edge(&self, name: &str, rect: [f32; 4], area: [f32; 4]) -> Edge {
        if self.staying.iter().any(|prefix| name.starts_with(prefix)) {
            return Edge::Middle;
        }
        let at = (rect[0].to_bits(), rect[1].to_bits());
        if let Some(&(_, _, edge)) = self
            .edges
            .get(name)
            .and_then(|same| same.iter().find(|(x, y, _)| (*x, *y) == at))
        {
            return edge;
        }
        centre(rect, area)
            .map(|at| edge_of(at, at, area))
            .unwrap_or_default()
    }

    /// `layout` with each widget moved `margin` grid units toward its edge. Sizes, and the
    /// models a perspective camera draws, are as they were.
    #[must_use]
    pub fn reflow(&self, layout: &Layout, area: [f32; 4], margin: f32) -> Layout {
        let mut out = layout.clone();
        let shift = |name: &str, rect: [f32; 4]| self.edge(name, rect, area).direction() * margin;
        for s in &mut out.sprites {
            s.rect[1] += shift(&s.name, s.rect);
        }
        for f in &mut out.fills {
            let by = shift(&f.name, f.rect);
            f.rect[1] += by;
            f.origin_y += by;
        }
        for l in &mut out.labels {
            l.y += shift(&l.name, [l.x, l.y, 0.0, 0.0]);
        }
        for m in &mut out.image_models {
            m.rect[1] += shift(&m.name, m.rect);
        }
        for m in out.models.iter_mut().filter(|m| m.orthographic) {
            let [x, y, _] = m.position;
            m.position[1] += shift(&m.name, [x, y, 0.0, 0.0]);
        }
        out
    }
}

#[cfg(test)]
mod tests;
