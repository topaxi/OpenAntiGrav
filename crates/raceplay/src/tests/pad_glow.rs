//! A used weapon pad on 2048's and Omega's circuits goes dark until it is ready again, while the
//! others keep cycling (`docs/rendering/pads.md`, "2048 and Omega"), and every drawn pad has its
//! own trigger. Off the real discs, `#[ignore]`d.

use super::craft_cull::target;
use super::scene_build::{livery, scene_with_billboards, test_gpu};
use super::*;
use crate::drawable::Uploads;
use crate::scene::Scene;
use oag_gameplay::PlayerInputs;
use oag_mesh_render::mesh_render::encode;
use oag_title::weapon_pad::{ClassCycles, Cycle, WeaponPadGlow};
use oag_vex::pads::PadClass;

const VITA: &str = "data/extracted/vita/PCSF00007";
const PS4: &str = "data/extracted/ps4";

const NAMES_2048: [&str; 10] = [
    "altima",
    "arena",
    "bridge",
    "cathedral",
    "mall",
    "park",
    "sol",
    "square",
    "subway",
    "tower",
];

/// The HD-lineage circuits 2048's first add-on pack re-ships.
const VITA_HD: [&str; 12] = [
    "Anulpha_Pass",
    "Chenghou_Project",
    "Metropia",
    "Moa_Therma",
    "Sebenco_Climb",
    "Sol_2",
    "Ubermall",
    "Vineta_K",
    "amphiseum",
    "modesto_heights",
    "talons_junction",
    "tech_de_ra",
];

const OMEGA_HD: [&str; 12] = [
    "01_vineta_k",
    "02_metropia",
    "03_moa_therma",
    "04_chenghou_project",
    "05_ubermall",
    "10_sebenco_climb",
    "12_sol_2",
    "15_anulpha_pass",
    "amphiseum",
    "modesto_heights",
    "talons_junction",
    "tech_de_ra",
];

fn load(source: &std::path::Path, track: &str, mode: Mode, mask: Option<u8>) -> Loaded {
    crate::load(&Options {
        source: source.display().to_string(),
        track: Some(track.to_string()),
        mode,
        active_weapon_pads: mask,
        no_effects: true,
        seed: Some(1),
        class: "VENOM".to_string(),
        ..Options::default()
    })
    .unwrap_or_else(|error| panic!("loading {track}: {error:#}"))
}

/// Every drawn weapon pad names a trigger of its class, every armed trigger has a picture, and
/// no pad was left without a glow entry.
fn check_match(source: &std::path::Path, track: &str, mask: Option<u8>) {
    let loaded = load(source, track, Mode::SingleRace, mask);
    let pads = &loaded.setup.weapon_pads;
    assert!(!pads.is_empty(), "{track}: has weapon pads");
    let mut pictured = vec![false; pads.len()];
    for bar in &loaded.track_model.pad_bars {
        let trigger = bar
            .trigger
            .unwrap_or_else(|| panic!("{track}: {} is in no pad's box", bar.shape));
        let armed = trigger.armed as usize;
        pictured[armed] = true;
        assert!(pads[armed].contains(bar.centre), "{track}: {}", bar.shape);
        let row = &oag_mesh_render::mesh_render::encode::rows(&loaded.track_model.materials)
            [bar.slot as usize - 1];
        assert_eq!(
            encode::pad_bar_class(row),
            Some(pads[armed].set.class),
            "{track}"
        );
    }
    assert!(
        pictured.iter().all(|&p| p),
        "{track}: {} of {} armed trigger(s) have no picture",
        pictured.iter().filter(|&&p| !p).count(),
        pads.len()
    );
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains(" 0 in several with no namesake")),
        "{track}: two armed pads share a spot and no name tells them apart"
    );
    println!(
        "{track} mask {mask:?}: {} of {} glow entries used, {} for pads",
        oag_mesh_render::mesh_render::encode::rows(&loaded.track_model.materials).len(),
        oag_mesh::mesh::rcs::EMISSIVE_LIMIT - 1,
        loaded.track_model.pad_bars.len()
    );
    // The builder's own word for a full table.
    assert!(
        !loaded
            .report
            .iter()
            .any(|line| line.contains("weapon pad(s) with no room")),
        "{track}: a pad was left on its material's entry"
    );
}

