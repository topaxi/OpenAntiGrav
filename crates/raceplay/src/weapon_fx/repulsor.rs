//! The Repulsor's particles and field model, for the desktop's view and a port alike.

use oag_core::math::{Mat4, Vec3};
use oag_fx::psys;
use oag_title::Trigger;
use oag_weapons::projectile::repulser::POOL_SIZE;

use crate::SimRace;
use crate::handles::EffectHandles;
use crate::repulser_field::{Field, field_basis, field_matrix};

/// Each pool slot's four running instances and its field model's eases.
#[derive(Debug, Clone)]
pub(crate) struct Repulsors {
    /// The blast, the forward and backward wave, then the fork wave.
    pub(crate) effects: [[Option<psys::Playing>; 4]; POOL_SIZE],
    fields: [Option<Field>; POOL_SIZE],
}

impl Default for Repulsors {
    fn default() -> Self {
        Self {
            effects: [[None; 4]; POOL_SIZE],
            fields: [None; POOL_SIZE],
        }
    }
}

impl Repulsors {
    /// Steps every live Repulsor's field model one tick, starting one on the tick its slot fills
    /// and dropping it when the slot empties.
    fn advance_fields(&mut self, core: &SimRace) {
        for (index, field) in self.fields.iter_mut().enumerate() {
            let Some(repulser) = core.sim.world.repulsers[index] else {
                *field = None;
                continue;
            };
            let field = field.get_or_insert_with(Field::new);
            field.step(repulser.age, repulser.fronts.is_some());
        }
    }

    /// Each slot's field model matrix, alpha and the Repulsor's age (the texture track's time:
    /// `Repulser_Init` seeds the model with `Node_SetAnimTimeTree(0.0)`) for every slot with a
    /// live field and a spline sample under its firer.
    pub(crate) fn draws(&self, core: &SimRace) -> [Option<(Mat4, f32, f32)>; POOL_SIZE] {
        std::array::from_fn(|index| {
            let field = self.fields[index]?;
            let repulser = core.sim.world.repulsers[index]?;
            let firer = core.sim.world.ships[repulser.owner as usize]
                .physics
                .body
                .position;
            let (_, sample, _) = core.sim.spline.nearest(firer)?;
            let matrix = field_matrix(
                firer,
                Vec3::from_array(sample.lateral),
                Vec3::from_array(sample.down),
                field.scale(),
            );
            Some((matrix, field.drawn_alpha(), repulser.age))
        })
    }

