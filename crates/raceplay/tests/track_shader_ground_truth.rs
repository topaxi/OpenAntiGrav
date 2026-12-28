//! A track file whose art names a shader of its mod (`oag_shader`), loaded through the race's
//! own load: the surfaces reach the view where the shader builds, the report says why where it
//! does not, and the simulation is the same either way.
//!
//! **`#[ignore]`d and never run in CI.** It needs `data/images/pulse-psp-eu.chd`.
//!
//! `docs/architecture/wasm-extensions/mod-shaders.md`, "A track surface".

use oag_gameplay::PlayerInputs;

const PULSE: &str = "data/images/pulse-psp-eu.chd";
const EXAMPLE: &str = "assets/mods/examples";

struct Loaded {
    surfaces: usize,
    hash: u64,
    report: String,
}

fn run(source: &str, track: &std::path::Path, off: &[&str]) -> Loaded {
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.to_string(),
        foreign_track: Some(track.to_path_buf()),
        class: "VENOM".to_string(),
        seed: Some(1),
        mods_off: off.iter().map(|id| (*id).to_string()).collect(),
        ..oag_raceplay::Options::default()
    })
    .expect("the hologram track loads");
    let report = loaded.report.join("\n");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    assert!(!race.core.sim.is_modded(), "a shader is no simulation mod");
    Loaded {
        surfaces: race.track_surfaces().len(),
        hash: race.core.sim.state_hash(),
        report,
    }
}

/// A copy of the hologram mod and the track it is made from, in `dir`, with `edit` run over it.
fn copy_of(example: &std::path::Path, label: &str) -> oag_testdata::scratch::TempDir {
    let dir = oag_testdata::scratch::dir(label);
    for name in ["oag-mod.toml", "fx/hologram.wgsl"] {
        let to = dir.join(name);
        std::fs::create_dir_all(to.parent().expect("a parent")).expect("a folder");
        std::fs::copy(example.join(name), &to).expect("copied");
    }
    let tracks = dir.join("tracks");
    std::fs::create_dir_all(&tracks).expect("a folder");
    for entry in std::fs::read_dir(example.join("tracks")).expect("the example's tracks") {
        let entry = entry.expect("an entry");
        std::fs::copy(entry.path(), tracks.join(entry.file_name())).expect("copied");
    }
    dir
}

#[test]
#[ignore = "needs a Pulse disc image"]
fn a_track_surface_shader_is_drawn_or_left_out_and_the_race_is_the_same() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    let example = oag_testdata::exact(&format!("{EXAMPLE}/hologram"))
        .expect("the examples submodule holds hologram");
    let source = image.display().to_string();
    let track = |dir: &std::path::Path| dir.join("tracks/hologram.track.toml");

    let on = run(&source, &track(&example), &[]);
    assert_eq!(on.surfaces, 2, "{}", on.report);
    assert!(
        on.report.contains("fx/hologram.wgsl loaded"),
        "{}",
        on.report
    );

    let off = run(&source, &track(&example), &["oag.hologram"]);
    let broken = copy_of(&example, "track-shader-broken");
    std::fs::write(broken.join("fx/hologram.wgsl"), "not a shader").expect("written");
    let broken = run(&source, &track(&broken), &[]);
    let unnamed = copy_of(&example, "track-shader-unnamed");
    let manifest = std::fs::read_to_string(unnamed.join("oag-mod.toml")).expect("readable");
    std::fs::write(
        unnamed.join("oag-mod.toml"),
        manifest.replace(
            "hologram = \"fx/hologram.wgsl\"",
            "other = \"fx/hologram.wgsl\"",
        ),
    )
    .expect("written");
    let unnamed = run(&source, &track(&unnamed), &[]);

    for (name, run, why) in [
        ("off", &off, "switched off"),
        ("broken", &broken, "left out"),
        ("unnamed", &unnamed, "[shaders] has no such name"),
    ] {
        assert_eq!(run.surfaces, 0, "{name}: {}", run.report);
        assert!(
            run.report.contains(why) && run.report.contains("draw"),
            "{name}: {}",
            run.report
        );
        assert_eq!(run.hash, on.hash, "{name}: the race is the same");
    }
}