/// A circuit 2048 or Omega built for itself: every weapon pad set armed (the most entries a race
/// can need), and a race's own mask, which leaves the elimination twins out.
fn check_native(source: &std::path::Path, track: &str) {
    check_match(source, track, Some(0b1111));
    check_match(source, track, None);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn every_2048_circuit_pairs_each_weapon_pad_with_its_trigger() {
    let Some(source) = oag_testdata::exact(VITA) else {
        return;
    };
    for name in NAMES_2048 {
        check_native(
            &source,
            &format!(r"Data\art\published\environments\{name}\track.vex"),
        );
    }
}

/// An HD-lineage circuit authors one pad set, so one build covers every mask.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn every_2048_hd_circuit_pairs_each_weapon_pad_with_its_trigger() {
    let Some(source) = oag_testdata::exact(VITA) else {
        return;
    };
    for name in VITA_HD {
        check_match(
            &source,
            &format!(r"Data\art\published\DLC1\environments\{name}\track.vex"),
            None,
        );
    }
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn every_omega_2048_circuit_pairs_each_weapon_pad_with_its_trigger() {
    let Some(source) = oag_testdata::exact(PS4) else {
        return;
    };
    for name in NAMES_2048 {
        check_native(&source, &format!(r"Data\environments2048\{name}\track.vex"));
    }
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn every_omega_hd_circuit_pairs_each_weapon_pad_with_its_trigger() {
    let Some(source) = oag_testdata::exact(PS4) else {
        return;
    };
    for name in OMEGA_HD {
        check_match(
            &source,
            &format!(r"Data\environments\{name}\track.vex"),
            None,
        );
    }
}

struct Drive<'q> {
    race: Race,
    scene: Scene,
    uploads: Uploads<'q>,
    cycles: ClassCycles,
}

/// A [`Drive`] over `$track` on a real device, or a return where the machine has none. A macro so
/// the device and queue live in the test's own frame.
macro_rules! drive {
    ($source:expr, $track:expr, $mode:expr, $run:expr) => {
        let Some((device, queue)) = test_gpu() else {
            return;
        };
        let loaded = load($source, $track, $mode, None);
        let scene = scene_with_billboards(
            &device,
            &queue,
            loaded.track_model,
            &[livery()],
            oag_display::display::Msaa::Off,
            (None, None, None),
            Default::default(),
            None,
        );
        let race = Race::start(loaded.setup, loaded.view, loaded.modules);
        let WeaponPadGlow::ByClass(cycles) = *race.core.sim.weapon_pad_glow else {
            panic!("{}: not a by-class title", $track);
        };
        #[allow(unused_mut)]
        let mut drive = Drive {
            race,
            scene,
            uploads: Uploads::immediate(&queue),
            cycles,
        };
        ($run)(&mut drive);
    };
}

impl Drive<'_> {
    /// Writes the frame at `seconds` and reads back each armed pad's colour.
    fn frame(&self, seconds: f32) -> Vec<[f32; 3]> {
        self.scene.write_road(
            &self.uploads,
            &self.race,
            seconds,
            (Mat4::IDENTITY, Mat4::IDENTITY),
            &mut Vec::new(),
            &mut Vec::new(),
        );
        let drawable = self.scene.track_drawable();
        let mut out = vec![None; self.race.core.sim.weapon_pads.len()];
        for (bar, colour) in drawable.pad_bars().iter().zip(drawable.pad_bar_colours()) {
            let at = bar.trigger.expect("matched").armed as usize;
            out[at] = Some(colour);
        }
        out.into_iter()
            .map(|c| c.expect("every armed pad is drawn"))
            .collect()
    }

    fn now(&self) -> f32 {
        self.race.world_clock_seconds()
    }

    /// The colour of armed pad `at` after `seconds` of cycling from its chosen start.
    fn cycling(&self, at: usize, seconds: f32) -> [f32; 3] {
        let pad = self.race.core.sim.weapon_pads[at].set.class;
        let cycle: Cycle = match pad {
            PadClass::Offensive => self.cycles.offensive,
            PadClass::Defensive => self.cycles.defensive,
            PadClass::Other => self.cycles.other,
        };
        let authored = self
            .scene
            .track_drawable()
            .pad_bars()
            .iter()
            .find_map(|bar| bar.trigger.filter(|t| t.armed as usize == at))
            .expect("drawn")
            .authored;
        let seed = (authored as usize % cycle.keyframes.len()) as f32;
        cycle.colour(seed + seconds * cycle.keys_per_second)
    }

    /// Puts the player's craft on pad `at` for one tick.
    fn drive_over(&mut self, at: usize) {
        let pad = self.race.core.sim.weapon_pads[at];
        let local: [f32; 3] = std::array::from_fn(|a| (pad.min[a] + pad.max[a]) * 0.5);
        let m = pad.to_world;
        let centre = Vec3::from_array(std::array::from_fn(|a| {
            local[0] * m[a] + local[1] * m[4 + a] + local[2] * m[8 + a] + m[12 + a]
        }));
        self.race.core.sim.world.ships[0].physics.body.position = centre;
        self.race.core.sim.pad_previous_position[0] = None;
        self.race.core.sim.weapon_pad_distance[0].fill(0.0);
        self.race.tick(&PlayerInputs::none());
    }

    /// One tick with the craft far from every pad.
    fn drive_on(&mut self) {
        self.race.core.sim.world.ships[0].physics.body.position = Vec3::splat(1.0e6);
        self.race.core.sim.pad_previous_position[0] = None;
        self.race.tick(&PlayerInputs::none());
    }
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|c| (a[c] - b[c]).abs() < 2e-3)
}

