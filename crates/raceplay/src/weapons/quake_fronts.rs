//! A Quake on a circuit that forks: its two fronts walk the track's own paths
//! (`docs/ghidra/functions/vita-2048-eu-v104/quake-wave.md`, "Forks").

use super::*;
use oag_vex::track::SplinePoint;
use oag_weapons::projectile::quake::fronts::{Cursor, Fronts, Paths};
use oag_weapons::projectile::quake::{CrossLine, Lane, Road, Wave};

/// How far the sibling route's nearest point may stand from the firer for the wave to start on
/// both (`Quake_Init`'s `900.0` squared).
const LAUNCH_SIBLING_REACH: f32 = 30.0;

/// How far `Track_FindSiblingSection` searches the other route.
const SIBLING_SEARCH: f32 = 500.0;

impl Paths for Spline {
    fn nodes(&self, path: u16) -> usize {
        self.control_count(path)
    }

    fn gap(&self, path: u16, from: usize, to: usize) -> f32 {
        match (self.control(path, from), self.control(path, to)) {
            (Some(a), Some(b)) => lifted(a).distance(lifted(b)),
            _ => 0.0,
        }
    }

    fn next(&self, path: u16) -> [Option<u16>; 2] {
        Self::slots(self.junction_after(path).map(|junction| junction.next))
    }

    fn prev(&self, path: u16) -> [Option<u16>; 2] {
        Self::slots(self.junction_before(path).map(|junction| junction.prev))
    }
}

fn lifted(point: &SplinePoint) -> Vec3 {
    Vec3::from_array(point.lifted_pos())
}

/// The line across the road `gone` of the way from `from` to `to`, carried the wave's half
/// width on along the tangent in the direction it travels.
pub(crate) fn line_between(
    from: &SplinePoint,
    to: &SplinePoint,
    gone: f32,
    wave: &Wave,
) -> CrossLine {
    let lead = wave.direction * oag_weapons::projectile::quake::half_width(wave.age);
    edges_between(from, to, gone, lead)
}

/// The line across the road `gone` of the way from `from` to `to`, `lead` on along the tangent.
fn edges_between(from: &SplinePoint, to: &SplinePoint, gone: f32, lead: f32) -> CrossLine {
    let blend = |a: [f32; 3], b: [f32; 3]| Vec3::from_array(a).lerp(Vec3::from_array(b), gone);
    let lateral = blend(from.lateral, to.lateral);
    let centre = blend(from.lifted_pos(), to.lifted_pos()) + blend(from.tangent, to.tangent) * lead;
    CrossLine {
        left: centre - lateral * from.half_width_left,
        right: centre + lateral * from.half_width_right,
    }
}

impl RaceSim {
    /// Whether this race's Quake runs the walk with two fronts.
    pub(crate) fn quake_forks(&self) -> bool {
        self.spline.has_forks()
    }

    /// Whether `position` stands on the road of `path`: across it, within its authored edges,
    /// and near its height.
    ///
    /// **Chosen, not measured:** the original keeps the path each craft is on
    /// (`Quake_SpanIntensityAt` compares it with the front's); where two routes share road the
    /// nearest sample of the whole track picks either, so this asks the front's own road.
    pub(crate) fn on_road(&self, path: u16, position: Vec3) -> bool {
        const EDGE: f32 = 2.0;
        const HEIGHT: f32 = 20.0;
        const ALONG: f32 = 8.0;
        (0..self.spline.control_count(path))
            .filter_map(|node| self.spline.control(path, node))
            .any(|point| {
                let away = position - lifted(point);
                let lateral = Vec3::from_array(point.lateral).normalize_or_zero();
                let tangent = Vec3::from_array(point.tangent).normalize_or_zero();
                let across = away.dot(lateral);
                let along = away.dot(tangent);
                along.abs() <= ALONG
                    && across >= -(point.half_width_left + EDGE)
                    && across <= point.half_width_right + EDGE
                    && (away - lateral * across - tangent * along).length() <= HEIGHT
            })
    }

