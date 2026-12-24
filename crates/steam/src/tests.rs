use super::*;
use crate::fixtures::{entry, file, unrelated};
use oag_testdata::scratch;

struct Rig {
    _dir: scratch::TempDir,
    steam: Steam,
    proc: scratch::TempDir,
}

fn rig(existing: Option<Vec<u8>>) -> Rig {
    let dir = scratch::dir("steam");
    let root = dir.path().join("Steam");
    let account = root.join("userdata/77/config");
    fs::create_dir_all(&account).unwrap();
    if let Some(bytes) = existing {
        fs::write(account.join("shortcuts.vdf"), bytes).unwrap();
    }
    let proc = scratch::dir("proc");
    let steam = Steam {
        install: Install { root: root.clone() },
        account: Account {
            id: 77,
            dir: root.join("userdata/77"),
            name: None,
            most_recent: true,
        },
        probe: Probe {
            pid_files: vec![],
            proc: proc.path().into(),
        },
        allow_running: false,
    };
    Rig {
        _dir: dir,
        steam,
        proc,
    }
}

fn spec(id: &str) -> Spec {
    Spec {
        name: format!("WipEout {id}"),
        exe: "/home/deck/Apps/OpenAntiGrav.AppImage".into(),
        start_dir: "/home/deck/Apps".into(),
        args: vec![],
        env: vec![],
        title_id: id.into(),
        icon: String::new(),
    }
}

fn read(rig: &Rig) -> Shortcuts {
    Shortcuts::parse(&fs::read(rig.steam.shortcuts_path()).unwrap()).unwrap()
}

#[test]
fn a_missing_file_is_created_with_the_one_shortcut() {
    let rig = rig(None);
    let added = rig
        .steam
        .add(&spec("pulse-psp"), &Artwork::default())
        .unwrap();
    assert_eq!(added.change, Change::Added);
    assert_eq!(read(&rig).appid_of("pulse-psp"), Some(added.appid));
    assert!(rig.steam.registered("pulse-psp").unwrap());
}

#[test]
fn unrelated_shortcuts_survive_add_and_remove_byte_for_byte() {
    let original = file(&unrelated());
    let rig = rig(Some(original.clone()));
    rig.steam.add(&spec("a"), &Artwork::default()).unwrap();
    rig.steam.add(&spec("b"), &Artwork::default()).unwrap();
    assert_eq!(read(&rig).len(), 4);
    assert!(rig.steam.remove("a").unwrap());
    assert!(rig.steam.remove("b").unwrap());
    assert!(!rig.steam.remove("b").unwrap());
    assert_eq!(fs::read(rig.steam.shortcuts_path()).unwrap(), original);
}

#[test]
fn adding_twice_leaves_the_file_unchanged() {
    let rig = rig(Some(file(&unrelated())));
    rig.steam.add(&spec("a"), &Artwork::default()).unwrap();
    let once = fs::read(rig.steam.shortcuts_path()).unwrap();
    let again = rig.steam.add(&spec("a"), &Artwork::default()).unwrap();
    assert_eq!(again.change, Change::Unchanged);
    assert_eq!(fs::read(rig.steam.shortcuts_path()).unwrap(), once);
}

#[test]
fn a_moved_app_updates_without_changing_the_appid() {
    let rig = rig(None);
    let first = rig.steam.add(&spec("a"), &Artwork::default()).unwrap();
    let mut moved = spec("a");
    moved.exe = "/run/media/card/OpenAntiGrav.AppImage".into();
    moved.name = "Different".into();
    let second = rig.steam.add(&moved, &Artwork::default()).unwrap();
    assert_eq!(second.change, Change::Updated);
    assert_eq!(second.appid, first.appid);
    let list = read(&rig);
    let e = list.entry_of("a").unwrap();
    assert_eq!(e.str("AppName"), Some("WipEout a"));
    assert_eq!(
        e.str("Exe"),
        Some("\"/run/media/card/OpenAntiGrav.AppImage\"")
    );
}

