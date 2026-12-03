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
//! `30,240,4`). An instance holds `oag_fx::psys::MAX_PARTICLES` particles and evicts the one nearest
//! death, so a late window reads a looping effect with its short-lived emitters starved. Each effect is loaded with HD's own lists plus its own name in `far_bars`,
//! `capped_bars` and `sprites`, started at the origin at scale 1, stepped over four seeds, and measured as seen by a
//! camera looking down -Z. Each streak emitter is measured alone: the others keep emitting, so a
//! child spawns off its parent, but draw with zero alpha. `docs/rendering/particle-fill.md`,
//! "The weapon effects' streaks against the original" reads the result.

use oag_core::math::Vec3;
use oag_core::rng::Rng;
use oag_fx::psys::{Effect, Render, System, TICK_HZ};

/// The tenth, middle and ninth-tenth of `values`.
fn deciles(values: &mut [f32]) -> (f32, f32, f32) {
    values.sort_by(f32::total_cmp);
    match values.len() {
        0 => (0.0, 0.0, 0.0),
        n => (values[n / 10], values[n / 2], values[n * 9 / 10]),
    }
}

/// `(long, short, colour)` of every visible quad of `solo`'s ticks `from..to` in steps of `step`.
fn quads(solo: &Effect, from: usize, to: usize, step: usize) -> Vec<(f32, f32, [f32; 4])> {
    let mut found = Vec::new();
    for seed in 1..=4u64 {
        let mut system = System::new();
        let mut rng = Rng::new(seed);
        system.ignite(solo, Vec3::ZERO, 1.0);
        for tick in 0..to {
            system.advance(solo, 1.0 / TICK_HZ, Vec3::ZERO, Vec3::Y, &mut rng);
            if tick < from || tick % step != 0 {
                continue;
            }
            let (additive, over) = system.vertices(solo, Vec3::X, Vec3::Y);
            for six in additive.chunks(6).chain(over.chunks(6)) {
                // The strip's four corners: two across one end, two across the other.
                let corners = [six[0], six[1], six[4], six[2]];
                let side = |a: usize, b: usize| {
                    let (p, q) = (corners[a].position, corners[b].position);
                    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
                };
                let first = (side(0, 1) + side(3, 2)) / 2.0;
                let second = (side(1, 2) + side(0, 3)) / 2.0;
                let (long, short) = (first.max(second), first.min(second));
                if short > 1e-4 && corners[0].colour[3] > 0.0 {
                    found.push((long, short, corners[0].colour));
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
            let found = quads(&solo, from, to, step);
            let mut long: Vec<f32> = found.iter().map(|q| q.0).collect();
            let mut short: Vec<f32> = found.iter().map(|q| q.1).collect();
            let mut ratio: Vec<f32> = found.iter().map(|q| q.0 / q.1).collect();
            let colour: [f32; 4] = std::array::from_fn(|channel| {
                let mut values: Vec<f32> = found.iter().map(|q| q.2[channel]).collect();
                deciles(&mut values).1
            });
            let (long, short, ratio) =
                (deciles(&mut long), deciles(&mut short), deciles(&mut ratio));
            println!(
                "{name} {:<24} n={} long {:.3}/{:.3}/{:.3} short {:.3}/{:.3}/{:.3} ratio {:.2}/{:.2}/{:.2} rgba {:?}",
                spec.name,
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
