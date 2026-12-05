use super::*;
use oag_testdata::scratch;

const CONFIGSET_TEXT: &str =
    "\"controller_config\"\n{\n\t\"413080\"\n\t{\n\t\t\"autosave\"\t\t\"1\"\n\t}\n}\n";

const TEMPLATE_TEXT: &str = "\u{feff}\"controller_mappings\"\r\n{\r\n\t\"version\" \"3\"\r\n\t\"description\" \"#Description\"\r\n\t\"group\"\r\n\t{\r\n\t\t\"id\" \"7\"\r\n\t\t\"mode\" \"switches\"\r\n\t\t\"inputs\"\r\n\t\t{\r\n\t\t\t\"button_escape\"\r\n\t\t\t{\r\n\t\t\t}\r\n\t\t}\r\n\t}\r\n}\r\n";

/// A fresh Steam install: the template, and no Steam Input folder at all.
fn fresh() -> scratch::TempDir {
    let root = scratch::dir("layout");
    let t = root.path().join(TEMPLATE);
    fs::create_dir_all(t.parent().unwrap()).unwrap();
    fs::write(t, TEMPLATE_TEXT).unwrap();
    root
}

fn balanced(text: &str) -> bool {
    text.matches('{').count() == text.matches('}').count()
}

#[test]
fn the_key_is_the_lowercase_name_without_dots() {
    assert_eq!(
        key("OpenAntiGrav-x86_64-portable.AppImage"),
        "openantigrav-x86_64-portableappimage"
    );
    assert_eq!(key("Wipeout Pulse (PSP)"), "wipeout pulse (psp)");
}

#[test]
fn a_fresh_install_gets_the_layout_the_folder_and_the_config_set() {
    let root = fresh();
    assert_eq!(
        install(root.path(), 7, "Wipeout Pulse (PSP)").unwrap(),
        Outcome::Generated
    );
    let config = config_dir(root.path(), 7);
    let dir = config.join("wipeout pulse (psp)");
    let text = fs::read_to_string(dir.join(LAYOUT)).unwrap();
    assert!(text.contains(NATIVE_TOUCH));
    assert!(text.contains("\"progenitor\"\t\t\"default://wipeout pulse (psp)\""));
    assert!(!text.starts_with('\u{feff}'));
    assert!(balanced(&text));
    assert!(text.contains("\r\n"));
    let at = text.find("always_on_action").unwrap();
    assert!(text.find("\"inputs\"").unwrap() < at && at < text.find("button_escape").unwrap());
    assert!(dir.join(MARKER).exists());
    let set = fs::read_to_string(config.join(CONFIGSET)).unwrap();
    assert!(set.contains("\"wipeout pulse (psp)\""));
    assert!(balanced(&set));
}

#[test]
fn an_existing_config_set_keeps_its_entries_and_gets_a_backup() {
    let root = fresh();
    let config = config_dir(root.path(), 7);
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join(CONFIGSET), CONFIGSET_TEXT).unwrap();
    install(root.path(), 7, "Wipeout HD").unwrap();
    let set = fs::read_to_string(config.join(CONFIGSET)).unwrap();
    assert!(set.contains("\"413080\"") && set.contains("\"wipeout hd\""));
    assert!(set.trim_end().ends_with('}'));
    assert_eq!(
        fs::read_to_string(config.join("configset_controller_neptune.vdf.oag-backup")).unwrap(),
        CONFIGSET_TEXT
    );
}

#[test]
fn doing_it_twice_changes_nothing() {
    let root = fresh();
    install(root.path(), 7, "Wipeout HD").unwrap();
    let set = fs::read_to_string(config_dir(root.path(), 7).join(CONFIGSET)).unwrap();
    assert_eq!(
        install(root.path(), 7, "Wipeout HD").unwrap(),
        Outcome::Present
    );
    assert_eq!(
        fs::read_to_string(config_dir(root.path(), 7).join(CONFIGSET)).unwrap(),
        set
    );
}

#[test]
fn a_layout_the_player_made_is_never_replaced_or_removed() {
    let root = fresh();
    let own = config_dir(root.path(), 7).join("wipeout hd");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join(LAYOUT), "mine").unwrap();
    assert_eq!(
        install(root.path(), 7, "Wipeout HD").unwrap(),
        Outcome::Present
    );
    remove(root.path(), 7, "Wipeout HD");
    assert_eq!(fs::read_to_string(own.join(LAYOUT)).unwrap(), "mine");
}

#[test]
fn removal_takes_a_folder_we_made() {
    let root = fresh();
    install(root.path(), 7, "Wipeout HD").unwrap();
    remove(root.path(), 7, "Wipeout HD");
    assert!(!config_dir(root.path(), 7).join("wipeout hd").exists());
}

#[test]
fn no_template_or_no_switches_group_makes_nothing() {
    assert!(generate("\"a\"\n{\n}\n", "k", "u").is_none());
    let bare = scratch::dir("layout");
    assert_eq!(install(bare.path(), 7, "x").unwrap(), Outcome::NoTemplate);
    assert!(!config_dir(bare.path(), 7).exists());
}