    /// Keeps each live Repulser's particle instances where the original
    /// keeps them, and releases them when it retires.
    ///
    /// - [`Trigger::RepulserBlast`] starts on the Repulser's first tick
    ///   (`Repulser_Init`) at the firer and follows the firer from then on,
    ///   because the matrix it is anchored to (`+0x1a0`) is rebuilt from the
    ///   firer's node every tick.
    /// - Two [`Trigger::Repulser`]s start on the tick the waves start
    ///   (`Repulser_SpawnWaves`) and follow the two wave centres.
    /// - A third [`Trigger::Repulser`] starts on the update a wave forks at a
    ///   split. All four are released when the slot empties (`Repulser_Reset`).
    ///
    /// The field model `Data\Weapons\pulse_repulsorwave.vex` steps here too
    /// ([`Repulsors::draws`]), and the blast takes the field's
    /// unscaled basis turned by its spin, the matrix `+0x1a0` it is anchored
    /// to (`Repulser_UpdateFieldModel`, `0x08876168`).
    pub(crate) fn advance(
        &mut self,
        core: &SimRace,
        stage: &mut psys::Stage,
        handles: &EffectHandles,
    ) -> [Option<Vec3>; POOL_SIZE] {
        let dt = core.sim.dt;
        self.advance_fields(core);
        let mut spawned = [None; POOL_SIZE];
        for index in 0..core.sim.world.repulsers.len() {
            let live = self.effects[index];
            let Some(repulser) = core.sim.world.repulsers[index] else {
                for playing in live.into_iter().flatten() {
                    stage.release(playing);
                }
                self.effects[index] = [None; 4];
                continue;
            };
            let firer = core.sim.world.ships[repulser.owner as usize]
                .physics
                .body
                .position;
            // The first tick, and only the first: a refused attach is not
            // retried later, so the blast cannot appear late.
            if live[0].is_none() && repulser.age <= dt * 1.5 {
                if let Some(effect) = handles.get(Trigger::RepulserBlast).cloned() {
                    let playing = stage.attach(&effect, firer, 1.0);
                    // `Repulser_SpawnBlastEffect` hands `Psys_Spawn_q` its `+0x1a0` by
                    // pointer (`param_5 = 1`), so the beads (flag `0x2`) ride it.
                    if let Some(playing) = playing {
                        stage.set_rides_frame(playing, true);
                    }
                    self.effects[index][0] = playing;
                }
            } else if let Some(playing) = live[0] {
                stage.follow(playing, firer);
            }
            if let (Some(playing), Some(field), Some((_, sample, _))) = (
                self.effects[index][0],
                self.fields[index],
                core.sim.spline.nearest(firer),
            ) {
                let (side, up, _) = field_basis(
                    Vec3::from_array(sample.lateral),
                    Vec3::from_array(sample.down),
                );
                stage.orient(playing, up);
                let spun = oag_core::math::Quat::from_axis_angle(up, field.spin) * side;
                stage.stretch(playing, 1.0, spun);
            }
            let Some(fronts) = repulser.fronts else {
                continue;
            };
            // The spawn tick is the one where the fronts have not moved. It is
            // also when `Repulser_SpawnWaves` starts screen flash kind 2 at the
            // firer (`FUN_088f00c0(.., 2, ..)`, `0x088765ac`).
            let spawning = fronts[0].previous == fronts[0].point && live[1].is_none();
            if spawning {
                spawned[index] = Some(firer);
            }
            // The fork's own `WO_REPULSER` (`REP2`, `0x32504552`), started on the
            // update it forks (`Repulser_AdvanceWave`, `0x08876914`) and anchored
            // at `+0xe0`, its matrix.
            let fork = repulser
                .fork
                .map(|fork| (fork.front, fork.front.previous == fork.front.point));
            let waves = [
                Some((fronts[0], spawning)),
                Some((fronts[1], spawning)),
                fork,
            ];
            for (slot, (front, starts)) in waves
                .into_iter()
                .enumerate()
                .filter_map(|(slot, wave)| Some((slot, wave?)))
            {
                let playing = match live[1 + slot] {
                    Some(playing) => {
                        stage.follow(playing, front.point);
                        Some(playing)
                    }
                    None if starts => {
                        let effect = handles.get(Trigger::Repulser).cloned();
                        let attached = effect.and_then(|e| stage.attach(&e, front.point, 1.0));
                        self.effects[index][1 + slot] = attached;
                        attached
                    }
                    None => None,
                };
                // `Repulser_AdvanceWave` builds the wave's matrix at unit scale
                // with `Y` the point's negated `down` and `Z` `across x up`
                // negated for direction 0, so `X` (`Y x Z`) is `-across` for the
                // forward wave and its fork and `across` for the backward one:
                // either way `Z` is the wave's travel, and shape 8's half ring
                // bows ahead of it. It then sets the instance's extent co-factor
                // (`+0x2c`) to the distance between the track's two edges over
                // `100` (`0x08876fc0..0x08877020`), so the root's `50` is half
                // the track's width. The same frame and width here, from the
                // nearest spline sample to the wave's centre.
                if let Some(playing) = playing
                    && let Some((_, sample, _)) = core.sim.spline.nearest(front.point)
                {
                    let lateral = Vec3::from_array(sample.lateral);
                    let backward = slot == 1;
                    let across = if backward { lateral } else { -lateral };
                    let up = -Vec3::from_array(sample.down);
                    let width =
                        (lateral * (sample.half_width_left + sample.half_width_right)).length();
                    stage.orient(playing, up);
                    stage.stretch(playing, width / 100.0, across);
                }
            }
        }
        spawned
    }
}
