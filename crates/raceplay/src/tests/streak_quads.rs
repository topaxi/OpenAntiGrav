//! Ours' streak quads per emitter, in the units `scripts/hd-particle-geometry.py` reads the
//! original's in: long side, short side, their ratio and the vertex colour.
//!
//! **A sweep, not a gate:** `#[ignore]`d and a no-op unless `OAG_SWEEP` and `OAG_STREAK_EFFECTS` are
//! set. It needs the HD disc image.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_STREAK_EFFECTS=WO_QUAKE,WO_MINE_EXPLO OAG_STREAK_TICKS=30,240,4 cargo nextest run \
//!     -p oag-raceplay --run-ignored only --no-capture streak_quads
//! ```
//!
//! `OAG_STREAK_TICKS` is `FROM,TO,STEP` in simulation ticks after the effect starts (default
//! `30,240,4`). `OAG_STREAK_VELOCITY` is `x,y,z` in units a second handed to the effect as its
//! carried velocity at the start (each emitter takes its own `+0x4d0` share), in the camera's
//! axes: `x` right, `y` up, `z` towards the viewer. `OAG_STREAK_CAMERA` is
//! `vx,vy,vz,below,behind`: a camera moving at that velocity, `behind` units back from the effect's
//! start and `below` units above it, so HD's bar is built at one depth as in a race (the quads whose
//! corners are all in front of it are the ones measured). `OAG_STREAK_ANCHOR` is `vx,vy,vz`: the
//! velocity of the point an attached effect rides. Each effect draws from HD's shared particle pool, is loaded with HD's own lists plus
//! its own name in `far_bars`, `capped_bars` and `sprites`, started at the origin at scale 1,
//! stepped over four seeds, and measured as seen by a camera looking down -Z. Each streak emitter is measured alone: the others keep emitting, so a
//! child spawns off its parent, but draw with zero alpha. `docs/rendering/particle-fill.md`,
//! "The weapon effects' streaks against the original" reads the result.

use oag_core::math::Vec3;
use oag_core::rng::Rng;
use oag_fx::psys::guard::GuardBand;
use oag_fx::psys::{Cull, Effect, Render, System, TICK_HZ};

/// The tenth, middle and ninth-tenth of `values`.
fn deciles(values: &mut [f32]) -> (f32, f32, f32) {
    values.sort_by(f32::total_cmp);
    match values.len() {
        0 => (0.0, 0.0, 0.0),
        n => (values[n / 10], values[n / 2], values[n * 9 / 10]),
    }
}

/// `(long, short, colour, view depth)` of every visible quad of `solo`'s ticks `from..to` in steps of `step`.
fn quads(
    solo: &Effect,
    from: usize,
    to: usize,
    step: usize,
    carried: Vec3,
    camera: Option<[f32; 5]>,
    anchor: Vec3,
) -> Vec<(f32, f32, [f32; 4], f32)> {
    let mut found = Vec::new();
    for seed in 1..=4u64 {
        let mut system = System::new();
        let mut rng = Rng::new(seed);
        system.ignite(solo, Vec3::ZERO, 1.0);
        system.carry(solo, carried);
        for tick in 0..to {
            let at = anchor * (tick as f32 / TICK_HZ);
            system.advance(solo, 1.0 / TICK_HZ, at, Vec3::Y, &mut rng);
            if tick < from || tick % step != 0 {
                continue;
            }
            let band = camera.map(|[x, y, z, below, behind]| GuardBand {
                eye: Vec3::new(0.0, below, behind) + Vec3::new(x, y, z) * (tick as f32 / TICK_HZ),
                right: Vec3::X,
                up: Vec3::Y,
                forward: Vec3::NEG_Z,
            });
            let (mut additive, mut over) = (Vec::new(), Vec::new());
            let cull = Cull {
                hidden: &[],
                seen: None,
                guard: band.as_ref(),
                near: None,
                most: None,
            };
            system.extend_vertices(&mut additive, &mut over, solo, Vec3::X, Vec3::Y, cull);
            for six in additive.chunks(6).chain(over.chunks(6)) {
                // The strip's four corners: two across one end, two across the other.
                let corners = [six[0], six[1], six[4], six[2]];
                if let Some(band) = &band
                    && corners
                        .iter()
                        .any(|c| (Vec3::from(c.position) - band.eye).dot(band.forward) < 0.5)
                {
                    continue;
                }
                let side = |a: usize, b: usize| {
                    let (p, q) = (corners[a].position, corners[b].position);
                    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
                };
                let first = (side(0, 1) + side(3, 2)) / 2.0;
                let second = (side(1, 2) + side(0, 3)) / 2.0;
                let (long, short) = (first.max(second), first.min(second));
                if short > 1e-4 && corners[0].colour[3] > 0.0 {
                    let depth = band.as_ref().map_or(0.0, |band| {
                        corners
                            .iter()
                            .map(|c| (Vec3::from(c.position) - band.eye).dot(band.forward))
                            .sum::<f32>()
                            / 4.0
                    });
                    found.push((long, short, corners[0].colour, depth));
                }
            }
        }
    }
    found
}

