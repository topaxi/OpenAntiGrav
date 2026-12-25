use super::*;

fn names(lines: &[(&str, &str)]) -> Names {
    let mut names = Names::default();
    for (name, file) in lines {
        names.add(Written::parse(name).expect("a name"), file);
    }
    names
}

#[test]
fn a_written_name_finds_every_spelling_of_the_path() {
    let names = names(&[("data/fe/images/pulse_logo", "logo")]);
    for path in [
        r"Data\FE\Images\pulse_logo.mip",
        "data/fe/images/pulse_logo.pct",
        r"X:\art\WIPEOUT PSP\PS2\Data\FE\Images\Pulse_Logo.tga",
        "/data/fe/images/pulse_logo.gtf",
    ] {
        assert_eq!(names.file(&Picture::path(path)), Some("logo"), "{path}");
    }
    assert_eq!(
        names.file(&Picture::path("data/fe/images/pulse_logo2.mip")),
        None
    );
}

#[test]
fn a_written_name_finds_an_entry_known_only_by_its_hash() {
    let names = names(&[(r"Data\FE\Images\hex_bg", "hex")]);
    let hash = wad::hash_name(r"data\fe\images\hex_bg.mip");
    assert_eq!(names.file(&Picture::entry(hash)), Some("hex"));
    assert_eq!(names.file(&Picture::entry(hash ^ 1)), None);
}

#[test]
fn a_number_finds_the_entry_and_the_path_that_hashes_to_it() {
    let hash = wad::hash_name(r"data\fe\images\hex_bg.mip");
    let names = names(&[(&format!("#{hash:08X}"), "hex")]);
    assert_eq!(names.file(&Picture::entry(hash)), Some("hex"));
    assert_eq!(
        names.file(&Picture::path("Data/FE/Images/hex_bg.mip")),
        Some("hex")
    );
    assert_eq!(
        names.file(&Picture::path("Data/FE/Images/hex_bg.pct")),
        None
    );
}

#[test]
fn a_model_narrows_a_name_and_the_bare_name_serves_the_rest() {
    let names = names(&[
        ("data/a/texture1", "any"),
        ("data/a/texture1@data/a/ship_fe", "menu"),
    ]);
    let picture = Picture::path("data/a/texture1.mip");
    let menu = picture.in_model(Some(r"Data\A\ship_fe.vex"));
    let race = picture.in_model(Some(r"Data\A\ship.vex"));
    assert_eq!(names.file(&menu), Some("menu"));
    assert_eq!(names.file(&race), Some("any"));
    assert_eq!(names.file(&picture), Some("any"));
}

#[test]
fn a_model_can_be_a_number() {
    let model = wad::hash_name(r"Data\A\ship_fe.vex");
    let names = names(&[(&format!("data/a/texture1@#{model:08x}"), "menu")]);
    let picture = Picture::path("data/a/texture1.mip");
    assert_eq!(
        names.file(&picture.in_model(Some("data/a/ship_fe.vex"))),
        Some("menu")
    );
    assert_eq!(names.file(&picture), None);
}

#[test]
fn a_skin_block_is_its_own_picture() {
    let names = names(&[("data/ships/a/skin:2", "two")]);
    let skin = Picture::path("data/ships/a/skin.dat");
    assert_eq!(names.file(&skin.block(2)), Some("two"));
    assert_eq!(names.file(&skin.block(1)), None);
    assert_eq!(names.file(&skin), None);
}

#[test]
fn omegas_texture_folder_is_the_others() {
    let names = names(&[("data/a/texturesps4/sign", "sign")]);
    assert_eq!(
        names.file(&Picture::path("data/a/textures/sign.gnf")),
        Some("sign")
    );
}

#[test]
fn a_bad_name_says_which_part_is_bad() {
    for (text, why) in [
        ("#12", BadName::Number),
        ("#1234567G", BadName::Number),
        ("data/a:5", BadName::Block),
        ("data/a@", BadName::Empty),
        ("", BadName::Empty),
    ] {
        assert_eq!(Written::parse(text), Err(why), "{text}");
    }
}

#[test]
fn a_dot_that_is_no_file_ending_stays_in_the_name() {
    assert_eq!(
        stem("Data\\Tex\\Caustics\\save.03.tga"),
        "data/tex/caustics/save.03"
    );
    assert_eq!(
        stem("data/tex/caustics/save.03"),
        "data/tex/caustics/save.03"
    );
    assert_ne!(
        stem("data/tex/caustics/save.03"),
        stem("data/tex/caustics/save.04")
    );
    assert_eq!(stem("z:\\Art\\skies\\sky1.tga"), "art/skies/sky1");
}