    /// Which of `wave`'s fronts reach `position`: both on a wave that has none.
    ///
    /// The lift along the road asks for the front's own road. The bump along the course
    /// (Pulse's and Pure's, `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`,
    /// "How a bump reaches the neighbours") reaches the paths before and after a front's too,
    /// and only the route beside it is out.
    pub(crate) fn fronts_under(&self, wave: &Wave, position: Vec3) -> [bool; 2] {
        let Some(fronts) = wave.fronts else {
            return [true; 2];
        };
        [Some(fronts.lead), fronts.second].map(|front| {
            front.is_some_and(|front| {
                let own = self.on_road(front.path, position);
                if self.quake_hit.rides_wave() {
                    return own;
                }
                own || !self
                    .sibling_route(front.path)
                    .is_some_and(|beside| self.on_road(beside, position))
            })
        })
    }

    /// The route the course bump must leave alone: the one beside a wave's only front.
    #[cfg(feature = "quake-road")]
    pub(crate) fn quake_barred_route(&self, wave: &Wave) -> Option<u16> {
        let fronts = wave.fronts?;
        match fronts.second {
            None => self.sibling_route(fronts.lead.path),
            Some(_) => None,
        }
    }

    /// The control point of `path` nearest `position`, and how far it stands.
    fn nearest_node(&self, path: u16, position: Vec3) -> Option<(usize, f32)> {
        (0..self.spline.control_count(path))
            .filter_map(|node| {
                Some((
                    node,
                    lifted(self.spline.control(path, node)?).distance(position),
                ))
            })
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
    }

    /// The fronts a Quake leaving `position` starts with: front 0 on the craft's own path at the
    /// nearer of the two control points it stands between, and front 1 on the other route of a
    /// split when that route runs right beside it (`Quake_Init`). `Track_SpansAreNeighbours` is
    /// taken as always, as the Detonator's placement does.
    pub(crate) fn quake_fronts_from(&self, position: Vec3) -> Option<Fronts> {
        let (sample, _, _) = self.spline.nearest(position)?;
        let (path, point) = self.spline.control_of(sample)?;
        let away = |node: usize| Some(lifted(self.spline.control(path, node)?).distance(position));
        let node = match (away(point), away(point + 1)) {
            (Some(here), Some(next)) if next < here => point + 1,
            _ => point,
        };
        let lead = Cursor {
            path,
            node: u16::try_from(node).ok()?,
            past: 0.0,
        };
        // Only the lift along the road starts on both routes; the course bump arms the firer's
        // own path (`Quake_Init`).
        let beside = self
            .sibling_route(path)
            .filter(|_| self.quake_hit.rides_wave());
        let second = beside.and_then(|other| {
            let at = lifted(self.spline.control(path, node)?);
            let (node, apart) = self.nearest_node(other, at)?;
            let near = apart < SIBLING_SEARCH
                && lifted(self.spline.control(other, node)?).distance(position)
                    < LAUNCH_SIBLING_REACH;
            near.then_some(Cursor {
                path: other,
                node: u16::try_from(node).ok()?,
                past: 0.0,
            })
        });
        Some(Fronts { lead, second })
    }

    /// The other route beside `path`: the other path out of the junction it leaves, else into
    /// the one it arrives at (`Track_FindSiblingSection`).
    fn sibling_route(&self, path: u16) -> Option<u16> {
        let other =
            |routes: [Option<u16>; 2]| routes.into_iter().flatten().find(|&route| route != path);
        other(self.spline.next_of_before(path)).or_else(|| other(self.spline.prev_of_after(path)))
    }

