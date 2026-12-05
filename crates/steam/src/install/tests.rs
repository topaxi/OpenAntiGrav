use super::*;
use oag_testdata::scratch;

const LOGIN: &str = r#""users"
{
	"76561198000000001" { "AccountName" "alice" "PersonaName" "Alice" "MostRecent" "0" }
	"76561198000000002" { "AccountName" "bob"   "PersonaName" "Bob"   "MostRecent" "1" }
}"#;

fn steam(root: &Path, accounts: &[u64], login: Option<&str>) {
    for id in accounts {
        fs::create_dir_all(root.join("userdata").join(id.to_string()).join("config")).unwrap();
    }
    if let Some(login) = login {
        fs::create_dir_all(root.join("config")).unwrap();
        fs::write(root.join("config/loginusers.vdf"), login).unwrap();
    }
}

#[test]
fn the_local_share_and_the_dot_steam_link_are_one_install() {
    let home = scratch::dir("home");
    let real = home.path().join(".local/share/Steam");
    steam(&real, &[1], None);
    fs::create_dir_all(home.path().join(".steam")).unwrap();
    std::os::unix::fs::symlink(&real, home.path().join(".steam/steam")).unwrap();
    let found = Install::discover(home.path(), None);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].root, fs::canonicalize(&real).unwrap());
}

#[test]
fn only_dot_steam_is_found_too() {
    let home = scratch::dir("home");
    steam(&home.path().join(".steam/steam"), &[1], None);
    assert_eq!(Install::discover(home.path(), None).len(), 1);
}

#[test]
fn a_flatpak_install_and_xdg_data_home_are_found() {
    let home = scratch::dir("home");
    steam(
        &home
            .path()
            .join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        &[1],
        None,
    );
    let data = home.path().join("data");
    steam(&data.join("Steam"), &[2], None);
    assert_eq!(Install::discover(home.path(), Some(&data)).len(), 2);
}

#[test]
fn no_steam_is_an_empty_list() {
    let home = scratch::dir("home");
    assert!(Install::discover(home.path(), None).is_empty());
    fs::create_dir_all(home.path().join(".steam/steam")).unwrap();
    assert!(Install::discover(home.path(), None).is_empty());
}

#[test]
fn one_account_is_chosen_without_asking() {
    let home = scratch::dir("home");
    let root = home.path().join(".local/share/Steam");
    steam(&root, &[1], None);
    let install = Install::discover(home.path(), None).remove(0);
    assert!(matches!(install.choose(), Choice::One(a) if a.id == 1));
}

#[test]
fn several_accounts_pick_the_most_recent_login() {
    let home = scratch::dir("home");
    let root = home.path().join(".local/share/Steam");
    steam(&root, &[39_734_273, 39_734_274, 0], Some(LOGIN));
    let install = Install::discover(home.path(), None).remove(0);
    let accounts = install.accounts();
    assert_eq!(
        accounts.iter().map(|a| a.id).collect::<Vec<_>>(),
        [39_734_273, 39_734_274]
    );
    assert_eq!(accounts[0].name.as_deref(), Some("alice"));
    assert!(matches!(install.choose(), Choice::One(a) if a.id == 39_734_274));
}

#[test]
fn several_accounts_with_no_signal_are_the_users_to_name() {
    let home = scratch::dir("home");
    let root = home.path().join(".local/share/Steam");
    steam(&root, &[5, 6], None);
    let install = Install::discover(home.path(), None).remove(0);
    assert!(matches!(install.choose(), Choice::Ask(list) if list.len() == 2));
}

#[test]
fn an_install_never_signed_in_has_no_account() {
    let home = scratch::dir("home");
    let root = home.path().join(".local/share/Steam");
    steam(&root, &[], None);
    let install = Install { root: root.clone() };
    assert_eq!(install.choose(), Choice::None);
}
