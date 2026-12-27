//! The `original` tier's shadow, tick against tick, on a real circuit.
//!
//! `#[ignore]`d: needs a disc image. `OAG_REQUIRE_GAME_DATA=1 cargo nextest run
//! -p oag-raceplay --run-ignored all shadow_stability`.
//!
//! The shadow is a flat polygon laid on the plane of the one collision
//! triangle the craft's downward ray hit. A hull is several units across and a
//! road is not flat, so away from that triangle the plane can stand under the
//! road - and which triangle is hit changes as the craft crosses seams. A
//! polygon buried under the road for one tick and clear of it on the next is a
//! shadow that blinks. This measures how deep, in world units, the drawn
//! polygon sits under the circuit's own floor, vertex by vertex and at each
//! triangle's centre.

use oag_core::math::Vec3;
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// Ticks past the warm-up each window covers.
const WINDOW: u64 = 60;

/// Where each window starts, in ticks after the race began. Moved from
/// `[900, 3000, 6000]` on 2026-10-19, when the autopilot took the original's
/// engine bits (x1.2, no acceleration cap) and reached the deep seams at other
/// ticks: a scan every 300 ticks put the raw polygon at 0.71 (Zone) at 1,200,
/// 0.69 (single race) at 3,600 and 0.77 (single race) / 0.62 (Zone) at 5,400.
const WARM: [u64; 3] = [1200, 3600, 5400];

/// How far under the road a conformed polygon may still sit, in world units.
///
/// **Chosen, not measured.** Well under the 0.6 the unconformed polygon reaches,
/// and above what the conformed one does, which is at worst the centre of a
/// sub-triangle between fitted vertices.
const CLEAR_ENOUGH: f32 = 0.1;

/// What one window of ticks measured.
struct Window {
    /// The deepest any sampled point of the drawn polygon sat under the floor.
    deepest: f32,
    /// How many ticks had a point buried by more than [`CLEAR_ENOUGH`].
    ticks_buried: usize,
    /// Ticks the craft had a shadow at all.
    ticks: usize,
}

fn measure(mode: oag_race::Mode, warm: u64, conform: bool) -> Option<Window> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let hull = loaded.shadows.hulls[0].clone().expect("an authored hull");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    for _ in 0..warm {
        race.tick(&PlayerInputs::none());
    }
    let mut out = Window {
        deepest: 0.0,
        ticks_buried: 0,
        ticks: 0,
    };
    for _ in 0..WINDOW {
        race.tick(&PlayerInputs::none());
        let axis = Vec3::from_array(oag_pulse::shadow::WORLD_AXIS);
        let placements = race.core.sim.hull_placements_of(
            axis,
            |slot| race.core.sim.world.ships[slot].physics.body,
            |_| false,
        );
        let Some(p) = placements.iter().find(|p| p.silhouette == 0) else {
            continue;
        };
        let mut v = Vec::new();
        oag_mesh::craft_shadow::hull_triangles(
            &oag_mesh::craft_shadow::Cast {
                hull: &hull,
                model: race.view_state().ship_model_matrix_of(&race.core, 0),
                axis,
                contact: p.contact,
                normal: p.normal,
                strength: p.strength,
            },
            &mut v,
        );
        if conform {
            oag_mesh::craft_shadow::conform_to_floor(&mut v, 0, |at, normal| {
                race.core.sim.floor_above(at, normal)
            });
        }
        let mut points: Vec<Vec3> = v.iter().map(|x| Vec3::from_array(x.position)).collect();
        points.extend(
            v.as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.iter().map(|x| Vec3::from_array(x.position)).sum::<Vec3>() / 3.0),
        );
        let mut deepest = 0.0f32;
        for at in points {
            // The floor above a point, measured along the polygon's own normal.
            if let Some(above) = race.core.sim.floor_above(at, p.normal) {
                deepest = deepest.max(above);
            }
        }
        out.ticks += 1;
        out.deepest = out.deepest.max(deepest);
        if deepest > CLEAR_ENOUGH {
            out.ticks_buried += 1;
        }
    }
    Some(out)
}

/// The shadow polygon stays clear of the road it is drawn on, tick after tick.
///
/// Before [`oag_mesh::craft_shadow::conform_to_floor`] existed this measured the
/// polygon up to 0.6 units under the road in Zone late in a lap, on several
/// ticks in a minute; `docs/rendering/shadows.md` has the table. On the
/// original's autopilot the unconformed polygon reaches 0.69 in the single race.
#[test]
#[ignore = "needs a real disc image under data/images/"]
fn the_shadow_polygon_is_not_buried_under_the_road() {
    let mut raw_worst = 0.0f32;
    // A window inside a loop has no shadow at all: the road is above the craft there.
    let mut cast = 0;
    // Zone and an ordinary race over the same circuit: since the autopilot
    // flies the original's player driver (2026-10-19) the deep raw windows are
    // in the single race rather than in Zone, so the sensitivity check reads
    // both and the conformed polygon is held clear in both.
    for mode in [oag_race::Mode::Zone, oag_race::Mode::SingleRace] {
        for warm in WARM {
            let Some(raw) = measure(mode, warm, false) else {
                return;
            };
            let fit = measure(mode, warm, true).expect("same image");
            println!(
                "{mode:?} @{warm}: raw deepest {:.3} buried on {}/{} ticks; conformed deepest {:.3} buried on {}/{}",
                raw.deepest, raw.ticks_buried, raw.ticks, fit.deepest, fit.ticks_buried, fit.ticks
            );
            raw_worst = raw_worst.max(raw.deepest);
            cast += fit.ticks;
            assert!(
                fit.deepest <= CLEAR_ENOUGH,
                "{mode:?} @{warm}: the conformed polygon is {:.3} under the road, past {CLEAR_ENOUGH}",
                fit.deepest,
            );
        }
    }
    assert!(cast > 180, "only {cast} ticks of the windows had a shadow");
    assert!(
        raw_worst > 0.3,
        "the unconformed polygon went only {raw_worst:.3} under the road: the probe has lost the \
         sensitivity this test is for"
    );
}