/// The colour a cooling pad holds (`docs/rendering/pads.md`, "2048 and Omega").
const DARK: [f32; 3] = [0.025, 0.0, 0.01];

fn a_used_pad_goes_dark_alone(source: &std::path::Path, track: &str) {
    drive!(source, track, Mode::SingleRace, |drive: &mut Drive<'_>| {
        used_pad_checks(drive, track)
    });
}

fn used_pad_checks(drive: &mut Drive<'_>, track: &str) {
    const USED: usize = 3;
    drive.drive_on();
    let before = drive.frame(drive.now());
    for (at, &colour) in before.iter().enumerate() {
        assert!(
            close(colour, drive.cycling(at, drive.now())),
            "{track}: {at}"
        );
    }

    let ahead = drive.race.snapshot_sim();
    drive.drive_over(USED);
    assert!(
        drive.race.core.sim.weapon_pad_refresh_left()[USED] > 0.0,
        "{track}: the pad was stamped"
    );
    let stopped = drive.now();
    let after = drive.frame(stopped);
    for (at, &colour) in after.iter().enumerate() {
        if at == USED {
            assert_eq!(colour, DARK, "{track}: the used pad");
        } else {
            assert!(close(colour, drive.cycling(at, stopped)), "{track}: {at}");
        }
    }

    // Dark for as long as it cools, the others moving on.
    let mut dark_frames = 0;
    while drive.race.core.sim.weapon_pad_refresh_left()[USED] > 0.0 {
        let colours = drive.frame(drive.now());
        assert_eq!(colours[USED], DARK, "{track}: still cooling");
        assert!(close(colours[0], drive.cycling(0, drive.now())), "{track}");
        drive.drive_on();
        dark_frames += 1;
    }
    assert!(dark_frames > 30, "{track}: {dark_frames} dark frame(s)");
    let ready = drive.frame(drive.now());
    assert_ne!(ready[USED], DARK, "{track}: lit again");
    // Its cycle stood still while it cooled, and resumes from there.
    let held = stopped + (drive.now() - stopped) / (dark_frames + 1) as f32;
    let drift = (ready[USED][0] - drive.cycling(USED, held)[0]).abs()
        + (ready[USED][1] - drive.cycling(USED, held)[1]).abs();
    assert!(drift < 0.5, "{track}: resumed away from where it stopped");

    // A clock that goes back (a replay seek) takes the ready pads with it.
    let back = drive.now() - 0.5;
    let rewound = drive.frame(back);
    assert!(
        close(rewound[0], drive.cycling(0, back)),
        "{track}: rewound"
    );

    // A restored race (a replay seek, the photo camera, a guest's rollback) shows the pads of
    // the instant restored: dark after the crossing, lit before it.
    drive.race.restore_for_viewing(&ahead);
    assert_ne!(
        drive.frame(drive.now())[USED],
        DARK,
        "{track}: sought back before the crossing"
    );
    drive.drive_over(USED);
    let used = drive.race.snapshot_sim();
    assert_eq!(
        drive.frame(drive.now())[USED],
        DARK,
        "{track}: crossed again"
    );
    drive.race.restore_for_viewing(&ahead);
    assert_ne!(drive.frame(drive.now())[USED], DARK, "{track}: and back");
    drive.race.restore_for_viewing(&used);
    assert_eq!(drive.frame(drive.now())[USED], DARK, "{track}: and forward");
    // A network guest rolled back to before a crossing the host says never happened.
    drive.drive_on();
    drive.race.restore_for_viewing(&ahead);
    drive.drive_on();
    let rolled = drive.race.snapshot_sim();
    drive.drive_over(USED);
    assert_eq!(drive.frame(drive.now())[USED], DARK, "{track}: predicted");
    drive.race.restore_sim(&rolled);
    drive.drive_on();
    assert_ne!(drive.frame(drive.now())[USED], DARK, "{track}: corrected");
    drive.race.restore_for_viewing(&used);

    // A paused race holds its picture.
    assert_eq!(
        drive.frame(drive.now()),
        drive.frame(drive.now()),
        "{track}"
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_used_2048_weapon_pad_goes_dark_until_it_is_ready() {
    let Some(source) = oag_testdata::exact(VITA) else {
        return;
    };
    a_used_pad_goes_dark_alone(&source, r"Data\art\published\environments\altima\track.vex");
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn a_used_omega_weapon_pad_goes_dark_until_it_is_ready() {
    let Some(source) = oag_testdata::exact(PS4) else {
        return;
    };
    a_used_pad_goes_dark_alone(&source, r"Data\environments\talons_junction\track.vex");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn an_eliminator_never_darkens_a_2048_pad() {
    let Some(source) = oag_testdata::exact(VITA) else {
        return;
    };
    let track = r"Data\art\published\environments\altima\track.vex";
    drive!(&source, track, Mode::Eliminator, eliminator_checks);
}

fn eliminator_checks(drive: &mut Drive<'_>) {
    drive.drive_on();
    drive.drive_over(3);
    assert_eq!(
        drive.race.core.sim.weapon_pad_current[0],
        Some(3),
        "the craft did cross the pad"
    );
    let colours = drive.frame(drive.now());
    for (at, &colour) in colours.iter().enumerate() {
        assert!(close(colour, drive.cycling(at, drive.now())), "{at}");
    }
}

/// A track file's two classed weapon pads on `source`: lit in their class's colour, and the one
/// taken goes dark while the other stays lit, through the frame's own writes.
fn a_borrowed_pad_dims_alone(source: &std::path::Path) {
    let mut file = oag_trackfile::fixture::oval();
    let template = file.weapon_pads[0];
    file.weapon_pads = [PadClass::Offensive, PadClass::Defensive]
        .into_iter()
        .enumerate()
        .map(|(i, class)| {
            let mut volume = template;
            volume.set.class = class;
            volume.to_world[13] += 30.0 * i as f32;
            volume
        })
        .collect();
    let dir = oag_testdata::scratch::dir("borrowed-pads-dim");
    let manifest = dir.child("t.track.toml");
    oag_trackfile::write(&file, &manifest).expect("writable");
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let loaded = crate::load(&Options {
        source: source.display().to_string(),
        foreign_track: Some(manifest.to_path_buf()),
        mode: Mode::SingleRace,
        no_effects: true,
        class: "VENOM".to_string(),
        ..Options::default()
    })
    .expect("loading the track file");
    let scene = scene_with_billboards(
        &device,
        &queue,
        loaded.track_model,
        &[livery()],
        oag_display::display::Msaa::Off,
        (None, None, None),
        Default::default(),
        loaded.weapon_pad_model,
    );
    let mut race = Race::start(loaded.setup, loaded.view, loaded.modules);
    let view = target(&device);
    let lit = |race: &Race| {
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.render(
            Encoding {
                gpu: Gpu {
                    device: &device,
                    queue: &queue,
                    view: &view,
                },
                encoder: &mut encoder,
            },
            race,
            (0.0, 0.0, 64.0, 64.0),
            ViewSettings {
                fov: oag_display::display::Fov::AUTHORED,
                cull: true,
                pvs_cull: true,
                anim_seconds: Some(0.5),
                shadows: oag_display::display::Shadows::Off,
                camera_jitter: None,
                zone_spectrum: &[],
                portal: None,
            },
            WindowEffects {
                motion_blur: oag_display::display::MotionBlur::Off,
                ..Default::default()
            },
        );
        queue.submit([encoder.finish()]);
        let pads = scene.weapon_pad_drawable().expect("weapon pads");
        pads.pad_bar_colours()
    };
    let ready = lit(&race);
    race.core.sim.weapon_pad_refresh_left[0] = 5.0;
    let taken = lit(&race);
    let sum = |c: [f32; 3]| c.iter().sum::<f32>();
    assert!(ready.len() >= 2, "{ready:?}");
    let (yellow, green) = (ready[0], ready[ready.len() / 2]);
    assert!(yellow[0] > yellow[2] && yellow[1] > yellow[2], "{yellow:?}");
    assert!(green[1] > green[0] && green[1] > green[2], "{green:?}");
    assert!(sum(taken[0]) < sum(ready[0]) * 0.25, "{taken:?} {ready:?}");
    assert_eq!(
        taken[ready.len() / 2],
        ready[ready.len() / 2],
        "the other pad"
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn an_hd_track_files_taken_pad_dims_alone() {
    let Some(source) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    a_borrowed_pad_dims_alone(&source);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_track_files_taken_pad_dims_alone() {
    let Some(source) = oag_testdata::exact(VITA) else {
        return;
    };
    a_borrowed_pad_dims_alone(&source);
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn an_omega_track_files_taken_pad_dims_alone() {
    let Some(source) = oag_testdata::exact(PS4) else {
        return;
    };
    a_borrowed_pad_dims_alone(&source);
}
