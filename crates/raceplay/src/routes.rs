//! An opponent at a fork: one AI line per way round, and the coin that picks
//! between them.
//!
//! **The law is recovered**: every craft flips a fair coin at every fork,
//! independently, on entering the path before it, and holds the choice to the
//! merge (`Ai_ChooseBranch`, `0x08854920`; `oag_ai::branch`). Without it every
//! craft follows the ring and takes the same side at every fork.
//!
//! **How a route is driven is ours.** A route line is the ring from the
//! route's merge round to its split, then the route's own samples: a full lap,
//! so a driver's windowed search, lookahead and curvature all work on it
//! unchanged, and leaving the route is the line wrapping back to its start.
//! The driver's index is into whichever line it is on, so everything that
//! pairs `driver.index` with a line or a sample goes through
//! [`RaceSim::line_of`] and [`RaceSim::ai_sample_for`]. Each route has its own speed
//! plan, built the way the ring's is ([`RaceSim::route_speed_plans`]), and **our
//! driver is not offered a route whose plan does not lap clean** - chosen, not
//! measured: it would park half its field where it cannot pace the road. The
//! original's driver reads no plan and is offered every authored route, as
//! `Ai_ChooseBranch` offers them (`docs/gameplay/ai.md`, "Who is offered which
//! route").

use log::{debug, warn};

use super::*;

/// How far short of a route's split, in line samples, a driver that drew it
/// moves onto its line: about 480 units, past the furthest a driver looks or
/// brakes ahead. **Chosen, not measured**: the original has no second line to
/// move onto, its lookahead walks the excluded path from the moment it draws.
pub(crate) const SWITCH_SAMPLES: usize = 320;

/// Line samples either side of a driver's index its own record is located in
/// when deciding a re-commit - the driver's own search window. Ours.
const RECOMMIT_WINDOW: usize = 48;

/// How much better a sibling must score than the craft's own record before a
/// re-commit moves it. Ours: the original's compare is a strict `<`
/// (`0x08854e00`). With the original's own scoring it stands in for two things of
/// our driver's: its steering pins a craft on 2048 cathedral's fork nose, which
/// without the margin is moved between the sides every tick, and at Omega park's
/// mouth it runs the craft just over the ring's edge, where route 3's control point
/// ties with the ring's record (1.08 against 0.91) and the craft is moved onto
/// route 3 (`docs/gameplay/ai.md`, "The re-commit's guards").
const RECOMMIT_MARGIN: f32 = 1.0;

/// One route's AI line and the bookkeeping that maps it onto the ring.
#[derive(Debug, Clone)]
pub(super) struct RouteLine {
    /// The line, a full lap: ring `merge..split`, then the route.
    pub(super) line: oag_ai::Line,
    /// Which spline sample each line index is, index-parallel to [`Self::line`].
    pub(super) order: Vec<u32>,
    /// How many of the line's samples are ring: line index `i < kept` is ring
    /// index `(merge + i) % ring_len`.
    pub(super) kept: usize,
    /// The ring index line index 0 stands on.
    pub(super) merge: usize,
    /// The ring path whose fork this route leaves from.
    pub(super) pre_fork: u16,
    /// The coins that pick it - `oag_race::course::Route::choices`.
    pub(super) choices: Vec<bool>,
    /// Its index in `Course::routes`: the numbering a mod's `prefer-route` names (a
    /// route that could not be matched onto the spline is skipped here, not there).
    pub(super) course_route: usize,
    /// This line's speed plan, built after the field is seated
    /// ([`RaceSim::route_speed_plans`]); `None` drives the corner model.
    pub(super) plan: Option<oag_ai::SpeedPlan>,
}

impl RouteLine {
    /// The index and squared distance of this route's own sample (past its ring stretch)
    /// nearest `position`; the earlier one on a tie.
    pub(super) fn nearest_own_sample(&self, position: Vec3) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for i in self.kept..self.line.len() {
            let distance = self.line.point(i).distance_squared(position);
            if best.is_none_or(|(_, b)| distance < b) {
                best = Some((i, distance));
            }
        }
        best
    }

    /// `branching` for a craft found on this route's own samples (route
    /// number `route`, `k + 1`): past the split, its fork decided. The visit
    /// count is kept, so the next coin is fresh. Ours, as
    /// [`oag_ai::branch::Branching::on_ring`] is.
    pub(super) fn entered(
        &self,
        branching: oag_ai::branch::Branching,
        route: u16,
    ) -> oag_ai::branch::Branching {
        oag_ai::branch::Branching {
            route,
            decided_at: self.pre_fork + 1,
            entered: true,
            visits: branching.visits,
            pending: 0,
        }
    }
}