#[test]
#[ignore = "a sweep: set OAG_SWEEP and OAG_STREAK_EFFECTS"]
fn streak_quads() {
    let (Some(_), Ok(names)) = (
        std::env::var_os("OAG_SWEEP"),
        std::env::var("OAG_STREAK_EFFECTS"),
    ) else {
        return;
    };
    let ticks: Vec<usize> = std::env::var("OAG_STREAK_TICKS")
        .unwrap_or_else(|_| "30,240,4".to_string())
        .split(',')
        .map(|v| v.parse().expect("a tick number"))
        .collect();
    let [from, to, step] = ticks[..] else {
        panic!("OAG_STREAK_TICKS is FROM,TO,STEP");
    };
    let vector = |name: &str| {
        std::env::var(name).map_or(Vec3::ZERO, |value| {
            let v: Vec<f32> = value
                .split(',')
                .map(|v| v.parse().expect("a velocity component"))
                .collect();
            Vec3::new(v[0], v[1], v[2])
        })
    };
    let (carried, anchor) = (vector("OAG_STREAK_VELOCITY"), vector("OAG_STREAK_ANCHOR"));
    let camera = std::env::var("OAG_STREAK_CAMERA").ok().map(|value| {
        let v: Vec<f32> = value
            .split(',')
            .map(|v| v.parse().expect("a camera number"))
            .collect();
        <[f32; 5]>::try_from(v).expect("vx,vy,vz,below,behind")
    });
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    for name in names.split(',') {
        let name: &'static str = Box::leak(name.to_string().into_boxed_str());
        let mut effects = *title.effects;
        let mut far_bars = effects.far_bars.to_vec();
        far_bars.push(name);
        effects.far_bars = Box::leak(far_bars.into_boxed_slice());
        let mut capped_bars = effects.capped_bars.to_vec();
        capped_bars.push(name);
        effects.capped_bars = Box::leak(capped_bars.into_boxed_slice());
        let mut sprites = effects.sprites.to_vec();
        sprites.push(name);
        effects.sprites = Box::leak(sprites.into_boxed_slice());
        let effects: &'static oag_title::Effects = Box::leak(Box::new(effects));
        let (effect, _) = crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            name,
            false,
            effects.colour_walk,
            effects,
        )
        .expect("the effect loads");
        for (index, spec) in effect.emitters.iter().enumerate() {
            if spec.render == Render::Billboard {
                continue;
            }
            let mut solo = effect.clone();
            for (other, emitter) in solo.emitters.iter_mut().enumerate() {
                if other != index {
                    emitter.colour_divisor = f32::INFINITY;
                }
            }
            let found = quads(&solo, from, to, step, carried, camera, anchor);
            let mut long: Vec<f32> = found.iter().map(|q| q.0).collect();
            let mut short: Vec<f32> = found.iter().map(|q| q.1).collect();
            let mut ratio: Vec<f32> = found.iter().map(|q| q.0 / q.1).collect();
            let colour: [f32; 4] = std::array::from_fn(|channel| {
                let mut values: Vec<f32> = found.iter().map(|q| q.2[channel]).collect();
                deciles(&mut values).1
            });
            let (long, short, ratio) =
                (deciles(&mut long), deciles(&mut short), deciles(&mut ratio));
            let depth = deciles(&mut found.iter().map(|q| q.3).collect::<Vec<f32>>()).1;
            println!(
                "{name} {:<24} inherit {} {:?} n={} long {:.3}/{:.3}/{:.3} short {:.3}/{:.3}/{:.3} ratio {:.2}/{:.2}/{:.2} rgba {:?} depth {depth:.1}",
                spec.name,
                spec.velocity_inherit,
                spec.render,
                found.len(),
                long.0,
                long.1,
                long.2,
                short.0,
                short.1,
                short.2,
                ratio.0,
                ratio.1,
                ratio.2,
                colour.map(|channel| (channel * 255.0) as i32),
            );
        }
    }
}
