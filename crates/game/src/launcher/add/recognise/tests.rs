//! Each kind of file and each refusal, with made-up files: no game content is in the repository.

use std::io::Write;

use super::super::{Verdict, verdict};
use super::*;

pub(crate) const MANIFEST: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.example"
name = "Example Mod"
version = "1.2.3"
authors = ["A. Modder"]
license = "CC-BY-4.0"
description = "A mod for the tests."
"#;

/// A zip of `members`, whatever they hold.
pub(crate) fn zip_of(path: &Path, members: &[(&str, Vec<u8>)]) {
    let mut writer = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in members {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap();
}

/// A one-entry WAD in the layout of `docs/formats/wad.md`.
pub(crate) fn wad(text: &[u8]) -> Vec<u8> {
    wad_holding("only", text)
}

/// [`wad`], with its one entry under `name`.
pub(crate) fn wad_holding(name: &str, text: &[u8]) -> Vec<u8> {
    let len = u32::try_from(text.len()).unwrap();
    let mut out = Vec::new();
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&oag_formats::wad::hash_name(name).to_le_bytes());
    out.extend_from_slice(&64u32.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.resize(64, 0);
    out.extend_from_slice(text);
    out
}

pub(crate) fn pulse_pack(path: &Path) {
    zip_of(
        path,
        &[
            ("UCES00465/PACK9.edat", wad(b"pulse")),
            ("UCES00465/PARAM.pbp", b"\0PBP".to_vec()),
        ],
    );
}

pub(crate) fn pure_pack(path: &Path, pi_wad: Vec<u8>) {
    zip_of(path, &[("UCES00001DX/pi.wad", pi_wad)]);
}

pub(crate) fn mod_zip(path: &Path) {
    zip_of(
        path,
        &[
            ("oag-mod.toml", MANIFEST.as_bytes().to_vec()),
            ("menu.toml", b"# rows\n".to_vec()),
        ],
    );
}

fn words() -> Words {
    Words::default()
}

fn check(files: &[PathBuf], installed: &[&str]) -> Verdict {
    let installed: Vec<String> = installed.iter().map(ToString::to_string).collect();
    verdict(
        files,
        Path::new("games"),
        &installed,
        &words(),
        &Default::default(),
    )
}

fn dir(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("recognise-{name}"))
}

#[test]
fn a_zip_of_a_pulse_pack_is_dlc_for_pulse_whatever_it_is_called() {
    let dir = dir("pulse");
    let named = dir.join("Some Pack (DLC).zip");
    let renamed = dir.join("download.bin");
    pulse_pack(&named);
    std::fs::copy(&named, &renamed).unwrap();
    for file in [named, renamed] {
        let Verdict::Dlc {
            game, installed, ..
        } = check(&[file], &[])
        else {
            panic!("a Pulse pack is DLC")
        };
        assert_eq!(game, oag_pulse::TITLE.name);
        assert!(!installed, "no game was listed");
    }
}

#[test]
fn dlc_says_whether_its_game_is_among_the_installed_ones() {
    let dir = dir("installed");
    let pack = dir.join("p.zip");
    pure_pack(&pack, wad(b"pure"));
    for (listed, want) in [(oag_pure::TITLE.name, true), (oag_pulse::TITLE.name, false)] {
        let Verdict::Dlc {
            game, installed, ..
        } = check(std::slice::from_ref(&pack), &[listed])
        else {
            panic!("a plain pi.wad is a Pure pack")
        };
        assert_eq!(game, oag_pure::TITLE.name);
        assert_eq!(installed, want);
    }
}

#[test]
fn an_encrypted_pure_pack_is_refused_with_the_notice_sentence() {
    let dir = dir("encrypted");
    let pack = dir.join("Pure (DLC).zip");
    pure_pack(&pack, (0..4096u32).map(|i| (i * 7) as u8 | 0x80).collect());
    let Verdict::Refused(lines) = check(&[pack], &[]) else {
        panic!("an encrypted pack is refused")
    };
    assert_eq!(
        lines.last().map(String::as_str),
        oag_ui::strings::project_table(None).get("OAG_NOTICE_PURE_DLC_ENCRYPTED"),
        "the sentence the boot NOTICE already gives"
    );
}