/// One line per route of `course`, built the way the ring's own line is.
///
/// Empty when there is no course or no fork. A route whose samples cannot be
/// matched one for one onto the spline table is skipped with a warning rather
/// than driven on a line that is not where the track is.
pub(super) fn route_lines(
    spline: &Spline,
    course: Option<&Course>,
    ring_order: &[u32],
    collision: &CollisionWorld,
    reach: f32,
    pads: &[oag_vex::pads::PadVolume],
) -> Vec<RouteLine> {
    let Some(course) = course else {
        return Vec::new();
    };
    let n = ring_order.len();
    if course.routes().is_empty() {
        return Vec::new();
    }
    if n != course.len() {
        warn!(
            "ai routes: ring line has {n} samples and the course {}, so no route is driven",
            course.len()
        );
        return Vec::new();
    }
    let mut out = Vec::new();
    for (k, route) in course.routes().iter().enumerate() {
        let kept = (route.split + n - route.merge) % n;
        if kept == 0 {
            warn!(
                "ai route {k}: leaves and rejoins at ring index {}, not driven",
                route.split
            );
            continue;
        }
        let mut order: Vec<u32> = (0..kept)
            .map(|i| ring_order[(route.merge + i) % n])
            .collect();
        let before = order.len();
        for &path in &route.paths {
            order.extend(
                (0..spline.len() as u32).filter(|&i| spline.path_of(i as usize) == Some(path)),
            );
        }
        if order.len() - before != route.len() {
            warn!(
                "ai route {k}: {} spline samples for {} route samples, not driven",
                order.len() - before,
                route.len()
            );
            continue;
        }
        let line = narrow_the_mouth(
            racing_line(spline, &order, collision, reach, pads),
            kept,
            route,
            course,
        );
        out.push(RouteLine {
            line,
            order,
            kept,
            merge: route.merge,
            pre_fork: route.pre_fork,
            choices: route.choices.clone(),
            course_route: k,
            plan: None,
        });
    }
    debug!("ai routes: {} way(s) round {} fork(s)", out.len(), {
        let mut forks: Vec<u16> = out.iter().map(|r| r.pre_fork).collect();
        forks.dedup();
        forks.len()
    });
    out
}

/// The speed plan for a driver on `route`: the ring's for `0`, else that
/// route's own, and of either its own hull's copy (`hull`, see
/// [`Race::adapt_hull_plans`]) where one was made, else the reference's.
pub(super) fn plan_for<'a>(
    routes: &'a [RouteLine],
    ring: Option<&'a oag_ai::SpeedPlan>,
    hull: Option<&'a super::speed_plan::HullPlans>,
    route: u16,
) -> Option<&'a oag_ai::SpeedPlan> {
    match route.checked_sub(1) {
        None => match hull.map(|h| &h.ring) {
            Some(super::speed_plan::HullRing::Own(plan)) => Some(plan),
            Some(super::speed_plan::HullRing::Reference) | None => ring,
        },
        Some(k) => {
            let k = usize::from(k);
            hull.and_then(|h| h.routes.get(k).and_then(Option::as_ref))
                .or_else(|| routes.get(k).and_then(|r| r.plan.as_ref()))
        }
    }
}

/// How close to the ring, in units, a route sample still counts as the shared
/// mouth of its fork. Ours, from the survey: every route on both titles stays
/// within this of the ring for its first 58-307 samples
/// (`cargo run -p oag-game --example fork_survey`).
const MOUTH: f32 = 8.0;

/// How far either side of the racing line a route's corridor reaches across
/// the shared mouth. Ours.
const MOUTH_CORRIDOR: f32 = 1.0;

