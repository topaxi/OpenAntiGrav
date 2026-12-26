//! A wave on a forked circuit: up to two fronts, each walking the track's own paths
//! (`docs/ghidra/functions/vita-2048-eu-v104/quake-wave.md`, "Forks").
//!
//! Front 0 starts on the firer's own path and is the only one that splits; front 1 takes the
//! other side of a fork and is one with front 0 again once both are on the same path.

/// The track as the walk reads it: paths of control points, joined at both ends.
pub trait Paths {
    /// How many control points `path` has.
    fn nodes(&self, path: u16) -> usize;
    /// The straight distance between two control points of `path`.
    fn gap(&self, path: u16, from: usize, to: usize) -> f32;
    /// The paths that leave where `path` arrives, the ring's first.
    fn next(&self, path: u16) -> [Option<u16>; 2];
    /// The paths that arrive where `path` leaves, the ring's first.
    fn prev(&self, path: u16) -> [Option<u16>; 2];
}

/// Where one front stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cursor {
    /// The path it is on.
    pub path: u16,
    /// The control point last reached.
    pub node: u16,
    /// Distance walked past [`Self::node`], toward the next one in travel.
    pub past: f32,
}

/// The wave's one or two fronts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fronts {
    /// Front 0.
    pub lead: Cursor,
    /// Front 1, while the wave is split.
    pub second: Option<Cursor>,
}

/// Steps a walk may take in one tick, so a path of coincident points cannot spin.
const STEP_LIMIT: usize = 4096;

impl Fronts {
    /// Walks every front `distance` further, `backward` for an Eliminator wave that runs against
    /// the track.
    ///
    /// Every front is given the distance first, then front 0 walks. A fork it meets gives front 1
    /// the distance front 0 has left there, replacing a front 1 already out. Front 1 is dropped
    /// the moment it stands on front 0's path, tested in its own turn, after front 0 has moved.
    pub fn walk(&mut self, paths: &impl Paths, distance: f32, backward: bool) {
        self.lead.past += distance;
        if let Some(second) = &mut self.second {
            second.past += distance;
        }
        let forked = advance(&mut self.lead, paths, backward);
        if let Some(forked) = forked {
            self.second = Some(forked);
        }
        let Some(mut second) = self.second else {
            return;
        };
        for _ in 0..STEP_LIMIT {
            if second.path == self.lead.path {
                self.second = None;
                return;
            }
            if !step(&mut second, paths, backward).0 {
                break;
            }
        }
        self.second = (second.path != self.lead.path).then_some(second);
    }
}

/// Walks front 0 until it has no whole gap left, returning the front it split off.
fn advance(cursor: &mut Cursor, paths: &impl Paths, backward: bool) -> Option<Cursor> {
    let mut forked = None;
    for _ in 0..STEP_LIMIT {
        let (moved, fork) = step(cursor, paths, backward);
        forked = fork.or(forked);
        if !moved {
            break;
        }
    }
    forked
}

/// One step of a front: on to the next control point, or past the end of its path onto the next,
/// which costs no distance. Returns whether it moved, and the other side of a fork it passed.
fn step(cursor: &mut Cursor, paths: &impl Paths, backward: bool) -> (bool, Option<Cursor>) {
    let (path, node) = (cursor.path, usize::from(cursor.node));
    let at_end = if backward {
        node < 1
    } else {
        node + 1 >= paths.nodes(path)
    };
    if at_end {
        let [first, other] = if backward {
            paths.prev(path)
        } else {
            paths.next(path)
        };
        let enter = |path: u16| {
            let node = if backward {
                paths.nodes(path).saturating_sub(1)
            } else {
                0
            };
            Cursor {
                path,
                node: u16::try_from(node).unwrap_or(u16::MAX),
                past: cursor.past,
            }
        };
        let Some(first) = first else {
            return (false, None);
        };
        let fork = other.map(enter);
        *cursor = enter(first);
        return (true, fork);
    }
    let to = if backward { node - 1 } else { node + 1 };
    let gap = paths.gap(path, node, to);
    if gap > cursor.past {
        return (false, None);
    }
    cursor.past -= gap;
    cursor.node = u16::try_from(to).unwrap_or(u16::MAX);
    (true, None)
}

#[cfg(test)]
mod tests;
