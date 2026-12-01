//! A Quake passing under the player on Wipeout HD: the camera and the drawn hull
//! stay above the road the wave lifts.
//!
//! The road is lifted by HD's `StaticQuake` vertex program
//! (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "The road: a vertex program,
//! and the registers it reads"), mirrored here over the registers the race feeds
//! it, so a camera or hull the wave does not carry ends up under it. The law
//! that carries them is the same page's "The lift's law".
//!
//! **`#[ignore]`d and never run in CI**: it needs a disc image.

use oag_core::math::Vec3;
use oag_display::display::CameraView;
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// How far behind the player the wave leaves from, so it arrives near its peak.
const BACK: f32 = 150.0;

/// The height a craft at rest on Talon's Junction's grid floats above the road.
/// The grid is level, so this puts the road under the eye too.
const RIDE_HEIGHT: f32 = 4.0;

fn lift_at(wave: &oag_mesh::mesh_render::QuakeWave, p: Vec3) -> f32 {
    let xyz = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]);
    let (amplitude, radius, width) = (wave.point_b[3], wave.point_a[3], wave.offset[3]);
    if amplitude <= 0.0 || radius <= 0.0 || width <= 0.0 {
        return 0.0;
    }
    let a = xyz(wave.point_a);
    let midpoint = (a + xyz(wave.point_b)) * 0.5;
    let falloff = (1.0 - (midpoint - p).length() / radius)
        .clamp(0.0, 1.0)
        .sqrt();
    let along = (a - p).cross(xyz(wave.offset)).length() / width / radius;
    amplitude * along.clamp(0.0, std::f32::consts::FRAC_PI_2).cos() * falloff
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_quake_never_puts_the_hd_camera_or_hull_under_the_road() {
    let Some(path) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: path.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some("feisar".into()),
        class: "venom".into(),
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    let stats = race
        .core
        .sim
        .quake_stats()
        .expect("the title authors a Quake");
    let player = race.core.sim.world.ships[0];
    let progress = player
        .standing
        .progress
        .expect("the player is on the course");
    let floor = player.physics.body.position.y - RIDE_HEIGHT;
    let under = |wave: &oag_mesh::mesh_render::QuakeWave, p: Vec3| {
        p.y - floor - lift_at(wave, Vec3::new(p.x, floor, p.z))
    };

    for view in [CameraView::Far, CameraView::Close, CameraView::Internal] {
        // Slot 1's wave, so the hit lands as it does in play.
        race.core.sim.world.ships[0] = player;
        race.core.sim.world.quake = None;
        race.set_camera_view(view);
        for _ in 0..120 {
            race.tick(&PlayerInputs::none());
        }
        race.core.sim.world.quake = Some(oag_weapons::projectile::quake::Wave::launch(
            1,
            progress - BACK,
            1.0,
            &stats,
        ));
        let (mut eye_least, mut hull_least) = (f32::MAX, f32::MAX);
        let (mut road_most, mut hull_rise) = (0.0f32, 0.0f32);
        let hull_at_rest = race.ship_model_matrix().w_axis.y;
        for _ in 0..90 {
            race.tick(&PlayerInputs::none());
            let wave = race.quake_wave();
            let eye = race.view_unshaken().inverse().w_axis.truncate();
            let hull = race.ship_model_matrix().w_axis.truncate();
            eye_least = eye_least.min(under(&wave, eye));
            hull_least = hull_least.min(under(&wave, hull));
            road_most = road_most.max(lift_at(&wave, Vec3::new(hull.x, floor, hull.z)));
            hull_rise = hull_rise.max(hull.y - hull_at_rest);
        }
        println!(
            "{view:?}: eye {eye_least:.2} and hull {hull_least:.2} above the lifted road at least; \
             road rose {road_most:.2}, hull {hull_rise:.2}"
        );
        assert!(
            road_most > 8.0,
            "{view:?}: the wave never reached the craft"
        );
        assert!(
            eye_least > 0.0,
            "{view:?}: the eye went {eye_least} under the road"
        );
        assert!(
            hull_least > 0.0,
            "{view:?}: the hull went {hull_least} under the road"
        );
    }
}