#[test]
fn a_running_steam_refuses_and_writes_nothing() {
    let original = file(&unrelated());
    let rig = rig(Some(original.clone()));
    let p = rig.proc.path().join("5");
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("comm"), "steam\n").unwrap();
    assert!(matches!(
        rig.steam.add(&spec("a"), &Artwork::default()),
        Err(Error::SteamRunning)
    ));
    assert!(matches!(rig.steam.remove("a"), Err(Error::SteamRunning)));
    assert_eq!(fs::read(rig.steam.shortcuts_path()).unwrap(), original);
    assert!(rig.steam.registered("a").is_ok());
}

#[test]
fn a_file_that_cannot_be_read_back_is_left_alone() {
    let mut bad = file(&unrelated());
    bad[0] = 0x05;
    let rig = rig(Some(bad.clone()));
    assert!(matches!(
        rig.steam.add(&spec("a"), &Artwork::default()),
        Err(Error::Vdf(_))
    ));
    assert_eq!(fs::read(rig.steam.shortcuts_path()).unwrap(), bad);
}

#[test]
fn the_first_change_leaves_a_backup_that_later_ones_keep() {
    let original = file(&unrelated());
    let rig = rig(Some(original.clone()));
    rig.steam.add(&spec("a"), &Artwork::default()).unwrap();
    rig.steam.add(&spec("b"), &Artwork::default()).unwrap();
    let backup = rig
        .steam
        .account
        .dir
        .join("config/shortcuts.vdf.oag-backup");
    assert_eq!(fs::read(backup).unwrap(), original);
}

#[test]
fn an_empty_title_id_is_refused() {
    let rig = rig(None);
    assert!(matches!(
        rig.steam.add(&spec(""), &Artwork::default()),
        Err(Error::BadTitleId)
    ));
}

#[cfg(unix)]
#[test]
fn the_files_mode_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let rig = rig(Some(file(&unrelated())));
    let path = rig.steam.shortcuts_path();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    rig.steam.add(&spec("a"), &Artwork::default()).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o755
    );
}

#[test]
fn artwork_is_named_by_the_stored_appid_and_removed_with_the_shortcut() {
    let existing = entry(0, 0x8123_0001, "Old", "\"/x\"", "--launch-title a", true);
    let rig = rig(Some(file(&[existing])));
    let art = Artwork {
        hero: Some(ArtFile::png(b"hero".to_vec())),
        wide: Some(ArtFile::png(b"wide".to_vec())),
        portrait: Some(ArtFile::png(b"port".to_vec())),
        icon: Some(ArtFile::png(b"icon".to_vec())),
    };
    let added = rig.steam.add(&spec("a"), &art).unwrap();
    assert_eq!(added.appid, 0x8123_0001);
    let grid = rig.steam.grid_dir();
    let id = 0x8123_0001_u32;
    for name in [
        format!("{id}_hero.png"),
        format!("{id}.png"),
        format!("{id}p.png"),
        format!("{id}_icon.png"),
    ] {
        assert!(grid.join(&name).exists(), "{name}");
    }
    let list = read(&rig);
    assert!(
        list.entry_of("a")
            .unwrap()
            .str("icon")
            .unwrap()
            .ends_with(&format!("{id}_icon.png"))
    );
    rig.steam.remove("a").unwrap();
    assert_eq!(fs::read_dir(&grid).unwrap().count(), 0);
}

#[test]
fn the_players_own_artwork_is_not_overwritten_or_deleted() {
    let rig = rig(None);
    let appid = shortcuts::new_appid(&spec("a").exe, &spec("a").name);
    let grid = rig.steam.grid_dir();
    fs::create_dir_all(&grid).unwrap();
    let mine = grid.join(format!("{appid}_hero.png"));
    fs::write(&mine, b"mine").unwrap();
    let art = Artwork {
        hero: Some(ArtFile::png(b"ours".to_vec())),
        ..Artwork::default()
    };
    rig.steam.add(&spec("a"), &art).unwrap();
    assert_eq!(fs::read(&mine).unwrap(), b"mine");
    rig.steam.remove("a").unwrap();
    assert_eq!(fs::read(&mine).unwrap(), b"mine");
}

