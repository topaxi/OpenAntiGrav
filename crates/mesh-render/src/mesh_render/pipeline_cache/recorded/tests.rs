use super::super::tests::{device, triangle_model};
use super::super::{Kept, Scope, ahead};
use super::*;
use crate::mesh_render;

pub(in crate::mesh_render::pipeline_cache) const PLAYED: Settings = Settings {
    format: wgpu::TextureFormat::Bgra8Unorm,
    samples: 1,
    anisotropy: Anisotropy::X2,
    eight_bit_scene: true,
    simplified_lighting: false,
    variant: Variant {
        water: oag_display::display::Water::Original,
        foliage_depth: false,
        own_shield: false,
    },
};

/// One model's build as a race scene makes it, with `settings`.
pub(in crate::mesh_render::pipeline_cache) fn scene(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    settings: Settings,
    workers: usize,
) -> (usize, super::super::Planned) {
    let scope = Scope::open();
    scope.compile_on_workers(workers);
    scope.zoned(false);
    scope.simplified_lighting(settings.simplified_lighting);
    mesh_render::request_pipelines(
        device,
        queue,
        &triangle_model(),
        mesh_render::BuildOptions {
            anisotropy: settings.anisotropy,
            sample_count: settings.samples,
            velocity: mesh_render::Velocity::Write,
            ..mesh_render::BuildOptions::new(settings.format)
        },
    )
    .expect("asking for the mesh pipelines");
    scope.finish_compiles();
    assert!(
        scope.described_pipelines().iter().all(|(_, made)| *made),
        "every pipeline of the scene exists once it has waited"
    );
    (scope.pipeline_counts().2, scope.planned())
}

/// What [`scene`] asks for, recorded with a recording's own settings and read back.
pub(in crate::mesh_render::pipeline_cache) fn recorded_scene(
    gpu: (&wgpu::Device, &wgpu::Queue),
) -> Vec<Description> {
    start();
    scene(
        gpu,
        Settings {
            format: wgpu::TextureFormat::Rgba8Unorm,
            samples: RECORDED_SAMPLES,
            anisotropy: Anisotropy::X16,
            eight_bit_scene: true,
            simplified_lighting: true,
            variant: Variant::default(),
        },
        0,
    );
    let lines = finish();
    assert!(lines.len() > 1, "the scene asks for several: {lines:?}");
    lines
        .iter()
        .map(|line| Description::parse(line).expect("a line this build wrote"))
        .collect()
}

#[test]
fn a_recording_replays_as_what_a_scene_of_other_settings_asks_for() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let list = recorded_scene((&device, &queue));
    let kept = std::sync::Arc::new(std::sync::Mutex::new(Kept::default()));
    let pass = ahead::Pass::start(
        &device,
        std::sync::Arc::clone(&kept),
        move || list,
        PLAYED,
        2,
        || (),
    );
    while !pass.is_done() {
        std::thread::yield_now();
    }
    let (built, planned) = kept
        .lock()
        .unwrap()
        .build(|| scene((&device, &queue), PLAYED, 2));
    assert_eq!(built, 0, "the scene asks for nothing the pass did not make");
    assert_eq!(planned, super::super::Planned::default(), "nor waits");
}

const BASE: Variant = Variant {
    water: oag_display::display::Water::Original,
    foliage_depth: false,
    own_shield: false,
};

const FILE: &str = r#"# a comment
circuits	one	two	three	one#zone	*craft
state	{ bindless = false, culled = true, depth = [true, "less"], fragment = "fs_main", multisampled = true, streamed = false, targets = [{ format = "rgba8unorm", writeMask = 15 }, { format = "rg16float", writeMask = 0 }], vertex = "vs_main" }
state	{ bindless = false, culled = true, depth = [true, "less"], fragment = "fs_gone", multisampled = true, streamed = false, targets = [{ format = "rgba8unorm", writeMask = 15 }], vertex = "vs_main" }
state	{ bindless = false, culled = false, depth = [true, "less"], fragment = "fs_main", multisampled = true, streamed = false, targets = [{ format = "rgba8unorm", writeMask = 15 }, { format = "rg16float", writeMask = 0 }], vertex = "vs_main" }
override	zone_race=0
override	gone=0
7	1	0	0
1	1	0	
8	1	0	
10	1	2	
7	1	1	0
7	1	0	1
7	1	9	0
1	8	2	
"#;

