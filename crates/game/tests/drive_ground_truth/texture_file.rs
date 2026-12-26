//! A mod's `oag-textures.toml` switched on or off on the MODS page changes a craft and the
//! front end's own pictures at once (ADR-0135).

use std::path::Path;

use super::{drive_with, pulse};

const ID: &str = "test.marked-pictures";

/// Where a craft and a front end picture sit in a frame, as fractions of its size.
const PULSE_CRAFT: [f32; 4] = [0.10, 0.24, 0.48, 0.58];
const PULSE_TITLE_BAR: [f32; 4] = [0.05, 0.01, 0.50, 0.08];
const HD_CRAFT: [f32; 4] = [0.44, 0.30, 0.80, 0.57];
const HD_TEAM_LOGO: [f32; 4] = [0.14, 0.21, 0.35, 0.30];
const PURE_CRAFT: [f32; 4] = [0.40, 0.68, 0.60, 0.95];
const PURE_MENU_HEAD: [f32; 4] = [0.04, 0.0, 0.52, 0.055];

const PULSE_SHIP_SELECT: &str = "select racebox; press cross; until page=race; select launch_race; \
                    press cross; until screen.id=track-select; until opening_reads=landed; ticks 30; press cross; \
                    until screen.id=ship-select; ticks 400";
const PULSE_LEAVE: &str = "press circle; until screen.id=track-select; press circle; \
                     until page=race; press circle; until page=main; ticks 200";
const PS2_LEAVE: &str = "press triangle; until screen.id=track-select; press triangle; \
                     until page=race; press triangle; until page=main; ticks 200";
/// HD's main page is a bar: Racebox is one step right of the first tab, MODS is under Options.
macro_rules! hd_ship_select {
    () => {
        "press cross; until page=race; select launch_race; \
         press cross; until screen.id=track-select; until opening_reads=landed; ticks 30; press cross; \
         until screen.id=ship-select; until background_reads=idle; ticks 200"
    };
}
const W2048_HD_TILE: [f32; 4] = [0.44, 0.20, 0.56, 0.42];
const W2048_CRAFT: [f32; 4] = [0.22, 0.55, 0.48, 0.95];
const W2048_MODE_TILE: [f32; 4] = [0.25, 0.20, 0.37, 0.42];
/// From the mode grid with Racebox's tile in focus into a race.
macro_rules! w2048_race {
    () => {
        "press cross; until page=race within 600; ticks 20; select launch_race; press cross; \
         until stage=race within 6000; ticks 200"
    };
}
const HD_LEAVE: &str = "press circle; until screen.id=track-select; press circle; \
                     until page=race; press circle; until page=main; ticks 200";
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
    /// The steps from the main page's first focus to the two pictures, and the same from where
    /// the MODS page leaves the focus.
    open: &'static str,
    open_again: &'static str,
    /// The steps from where a look leaves the focus into the MODS page.
    to_mods: &'static str,
    leave: &'static str,
    /// The button that goes back a page.
    back: &'static str,
    /// The steps from the launch to the first look, and from the MODS page back to where a look
    /// starts.
    start: &'static str,
    from_mods: &'static str,
    /// A part of the front end picture's frame the mod names nothing in: the disc's art in all
    /// three states, so a picture drawn from another's rectangle shows.
    untouched: Option<[f32; 4]>,
}

const START: &str = "boot; until stage=menu within 3000; ticks 200";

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

/// The share of the pixels inside `part` that differ between two screenshots.
fn difference(a: &Path, b: &Path, part: [f32; 4]) -> f32 {
    let [a, b] = [a, b].map(|path| {
        oag_texture::replacer::decode_png(&std::fs::read(path).expect("a screenshot"))
            .expect("a PNG")
    });
    let [x0, y0, x1, y1] = [
        (part[0], a.width),
        (part[1], a.height),
        (part[2], a.width),
        (part[3], a.height),
    ]
    .map(|(f, side)| (f * side as f32) as usize);
    let (mut differ, mut all) = (0, 0);
    for y in y0..y1 {
        for x in x0..x1 {
            let at = (y * a.width as usize + x) * 4;
            all += 1;
            differ += u32::from((0..3).any(|c| a.rgba[at + c].abs_diff(b.rgba[at + c]) > 40));
        }
    }
    differ as f32 / all as f32
}

