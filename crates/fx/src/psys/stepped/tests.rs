use oag_core::math::Vec3;
use oag_core::rng::Rng;
use oag_pob::{Channel, ChannelMode};

use super::SizeSteps;
use crate::psys::System;
use crate::psys::particle::Particle;
use crate::psys::tests::{DT, effect};

fn keyframed(lo: f32, hi: f32, keys: &[(f32, f32)]) -> Channel {
    Channel {
        period: 0.0,
        mode: ChannelMode::Keyframed,
        lo,
        hi,
        keys: keys.to_vec(),
    }
}

/// `WO_MISSILE_BOUNCE`'s root size block, as HD's disc authors it.
fn bounce_size() -> Channel {
    keyframed(
        0.0,
        2.0,
        &[
            (0.0, 1.0),
            (0.125_641, 0.130_137),
            (0.435_897, 0.130_137),
            (1.0, 0.0),
        ],
    )
}

/// And its alpha block, whose `0.933` key is a time of the merged timeline.
fn bounce_alpha() -> Channel {
    keyframed(0.0, 255.0, &[(0.0, 1.0), (0.933_333, 1.0), (1.0, 0.0)])
}

fn still() -> Channel {
    Channel {
        period: 0.0,
        mode: ChannelMode::Constant,
        lo: 0.0,
        hi: 0.0,
        keys: Vec::new(),
    }
}

/// The half size of one particle, life 15 ticks, over its first `draws` draws, with the size
/// block stepped or read at the particle's age.
fn halves(stepped: bool, draws: usize) -> Vec<f32> {
    let mut built = (*effect("probe", false, 1.0)).clone();
    let spec = &mut built.emitters[0];
    spec.lifetime_ticks = (15.0, 0.0);
    spec.size = bounce_size();
    spec.alpha = bounce_alpha();
    spec.size_steps = stepped
        .then(|| SizeSteps::from_blocks([&bounce_alpha(), &bounce_size(), &still(), &still()]))
        .flatten();
    let effect = std::sync::Arc::new(built);
    let mut rng = Rng::new(5);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    let mut halves = Vec::new();
    for _ in 0..draws {
        system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        let (additive, over) = system.vertices(&effect, Vec3::X, Vec3::Y);
        let xs = additive.iter().chain(&over).map(|v| v.position[0]);
        let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        halves.push((hi - lo) / 2.0);
    }
    halves
}

/// HD's update moves a segment once per update and only after drawing: with a 15-tick life the
/// bounce's steep first segment (`2.0` to `0.26` in `0.126` of the life) is integrated for one
/// update, `2 - 13.85 / 15 = 1.077`, and then the flat segment holds that value. Read at the age,
/// the keys put it at `0.26` from the third draw on, the shrink the original's films do not show
/// (`docs/rendering/particle-fill.md`, "The weapon effects' streaks against the original").
#[test]
fn a_stepped_size_block_holds_what_one_update_of_a_short_segment_reached() {
    let stepped = halves(true, 7);
    let read = halves(false, 7);
    for (draw, (got, want)) in stepped
        .iter()
        .zip([2.0, 1.0769, 1.0769, 1.0769, 1.0769, 1.0769, 1.0769])
        .enumerate()
    {
        assert!(
            (got - want).abs() < 1e-3,
            "stepped draw {draw}: {stepped:?}"
        );
    }
    for (draw, (got, want)) in read
        .iter()
        .zip([2.0, 1.0769, 0.2603, 0.2603, 0.2603, 0.2603, 0.2603])
        .enumerate()
    {
        assert!((got - want).abs() < 1e-3, "read draw {draw}: {read:?}");
    }
}

/// The bake merges the four blocks' times, one within `0.01` of the last kept is dropped, and a
/// keyframed block with a period makes it give up.
#[test]
fn the_bake_merges_the_blocks_times_and_gives_up_on_a_period() {
    let alpha = keyframed(0.0, 1.0, &[(0.0, 0.0), (0.505, 1.0), (1.0, 0.0)]);
    let size = keyframed(1.0, 3.0, &[(0.0, 1.0), (0.5, 0.0), (1.0, 0.5)]);
    let steps = SizeSteps::from_blocks([&alpha, &size, &still(), &still()]).expect("bakes");
    assert_eq!(steps.times, vec![0.0, 0.5, 1.0, f32::MAX]);
    assert_eq!(steps.start, 3.0);
    assert_eq!(steps.rates, vec![-4.0, 2.0, 0.0]);

    let mut looping = alpha.clone();
    looping.period = 1.0;
    assert_eq!(
        SizeSteps::from_blocks([&looping, &size, &still(), &still()]),
        None
    );
    assert_eq!(
        SizeSteps::from_blocks([&alpha, &still(), &still(), &still()]),
        None,
        "a size block that is not keyframed is read as it is"
    );
}

