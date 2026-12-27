//! The Quake's bump of the road and the shield shell's colour, drawn between ticks.
//!
//! Both are state a tick sets and a draw reads: the wave's place on the course (the Pulse
//! ripple's CPU vertex rewrite, `scene/frame/road.rs`), the surface uniform HD, 2048 and
//! Omega's road reads (`Race::quake_wave`), and the colour the shell has faded to. The wave
//! moves 4.5 units a tick on a bump a dozen units high, so drawn at 60 Hz its front edge
//! judders on a faster panel.
//!
//! What is blended is the state the tick left, never the vertices. A blend is skipped, and
//! the current tick drawn as it is, where it would sweep something that is not motion: a wave
//! that is not the one a tick ago (it began this tick, or a re-press replaced it), one that
//! has just gone, a shell that has just come up or just gone. At draw alpha `1.0` every
//! reader returns the tick's own value untouched.

use super::*;
use oag_mesh_render::mesh_render::QuakeWave;
use oag_render::ripple::Wave;
use oag_weapons::projectile::quake::Wave as SimWave;

/// What the road draws from, as the previous tick left it.
#[derive(Debug, Clone, Copy)]
pub(super) struct RoadPose {
    /// The simulation's wave, `None` with none in flight.
    wave: Option<SimWave>,
    /// The surface uniforms [`RaceView::quake_surface`] held.
    surface: [Option<QuakeWave>; 2],
}

impl RoadPose {
    pub(super) fn of(core: &SimRace, view: &RaceView) -> Self {
        Self {
            wave: core.sim.world.quake,
            surface: view.quake_surface,
        }
    }
}

/// Whether `current` is the wave `previous` was a tick ago, moved on: the same shooter and way
/// round, and older. A wave that began this tick, or a re-press that replaced a travelling
/// one, is not, and would sweep the bump across the track in one frame.
fn same_wave(previous: &SimWave, current: &SimWave) -> bool {
    previous.owner == current.owner
        && previous.direction == current.direction
        && previous.age < current.age
}

/// `previous` carried `alpha` of the way to `current` along a course of length `ring`, the
/// shorter way round (`ring` of `0.0` is no loop): across the start line a wave at `1999.0`
/// then `3.5` on a `2000.0` lap goes through `0.0`, not back through `1000.0`.
pub(crate) fn along(previous: f32, current: f32, alpha: f32, ring: f32) -> f32 {
    let mut step = current - previous;
    if ring > 0.0 {
        step = (step + ring * 0.5).rem_euclid(ring) - ring * 0.5;
    }
    previous + step * alpha
}

fn lerp(from: f32, to: f32, alpha: f32) -> f32 {
    from + (to - from) * alpha
}

fn lerp4(from: [f32; 4], to: [f32; 4], alpha: f32) -> [f32; 4] {
    std::array::from_fn(|i| lerp(from[i], to[i], alpha))
}

impl RaceView {
    /// The alpha to blend by when the latest tick path stepped the world by exactly one tick,
    /// `None` otherwise: a flyby or cosmetic tick holds the world still, and a reader keyed on
    /// [`World::tick`] must hold with it.
    pub(super) fn world_alpha(&self, core: &SimRace) -> Option<f32> {
        let poses = &self.poses;
        let previous = poses.previous.as_ref()?;
        (poses.alpha < 1.0 && previous.world_tick + 1 == core.sim.world.tick).then_some(poses.alpha)
    }

    /// The previous tick's wave and the alpha to blend toward the current one by, `None` when
    /// the road is drawn at this tick.
    fn wave_between(&self, core: &SimRace) -> Option<(SimWave, f32)> {
        let alpha = self.world_alpha(core)?;
        let previous = self.poses.previous.as_ref()?.road.wave?;
        same_wave(&previous, &core.sim.world.quake?).then_some((previous, alpha))
    }

    /// The bump the Pulse ripple rewrites the road to, at the draw alpha: `None` with no wave
    /// in flight. Its position and age are blended, and the profile read off them
    /// ([`Wave::at`]), so a vertex rises and falls as the crest passes it rather than in
    /// 4.5-unit steps. `progress` takes the shorter way round the lap, so a wave crossing the
    /// start line does not run backwards for a frame.
    pub(crate) fn ripple_wave(&self, core: &SimRace) -> Option<Wave> {
        let current = core.sim.world.quake?;
        let barred = core.sim.quake_barred_route(&current);
        let Some((previous, alpha)) = self.wave_between(core) else {
            return Some(Wave {
                barred,
                ..Wave::at(current.progress, current.direction, current.age)
            });
        };
        let ring = core.sim.course.as_deref().map_or(0.0, |c| c.length());
        Some(Wave {
            barred,
            ..Wave::at(
                along(previous.progress, current.progress, alpha, ring),
                current.direction,
                lerp(previous.age, current.age, alpha),
            )
        })
    }

    /// The road's lift uniform at the draw alpha: what HD, 2048 and Omega's surfaces read
    /// (`QuakeWave::off` with no wave in flight). Each field is blended and the offset rebuilt
    /// from the blended edge points; `up` stays a lerp of two near-parallel unit vectors, not
    /// renormalised.
    pub(crate) fn quake_surface_drawn(&self, core: &SimRace) -> [QuakeWave; 2] {
        std::array::from_fn(|front| self.front_surface_drawn(core, front))
    }

    fn front_surface_drawn(&self, core: &SimRace, front: usize) -> QuakeWave {
        let Some(current) = self.quake_surface[front] else {
            return QuakeWave::off();
        };
        let blended = self.wave_between(core).and_then(|(_, alpha)| {
            let previous = self.poses.previous.as_ref()?.road.surface[front]?;
            let jump = Vec3::from_slice(&previous.point_a[..3])
                .distance(Vec3::from_slice(&current.point_a[..3]));
            (jump <= SNAP_DISTANCE).then_some((previous, alpha))
        });
        let Some((previous, alpha)) = blended else {
            return current;
        };
        let point_a = lerp4(previous.point_a, current.point_a, alpha);
        let point_b = lerp4(previous.point_b, current.point_b, alpha);
        let across = Vec3::from_slice(&point_b[..3]) - Vec3::from_slice(&point_a[..3]);
        QuakeWave {
            point_b,
            point_a,
            offset: [across.x, across.y, across.z, across.length()],
            up: lerp4(previous.up, current.up, alpha),
        }
    }

    /// The colour the craft in `slot`'s shell is drawn at: the fade between the last two ticks'
    /// at the draw alpha, with this tick's flicker on it. Drawn at this tick across a shell
    /// that was not up a tick ago (an activation jumps the colour) or is not now.
    pub(crate) fn shell_colour_of(&self, core: &SimRace, slot: usize) -> [f32; 4] {
        let state = &self.shield[slot];
        let from = match (self.ship_alpha(core, slot), &self.poses.previous) {
            (Some(alpha), Some(previous)) if previous.ships[slot].shield_up && state.visible() => {
                Some((previous.ships[slot].shield_fade, alpha))
            }
            _ => None,
        };
        match from {
            Some((from, alpha)) => state.shell_colour_from(lerp4(from, state.fade(), alpha)),
            None => state.shell_colour(),
        }
    }
}