/// Looks at both pictures with the mod on, off and on again, switched on the MODS page.
fn switches_at_once(image: &Path, case: &Case) {
    let shots = oag_testdata::scratch::dir(case.tag);
    let mods = shots.join("mods");
    write_mod(&mods, case);
    let switch = |to: &str| {
        format!(
            "{into}; until page=mods; select {ID}; press cross; \
             until page=mod_detail; set mods.enabled={to}; ticks 200; press {back}; \
             until page=mods; {out}",
            into = case.to_mods,
            back = case.back,
            out = case.from_mods
        )
    };
    let states = ["on", "off", "again"];
    let shot = |state: &str, what: &str| shots.join(format!("{state}-{what}.png"));
    let look = |state: &str, open: &str| {
        let craft = shot(state, "craft");
        let main = if case.picture_on_main {
            format!("screenshot {}; ", shot(state, "main").display())
        } else {
            String::new()
        };
        format!(
            "{main}{}; screenshot {}; {}",
            open,
            craft.display(),
            case.leave
        )
    };
    let script = format!(
        "{}; {}; {}; {}; {}; {}",
        case.start,
        look("on", case.open),
        switch("off"),
        look("off", case.open_again),
        switch("on"),
        look("again", case.open_again),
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
    if let Some(part) = case.untouched {
        for state in ["off", "again"] {
            let differ = difference(&shot("on", picture_shot), &shot(state, picture_shot), part);
            assert!(
                differ < 0.05,
                "{} {state}: {differ} of {part:?} moved",
                case.tag
            );
        }
    }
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
        open_again: PULSE_SHIP_SELECT,
        to_mods: "select mods; press cross",
        leave: PULSE_LEAVE,
        back: "circle",
        start: START,
        untouched: None,
        from_mods: "press circle; until page=main; ticks 200",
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
        open_again: PULSE_SHIP_SELECT,
        to_mods: "select mods; press cross",
        leave: PS2_LEAVE,
        back: "triangle",
        start: START,
        untouched: None,
        from_mods: "press triangle; until page=main; ticks 200",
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
        open_again: PURE_RACE,
        to_mods: "select mods; press cross",
        leave: PURE_LEAVE,
        back: "triangle",
        start: START,
        untouched: None,
        from_mods: "press triangle; until page=main; ticks 200",
    };
    switches_at_once(&image, &case);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mods_page_switches_a_texture_files_pictures_at_once_on_hd() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let case = Case {
        tag: "drive-texture-file-hd",
        table: "wipeout-hd",
        names: &[
            "data/ships/assegai/fe/logo",
            "data/ships/assegai_c1/fe/logo",
            "data/ships/assegai/livery1/assegai_tp_1024",
            "data/ships/assegai_c1/textures_dlc/livery1/assegai_c1_livery",
        ],
        craft: HD_CRAFT,
        picture: HD_TEAM_LOGO,
        picture_on_main: false,
        open: concat!("press right; ticks 30; ", hd_ship_select!()),
        open_again: concat!(
            "press up; ticks 30; press left; ticks 30; press left; ticks 30; ",
            hd_ship_select!()
        ),
        to_mods: "press right; ticks 30; press right; ticks 30; press down; ticks 30; press cross",
        leave: HD_LEAVE,
        back: "circle",
        start: START,
        untouched: None,
        from_mods: "press circle; until page=main; ticks 200",
    };
    switches_at_once(&image, &case);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_mods_page_switches_a_texture_files_pictures_at_once_on_omega() {
    let Some(image) = oag_testdata::image("omega-ps4-eu.pkg") else {
        return;
    };
    let case = Case {
        tag: "drive-texture-file-omega",
        table: "wipeout-omega-collection",
        names: &[
            "data/art/published/hdships/assegai/fe/logo",
            "data/art/published/hdships/assegai_c1/fe/logo",
            "data/art/published/hdships/assegai/livery1/assegai_tp_1024",
            "data/art/published/hdships/assegai_c1/textures_dlc/livery1/assegai_c1_livery",
        ],
        craft: HD_CRAFT,
        picture: HD_TEAM_LOGO,
        picture_on_main: false,
        open: concat!("press right; ticks 30; ", hd_ship_select!()),
        open_again: concat!(
            "press up; ticks 30; press left; ticks 30; press left; ticks 30; ",
            hd_ship_select!()
        ),
        to_mods: "press right; ticks 30; press right; ticks 30; press down; ticks 30; press cross",
        leave: HD_LEAVE,
        back: "circle",
        start: START,
        untouched: None,
        from_mods: "press circle; until page=main; ticks 200",
    };
    switches_at_once(&image, &case);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_mods_page_switches_a_texture_files_pictures_at_once_on_2048() {
    let Some(image) = super::destroyed_race::vita() else {
        return;
    };
    let case = Case {
        tag: "drive-texture-file-2048",
        table: "wipeout-2048",
        names: &[
            "data/fe/newimages/gamemodechoice/gm_spcampaign",
            "data/art/published/ships/feisar2048/3/textures_1/feisar_speed_livery",
        ],
        craft: W2048_CRAFT,
        picture: W2048_MODE_TILE,
        picture_on_main: true,
        open: concat!(
            "press right; ticks 20; press right; ticks 20; press right; ticks 20; \
             press right; ticks 20; ",
            w2048_race!()
        ),
        open_again: w2048_race!(),
        to_mods: "select mods; press cross",
        leave: "press start; ticks 60; select pause_quit; press cross; ticks 60; \
                press left; ticks 5; press cross; until page=main within 600; ticks 100",
        back: "circle",
        start: "until frontend=\"Boot Intro Movie\" within 600; press start; \
                until frontend=TitleScreen within 600; press cross; \
                until frontend=GameModeChoice within 600; ticks 200",
        from_mods: "press circle; until page=main; ticks 30; press circle; \
                    until frontend=GameModeChoice within 600; ticks 200",
        untouched: Some(W2048_HD_TILE),
    };
    switches_at_once(&image, &case);
}
