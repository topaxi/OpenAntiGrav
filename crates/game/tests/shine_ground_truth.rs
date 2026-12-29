//! A Pulse hull's `0x2000` extra pass on a real disc image.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game shine_ground_truth:: --run-ignored all
//! ```
//!
//! # What only real data can say here
//!
//! The original draws six batches of every team's hull twice - once under
//! environment mapping with the material's *second* texture - `envtest4bit.tga`,
//! or `envmap_stripe2.tga` on AG_Systems - which a recorded GE list on Talon's Junction showed under `TEXMAPMODE` 2,
//! lights 0 and 1, lighting off. This proves the loader finds exactly those
//! batches on every team's own `Ship.vex` and hands the second texture to the
//! second draw, so a loader that read the wrong bit, the wrong material word
//! or the wrong file comes back with another count or another texture and
//! fails here rather than drawing nothing quietly.

use oag_livery::{self as livery, LoadContext};
use oag_race::Mode;

/// Every Pulse PSP team, by the directory the disc keeps it in.
const TEAMS: [&str; 8] = [
    "Assegai",
    "Qirex",
    "Feisar",
    "AG_Systems",
    "EGX",
    "Goteki",
    "Triakis",
    "Piranha",
];

fn load(shine: bool) -> Option<Vec<livery::Livery>> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let mut archives =
        oag_assets::Archives::open(&image.to_string_lossy(), oag_pulse::TITLE).expect("archives");
    let teams: Vec<String> = TEAMS.iter().map(|t| (*t).to_string()).collect();
    let mut report = Vec::new();
    let liveries = livery::load(
        &mut archives,
        &teams,
        &LoadContext {
            store: Default::default(),
            race: oag_pulse::TITLE.race,
            mode: Mode::SingleRace,
            flare: oag_pulse::TITLE.flare,
            hull_overlay: false,
            leach_overlay: false,
            hull_shine: shine,
            hull_wreck: false,
            absorb_shell: false,
            own_shield: false,
            zone_liveries: &[],
            painted_field: false,
            slot_paints: &[],
            circuit_hull: None,
            player_livery: None,
        },
        None,
        None,
        &[],
        &mut report,
    )
    .expect("the liveries load");
    Some(liveries)
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn every_teams_hull_carries_six_extra_pass_batches_under_the_env_map() {
    let Some(liveries) = load(true) else { return };
    assert_eq!(liveries.len(), TEAMS.len());
    for (team, livery) in TEAMS.iter().zip(&liveries) {
        let shine = livery
            .shine
            .as_ref()
            .unwrap_or_else(|| panic!("{team}: no extra pass was built"));
        // shipShape's three blended batches, both airbrakes' one each and the
        // canopy's glass - the six the recorded GE list showed under mode 2.
        assert_eq!(shine.draws.len(), 6, "{team}");
        for draw in &shine.draws {
            let texture = shine.textures[draw.texture.expect("a texture")]
                .as_ref()
                .expect("a decoded texture");
            println!(
                "{team}: shine draw {:?} under {}",
                draw.range, texture.label
            );
            // `envtest4bit.tga` on seven teams, `envmap_stripe2.tga` on
            // AG_Systems: each is whatever the hull's own material names.
            assert!(
                texture.label.contains("env"),
                "{team}: a shine draw is under {}, not an environment map",
                texture.label
            );
            // The same vertices the hull's own draw of that batch uses.
            let hull = &livery.hull;
            assert!(
                hull.draws
                    .iter()
                    .chain(&hull.transparent_draws)
                    .chain(&hull.alpha_tested_draws)
                    .any(|own| own.range == draw.range),
                "{team}: a shine draw has no batch of the hull behind it"
            );
        }
        // Where a flap's own vertices carry an extra-pass batch, `shine::write`
        // swings it with the hull's base draw: the original draws both under the
        // flap's one node matrix. Every team's flap carries exactly one - and Feisar's
        // and Triakis's flap is two meshes (`AirBrake_*Shape` and the
        // `underbrake_flash*Shape` after it), which the span must cover whole.
        for (side, flap) in shine.airbrakes.iter().enumerate() {
            let flap = flap
                .as_ref()
                .unwrap_or_else(|| panic!("{team}: the shine model lost airbrake {side}"));
            let on_flap = shine
                .draws
                .iter()
                .filter(|d| {
                    let indices = &shine.indices[d.range.start as usize..d.range.end as usize];
                    !indices.is_empty() && indices.iter().all(|i| flap.vertices.contains(i))
                })
                .count();
            println!("{team}: {on_flap} shine batch(es) on airbrake {side}");
            assert_eq!(on_flap, 1, "{team}: airbrake {side}'s own batch");
        }
        // The hull itself is untouched: its draws name their own textures.
        assert!(
            livery
                .hull
                .draws
                .iter()
                .chain(&livery.hull.transparent_draws)
                .all(|d| d.texture.is_none_or(|t| livery.hull.textures[t]
                    .as_ref()
                    .is_none_or(|t| !t.label.contains("env")))),
            "{team}: the hull's own pass was handed the env texture"
        );
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_context_that_does_not_ask_for_the_pass_builds_none() {
    let Some(liveries) = load(false) else { return };
    assert!(liveries.iter().all(|l| l.shine.is_none()));
}

fn grid_frame(
    image: &std::path::Path,
    scratch: &std::path::Path,
    name: &str,
    flag: &[&str],
) -> Vec<u8> {
    let out = scratch.join(format!("{name}.png"));
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--race",
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--size",
            "480x272",
        ])
        .args(["--render-scale", "100", "--msaa", "off"])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--motion-blur", "off", "--ticks", "1"])
        .args(flag)
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .status()
        .expect("running oag-game");
    assert!(status.success(), "oag-game {name}");
    std::fs::read(&out).expect("reading the screenshot")
}

