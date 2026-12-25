//! A mod's `oag-textures.toml` switched on or off on the MODS page changes a craft and the
//! front end's own pictures at once (ADR-0135).

use std::path::Path;

use super::{drive_with, pulse};

const ID: &str = "test.marked-pictures";

/// Where a craft and a front end picture sit in a frame, as fractions of its size.
const PULSE_CRAFT: [f32; 4] = [0.10, 0.24, 0.48, 0.58];
const PULSE_TITLE_BAR: [f32; 4] = [0.05, 0.01, 0.50, 0.08];
const PURE_CRAFT: [f32; 4] = [0.40, 0.68, 0.60, 0.95];
const PURE_MENU_HEAD: [f32; 4] = [0.04, 0.0, 0.52, 0.055];

const PULSE_SHIP_SELECT: &str = "select racebox; press cross; until page=race; select launch_race; \
                    press cross; until screen.id=track-select; until opening_reads=landed; ticks 30; press cross; \
                    until screen.id=ship-select; ticks 400";
const PULSE_LEAVE: &str = "press circle; until screen.id=track-select; press circle; \
                     until page=race; press circle; until page=main; ticks 200";
const PS2_LEAVE: &str = "press triangle; until screen.id=track-select; press triangle; \
                     until page=race; press triangle; until page=main; ticks 200";
/// Pure's menus draw no textured craft, so its craft is looked at in a race.
const PURE_RACE: &str = "select racebox; press cross; until page=race; select launch_race; \
                    press cross; until screen.id=track-select within 600; ticks 30; press cross; \
                    until screen.id=ship-select within 600; ticks 30; press cross; \
                    until stage=race within 4000; ticks 200";
const PURE_LEAVE: &str = "press start; ticks 60; select pause_quit; press cross; ticks 60; \
                     press left; ticks 5; press cross; ticks 60; until stage=menu within 600; \
                     ticks 60; press triangle; until page=main within 600; ticks 200";

/// One title's mod, and the walk that shows its two pictures.
struct Case {
    tag: &'static str,
    table: &'static str,
    names: &'static [&'static str],
    craft: [f32; 4],
    picture: [f32; 4],
    /// Whether the front end picture is read on the main page, the craft being elsewhere.
    picture_on_main: bool,
    open: &'static str,
    leave: &'static str,
    /// The button that goes back a page.
    back: &'static str,
}

/// A mod folder that paints the case's pictures one flat magenta.
fn write_mod(base: &Path, case: &Case) {
    let dir = base.join("marked");
    std::fs::create_dir_all(dir.join("art")).unwrap();
    std::fs::write(
        dir.join("oag-mod.toml"),
        format!(
            "[toml-schema]\nlocation = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\"\nversion = \"1.0.0\"\n\
             [mod]\nid = \"{ID}\"\nname = \"Marked\"\nversion = \"1.0.0\"\nauthors = [\"test\"]\nlicense = \"MIT\"\ndescription = \"marked\"\n"
        ),
    )
    .unwrap();
    let lines: String = case
        .names
        .iter()
        .map(|n| format!("\"{n}\" = \"art/mark.png\"\n"))
        .collect();
    std::fs::write(
        dir.join("oag-textures.toml"),
        format!(
            "[toml-schema]\nlocation = \"https://openantigrav.pages.dev/mods/schemas/v1/textures.tosd\"\nversion = \"1.0.0\"\n[{}]\n{lines}",
            case.table
        ),
    )
    .unwrap();
    let rgba: Vec<u8> = [255, 0, 255, 255].repeat(256 * 256);
    std::fs::write(
        dir.join("art/mark.png"),
        oag_texture::png::encode_rgba(256, 256, &rgba),
    )
    .unwrap();
}

/// The share of the pixels inside `part` that are the mark's magenta, or near it under light and
/// under a menu's blue tint.
fn magenta(path: &Path, part: [f32; 4]) -> f32 {
    let image = oag_texture::replacer::decode_png(&std::fs::read(path).expect("a screenshot"))
        .expect("a PNG");
    let [x0, y0, x1, y1] = [
        (part[0], image.width),
        (part[1], image.height),
        (part[2], image.width),
        (part[3], image.height),
    ]
    .map(|(f, side)| (f * side as f32) as usize);
    let (mut marked, mut all) = (0, 0);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = &image.rgba[(y * image.width as usize + x) * 4..][..4];
            all += 1;
            marked += u32::from(p[0] > 60 && p[2] > 100 && p[1] < p[2] / 4);
        }
    }
    marked as f32 / all as f32
}