#[test]
fn a_zip_with_a_manifest_is_a_mod_named_by_it_and_a_texture_pack_says_so() {
    let dir = dir("mod");
    let module = dir.join("whatever.bin");
    mod_zip(&module);
    let Verdict::Mod {
        name,
        texture_pack,
        code,
    } = check(&[module], &[])
    else {
        panic!("a manifest makes a mod")
    };
    assert_eq!(
        (name.as_str(), texture_pack, code),
        ("Example Mod", false, false)
    );

    let pack = dir.join("My Textures.zip");
    zip_of(
        &pack,
        &[("textures.ini", b"[options]\nversion = 1\n".to_vec())],
    );
    let Verdict::Mod { texture_pack, .. } = check(&[pack], &[]) else {
        panic!("a textures.ini zip is a texture pack")
    };
    assert!(texture_pack);
}

#[test]
fn a_file_that_is_none_of_them_is_refused_with_its_name() {
    let dir = dir("none");
    let photos = dir.join("holiday.zip");
    zip_of(&photos, &[("a.jpg", vec![0xff, 0xd8, 0xff])]);
    let text = dir.join("notes.txt");
    std::fs::write(&text, "hello").unwrap();
    let broken = dir.join("broken.oagmod");
    std::fs::write(&broken, b"not a zip").unwrap();
    for file in [photos, text, broken] {
        let shown = file.file_name().unwrap().to_string_lossy().into_owned();
        let Verdict::Refused(lines) = check(&[file], &[]) else {
            panic!("{shown} is not usable")
        };
        assert!(lines.join(" ").contains(&shown), "{lines:?}");
    }
}

#[test]
fn files_of_two_kinds_are_not_added_together() {
    let dir = dir("mixed");
    let (dlc, module, other) = (dir.join("a.zip"), dir.join("b.zip"), dir.join("c.zip"));
    pulse_pack(&dlc);
    mod_zip(&module);
    pure_pack(&other, wad(b"pure"));
    for files in [
        vec![dlc.clone(), module.clone()],
        vec![dlc.clone(), other.clone()],
    ] {
        assert!(
            matches!(check(&files, &[]), Verdict::Refused(_)),
            "{files:?}"
        );
    }
    assert!(matches!(
        check(&[module.clone(), module], &[]),
        Verdict::Mod { .. }
    ));
}

#[test]
fn each_kind_goes_to_the_folder_its_own_search_list_names() {
    let list = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
    let user = Some(PathBuf::from("user/dlc"));
    assert_eq!(
        folder_in(&list(&["data/dlc", "user/dlc"]), user.clone()),
        PathBuf::from("user/dlc"),
        "the per-user folder when the list holds it"
    );
    assert_eq!(
        folder_in(&list(&["elsewhere"]), user.clone()),
        PathBuf::from("elsewhere"),
        "$OAG_DLC or a setting replaced the list: its first folder"
    );
    assert_eq!(folder_in(&[], user), PathBuf::from("user/dlc"));
    assert_eq!(folder_in(&[], None), PathBuf::new());
}

