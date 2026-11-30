//! Omega opened straight from `omega-ps4-eu.pkg` (its patch found beside it)
//! must be the same Omega as the extracted folders: the same archive for every
//! name, and the same bytes out of it. A whole race frame was compared outside
//! this suite (`docs/formats/ps4-package.md`).
//!
//! And the base package alone, with no patch beside it, opens as Omega off its
//! own `data00` (`docs/formats/omega-status.md`, "The base package alone").

use std::path::PathBuf;

const NAMES: [&str; 6] = [
    r"Data\Plugins\Frontend\Gui\Skin.xml",
    r"Data\Plugins\Grids\grid_00.xml",
    r"Data\Plugins\tracks\Definition.xml",
    r"Data\Plugins\teams\Definition.xml",
    r"Data\environments\tech_de_ra\track.vex",
    r"Data\environments\tech_de_ra\track.EnvSettings",
];

fn sources() -> Option<(String, String)> {
    let folder = oag_testdata::exact("data/extracted/ps4")?;
    let pkg: PathBuf = oag_testdata::exact("omega-ps4-eu.pkg")?;
    Some((pkg.display().to_string(), folder.display().to_string()))
}

/// The archive that serves a name is the same one, by file name, in both.
fn tail(spec: &str) -> &str {
    spec.rsplit(['/', '\\']).next().unwrap_or(spec)
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu*.pkg and data/extracted/ps4"]
fn the_pkg_pair_serves_what_the_extracted_folders_serve() {
    let Some((pkg, folder)) = sources() else {
        return;
    };
    let mut from_pkg = oag_omega::open(&pkg).expect("opens from the .pkg");
    let mut from_folder = oag_omega::open(&folder).expect("opens from the folders");
    for name in NAMES {
        let (a, b) = (
            from_pkg
                .locations(name)
                .iter()
                .map(|s| tail(s).to_string())
                .collect::<Vec<_>>(),
            from_folder
                .locations(name)
                .iter()
                .map(|s| tail(s).to_string())
                .collect::<Vec<_>>(),
        );
        assert_eq!(a, b, "{name}: archives holding it, in search order");
        assert!(!a.is_empty(), "{name} is in neither");
        let (x, y) = (from_pkg.read_name(name), from_folder.read_name(name));
        assert_eq!(x.is_ok(), y.is_ok(), "{name}");
        if let (Ok(x), Ok(y)) = (x, y) {
            assert!(x == y, "{name}: bytes differ");
        }
    }
}

/// What the base package alone has to serve for the front end and a race.
const BASE_ONLY_NAMES: [&str; 8] = [
    r"Data\Plugins\Frontend\Gui\Skin.xml",
    r"Data\Plugins\Frontend\Gui\MainMenu_Definition.xml",
    r"Data\Plugins\languages\english\entries.xml",
    r"Data\Plugins\teams\Definition.xml",
    r"Data\Plugins\tracks\Definition.xml",
    r"Data\Plugins\music\Definition.xml",
    r"Data\environments\tech_de_ra\track.vex",
    r"Data\environments\tech_de_ra\track.EnvSettings",
];

/// A base `.pkg` with no patch in its folder, and the base's own extracted
/// folder, both open with `data00` as the bulk archive and say what is missing.
#[cfg(unix)]
#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg and data/extracted/ps4/omega-eu"]
fn the_base_package_alone_opens_and_says_what_it_lacks() {
    let (Some(pkg), Some(folder)) = (
        oag_testdata::exact("omega-ps4-eu.pkg"),
        oag_testdata::exact("data/extracted/ps4/omega-eu"),
    ) else {
        return;
    };
    let alone = oag_testdata::scratch::dir("omega-base-alone");
    let link = alone.path().join("omega-ps4-eu.pkg");
    std::os::unix::fs::symlink(pkg.canonicalize().expect("the base package"), &link)
        .expect("a symlink in scratch");

    for source in [link.display().to_string(), folder.display().to_string()] {
        let mut archives = oag_omega::open(&source).expect("the base alone opens");
        let layout = &archives.layout;
        assert_eq!(tail(&layout.data), "data00.psarc", "{source}");
        assert_eq!(layout.extra.len(), 4, "{source}: data01 to data04");
        let gap = layout
            .update_gap(oag_omega::TITLE)
            .expect("the report names what the base lacks");
        assert!(gap.contains("(not mounted)"), "{gap}");
        for name in BASE_ONLY_NAMES {
            archives
                .read_name(name)
                .unwrap_or_else(|error| panic!("{source}: {name}: {error}"));
        }
    }

    // With the patch beside it nothing is reported and `data09` still leads.
    let Some((_, patched)) = sources() else {
        return;
    };
    let archives = oag_omega::open(&patched).expect("the pair opens");
    assert_eq!(tail(&archives.layout.data), "data09.psarc");
    assert_eq!(archives.layout.update_gap(oag_omega::TITLE), None);
}