/// Looks at both pictures with the mod on, off and on again, switched on the MODS page.
fn switches_at_once(image: &Path, case: &Case) {
    let shots = oag_testdata::scratch::dir(case.tag);
    let mods = shots.join("mods");
    write_mod(&mods, case);
    let switch = |to: &str| {
        format!(
            "select mods; press cross; until page=mods; select {ID}; press cross; \
             until page=mod_detail; set mods.enabled={to}; ticks 200; press {back}; \
             until page=mods; press {back}; until page=main; ticks 200",
            back = case.back
        )
    };
    let states = ["on", "off", "again"];
    let shot = |state: &str, what: &str| shots.join(format!("{state}-{what}.png"));
    let look = |state: &str| {
        let craft = shot(state, "craft");
        let main = if case.picture_on_main {
            format!("screenshot {}; ", shot(state, "main").display())
        } else {
            String::new()
        };
        format!(
            "{main}{}; screenshot {}; {}",
            case.open,
            craft.display(),
            case.leave
        )
    };
    let script = format!(
        "boot; until stage=menu within 3000; ticks 200; {}; {}; {}; {}; {}",
        look("on"),
        switch("off"),
        look("off"),
        switch("on"),
        look("again"),
    );
    let run = drive_with(
        image,
        case.tag,
        &script,
        None,
        &[("OAG_MODS", mods.to_str().expect("utf-8"))],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let picture_shot = if case.picture_on_main {
        "main"
    } else {
        "craft"
    };
    for (state, marked) in states.into_iter().zip([true, false, true]) {
        let craft = magenta(&shot(state, "craft"), case.craft);
        let picture = magenta(&shot(state, picture_shot), case.picture);
        if marked {
            assert!(
                craft > 0.05 && picture > 0.3,
                "{} {state}: {craft} {picture}",
                case.tag
            );
        } else {
            assert!(
                craft < 0.01 && picture < 0.01,
                "{} {state}: {craft} {picture}",
                case.tag
            );
        }
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mods_page_switches_a_texture_files_pictures_at_once_on_pulse() {
    let Some(image) = pulse() else {
        return;
    };
    let case = Case {
        tag: "drive-texture-file-pulse",
        table: "wipeout-pulse",
        names: &[
            "data/fe/images/pulse_assets",
            "data/ships/assegai/textures/texture1",
            "data/ships/assegai/textures/texture2",
            "data/ships/assegai/textures/texture3",
        ],
        craft: PULSE_CRAFT,
        picture: PULSE_TITLE_BAR,
        picture_on_main: false,
        open: PULSE_SHIP_SELECT,
        leave: PULSE_LEAVE,
        back: "circle",
    };
    switches_at_once(&image, &case);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mods_page_switches_a_texture_files_pictures_at_once_on_pulse_ps2() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        return;
    };
    let case = Case {
        tag: "drive-texture-file-ps2",
        table: "wipeout-pulse",
        names: &[
            "data/fe/images/pulse_assets",
            "data/ships/assegai/textures/all_textures",
        ],
        craft: PULSE_CRAFT,
        picture: PULSE_TITLE_BAR,
        picture_on_main: false,
        open: PULSE_SHIP_SELECT,
        leave: PS2_LEAVE,
        back: "triangle",
    };
    switches_at_once(&image, &case);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mods_page_switches_a_texture_files_pictures_at_once_on_pure() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let case = Case {
        tag: "drive-texture-file-pure",
        table: "wipeout-pure",
        names: &[
            "data/fe/images/fetextures",
            "data/fe/images/fetextures_startscreen",
            "data/fe/images/profile_frame",
            "data/ships/feisar/textures/feis_01_shinemap",
            "data/ships/feisar/textures/feis_02_shinemap",
            "data/ships/feisar/textures/feis_03_shinemap",
        ],
        craft: PURE_CRAFT,
        picture: PURE_MENU_HEAD,
        picture_on_main: true,
        open: PURE_RACE,
        leave: PURE_LEAVE,
        back: "triangle",
    };
    switches_at_once(&image, &case);
}
