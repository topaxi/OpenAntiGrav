use super::*;
use crate::fixtures::{entry, file, unrelated};

fn spec(id: &str) -> Spec {
    Spec {
        name: format!("Title {id}"),
        exe: "/home/deck/OpenAntiGrav.AppImage".into(),
        start_dir: "/home/deck".into(),
        args: vec![],
        env: vec!["APPIMAGE_EXTRACT_AND_RUN=1".into()],
        title_id: id.into(),
        icon: String::new(),
    }
}

#[test]
fn a_file_from_steam_round_trips_untouched() {
    let bytes = file(&unrelated());
    assert_eq!(Shortcuts::parse(&bytes).unwrap().to_bytes().unwrap(), bytes);
}

#[test]
fn registering_adds_one_entry_and_keeps_the_others_byte_for_byte() {
    let others = unrelated();
    let mut list = Shortcuts::parse(&file(&others)).unwrap();
    assert_eq!(list.upsert(&spec("pulse-psp")), Change::Added);
    let out = list.to_bytes().unwrap();
    let back = Shortcuts::parse(&out).unwrap();
    assert_eq!(back.len(), 3);
    assert!(out.starts_with(&file(&others)[..file(&others).len() - 2]));
    assert!(back.entry_of("pulse-psp").is_some());
}

#[test]
fn launch_options_carry_env_before_the_command_and_the_id_after() {
    let mut list = Shortcuts::empty();
    list.upsert(&spec("pulse-psp"));
    let e = list.entry_of("pulse-psp").unwrap();
    assert_eq!(
        e.str("LaunchOptions"),
        Some("APPIMAGE_EXTRACT_AND_RUN=1 %command% --launch-title pulse-psp")
    );
    assert_eq!(e.str("Exe"), Some("\"/home/deck/OpenAntiGrav.AppImage\""));
}

#[test]
fn with_nothing_before_it_the_options_are_plain_arguments() {
    let mut s = spec("p");
    s.env.clear();
    s.args = vec!["--no-intro".into()];
    let mut list = Shortcuts::empty();
    list.upsert(&s);
    let e = list.entry_of("p").unwrap();
    assert_eq!(e.str("LaunchOptions"), Some("--launch-title p --no-intro"));
}

#[test]
fn registering_twice_is_a_no_op() {
    let mut list = Shortcuts::empty();
    list.upsert(&spec("a"));
    let once = list.to_bytes().unwrap();
    assert_eq!(list.upsert(&spec("a")), Change::Unchanged);
    assert_eq!(list.to_bytes().unwrap(), once);
    assert_eq!(list.len(), 1);
}

#[test]
fn a_moved_app_updates_the_entry_and_keeps_its_identity() {
    let old = entry(
        0,
        0x8ABC_DEF0,
        "My Renamed Pulse",
        "\"/old/place.AppImage\"",
        "--launch-title pulse-psp",
        true,
    );
    let mut list = Shortcuts::parse(&file(&[old])).unwrap();
    assert_eq!(list.upsert(&spec("pulse-psp")), Change::Updated);
    let e = list.entry_of("pulse-psp").unwrap();
    assert_eq!(e.int("appid"), Some(0x8ABC_DEF0));
    assert_eq!(e.str("AppName"), Some("My Renamed Pulse"));
    assert_eq!(e.int("LastPlayTime"), Some(1_700_000_000));
    assert_eq!(e.str("Exe"), Some("\"/home/deck/OpenAntiGrav.AppImage\""));
    assert!(matches!(e.get("tags"), Some(Value::Map(t)) if t.0.len() == 1));
}

#[test]
fn old_lowercase_keys_are_updated_in_place_not_duplicated() {
    let old = entry(0, 0x8000_0009, "P", "\"/x\"", "--launch-title p", false);
    let mut list = Shortcuts::parse(&file(&[old])).unwrap();
    list.upsert(&spec("p"));
    let e = list.entry_of("p").unwrap();
    assert_eq!(
        e.0.iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("exe"))
            .count(),
        1
    );
    assert!(e.0.iter().any(|(k, _)| k == "exe"));
}

#[test]
fn removal_takes_only_our_entry_and_renumbers() {
    let mut all = unrelated();
    all.insert(
        1,
        entry(
            1,
            0x8000_0002,
            "Ours",
            "\"/a\"",
            "%command% --launch-title t",
            true,
        ),
    );
    let mut list = Shortcuts::parse(&file(&all)).unwrap();
    assert!(list.remove("t"));
    assert!(!list.remove("t"));
    let keys: Vec<_> = list
        .list()
        .unwrap()
        .0
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(keys, ["0", "1"]);
    assert_eq!(list.len(), 2);
    assert!(list.title_ids().is_empty());
}

#[test]
fn an_entry_is_ours_by_its_launch_option_not_its_name() {
    let mut list = Shortcuts::empty();
    list.upsert(&spec("a"));
    list.upsert(&spec("b"));
    assert_eq!(list.title_ids(), ["a", "b"]);
    let lookalike = entry(0, 1, "Title a", "\"/x\"", "--other a", true);
    let list = Shortcuts::parse(&file(&[lookalike])).unwrap();
    assert!(list.entry_of("a").is_none());
}

#[test]
fn awkward_ids_survive_the_launch_options() {
    let mut s = spec("it's a \"title\"");
    s.args = vec!["--no-intro".into()];
    let mut list = Shortcuts::empty();
    list.upsert(&s);
    assert!(list.entry_of("it's a \"title\"").is_some());
}

#[test]
fn a_new_shortcuts_id_is_the_crc_with_the_top_bit() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    let id = new_appid("/a", "N");
    assert_eq!(id & 0x8000_0000, 0x8000_0000);
    assert_eq!(id, crc32(b"\"/a\"N") | 0x8000_0000);
}
