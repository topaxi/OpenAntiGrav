//! 2048's flipbooks walk as HD's do: a random spawn inside the record's range, one rate step
//! an update, the hold, the wrap at `count - 0.01`
//! (`docs/ghidra/functions/vita-2048-eu-v104/particle-flipbooks.md`).

use std::sync::Arc;

use oag_core::Rng;
use oag_core::math::Vec3;
use oag_fx::psys::{Effect, Library, System, TICK_HZ};
use oag_title::{Title, engine_effects};

/// `BIG_BANGS`, the Rocket wall burst's `WO2048_smoke_8x4` emitter: cells 0 to 6 at spawn, held
/// on 31, the sheet's last and grey smoke.
struct BigBangs {
    effect: Arc<Effect>,
    rect: [f32; 4],
}

fn big_bangs() -> Option<BigBangs> {
    let source = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    let mut archives = oag_2048::open(&source.display().to_string()).expect("2048 opens");
    let title: &Title = oag_2048::TITLE;
    let (effect, _) = crate::assets::listed_particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
        title.effects,
        engine_effects::TRACK_BLAST_EFFECT,
        false,
        title.effects.colour_walk,
        title.effects,
    )
    .expect("the effect loads");
    let mut library = Library::new();
    library.insert(engine_effects::TRACK_BLAST_EFFECT, effect);
    let effect = library
        .get(engine_effects::TRACK_BLAST_EFFECT)
        .expect("inserted");
    let rect = effect
        .emitters
        .iter()
        .find(|e| e.name == "BIG_BANGS")
        .and_then(|e| e.sheet_rect)
        .expect("BIG_BANGS has its sprite on the sheet");
    Some(BigBangs {
        effect: effect.clone(),
        rect,
    })
}

/// The cell and alpha of every `BIG_BANGS` quad drawn after `ticks` updates.
fn drawn(bangs: &BigBangs, ticks: usize) -> Vec<(u16, f32)> {
    let (mut system, mut rng) = (System::new(), Rng::new(1));
    system.ignite(&bangs.effect, Vec3::ZERO, 1.0);
    for _ in 0..ticks {
        system.advance(&bangs.effect, 1.0 / TICK_HZ, Vec3::ZERO, Vec3::Y, &mut rng);
    }
    let (additive, over) = system.vertices(&bangs.effect, Vec3::X, Vec3::Y);
    let [u0, v0, u1, v1] = bangs.rect;
    let (cell_w, cell_h) = ((u1 - u0) / 8.0, (v1 - v0) / 4.0);
    additive
        .iter()
        .chain(&over)
        .collect::<Vec<_>>()
        .chunks(6)
        .filter_map(|quad| {
            let centre = quad.iter().fold([0.0, 0.0], |at, v| {
                [at[0] + v.texcoord[0] / 6.0, at[1] + v.texcoord[1] / 6.0]
            });
            if !(u0..u1).contains(&centre[0]) || !(v0..v1).contains(&centre[1]) {
                return None;
            }
            let column = ((centre[0] - u0) / cell_w) as u16;
            let row = ((centre[1] - v0) / cell_h) as u16;
            Some((row * 8 + column, quad[0].colour[3]))
        })
        .collect()
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_wall_bursts_smoke_walks_to_its_grey_cell_and_holds_there() {
    let Some(bangs) = big_bangs() else {
        return;
    };
    let cells = |ticks| drawn(&bangs, ticks).iter().map(|q| q.0).collect::<Vec<_>>();
    let young = cells(2);
    assert!(!young.is_empty(), "BIG_BANGS draws quads");
    assert!(
        young.iter().all(|&c| c <= 9),
        "born on 0 to 6 and two steps of one cell: {young:?}"
    );
    // 0.85 s: every live particle is past 31 frames, so held there.
    let late = cells(51);
    let oldest_first: Vec<_> = late.iter().filter(|&&c| c == 31).collect();
    assert!(
        oldest_first.len() > late.len() / 2,
        "most of the smoke is on the grey cell 31 at 0.85 s: {late:?}"
    );
    assert!(
        late.iter().all(|&c| c <= 31),
        "no wrap past the hold: {late:?}"
    );
    let very_late = cells(90);
    assert!(
        very_late.iter().all(|&c| c == 31),
        "every particle holds on 31: {very_late:?}"
    );
    // Its alpha channel thins the held smoke out.
    let mean = |ticks| {
        let q = drawn(&bangs, ticks);
        q.iter().map(|q| q.1).sum::<f32>() / q.len() as f32
    };
    assert!(mean(120) < mean(51), "{} against {}", mean(120), mean(51));
}