/// Past its own last key a block bakes to `0`, not to its last value: the bake's walk runs out.
#[test]
fn a_block_past_its_last_key_bakes_to_zero() {
    let alpha = keyframed(0.0, 1.0, &[(0.0, 1.0), (1.0, 0.0)]);
    let size = keyframed(0.0, 2.0, &[(0.0, 1.0), (0.5, 0.5)]);
    let steps = SizeSteps::from_blocks([&alpha, &size, &still(), &still()]).expect("bakes");
    assert_eq!(steps.times, vec![0.0, 0.5, 1.0, f32::MAX]);
    assert_eq!(steps.rates, vec![-2.0, -2.0, 0.0]);
}

/// A stepped value can overshoot below zero, and nothing clamps it: HD's `PartRender` draws a
/// negative `+0x70` as the same quad mirrored, never capped (`size / z` is then positive), and so
/// does ours. Here the second update lands in a `-9` segment: `1 - 9 / 2 = -3.5`.
#[test]
fn an_overshot_size_draws_mirrored_at_its_own_extent() {
    let size = keyframed(0.0, 1.0, &[(0.0, 1.0), (0.1, 0.9), (0.2, 0.0)]);
    let alpha = keyframed(0.0, 255.0, &[(0.0, 1.0), (1.0, 1.0)]);
    let mut built = (*effect("probe", false, 1.0)).clone();
    let spec = &mut built.emitters[0];
    spec.lifetime_ticks = (2.0, 0.0);
    spec.size = size.clone();
    spec.alpha = alpha.clone();
    spec.size_steps = SizeSteps::from_blocks([&alpha, &size, &still(), &still()]);
    let effect = std::sync::Arc::new(built);
    let mut rng = Rng::new(5);
    let mut system = System::new();
    system.ignite(&effect, Vec3::ZERO, 1.0);
    let mut halves = Vec::new();
    for _ in 0..2 {
        system.advance(&effect, DT, Vec3::ZERO, Vec3::Y, &mut rng);
        let (additive, over) = system.vertices(&effect, Vec3::X, Vec3::Y);
        let xs = additive.iter().chain(&over).map(|v| v.position[0]);
        let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        halves.push((hi - lo) / 2.0);
    }
    assert!((halves[0] - 1.0).abs() < 1e-3, "{halves:?}");
    assert!((halves[1] - 3.5).abs() < 1e-3, "{halves:?}");
}

/// Wipeout Pulse's `WO_MISSILE_BOUNCE` `drift_down`, baked off the PSP disc, holds what the
/// original's table does and draws what the original drew: its size keys at `0.4359` and `0.4385`
/// are one time of the merged timeline, and the first draw past it still holds `0.995` where the
/// keys give `0.33` (`docs/ghidra/functions/psp-pulse-usa/particle-channels.md`, "Read live").
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulses_baked_drift_down_draws_what_the_original_drew() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let mut archive =
        oag_assets::Archive::open(&format!("{}:PSP_GAME/USRDIR/Data.wad", image.display()))
            .expect("open Data.wad");
    let blob = archive
        .read_name(&crate::sparks::effect_path("WO_MISSILE_BOUNCE"))
        .expect("the entry reads");
    let effect = crate::psys::Effect::parse(&blob, crate::psys::ColourScale::Full).expect("parses");
    let steps = effect
        .emitters
        .iter()
        .find(|e| e.name == "drift_down")
        .and_then(|e| e.authored_size_steps.clone())
        .expect("drift_down bakes");

    let close = |got: &[f32], want: &[f32], tolerance: f32| {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < tolerance, "{got:?} against {want:?}");
        }
    };
    close(
        &steps.times[..6],
        &[0.0, 0.4359, 0.5744, 0.7179, 0.8436, 1.0],
        1e-3,
    );
    close(
        &steps.rates[..5],
        &[1.595, -2.562, 2.47, -0.038, 0.031],
        5e-3,
    );

    // One particle's life, 69.4 updates at the original's age step of `0.4475 / 31`.
    let d_age = 0.4475 / 31.0;
    let mut particle = Particle::DEAD;
    steps.seed(&mut particle);
    let (mut age, mut drawn) = (0.0, Vec::new());
    for _ in 0..32 {
        drawn.push(particle.stepped_size);
        age += d_age;
        steps.step(&mut particle, age, d_age);
    }
    close(
        &[drawn[0], drawn[1], drawn[30], drawn[31]],
        &[0.3048, 0.3283, 0.9955, 0.9585],
        3e-3,
    );
}
