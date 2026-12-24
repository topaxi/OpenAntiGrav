use super::*;
use oag_disc::Platform;
use oag_steam::{Choice, Probe};
use oag_testdata::scratch;
use oag_ui_screens::shell::launcher::State;

fn row(source: &str, platform: Platform, title: &'static oag_title::Title) -> Candidate {
    Candidate {
        source: source.into(),
        name: source.into(),
        platform,
        serial: None,
        state: State::Playable(title),
    }
}

fn broken() -> Candidate {
    Candidate {
        source: "bad.iso".into(),
        name: "bad.iso".into(),
        platform: Platform::Psp,
        serial: None,
        state: State::Unavailable("will not open".into()),
    }
}

fn survey() -> Vec<Candidate> {
    vec![
        broken(),
        row("pulse.chd", Platform::Psp, oag_pulse::TITLE),
        row("pulse-ps2.iso", Platform::Ps2, oag_pulse::TITLE),
        row("pure.iso", Platform::Psp, oag_pure::TITLE),
    ]
}

#[test]
fn an_id_names_the_title_and_platform_not_the_file() {
    let rows = survey();
    assert_eq!(title_id(&rows[1]).as_deref(), Some("wipeout-pulse-psp"));
    assert_eq!(title_id(&rows[2]).as_deref(), Some("wipeout-pulse-ps2"));
    assert_eq!(title_id(&broken()), None);
    let moved = row("/elsewhere/other.chd", Platform::Psp, oag_pulse::TITLE);
    assert_eq!(title_id(&moved), title_id(&rows[1]));
    let loose = row("folder", Platform::Unknown, oag_pulse::TITLE);
    assert_eq!(title_id(&loose).as_deref(), Some("wipeout-pulse"));
}

#[test]
fn a_known_id_resolves_to_its_image() {
    let rows = survey();
    assert_eq!(
        resolve("wipeout-pulse-ps2", &rows).unwrap().source,
        "pulse-ps2.iso"
    );
}

#[test]
fn an_unknown_id_says_what_is_installed() {
    let rows = survey();
    let err = resolve("nope", &rows).unwrap_err();
    assert_eq!(err.asked, "nope");
    assert_eq!(err.available.len(), 3);
    assert!(err.to_string().contains("wipeout-pulse-psp"));
    let none = resolve("x", &[broken()]).unwrap_err();
    assert!(none.to_string().contains("no playable image"));
    assert!(resolve("", &rows).is_err());
}

#[test]
fn the_shortcut_names_the_appimage_not_its_temporary_mount() {
    let rows = survey();
    let image = Path::new("/home/deck/Apps/OpenAntiGrav.AppImage");
    let mount = Path::new("/mnt/.mount_OpenAnXXXX/usr/bin/oag-game");
    let spec = spec_for(&rows[1], Some(image), mount, Some(Path::new("/work"))).unwrap();
    assert_eq!(spec.exe, "/home/deck/Apps/OpenAntiGrav.AppImage");
    assert_eq!(spec.start_dir, "/home/deck/Apps");
    assert_eq!(spec.env, ["APPIMAGE_EXTRACT_AND_RUN=1"]);
    assert_eq!(spec.title_id, "wipeout-pulse-psp");
    assert_eq!(spec.name, format!("{} (PSP)", oag_pulse::TITLE.name));
    let dev = spec_for(
        &rows[1],
        None,
        Path::new("/src/target/oag-game"),
        Some(Path::new("/src")),
    )
    .unwrap();
    assert_eq!(dev.exe, "/src/target/oag-game");
    assert_eq!(dev.start_dir, "/src");
    assert!(dev.env.is_empty());
    assert!(spec_for(&broken(), None, mount, None).is_none());
}

fn steam_tree(home: &Path, accounts: &[u32]) {
    for id in accounts {
        std::fs::create_dir_all(home.join(format!(".local/share/Steam/userdata/{id}/config")))
            .unwrap();
    }
}

fn probe() -> Probe {
    Probe {
        pid_files: vec![],
        proc: "/nonexistent".into(),
    }
}

#[test]
fn no_steam_is_reported() {
    let home = scratch::dir("home");
    assert_eq!(
        connect(home.path(), None, None, probe()).unwrap_err(),
        Unavailable::NoSteam
    );
}

#[test]
fn an_install_never_signed_in_is_reported() {
    let home = scratch::dir("home");
    std::fs::create_dir_all(home.path().join(".local/share/Steam/userdata")).unwrap();
    assert_eq!(
        connect(home.path(), None, None, probe()).unwrap_err(),
        Unavailable::NoAccount
    );
}

#[test]
fn several_accounts_need_naming_and_a_named_one_is_used() {
    let home = scratch::dir("home");
    steam_tree(home.path(), &[11, 22]);
    let err = connect(home.path(), None, None, probe()).unwrap_err();
    assert!(matches!(&err, Unavailable::Several(l) if l.len() == 2));
    assert!(err.to_string().contains("--steam-account"));
    let steam = connect(home.path(), None, Some(22), probe()).unwrap();
    assert_eq!(steam.account.id, 22);
    assert_eq!(
        connect(home.path(), None, Some(99), probe()).unwrap_err(),
        Unavailable::UnknownAccount(99)
    );
}

#[test]
fn one_account_is_used_without_naming_it() {
    let home = scratch::dir("home");
    steam_tree(home.path(), &[5]);
    assert_eq!(
        connect(home.path(), None, None, probe())
            .unwrap()
            .account
            .id,
        5
    );
    let _ = Choice::None;
}

#[test]
fn adding_and_removing_through_the_game_side_reports_each_outcome() {
    let home = scratch::dir("home");
    steam_tree(home.path(), &[5]);
    let steam = connect(home.path(), None, None, probe()).unwrap();
    let rows = survey();
    assert_eq!(add(&steam, &rows[1]), Report::Added);
    assert!(registered(&steam, "wipeout-pulse-psp"));
    assert_eq!(add(&steam, &rows[1]), Report::AlreadyAdded);
    assert_eq!(
        add(&steam, &broken()),
        Report::Failed("that title is not installed".into())
    );
    assert_eq!(remove(&steam, "wipeout-pulse-psp"), Report::Removed);
    assert_eq!(remove(&steam, "wipeout-pulse-psp"), Report::NotAdded);
}

#[test]
fn a_running_steam_is_reported_and_nothing_is_written() {
    let home = scratch::dir("home");
    steam_tree(home.path(), &[5]);
    let proc = scratch::dir("proc");
    std::fs::create_dir_all(proc.path().join("9")).unwrap();
    std::fs::write(proc.path().join("9/comm"), "steam\n").unwrap();
    let running = Probe {
        pid_files: vec![],
        proc: proc.path().into(),
    };
    let mut steam = connect(home.path(), None, None, running).unwrap();
    assert_eq!(add(&steam, &survey()[1]), Report::SteamRunning);
    assert!(!steam.shortcuts_path().exists());
    steam.allow_running = true;
    assert_eq!(add(&steam, &survey()[1]), Report::Added);
}