#[test]
fn a_file_gives_the_common_set_of_a_kind_and_a_circuits_own() {
    let recording = Recording::parse(FILE);
    assert_eq!(recording.circuits().len(), 5);
    let common = recording.common("", BASE);
    assert_eq!(common.len(), 1, "one of three circuits is not half");
    assert_eq!(common[0].constants, [("zone_race", 0.0)]);
    assert_eq!(recording.of_circuit("one", BASE).len(), 2);
    assert_eq!(recording.of_circuit("two", BASE).len(), 1);
    assert_eq!(
        recording.common("#zone", BASE),
        recording.of_circuit("one#zone", BASE)
    );
    assert!(recording.common("#detonator", BASE).is_empty());
    assert!(recording.of_circuit("four", BASE).is_empty());
}

/// A confirmed circuit's own come first and the guess is dropped; a craft's come last.
#[test]
fn a_race_compiles_its_circuits_own_then_the_common_set_then_the_crafts() {
    let recording = Recording::parse(FILE);
    let common = recording.common("", BASE);
    let craft = recording.of_circuit("*craft", BASE);
    let one = recording.of_circuit("one", BASE);
    let own = one.iter().find(|own| **own != common[0]).unwrap().clone();
    assert_eq!(
        recording.for_race("", None, None, BASE),
        [&common[..], &craft].concat()
    );
    assert_eq!(
        recording.for_race("", None, Some("one"), BASE),
        [&common[..], &[own], &craft].concat()
    );
    assert_eq!(
        recording.for_race("", Some("one"), Some("two"), BASE),
        [&one[..], &craft].concat()
    );
}

/// An entry point or an override the shader no longer has, and a line naming no state.
#[test]
fn a_line_of_another_build_is_counted_and_left_out() {
    assert_eq!(Recording::parse(FILE).stale, 3);
}

#[test]
fn a_circuit_is_named_by_its_directory_either_way_round() {
    for entry in [
        r"Data\Environments\16_Track\track.vex",
        "/data/environments/16_track/track_reversed.vex",
    ] {
        assert_eq!(circuit_name(entry, "#zone"), "16_track#zone");
    }
}

#[test]
fn a_line_no_recorded_race_asked_for_is_missing_whichever_the_variant() {
    let recording = Recording::parse(FILE);
    let line = recording.common("", BASE)[0].text().unwrap();
    let asked = [
        line.clone(),
        line.replace("bindless = false", "bindless = true"),
        line.replace("streamed = false", "streamed = true"),
    ];
    assert_eq!(recording.missing("", "two", BASE, &asked), [&asked[2]]);
}

/// A line asked only with foliage depth on is compiled with it on and not otherwise.
#[test]
fn a_setting_adds_its_own_lines_and_only_while_it_is_in_force() {
    let recording = Recording::parse(FILE);
    let depth = Variant {
        foliage_depth: true,
        ..BASE
    };
    assert_eq!(depth.index(), 3);
    assert_eq!(recording.of_circuit("one", depth).len(), 1);
    assert_eq!(recording.of_circuit("one", depth)[0].constants, []);
    assert_eq!(recording.of_circuit("one", BASE).len(), 2);
}

/// With no circuit confirmed, the guessed circuit's own come before a line only most circuits
/// ask for.
#[test]
fn the_guessed_circuit_comes_before_what_only_most_circuits_ask_for() {
    let file = FILE.replace("7\t1\t0\t0\n", "7\t1\t0\t0\n3\t1\t2\t\n4\t1\t0\t\n");
    let recording = Recording::parse(&file);
    let every = recording.common("", BASE)[0].clone();
    let list = recording.for_race("", None, Some("three"), BASE);
    let three = recording.of_circuit("three", BASE);
    let most = recording
        .common("", BASE)
        .into_iter()
        .find(|line| *line != every && !three.contains(line))
        .expect("a line two of three circuits ask for, not the third");
    let at = |wanted: &Description| list.iter().position(|line| line == wanted).unwrap();
    assert_eq!(at(&every), 0);
    for own in &three {
        assert!(at(own) < at(&most));
    }
}