    /// The control points `front` stands between, and how much of the way it has gone.
    fn front_span(&self, wave: &Wave, front: &Cursor) -> Option<(&SplinePoint, &SplinePoint, f32)> {
        let node = usize::from(front.node);
        let from = self.spline.control(front.path, node)?;
        let to = if wave.direction < 0.0 {
            node.checked_sub(1)
        } else {
            Some(node + 1)
        }
        .and_then(|to| self.spline.control(front.path, to))
        .unwrap_or(from);
        let span = lifted(from).distance(lifted(to));
        let gone = if span > 0.0 { front.past / span } else { 0.0 };
        Some((from, to, gone))
    }

    /// The line across the road `front` lifts for `wave`.
    pub(crate) fn front_line(&self, wave: &Wave, front: &Cursor) -> Option<CrossLine> {
        let (from, to, gone) = self.front_span(wave, front)?;
        Some(line_between(from, to, gone, wave))
    }

    /// The two edges and up of the road `front` stands on, for the course bump's fire.
    pub(crate) fn front_section(&self, wave: &Wave, front: &Cursor) -> Option<(Vec3, Vec3, Vec3)> {
        let (from, to, gone) = self.front_span(wave, front)?;
        let line = edges_between(from, to, gone, 0.0);
        let up = (-Vec3::from_array(from.down))
            .try_normalize()
            .unwrap_or(Vec3::Y);
        Some((line.left, line.right, up))
    }

    /// Where each of `wave`'s fronts lifts the road.
    pub(crate) fn quake_lanes(&self, wave: &Wave) -> [Option<Lane>; 2] {
        let Some(fronts) = wave.fronts else {
            let line = self.quake_line(wave);
            return [
                line.map(|line| Lane {
                    line,
                    progress: wave.progress,
                }),
                None,
            ];
        };
        [Some(fronts.lead), fronts.second].map(|front| {
            let front = front?;
            Some(Lane {
                line: self.front_line(wave, &front)?,
                progress: self.front_progress(wave, &front).unwrap_or(wave.progress),
            })
        })
    }

    /// [`Self::quake_lanes`] and which of them each craft stands on the road of.
    pub(crate) fn quake_road(&self, wave: &Wave) -> Road {
        let mut road = Road {
            lanes: self.quake_lanes(wave),
            ..Road::NONE
        };
        if wave.fronts.is_some() {
            let ships = self.world.ships.iter().take(self.world.ship_count as usize);
            for (on, ship) in road.on.iter_mut().zip(ships) {
                *on = self.fronts_under(wave, ship.physics.body.position);
            }
        }
        road
    }

    /// One tick of a forked circuit's wave: ages it, walks its fronts `distance` on and puts
    /// [`Wave::progress`] at front 0's place on the ring.
    pub(crate) fn walk_quake_fronts(&self, wave: &mut Wave, distance: f32, dt: f32) {
        let Some(mut fronts) = wave.fronts else {
            return;
        };
        fronts.walk(&*self.spline, distance, wave.direction < 0.0);
        wave.fronts = Some(fronts);
        let progress = self.front_progress(wave, &fronts.lead);
        wave.advance_to(progress.unwrap_or(wave.progress), dt);
    }

    /// Where a front stands in course progress, a side route's its stand-in on the ring.
    pub(crate) fn front_progress(&self, wave: &Wave, front: &Cursor) -> Option<f32> {
        let (from, to, gone) = self.front_span(wave, front)?;
        let at = lifted(from).lerp(lifted(to), gone);
        self.course.as_deref()?.progress_between(at, None)
    }

    /// The progress of every front of `wave` whose road `position` is on.
    pub(crate) fn quake_fronts_at(&self, wave: &Wave, position: Vec3) -> [Option<f32>; 2] {
        match wave.fronts {
            None => [Some(wave.progress), None],
            Some(fronts) => {
                let under = self.fronts_under(wave, position);
                let both = [Some(fronts.lead), fronts.second];
                std::array::from_fn(|i| {
                    both[i]
                        .filter(|_| under[i])
                        .and_then(|front| self.front_progress(wave, &front))
                })
            }
        }
    }
}