/// A route line whose corridor is pinned close to its racing line while the
/// route still shares tarmac with the ring.
///
/// **Chosen, not measured.** An alternate path's authored corridor covers the
/// whole road at its fork, and until the two roads separate that includes the
/// ring's side: on `05_Track` a Novice holding the far side of the route's
/// corridor rode the ring's take-off ramp at route sample 112, flew a second,
/// and met the divider at 161, every lap (`fork_trace`), and an
/// Ace field lost two craft there. Past the mouth the corridor is the
/// author's again.
fn narrow_the_mouth(
    line: oag_ai::Line,
    kept: usize,
    route: &oag_race::course::Route,
    course: &Course,
) -> oag_ai::Line {
    let near_ring = |p: Vec3| {
        (0..course.len())
            .filter_map(|i| course.position(i))
            .any(|c| (c - p).length() <= MOUTH)
    };
    let mouth = route
        .positions
        .iter()
        .position(|p| !near_ring(*p))
        .unwrap_or(0);
    if mouth == 0 || !line.has_corridor() {
        return line;
    }
    let points: Vec<Vec3> = (0..line.len()).map(|i| line.point(i)).collect();
    let corridor: Vec<oag_ai::Frame> = (0..line.len())
        .map(|i| {
            let frame = line.corridor_at(i).unwrap_or(oag_ai::Frame {
                lateral: Vec3::X,
                left: 0.0,
                right: 0.0,
            });
            if (kept..kept + mouth).contains(&i) {
                oag_ai::Frame {
                    left: frame.left.max(-MOUTH_CORRIDOR),
                    right: frame.right.min(MOUTH_CORRIDOR),
                    ..frame
                }
            } else {
                frame
            }
        })
        .collect();
    let unsupported: Vec<bool> = (0..line.len()).map(|i| line.is_unsupported(i)).collect();
    oag_ai::Line::with_corridor(points, corridor)
        .with_unsupported(unsupported)
        .with_strides(oag_ai::Tuning::default().curvature_span)
}

/// The line a driver on `route` follows: the ring for `0`, else that route's.
///
/// A free function over the two fields rather than a method, so a caller
/// holding `&mut` on a ship can still borrow it.
pub(super) fn line_for<'a>(
    routes: &'a [RouteLine],
    ring: &'a oag_ai::Line,
    route: u16,
) -> &'a oag_ai::Line {
    route
        .checked_sub(1)
        .and_then(|k| routes.get(usize::from(k)))
        .map_or(ring, |r| &r.line)
}

impl SimRace {
    /// The speed plan slot `slot`'s driver follows on its own line: the
    /// ring's, a route's, or none.
    #[must_use]
    pub fn plan_of(&mut self, slot: usize) -> Option<&oag_ai::SpeedPlan> {
        self.ensure_speed_plans();
        plan_for(
            &self.sim.routes,
            self.sim.speed_plan.as_deref(),
            super::speed_plan::hull_of(&self.sim.hull_plans, self.sim.hull_index(slot)),
            self.sim.world.ships[slot].driver.branching.route,
        )
    }
}

impl RaceSim {
    /// The line slot `slot`'s driver is on - the ring, or a route.
    #[must_use]
    pub fn line_of(&self, slot: usize) -> &oag_ai::Line {
        line_for(
            &self.routes,
            &self.racing_line,
            self.world.ships[slot].driver.branching.route,
        )
    }

    /// The spline sample index of line index `ai_index` on slot `slot`'s line.
    pub(super) fn sample_index_for(&self, slot: usize, ai_index: usize) -> Option<usize> {
        let route = self.world.ships[slot].driver.branching.route;
        match route
            .checked_sub(1)
            .and_then(|k| self.routes.get(usize::from(k)))
        {
            Some(r) if !r.order.is_empty() => Some(r.order[ai_index % r.order.len()] as usize),
            _ => self.sample_index_of(ai_index),
        }
    }

    /// The control point under spline sample `sample`, for a search that starts near it.
    pub(super) fn control_near(
        &self,
        sample: Option<usize>,
    ) -> Option<oag_gameplay::cage::ControlPoint> {
        #[cfg(test)]
        if let Some(instead) = crate::tests::cage_near::INSTEAD.get() {
            return instead(self.world.tick);
        }
        let (path, point) = self.spline.control_of(sample?)?;
        Some(oag_gameplay::cage::ControlPoint { path, point })
    }

    /// The spline sample slot `slot`'s driver stands on at `ai_index` of its
    /// own line - [`Self::ai_sample`] for a craft that may be on a route.
    #[must_use]
    pub fn ai_sample_for(&self, slot: usize, ai_index: usize) -> Option<&Sample> {
        self.sample_index_for(slot, ai_index)
            .and_then(|index| self.spline.sample(index))
    }

    /// How many ways round forks this race's drivers can take.
    #[must_use]
    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    /// Moves slot `slot`'s driver between the ring and the routes, before it
    /// drives this tick: the coin on entering a pre-fork path, and back onto
    /// the ring once past the merge. `Ai_ChooseBranch`'s states 0-2.
    ///
    /// `original` is whether the original's driver flies the craft this tick
    /// (an Autopilot, or the original's own field): it reads no speed plan, so the coin
    /// offers it every route and [`Self::recommit`] follows it onto any, planned or not.
    pub(super) fn steer_branching(&mut self, slot: usize, original: bool) {
        if self.step_branching(slot, original) {
            self.recommit(slot, original);
        }
    }