#[test]
fn a_picture_set_over_one_of_ours_is_the_players() {
    let rig = rig(None);
    let portrait = |bytes: &[u8]| Artwork {
        portrait: Some(ArtFile::png(bytes.to_vec())),
        ..Artwork::default()
    };
    let added = rig.steam.add(&spec("a"), &portrait(b"ours")).unwrap();
    let file = rig.steam.grid_dir().join(format!("{}p.png", added.appid));
    fs::write(&file, b"theirs").unwrap();
    rig.steam.add(&spec("a"), &portrait(b"newer")).unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"theirs");
    rig.steam.remove("a").unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"theirs");
}

#[test]
fn the_players_picture_of_another_extension_is_not_shadowed() {
    let rig = rig(None);
    let appid = shortcuts::new_appid(&spec("a").exe, &spec("a").name);
    let grid = rig.steam.grid_dir();
    fs::create_dir_all(&grid).unwrap();
    fs::write(grid.join(format!("{appid}p.jpg")), b"mine").unwrap();
    let art = Artwork {
        portrait: Some(ArtFile::png(b"ours".to_vec())),
        ..Artwork::default()
    };
    rig.steam.add(&spec("a"), &art).unwrap();
    assert!(!grid.join(format!("{appid}p.png")).exists());
}

/// The shortcut names the icon that is there, not the one we would have written.
#[test]
fn the_players_icon_of_another_extension_is_the_shortcuts() {
    let rig = rig(None);
    let appid = shortcuts::new_appid(&spec("a").exe, &spec("a").name);
    let grid = rig.steam.grid_dir();
    fs::create_dir_all(&grid).unwrap();
    let mine = grid.join(format!("{appid}_icon.jpg"));
    fs::write(&mine, b"mine").unwrap();
    let art = Artwork {
        icon: Some(ArtFile::png(b"ours".to_vec())),
        ..Artwork::default()
    };
    rig.steam.add(&spec("a"), &art).unwrap();
    let list = read(&rig);
    let icon = list.entry_of("a").and_then(|e| e.str("icon"));
    assert_eq!(icon, mine.to_str());
}

#[test]
fn artwork_that_cannot_be_placed_does_not_stop_the_shortcut() {
    let rig = rig(None);
    fs::write(rig.steam.grid_dir(), b"a file where the folder should be").unwrap();
    let art = Artwork {
        hero: Some(ArtFile::png(vec![1])),
        ..Artwork::default()
    };
    let added = rig.steam.add(&spec("a"), &art).unwrap();
    assert!(!added.warnings.is_empty());
    assert!(rig.steam.registered("a").unwrap());
}

#[test]
fn a_forced_write_goes_through_while_steam_runs() {
    let mut rig = rig(None);
    let p = rig.proc.path().join("5");
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("comm"), "steam\n").unwrap();
    rig.steam.allow_running = true;
    rig.steam.add(&spec("a"), &Artwork::default()).unwrap();
    assert!(rig.steam.registered("a").unwrap());
    assert!(rig.steam.remove("a").unwrap());
}

fn jpg(bytes: &[u8]) -> ArtFile {
    ArtFile {
        bytes: bytes.to_vec(),
        ext: "jpg".into(),
    }
}

#[test]
fn art_in_another_format_replaces_what_we_placed_before() {
    let rig = rig(None);
    let first = Artwork {
        portrait: Some(ArtFile::png(b"generated".to_vec())),
        ..Artwork::default()
    };
    let added = rig.steam.add(&spec("a"), &first).unwrap();
    let grid = rig.steam.grid_dir();
    assert!(grid.join(format!("{}p.png", added.appid)).exists());
    let second = Artwork {
        portrait: Some(jpg(b"cover")),
        ..Artwork::default()
    };
    rig.steam.add(&spec("a"), &second).unwrap();
    assert!(!grid.join(format!("{}p.png", added.appid)).exists());
    assert_eq!(
        fs::read(grid.join(format!("{}p.jpg", added.appid))).unwrap(),
        b"cover"
    );
    rig.steam.remove("a").unwrap();
    assert_eq!(fs::read_dir(&grid).unwrap().count(), 0);
}