/// A `param.sfo` with a `TITLE_ID` and a `CATEGORY`.
fn sfo(id: &str, category: &str) -> Vec<u8> {
    let pairs = [("TITLE_ID", id), ("CATEGORY", category)];
    let (mut keys, mut values, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for (key, value) in pairs {
        index.extend_from_slice(&u16::try_from(keys.len()).unwrap().to_le_bytes());
        index.extend_from_slice(&0x0204_u16.to_le_bytes());
        index.extend_from_slice(&u32::try_from(value.len() + 1).unwrap().to_le_bytes());
        index.extend_from_slice(&16_u32.to_le_bytes());
        index.extend_from_slice(&u32::try_from(values.len()).unwrap().to_le_bytes());
        keys.extend_from_slice(key.as_bytes());
        keys.push(0);
        values.extend_from_slice(value.as_bytes());
        values.push(0);
    }
    let key_table = 20 + index.len();
    let mut out = b"\0PSF".to_vec();
    out.extend_from_slice(&0x101_u32.to_le_bytes());
    out.extend_from_slice(&u32::try_from(key_table).unwrap().to_le_bytes());
    out.extend_from_slice(&u32::try_from(key_table + keys.len()).unwrap().to_le_bytes());
    out.extend_from_slice(&2_u32.to_le_bytes());
    out.extend_from_slice(&index);
    out.extend_from_slice(&keys);
    out.extend_from_slice(&values);
    out
}

/// A Vita package of `category` for `id`, written stored as a NoNpDrm dump is.
fn vita_package(path: &Path, id: &str, category: &str) {
    let mut writer = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in [
        ("sce_sys/param.sfo", sfo(id, category)),
        ("data/extra.bin", b"x".to_vec()),
    ] {
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn a_vita_dlc_package_is_dlc_for_its_game_kept_beside_the_game_and_never_a_mod() {
    let dir = dir("vita-dlc");
    let pack = dir.join("2048-dlc1.vpk");
    vita_package(&pack, "PCSF00007", "ac");
    let Verdict::Dlc {
        game,
        installed,
        in_games,
        ..
    } = check(std::slice::from_ref(&pack), &[])
    else {
        panic!("a Vita DLC package is DLC")
    };
    assert_eq!(game, oag_2048::TITLE.name);
    assert!(in_games && !installed);
    assert_eq!(
        check(&[pack], &[]).kind(),
        Some(crate::launcher::Kind::Game),
        "it goes where the game's other files are"
    );
}

#[test]
fn a_patch_is_added_beside_a_game_and_refused_alone() {
    let dir = dir("vita-patch");
    let games = dir.join("games");
    std::fs::create_dir_all(&games).unwrap();
    let (patch, base) = (dir.join("patch.vpk"), dir.join("game.vpk"));
    vita_package(&patch, "PCSF00007", "gp");
    vita_package(&base, "PCSF00007", "gd");
    let judge = |files: &[PathBuf]| verdict(files, &games, &[], &words(), &Default::default());
    assert!(matches!(
        judge(std::slice::from_ref(&patch)),
        Verdict::Refused(_)
    ));
    std::fs::copy(&base, games.join("game.vpk")).unwrap();
    assert!(matches!(judge(&[patch]), Verdict::Game { .. }));
}

/// A download as a code host or a modder's site packs it: several packs under `Texture Packs`,
/// each zip stored as it is, beside files that are no pack of ours.
fn collection(dir: &Path, packs: &[&str]) -> PathBuf {
    let inner = dir.join("inner.zip");
    zip_of(
        &inner,
        &[("textures.ini", b"[options]\nversion = 1\n".to_vec())],
    );
    let bytes = std::fs::read(&inner).unwrap();
    std::fs::remove_file(&inner).unwrap();
    let mut members: Vec<(String, Vec<u8>)> = vec![(
        "Some Mods/Content/Press Kits.txt".to_string(),
        b"words".to_vec(),
    )];
    for name in packs {
        members.push((
            format!("Some Mods/Texture Packs/{name}/textures.zip"),
            bytes.clone(),
        ));
    }
    let members: Vec<(&str, Vec<u8>)> = members
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.clone()))
        .collect();
    let path = dir.join("Some Mods.zip");
    zip_of(&path, &members);
    path
}

#[test]
fn a_download_of_several_packs_is_recognised_as_the_search_finds_it() {
    let dir = dir("collection");
    let file = collection(&dir, &["One (2026-01-01)", "Two (2026-02-02)"]);
    let Verdict::Mod {
        name, texture_pack, ..
    } = check(std::slice::from_ref(&file), &[])
    else {
        panic!("a collection of packs is added as one file")
    };
    assert!(texture_pack);
    assert_eq!(name, "One (2026-01-01), Two (2026-02-02)");
    assert_eq!(
        oag_mod::search(&[dir.path().to_path_buf()]).len(),
        2,
        "what was recognised is what the search lists"
    );
}

#[test]
fn a_download_with_no_pack_of_ours_is_still_refused() {
    let dir = dir("collection-none");
    let file = collection(&dir, &[]);
    assert!(matches!(check(&[file], &[]), Verdict::Refused(_)));
}