/// The pass reaches the picture: the grid frame differs with it and without
/// it (`--no-hull-shine`). Dropping the pass from the draw, the loader or the
/// per-frame write leaves the two equal.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn the_extra_pass_changes_the_grid_frame() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("shine");
    let with = grid_frame(&image, &scratch, "with", &[]);
    let without = grid_frame(&image, &scratch, "without", &["--no-hull-shine"]);
    std::fs::remove_dir_all(&scratch).ok();
    assert_ne!(with, without, "the hull's extra pass drew nothing");
}

/// A circuit's own pass reaches the frame: the grid frame of `07_Track`,
/// whose tunnel rims and walls carry chrome-mapped batches in view from the
/// grid, differs with and without it (`--no-track-shine`).
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn the_circuits_extra_pass_changes_the_grid_frame() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("track-shine");
    let track = ["--track", r"Data\Environments\07_Track\track.vex"];
    let with = grid_frame(&image, &scratch, "with", &track);
    let without = grid_frame(
        &image,
        &scratch,
        "without",
        &["--track", track[1], "--no-track-shine"],
    );
    std::fs::remove_dir_all(&scratch).ok();
    assert_ne!(with, without, "the circuit's extra pass drew nothing");
}

fn ship_select_frame(
    image: &std::path::Path,
    scratch: &std::path::Path,
    name: &str,
    flag: &[&str],
) -> Vec<u8> {
    let out = scratch.join(format!("{name}.png"));
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(image)
        .args([
            "--menu-page",
            "ship-select",
            "--no-audio",
            "--size",
            "480x272",
        ])
        .args(["--render-scale", "100", "--msaa", "off"])
        .args(["--screen-filter", "off", "--anisotropy", "off"])
        .args(["--motion-blur", "off", "--no-hull-shake"])
        .args([
            "--menu-picker-seconds",
            "20.403",
            "--menu-model-seconds",
            "0.082",
        ])
        .args(flag)
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .status()
        .expect("running oag-game");
    assert!(status.success(), "oag-game {name}");
    std::fs::read(&out).expect("reading the screenshot")
}

/// The PSP's Ship Select draws the hull's extra pass, as the recorded GE list of the screen
/// does (six `TEXMAPMODE` 2 PRIMs): the page differs with and without it. Dropping the pass
/// from the draw, the build or the rule leaves the two equal.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn the_psps_ship_select_draws_the_extra_pass() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("shine-menu-psp");
    let with = ship_select_frame(&image, &scratch, "with", &[]);
    let without = ship_select_frame(&image, &scratch, "without", &["--no-hull-shine"]);
    assert_ne!(with, without, "the menu's extra pass drew nothing");
}

/// The PS2's Ship Select does not: its screen is unrecorded and a PCSX2 frame of it carries no
/// gloss, so the PSP's measured pass is not carried over to it.
#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd and a GPU adapter"]
fn the_ps2s_ship_select_draws_no_extra_pass() {
    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("shine-menu-ps2");
    let with = ship_select_frame(&image, &scratch, "with", &[]);
    let without = ship_select_frame(&image, &scratch, "without", &["--no-hull-shine"]);
    assert_eq!(with, without, "the PS2's menu drew the extra pass");
}

/// The pixels of an RGBA or RGB PNG whose every channel is at least 250, as `(y, x)`.
fn saturated(png_bytes: &[u8]) -> Vec<(usize, usize)> {
    let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut reader = decoder.read_info().expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut pixels).expect("a frame");
    let channels = info.color_type.samples();
    let width = info.width as usize;
    pixels[..info.buffer_size()]
        .chunks(channels)
        .enumerate()
        .filter(|(_, px)| px[..3].iter().all(|&c| c >= 250))
        .map(|(i, _)| (i / width, i % width))
        .collect()
}

/// The PSP's Ship Select draws the white glints along the craft's inner wing where the original
/// does. They come from the original's draw order and its 480 depth steps, not from a texture:
/// drawn at float depth, no pixel of the craft saturates. The original's frame of this pose has
/// eight, at y 117 to 123 and x 95 to 105 (`docs/ui/selection-screens.md`, "Where the glints
/// come from").
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn the_psps_ship_select_draws_the_glints_on_the_inner_wing() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let scratch = oag_testdata::scratch::dir("shine-menu-glints");
    let frame = ship_select_frame(&image, &scratch, "glints", &[]);
    let craft: Vec<_> = saturated(&frame)
        .into_iter()
        .filter(|&(y, x)| (70..200).contains(&y) && (60..220).contains(&x))
        .collect();
    assert!(craft.len() >= 5, "{} glint pixels: {craft:?}", craft.len());
    assert!(
        craft
            .iter()
            .all(|&(y, x)| (115..126).contains(&y) && (93..108).contains(&x)),
        "a glint off the inner wing: {craft:?}"
    );
}