    /// [`Self::steer_branching`] for an opponent: the one steer of its tick,
    /// and whether the original's autopilot flies it
    /// ([`Self::opponent_autopilot_flies`]; never unless `free`, racing and
    /// not under the original's own field). The re-commit runs once, after
    /// that is known, with the sibling rule of the driver that flies: the
    /// original's for its autopilot and for its own field.
    ///
    /// The coin and the moves onto and off a route run first, because the run-up
    /// test reads the route they leave
    /// (`docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`, "Re-commit and
    /// the Autopilot"). The coin offers what the race's own field may drive, not
    /// what an Autopilot stint may: our driver has the craft back when it ends.
    pub(super) fn steer_opponent(&mut self, slot: usize, free: bool) -> bool {
        let recommit = self.step_branching(slot, self.original_ai_active());
        let original = free && self.opponent_autopilot_flies(slot);
        if recommit {
            self.recommit(slot, original || self.original_ai_active());
        }
        original
    }

    /// [`Self::steer_branching`]'s states 0-2, without the re-commit; whether
    /// the re-commit is due. Counted in [`Self::branching_steps`]. `original` offers the
    /// coin and a mod's preference every route; without it, the planned ones.
    fn step_branching(&mut self, slot: usize, original: bool) -> bool {
        if let Some(steps) = self.branching_steps.get_mut(slot) {
            *steps += 1;
        }
        if self.routes.is_empty() {
            return false;
        }
        let Some(course) = self.course.as_deref() else {
            return false;
        };
        let n = course.len();
        if n == 0 {
            return false;
        }
        let routes = &self.routes;
        let offered = |r: &RouteLine| original || r.plan.is_some();
        let preferred = self.extensions.preferred_route(slot);
        let driver = &self.world.ships[slot].driver;
        let (seed, mut branching) = (driver.seed, driver.branching);
        let mut index = driver.index as usize;
        match branching.route.checked_sub(1).map(usize::from) {
            None => {
                let Some(path) = course.path_of(index % n) else {
                    return false;
                };
                // A mod's `prefer-route` (`crate::extensions`): a route leaving this
                // fork that the coin could have drawn. Ours.
                let preferred = preferred
                    .and_then(|c| routes.iter().position(|r| r.course_route == usize::from(c)))
                    .filter(|&k| routes[k].pre_fork == path && offered(&routes[k]))
                    .and_then(|k| u16::try_from(k + 1).ok());
                let thrown = branching.decided_at != path + 1;
                if !routes.iter().any(|r| r.pre_fork == path) {
                    branching.decided_at = 0;
                    branching.pending = 0;
                } else if thrown {
                    // State 0: one coin sequence per visit to the pre-fork path.
                    branching.decided_at = path + 1;
                    // Our driver's share of the coin for a route whose plan did not
                    // verify stays on the ring (`RaceSim::route_speed_plans`).
                    let candidates = routes
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| r.pre_fork == path && offered(r))
                        .map(|(k, r)| (k, r.choices.as_slice()));
                    let mut visits = branching.visits;
                    let chosen = oag_ai::branch::choose(seed, &mut visits, candidates);
                    branching.visits = visits;
                    branching.pending = chosen.map_or(0, |k| u16::try_from(k + 1).unwrap_or(0));
                }
                // Where gates open and shut, what a craft has settled on by the nose stands: a
                // preference takes the draw's place only until then. A gate shut on that way, and
                // another way open and sooner: it changes to the other one. As late as the coin
                // itself, or while the nose is still far.
                let gates = self.any_gates();
                if gates && (thrown || self.may_change_its_mind(index, path)) {
                    branching.pending = preferred.unwrap_or(branching.pending);
                    if let Some(way) =
                        self.way_past_a_shut_gate(slot, index, branching.pending, original)
                    {
                        branching.pending = way;
                    }
                }
                // The coin is thrown on entering the pre-fork path; the driver
                // moves onto the route's line only within `SWITCH_SAMPLES` of
                // the split, so the shared stretch is driven on the ring's line
                // and plan. A preference held then wins over the coin's draw, which
                // is still made above, so the coin's stream does not move.
                let take = preferred.filter(|_| !gates).unwrap_or(branching.pending);
                if let Some(k) = take.checked_sub(1).map(usize::from)
                    && let Some(r) = routes.get(k)
                {
                    let into = (index % n + n - r.merge) % n;
                    if into < r.kept && r.kept - into <= SWITCH_SAMPLES {
                        branching.route = take;
                        branching.pending = 0;
                        branching.entered = false;
                        index = into;
                    }
                }
            }
            Some(k) => {
                let Some(r) = routes.get(k) else {
                    self.world.ships[slot].driver.branching = branching.on_ring();
                    return false;
                };
                if index >= r.kept {
                    // State 2: on the route's own samples.
                    branching.entered = true;
                } else if branching.entered {
                    // Back on the ring part of the line: past the merge.
                    index = (r.merge + index) % n;
                    branching = branching.on_ring();
                } else if self.short_of_the_nose(r.merge + index, r)
                    && let Some(way) =
                        self.way_past_a_shut_gate(slot, r.merge + index, branching.route, original)
                {
                    // Still on the stretch the ways share: back onto the ring's line, with the
                    // draw changed.
                    index = (r.merge + index) % n;
                    branching.route = 0;
                    branching.pending = way;
                }
            }
        }
        let driver = &mut self.world.ships[slot].driver;
        driver.index = u32::try_from(index).unwrap_or(0);
        driver.branching = branching;
        true
    }

    /// Whether every route that leaves ring path `path` is still far enough from ring sample
    /// `index` for a driver to change its mind.
    fn may_change_its_mind(&self, index: usize, path: u16) -> bool {
        let mut routes = self.routes.iter().filter(|r| r.pre_fork == path);
        routes.all(|r| self.short_of_the_nose(index, r))
    }

    /// The route a craft put down at `position` stands on, as `(k + 1, line index)`: one whose
    /// road holds it where the ring's does not (another arm, or another level of the lap).
    /// `None` on the ring's own road, shared mouths included, and off every road.
    pub(super) fn route_under(&self, position: Vec3) -> Option<(u16, usize)> {
        // The nearest sample of `order`, from `from` on, whose road holds the position.
        let holds = |order: &[u32], from: usize| {
            (from..order.len())
                .filter_map(|i| Some((i, self.spline.sample(order[i] as usize)?)))
                .filter(|(_, sample)| road_holds(sample, position))
                .map(|(i, sample)| (i, Vec3::from_array(sample.pos).distance_squared(position)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        if self.routes.is_empty() || holds(&self.ai_order, 0).is_some() {
            return None;
        }
        self.routes
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                let (at, distance) = holds(&r.order, r.kept)?;
                Some((u16::try_from(k + 1).ok()?, at, distance))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(route, at, _)| (route, at))
    }

    /// The nearest point of any route's own samples (past its ring stretch)
    /// to `position`: the route number (`k + 1`), the line index and the
    /// squared distance. For a cold locate, which otherwise only sees the ring.
    pub(super) fn nearest_route_sample(&self, position: Vec3) -> Option<(u16, usize, f32)> {
        let mut best: Option<(u16, usize, f32)> = None;
        for (k, r) in self.routes.iter().enumerate() {
            let route = u16::try_from(k + 1).unwrap_or(0);
            if let Some((i, distance)) = r.nearest_own_sample(position)
                // Strictly nearer, so a tie keeps the earlier candidate.
                && best.is_none_or(|(_, _, b)| distance < b)
            {
                best = Some((route, i, distance));
            }
        }
        best
    }

    /// A craft knocked off its side of a fork onto another follows the side it
    /// is on.
    ///
    /// `Ai_ChooseBranch`'s state 2 re-commit (`0x08854ae4`-`0x08854e58`): only
    /// on the craft's round-robin tick, one in eight ([`RaceSim::racer_tick`]),
    /// and only when the craft is **off the track and moving**, score it against its own
    /// side's located record and against one point on each sibling with
    /// [`fork_placement_score`], and take the sibling that scores lower.
    /// Siblings are the ring and every route leaving the same fork. The original
    /// relocates on one sibling path; a nested fork has several, and all are
    /// tried here.
    ///
    /// **Which siblings count is ours.** This project's driver is kept off a
    /// route with no verified speed plan, so for it only a plannable route is a
    /// sibling. The original's driver (`original`) reads no plan and re-commits
    /// onto whichever route it is on, as `Ai_ChooseBranch` does: its races
    /// learn no route plans at all, and without this a Zone craft that fell
    /// short of `05_Track`'s first jump onto route 1's deck kept steering at the
    /// ring 60 units above it and ground the wall until its shield was gone.
    fn recommit(&mut self, slot: usize, original: bool) {
        if !self.racer_tick(slot) {
            return;
        }
        let Some(n) = self.course.as_deref().map(Course::len) else {
            return;
        };
        let ship = &self.world.ships[slot];
        // **Not in the air, ours.** State 2 reads no grounded flag, but the
        // original never re-commits in flight: all 65 captured re-commits onto
        // `05_Track`'s deck scored the deck 0.2-3.1, at 1-5 above it. Without this,
        // ours re-commits 10-20 above the deck, scoring it 6-19. What holds the
        // original back is not found (`docs/gameplay/ai.md`, "The re-commit's
        // guards").
        if ship.physics.time_airborne > 0.0 {
            return;
        }
        let position = ship.physics.body.position;
        let moving = ship.physics.body.linear_velocity.length() >= 0.1;
        let branching = ship.driver.branching;
        let index = ship.driver.index as usize;
        let routes = &self.routes;
        // Which fork's stretch the craft is in.
        let fork = match branching.route.checked_sub(1).map(usize::from) {
            Some(k) => {
                let Some(r) = routes.get(k) else { return };
                if !branching.entered || index < r.kept {
                    return;
                }
                r.pre_fork
            }
            None => {
                let stretches = routes
                    .iter()
                    .map(|r| (r.pre_fork, (r.merge + r.kept) % n, r.merge));
                let Some(fork) = fork_behind(stretches, index % n, n) else {
                    return;
                };
                fork
            }
        };
        // The craft's own side is scored at the original's lap cursor record
        // (`racer+0x260`, `craft+0xaf0`): `AiTrack_LocatePosition`'s projection of
        // the craft onto the path it is committed to (`Craft_UpdateLapProgress`
        // honours the excluded path). Ours seeds it from the committed line's sample
        // nearest the craft within the driver's own search window, which keeps it
        // off an overpass and off a third path, then walks to the nearest control
        // point and projects (`docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`,
        // "The re-commit scores a projected record against a control point").
        let order: &[u32] = match branching.route.checked_sub(1).map(usize::from) {
            Some(k) => &routes[k].order,
            None => &self.ai_order,
        };
        let seed = (index.saturating_sub(RECOMMIT_WINDOW)..index + RECOMMIT_WINDOW)
            .filter_map(|i| {
                let s = *order.get(i % order.len().max(1))? as usize;
                Some((s, self.spline.sample(s)?))
            })
            .fold(None::<(usize, f32)>, |best, (s, sample)| {
                let distance = Vec3::from_array(sample.pos).distance_squared(position);
                // Strictly nearer, so a tie keeps the earlier sample.
                if best.is_none_or(|(_, b)| distance < b) {
                    Some((s, distance))
                } else {
                    best
                }
            });
        let Some((seed, _)) = seed else { return };
        let Some((record, own_point)) = own_record(&self.spline, seed, position) else {
            return;
        };
        if !moving || on_the_track(&record, position) {
            return;
        }
        let own = placement_score(&record, position);
        // A sibling must beat the craft's own record by `RECOMMIT_MARGIN`; the
        // original's comparison is strict `<`. Ours.
        let here = own - RECOMMIT_MARGIN;
        if here <= 0.0 {
            return;
        }
        // Each sibling is scored at one control point, as the original's
        // `AiTrack_LocateOnSiblingPath` returns one (`0x0887d4d4`): the sibling's
        // control point nearest, in 3D, the control point the craft's own cursor
        // holds. Not interpolated, and not the best score over the stretch: scored
        // that way, a craft between two converging roads flipped between them every
        // tick.
        let Some(query) = self
            .spline
            .control_of(seed)
            .and_then(|(path, _)| self.spline.control(path, own_point))
            .map(|p| Vec3::from_array(p.lifted_pos()))
        else {
            return;
        };
        // **The mouth rule, ours and for our driver.** A sibling point within a track
        // width of the driver's own line point is no candidate. The original has no such
        // test, and its driver goes without: on Outpost 7 the lower road runs 26 units
        // under the ring, so the rule kept a craft that missed the bridge's ramp steering
        // at the bridge from under it. Without it our driver, on 2048 `sol`, re-commits
        // onto route 1 where it drives its road, and in the race that makes a craft put
        // back before the gap after the descent fails it in a loop
        // (`docs/gameplay/ai.md`, "The re-commit's guards").
        let mouth = record.half_width_left + record.half_width_right;
        let own_line = self
            .ai_sample_for(slot, index)
            .map(|c| Vec3::from_array(c.pos))
            .unwrap_or(position);
        let mut best: Option<(u16, usize, f32)> = None;
        let spline = &self.spline;
        let mut consider = |route: u16, order: &[u32], from: usize, to: usize| {
            // The stretch's control points: its samples at `t = 0`.
            let mut first = None;
            let mut last = None;
            let mut nearest: Option<(usize, &oag_vex::track::SplinePoint, f32)> = None;
            for i in from..to {
                let s = order[i % order.len()] as usize;
                let Some((path, point)) = spline.control_of(s) else {
                    continue;
                };
                if spline.sample_at_control(path, point) != Some(s) {
                    continue;
                }
                let Some(control) = spline.control(path, point) else {
                    continue;
                };
                first.get_or_insert(i);
                last = Some(i);
                let distance = Vec3::from_array(control.lifted_pos()).distance_squared(query);
                // Strictly nearer, so a tie keeps the earlier point.
                if nearest.is_none_or(|(_, _, b)| distance < b) {
                    nearest = Some((i, control, distance));
                }
            }
            let Some((i, control, _)) = nearest else {
                return;
            };
            // Nearest at either end of the stretch: the craft is not alongside
            // it but before or past it, where the stretch joins the ring. On
            // 2048 `mall` a route sharing the fork merges behind the craft, and
            // re-committing onto its last point put the driver back at that
            // merge every tick.
            if Some(i) == first || Some(i) == last {
                return;
            }
            let at = i % order.len();
            if !original && (Vec3::from_array(control.pos) - own_line).length() <= mouth {
                return;
            }
            let score = fork_point_score(control, position);
            if score < here && best.is_none_or(|(_, _, b)| score < b) {
                best = Some((route, at, score));
            }
        };
        for (k, r) in routes.iter().enumerate() {
            // For our driver, only a route the coin may draw is a sibling.
            if r.pre_fork != fork || (r.plan.is_none() && !original) {
                continue;
            }
            let route = u16::try_from(k + 1).unwrap_or(0);
            if route != branching.route {
                consider(route, &r.order, r.kept, r.order.len());
            }
        }
        if branching.route != 0
            && let Some(r) = routes.iter().find(|r| r.pre_fork == fork)
        {
            let split = (r.merge + r.kept) % n;
            let span = (r.merge + n - split) % n;
            consider(0, &self.ai_order, split, split + span);
        }
        let Some((route, at, _)) = best else { return };
        if let Some(count) = self.recommits.get_mut(slot) {
            *count += 1;
        }
        let driver = &mut self.world.ships[slot].driver;
        driver.index = u32::try_from(at).unwrap_or(0);
        driver.branching.route = route;
        driver.branching.entered = route != 0;
    }
}

/// The fork whose stretch, split to merge, holds ring index `ring` of `n`, as its
/// [`RouteLine::pre_fork`]; of several, the one the craft passed last. `stretches` is each
/// route's `(pre_fork, split, merge)`. A fork can lie inside another's stretch, and the ring's
/// sibling there is the road that left at the junction just passed, as
/// `AiTrack_LocateOnSiblingPath` finds it from the path's entry junction. "Last" is counted back
/// from the craft and not by index, since a stretch can run over the start line. Routes with
/// the same split leave the same fork; the first is taken.
pub(super) fn fork_behind(
    stretches: impl Iterator<Item = (u16, usize, usize)>,
    ring: usize,
    n: usize,
) -> Option<u16> {
    stretches
        .map(|(fork, split, merge)| (fork, (ring + n - split) % n, (merge + n - split) % n))
        .filter(|&(_, past, long)| past < long)
        .min_by_key(|&(_, past, _)| past)
        .map(|(fork, ..)| fork)
}

/// The fields of a track record the re-commit reads: the lifted centreline point,
/// `down` (`+0x20`), `lateral` (`+0x30`) and the half-widths (`+0x44`/`+0x48`).
#[derive(Debug, Clone, Copy)]
struct Record {
    lifted: Vec3,
    down: Vec3,
    lateral: Vec3,
    half_width_left: f32,
    half_width_right: f32,
}

impl Record {
    fn sample(sample: &Sample) -> Self {
        let down = Vec3::from_array(sample.down);
        Self {
            lifted: Vec3::from_array(sample.pos) - down * oag_vex::track::HOVER_LIFT,
            down,
            lateral: Vec3::from_array(sample.lateral),
            half_width_left: sample.half_width_left,
            half_width_right: sample.half_width_right,
        }
    }

    fn located(located: &oag_gameplay::grid_walk::Located) -> Self {
        Self {
            lifted: located.position,
            down: located.down,
            lateral: located.lateral,
            half_width_left: located.half_width_left,
            half_width_right: located.half_width_right,
        }
    }

    fn point(point: &oag_vex::track::SplinePoint) -> Self {
        Self {
            lifted: Vec3::from_array(point.lifted_pos()),
            down: Vec3::from_array(point.down),
            lateral: Vec3::from_array(point.lateral),
            half_width_left: point.half_width_left,
            half_width_right: point.half_width_right,
        }
    }
}

/// `Ai_ChooseBranch`'s placement score: how far outside the track's width
/// `position` is, as a fraction of that width, times ten, plus how far it is
/// off the road's surface.
///
/// The second term reads the record's `+0x20` axis (`0x08854b24`), which is
/// `down`, not the tangent: the height off the located point, which the
/// original's track has lifted `HOVER_LIFT` along `down` at load. At five
/// captured re-commits on `05_Track` it gives the original's own two scores to
/// within 0.11 (`docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`, "The
/// score is height, not distance along").
#[must_use]
pub fn fork_placement_score(sample: &Sample, position: Vec3) -> f32 {
    placement_score(&Record::sample(sample), position)
}

/// The re-commit's score of the craft's own side: against `AiTrack_LocatePosition`'s
/// record of `position` on the path of sample `seed` (`racer+0x260`), with the control
/// point that record's cursor holds, the query for the sibling's point.
#[must_use]
pub fn fork_own_score(spline: &Spline, seed: usize, position: Vec3) -> Option<(f32, usize)> {
    let (record, point) = own_record(spline, seed, position)?;
    Some((placement_score(&record, position), point))
}

/// The re-commit's score of a sibling: against its control point itself, not an
/// interpolated record (`AiTrack_LocateOnSiblingPath` returns a point, `0x08854cec`).
#[must_use]
pub fn fork_point_score(point: &oag_vex::track::SplinePoint, position: Vec3) -> f32 {
    placement_score(&Record::point(point), position)
}

fn own_record(spline: &Spline, seed: usize, position: Vec3) -> Option<(Record, usize)> {
    let (located, point) = spline.project(seed, position)?;
    Some((Record::located(&located), point))
}

fn placement_score(record: &Record, position: Vec3) -> f32 {
    let (outside, height) = placement(record, position);
    outside * 10.0 + height
}

/// How far off a road's surface a craft put on it can stand: over the reset's lift and the
/// hulls' spawn heights, under the 26 units by which Outpost 7's lower road runs under the
/// ring. Ours.
const PUT_DOWN_HEIGHT: f32 = 16.0;

/// How far along the road from a sample a position still belongs to it, past the spacing
/// between two samples. Ours.
const PUT_DOWN_REACH: f32 = 12.0;

/// Whether `sample`'s piece of road holds `position`: within its width, near its surface and
/// beside it rather than further along.
fn road_holds(sample: &Sample, position: Vec3) -> bool {
    let (outside, height) = placement(&Record::sample(sample), position);
    let along = (position - Vec3::from_array(sample.pos)).dot(Vec3::from_array(sample.tangent));
    outside == 0.0 && height <= PUT_DOWN_HEIGHT && along.abs() <= PUT_DOWN_REACH
}

/// Whether `position` is on the track at `record`, the re-commit's first test
/// (`0x08854c34`-`0x08854c60`): inside its width and under 5 off its surface.
fn on_the_track(record: &Record, position: Vec3) -> bool {
    let (outside, height) = placement(record, position);
    outside == 0.0 && height < 5.0
}

/// [`fork_placement_score`]'s two terms: the fraction of the track's width
/// `position` is outside it, and its height off the lifted surface.
fn placement(record: &Record, position: Vec3) -> (f32, f32) {
    let offset = position - record.lifted;
    let height = offset.dot(record.down).abs();
    let width = record.half_width_left + record.half_width_right;
    let across = if width > 0.0 {
        (offset.dot(record.lateral) + record.half_width_left) / width
    } else {
        0.0
    };
    let outside = if across < 0.0 {
        -across
    } else if across > 1.0 {
        across - 1.0
    } else {
        0.0
    };
    (outside, height)
}
