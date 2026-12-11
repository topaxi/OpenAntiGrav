//! Each title's `Title::main_menu` rows, against the main menu its own disc authors.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project
//! does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! just test-data
//! ```
//!
//! # What this is for
//!
//! The vanilla top level of this build's menu is each title's own list
//! ([`oag_title::MainMenu::rows`]), by the `idstring` the disc spells, in the disc's
//! order. This reads the file back on every pressing and every archive that carries
//! it and compares the whole list, so a row dropped, added or reordered fails by
//! name rather than by a menu that quietly drifted. The rows this build has nothing
//! behind (`builds: None`) stay in the list: the list is the disc's.
//!
//! The same pass reads each title's pause screens (`Title::pause_menu`) out of the
//! `InGame_Definition.xml` beside it: every authored screen's row list, whole, and the
//! default the pause redirect names.

use std::path::{Path, PathBuf};

use oag_tables::fexml::{self, Node};
use oag_title::{MainMenu, OriginalRow};

/// The `idstring` of every `<Entry>` (or `<TouchButton>`) of the first menu widget
/// named `widget` under the screen named `screen`.
fn entries(root: &Node, screen: &str, widget: &str) -> Vec<String> {
    fn find<'a>(node: &'a Node, screen: &str) -> Option<&'a Node> {
        if node.name.eq_ignore_ascii_case("Screen") && node.attr("name") == Some(screen) {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, screen))
    }
    fn widget_of<'a>(node: &'a Node, widget: &str) -> Option<&'a Node> {
        let menu =
            node.name.eq_ignore_ascii_case("Menu") || node.name.eq_ignore_ascii_case("HorizMenu");
        if menu && node.attr("name") == Some(widget) {
            return Some(node);
        }
        node.children
            .iter()
            .find_map(|child| widget_of(child, widget))
    }
    let screen = find(root, screen).unwrap_or_else(|| panic!("no screen {screen:?}"));
    let menu = widget_of(screen, widget).unwrap_or_else(|| panic!("no widget {widget:?}"));
    menu.children
        .iter()
        .filter(|node| node.name.eq_ignore_ascii_case("Entry"))
        .filter_map(|node| node.attr("idstring").or_else(|| node.attr("IDString")))
        .map(str::to_string)
        .collect()
}

fn ids(rows: &[OriginalRow]) -> Vec<&'static str> {
    rows.iter().map(|row| row.disc_id).collect()
}

fn image(name: &str) -> Option<PathBuf> {
    oag_testdata::image(&format!("data/images/{name}"))
}

fn read(archives: &mut oag_assets::Archives, name: &str) -> Node {
    let blob = archives
        .read_name(name)
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    fexml::parse(&fexml::text(&blob).unwrap_or_else(|e| panic!("{name}: {e}")))
}

/// Every archive's own copy of `name`, as `(archive label, parsed root)`.
fn copies(archives: &mut oag_assets::Archives, name: &str) -> Vec<(String, Node)> {
    let mut out = Vec::new();
    let containers = std::iter::once(&mut archives.data)
        .chain(archives.patch.iter_mut())
        .chain(archives.fe.iter_mut())
        .chain(archives.extra.iter_mut());
    for container in containers {
        if !container.contains(name) {
            continue;
        }
        let label = container.label().to_string();
        let blob = container
            .read_entry(name)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        let xml = fexml::text(&blob).unwrap_or_else(|e| panic!("{label}: {e}"));
        out.push((label, fexml::parse(&xml)));
    }
    out
}

const PULSE_MAIN: &str = r"Data\Plugins\PI001\GUI\MainMenu_Definition.xml";
const PULSE_INGAME: &str = r"Data\Plugins\PI001\GUI\InGame_Definition.xml";
const HD_MAIN: &str = r"Data\Plugins\Frontend\Gui\MainMenu_Definition.xml";

fn check(menu: &MainMenu, found: &[String], what: &str) {
    assert_eq!(
        found,
        ids(menu.rows_for(false)),
        "{what}: the disc's main menu against `Title::main_menu`"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulses_psp_main_menu_is_the_seven_rows_on_both_pressings() {
    for name in ["pulse-psp-eu.chd", "pulse-psp-usa.chd"] {
        let Some(image) = image(name) else { continue };
        let mut archives = oag_pulse::open(&image.display().to_string()).expect("opening the disc");
        let root = read(&mut archives, PULSE_MAIN);
        check(
            oag_pulse::TITLE.main_menu,
            &entries(&root, "Main Menu", "Mode"),
            name,
        );
    }
}

/// Checked, differs: the PS2 pressing authors two split-screen rows after the first
/// (`FE_RACE_CAM_SS`, `FE_RACE_CAM_SSH`) and neither the multiplayer nor the website row. This
/// build shows the PSP's list on both pressings, with MULTIPLAYER (`FE_MP`, the PSP's multiplayer
/// entry) where the PS2 has its split rows' replacement: the split screen is LOCAL MULTIPLAYER on
/// the page behind that row, so the PS2's two rows are the one thing `Title::main_menu` does not
/// build for them.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulses_ps2_main_menu_has_split_rows_that_multiplayer_replaces() {
    let Some(image) = image("pulse-ps2-eu.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("opening the disc");
    let root = read(&mut archives, PULSE_MAIN);
    let ps2 = entries(&root, "Main Menu", "Mode");
    assert_eq!(
        ps2,
        [
            "FE_RACE_CAM",
            "FE_RACE_CAM_SS",
            "FE_RACE_CAM_SSH",
            "FE_RACEBOX",
            "FE_PROFILE",
            "FE_OPT_PLUS",
            "FE_EXTRAS"
        ]
    );
    let menu = oag_pulse::TITLE.main_menu;
    let opens = |id: &str| {
        menu.rows
            .iter()
            .find(|row| row.disc_id == id)
            .and_then(|row| row.builds)
    };
    let from_disc: Vec<&str> = ps2.iter().filter_map(|id| opens(id)).collect();
    assert_eq!(
        from_disc,
        ["campaign", "racebox", "options", "extras"],
        "what the PS2 disc's own rows build here, the split rows opening nothing of theirs"
    );
    let built: Vec<&str> = menu.built(false).collect();
    assert_eq!(
        built,
        ["campaign", "racebox", "multiplayer", "options", "extras"],
        "and MULTIPLAYER stands where the PSP's FE_MP does"
    );
}

/// The wording of Pulse's MULTIPLAYER row is the PSP disc's own `FE_MP` (`english.toml` carries
/// it, so the PS2 pressing, which authors no such row, shows the same word); its help line is
/// read from the disc by `FE_HELP_MP`, with the PSP's words as the fallback for a pressing
/// whose table lacks or marks it unused.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_multiplayer_rows_words_are_the_psp_discs_own() {
    let Some(image) = image("pulse-psp-eu.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("opening the disc");
    // English is `PI000` on the EU pressing and `PI012` on the USA one.
    let blob = ["PI000", "PI012"]
        .iter()
        .find_map(|plugin| {
            archives
                .read_name(&format!(r"Data\Plugins\{plugin}\entries.xml"))
                .ok()
        })
        .expect("an English plugin on the PSP disc");
    let table = oag_ui::language::StringTable::from_xml(&fexml::text(&blob).expect("text"));
    let ours = oag_ui::strings::project_table(None);
    let row = oag_pulse::TITLE
        .main_menu
        .multiplayer
        .expect("a worded row");
    assert_eq!(
        ours.get(row.label.id),
        table.get("FE_MP"),
        "{} against the disc's FE_MP",
        row.label.id
    );
    assert_eq!(
        row.subtitle.id, "FE_HELP_MP",
        "the help line is read by the disc's id"
    );
    assert_eq!(
        Some(row.subtitle.text),
        table.get("FE_HELP_MP"),
        "the fallback words are the disc's own"
    );
}

/// The EU disc authors five rows; the USA disc the same four without `Teasers`
/// (checked, differs: the teaser row is a European extra, and nothing is built behind
/// it either way).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pures_main_menu_is_five_rows_on_the_eu_disc_and_the_same_without_teasers_on_the_usa_one() {
    let menu = oag_pure::TITLE.main_menu;
    for (name, teasers) in [("pure-psp-eu.chd", true), ("pure-psp-usa.chd", false)] {
        let Some(image) = image(name) else { continue };
        let mut archives = oag_pure::open(&image.display().to_string()).expect("opening the disc");
        let root = read(&mut archives, oag_pure::names::FRONTEND_ROOT);
        let found = entries(&root, "Main Menu", "Mode");
        let want: Vec<&str> = ids(menu.rows)
            .into_iter()
            .filter(|id| teasers || *id != "Teasers")
            .collect();
        assert_eq!(found, want, "{name}");
    }
}

/// The five archives that carry `MainMenu_Definition.xml` agree, so the menu does not
/// change with which archive a mounted pack or update adds.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hds_main_menu_is_the_same_five_rows_in_every_archive() {
    let Some(image) = image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("opening the disc");
    let all = copies(&mut archives, HD_MAIN);
    assert_eq!(
        all.len(),
        5,
        "{:?}",
        all.iter().map(|c| &c.0).collect::<Vec<_>>()
    );
    for (label, root) in &all {
        check(
            oag_hd::TITLE.main_menu,
            &entries(root, "Main Menu", "Mode"),
            label,
        );
    }
}

/// Omega's own copies (its base package and the day-one patch's `data09.psarc`) author
/// HD's five rows.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omegas_main_menu_is_hds_five_rows_in_every_archive_that_has_one() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let mut archives = oag_omega::open(&source.display().to_string()).expect("opening Omega");
    let all = copies(&mut archives, HD_MAIN);
    assert!(!all.is_empty());
    for (label, root) in &all {
        check(
            oag_omega::TITLE.main_menu,
            &entries(root, "Main Menu", "Mode"),
            label,
        );
    }
}

/// 2048's `GameModeChoice`: four tiles in the base package, six once the v1.04 patch
/// is mounted. Which list a run uses follows whether the patch is mounted
/// (`MainMenu::rows_for`). Whether the DLC packages hide the two HD and Fury tiles is not
/// read; nothing here depends on it.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn wipeout_2048s_game_mode_grid_is_four_tiles_in_the_base_and_six_with_the_patch() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted/vita/PCSF00007");
    if !path.join("base/PSP2/data.psarc").exists() {
        return;
    }
    let mut archives = oag_2048::open(&path.display().to_string()).expect("opening 2048");
    let name = r"Data\Plugins\Frontend\NEWGUI\Definition.xml";
    let screen = "GameModeChoice";
    let tiles = |root: &Node| -> Vec<String> {
        fn find<'a>(node: &'a Node, screen: &str) -> Option<&'a Node> {
            if node.attr("name") == Some(screen) {
                return Some(node);
            }
            node.children.iter().find_map(|child| find(child, screen))
        }
        // The id lives on the button's own `<Values>`; `confirmButton` carries none and
        // is not a mode tile.
        find(root, screen)
            .expect("GameModeChoice")
            .children
            .iter()
            .filter(|node| node.name.eq_ignore_ascii_case("TouchButton"))
            .filter_map(|node| node.value("idstring"))
            .map(str::to_string)
            .collect()
    };
    let base_label = archives.data.label().to_string();
    let all = copies(&mut archives, name);
    let base = all
        .iter()
        .find(|(label, _)| *label == base_label)
        .expect("the base package carries the file");
    let menu = oag_2048::TITLE.main_menu;
    assert_eq!(tiles(&base.1), ids(menu.rows_for(false)), "base package");
    // `data2.psarc` (v1.04) authors the six tiles and is searched ahead of `data1`;
    // `data1.psarc` (the earlier patch) authors the four plus an HD tile that reuses
    // `FE_SP_CAMPAIGN`, shadowed whenever both mount.
    let by = |suffix: &str| {
        all.iter()
            .find(|(label, _)| label.ends_with(suffix))
            .unwrap_or_else(|| panic!("no copy in {suffix}"))
    };
    assert_eq!(
        tiles(&by("data2.psarc").1),
        ids(menu.rows_for(true)),
        "data2"
    );
    assert_eq!(
        tiles(&by("data1.psarc").1),
        [
            "FE_SP_CAMPAIGN",
            "FE_MP_CAMPAIGN",
            "FE_ADHOC",
            "FE_CROSSPLAY",
            "FE_SP_CAMPAIGN"
        ],
        "data1"
    );
}

/// Pulse's four DLC packs carry team data and front-end art, and no main menu: the
/// menu does not change once they are mounted.
#[test]
#[ignore = "needs a disc image in data/images/ and DLC packs in data/dlc/"]
fn no_pulse_dlc_pack_carries_a_main_menu() {
    let Some(image) = image("pulse-psp-usa.chd") else {
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/dlc");
    if !root.is_dir() {
        return;
    }
    let cache = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cache/dlc");
    let (packs, _) = oag_source::dlc::packs(&[root], &cache, &[]);
    assert!(!packs.is_empty(), "the Pulse packs are found");
    let count = packs.len();
    let mut archives = oag_pulse::open_with_packs(&image.display().to_string(), packs)
        .expect("mounting the packs");
    // Four packs, each four `.edat` archives.
    assert!(
        archives.packs.len() >= count,
        "{} containers",
        archives.packs.len()
    );
    for pack in &archives.packs {
        assert!(!pack.contains(PULSE_MAIN), "{}", pack.label());
    }
    let root = read(&mut archives, PULSE_MAIN);
    check(
        oag_pulse::TITLE.main_menu,
        &entries(&root, "Main Menu", "Mode"),
        "with the packs mounted",
    );
}

/// 2048's two DLC archives carry a tracks plugin and no front-end definition at all, so
/// no file on the disc side redefines `GameModeChoice`. That does not say what the
/// executable does with `g_bDlc1Mounted` and `g_bDlc2Mounted` (read at dozens of sites):
/// whether it hides the HD and Fury tiles without them is not read.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn wipeout_2048s_dlc_archives_carry_no_front_end_definition() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted/vita/PCSF00007");
    for dlc in ["dlc1/PSP2/dlc1.psarc", "dlc2/PSP2/dlc2.psarc"] {
        let path = base.join(dlc);
        if !path.exists() {
            return;
        }
        let archive = oag_assets::psarc::Archive::open(&path.display().to_string()).expect(dlc);
        let found: Vec<String> = archive
            .paths()
            .iter()
            .map(|p| p.to_lowercase())
            .filter(|p| p.contains("newgui") || p.contains("mainmenu") || p.contains("skin.xml"))
            .collect();
        assert!(found.is_empty(), "{dlc}: {found:?}");
    }
}

/// The `goto` of the first `<Default>` under the screen named `screen`.
fn default_goto(root: &Node, screen: &str) -> Option<String> {
    fn find<'a>(node: &'a Node, screen: &str) -> Option<&'a Node> {
        if node.name.eq_ignore_ascii_case("Screen") && node.attr("name") == Some(screen) {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, screen))
    }
    fn default(node: &Node) -> Option<&Node> {
        if node.name.eq_ignore_ascii_case("Default") {
            return Some(node);
        }
        node.children.iter().find_map(default)
    }
    default(find(root, screen)?)?
        .attr("goto")
        .map(str::to_string)
}

/// Every pause screen the title authors, row for row, and the screen its pause redirect
/// opens by default. `InGame Pause MP` and its tournament host are the network modes' and a
/// race here never opens them, so they are not in the table.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulses_psp_pause_screens_are_the_four_single_player_lists_on_both_pressings() {
    let pause = oag_pulse::TITLE
        .pause_menu
        .expect("Pulse authors pause screens");
    for name in ["pulse-psp-eu.chd", "pulse-psp-usa.chd"] {
        let Some(image) = image(name) else { continue };
        let mut archives = oag_pulse::open(&image.display().to_string()).expect("opening the disc");
        let root = read(&mut archives, PULSE_INGAME);
        for screen in pause.screens {
            let rows: Vec<&str> = screen.rows.iter().map(|row| row.disc_id).collect();
            assert_eq!(
                entries(&root, screen.name, "Option"),
                rows,
                "{name}: {:?} against `Title::pause_menu`",
                screen.name
            );
        }
        assert_eq!(
            default_goto(&root, "InGame Pause Redirect").as_deref(),
            Some(pause.default_screen),
            "{name}: the screen the pause redirect opens by default"
        );
        for (_, screen) in pause.by_mode {
            assert!(
                pause.screen(screen).is_some(),
                "{name}: {screen:?} is a table row"
            );
        }
    }
}

/// Checked, differs: the PS2 pressing authors the same four screens without `EXT_PHOTO` and
/// `IG_PAUSE_GMAN`. The table is the PSP's; the PS2 gets the same rows built, because the game
/// manual is not built anywhere and PHOTO MODE is this project's row after OPTIONS where the
/// screen authors none (`PauseMenu::offers_photo`).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulses_ps2_pause_screens_are_the_psps_without_photo_and_the_manual() {
    let pause = oag_pulse::TITLE
        .pause_menu
        .expect("Pulse authors pause screens");
    let Some(image) = image("pulse-ps2-eu.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("opening the disc");
    let root = read(&mut archives, PULSE_INGAME);
    for screen in pause.screens {
        let rows: Vec<&str> = screen
            .rows
            .iter()
            .map(|row| row.disc_id)
            .filter(|id| !["EXT_PHOTO", "IG_PAUSE_GMAN"].contains(id))
            .collect();
        assert_eq!(
            entries(&root, screen.name, "Option"),
            rows,
            "PS2: {:?} against `Title::pause_menu` without the two rows it lacks",
            screen.name
        );
    }
    assert_eq!(
        default_goto(&root, "InGame Pause Redirect").as_deref(),
        Some(pause.default_screen),
        "PS2: the screen the pause redirect opens by default"
    );
}

/// Every pause screen authors the one `MusicList` `oag_pulse`'s table draws, with the values it
/// reads: the PSP's `y="220"` and `small` face, the PS2's `y="270"` and `menu` face in its own grid,
/// and on both no `Wrap` or `AutoRepeat`, so a step stops at either end and a held key steps once
/// (`docs/ghidra/functions/psp-pulse-usa/music-list.md`). The PS2's behaviour is inherited from the
/// PSP's.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulses_pause_screens_author_the_music_list_the_table_draws() {
    fn find<'a>(node: &'a Node, screen: &str) -> Option<&'a Node> {
        if node.name.eq_ignore_ascii_case("Screen") && node.attr("name") == Some(screen) {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, screen))
    }
    let pause = oag_pulse::TITLE
        .pause_menu
        .expect("Pulse authors pause screens");
    for (name, platform) in [
        ("pulse-psp-eu.chd", oag_title::Platform::Psp),
        ("pulse-psp-usa.chd", oag_title::Platform::Psp),
        ("pulse-ps2-eu.chd", oag_title::Platform::Ps2),
    ] {
        let spec = pause
            .music_list_for(platform)
            .expect("Pulse draws a music list");
        let Some(image) = image(name) else { continue };
        let mut archives = oag_pulse::open(&image.display().to_string()).expect("opening the disc");
        let root = read(&mut archives, PULSE_INGAME);
        for screen in pause.screens {
            let node = find(&root, screen.name).unwrap_or_else(|| panic!("no screen {screen:?}"));
            let lists: Vec<&Node> = node
                .children
                .iter()
                .filter(|child| child.name.eq_ignore_ascii_case("MusicList"))
                .collect();
            assert_eq!(
                lists.len(),
                1,
                "{name}: {:?} has one MusicList",
                screen.name
            );
            let values = lists[0]
                .children
                .iter()
                .find(|child| child.name.eq_ignore_ascii_case("Values"))
                .expect("its Values");
            let attr = |key: &str| values.attr(key);
            assert_eq!(attr("y"), Some(format!("{}", spec.y).as_str()), "{name}: y");
            assert_eq!(attr("font"), Some(spec.font), "{name}: font");
            assert_eq!(attr("x"), Some("FEGlobals->MenuXOffset"), "{name}: x");
            assert_eq!(attr("Wrap").is_some(), spec.wraps, "{name}: Wrap");
            assert_eq!(attr("AutoRepeat"), None, "{name}: AutoRepeat");
        }
    }
}

/// The `(item, equals, goto)` of every `Entry` of `screen`'s redirect named `redirect`, and its
/// `Default`'s `goto`.
fn redirect_rows(
    root: &Node,
    screen: &str,
    redirect: &str,
) -> (Vec<(String, String, String)>, String) {
    fn find<'a>(node: &'a Node, screen: &str) -> Option<&'a Node> {
        if node.name.eq_ignore_ascii_case("Screen") && node.attr("name") == Some(screen) {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, screen))
    }
    let screen = find(root, screen).unwrap_or_else(|| panic!("no screen {screen:?}"));
    let redirect = screen
        .children
        .iter()
        .find(|node| {
            node.name.eq_ignore_ascii_case("Redirect") && node.attr("name") == Some(redirect)
        })
        .unwrap_or_else(|| panic!("no redirect {redirect:?}"));
    let attr = |node: &Node, name: &str| node.attr(name).unwrap_or_default().to_string();
    let rows = redirect
        .children
        .iter()
        .filter(|node| node.name.eq_ignore_ascii_case("Entry"))
        .map(|node| (attr(node, "item"), attr(node, "equals"), attr(node, "goto")))
        .collect();
    let default = redirect
        .children
        .iter()
        .find(|node| node.name.eq_ignore_ascii_case("Default"))
        .map(|node| attr(node, "goto"))
        .expect("a default");
    (rows, default)
}

/// Where `screen`'s redirect that carries `forward="start"` goes by default.
fn start_goes_to(root: &Node, screen: &str) -> Option<String> {
    fn find<'a>(node: &'a Node, screen: &str) -> Option<&'a Node> {
        if node.name.eq_ignore_ascii_case("Screen") && node.attr("name") == Some(screen) {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, screen))
    }
    find(root, screen)?
        .children
        .iter()
        .filter(|node| node.name.eq_ignore_ascii_case("Redirect"))
        .find(|redirect| {
            redirect.children.iter().any(|values| {
                values.name.eq_ignore_ascii_case("Values")
                    && values.attr("forward") == Some("start")
            })
        })?
        .children
        .iter()
        .find(|node| node.name.eq_ignore_ascii_case("Default"))?
        .attr("goto")
        .map(str::to_string)
}

/// Pure's pause screens are the `<Menu name="Option">` entries of the three screens `InGame`'s
/// START redirect picks between, on both pressings. The mode is **in the file**: the redirect
/// tests the front end's own `Single Player->Mode` and `Main Menu->Mode`, so `by_mode` is read
/// back from its `Entry` rows (Tournament and multiplayer: `InGame NoRestart Main Menu`; Free
/// Play: `InGame Free Play Menu`; everything else the default), where Pulse's and HD's is the
/// executable's switch. The band, its two rules and the menu's place are the file's too, and
/// the table's `menu_rows` are the two things it does not author (measured, `docs/ui/pause-menu.md`).
/// `InGame Pause` is a rowless band with a `Paused` text: no row to choose, not what START opens.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pures_pause_screens_are_the_three_menus_the_ingame_redirect_picks_between() {
    let pause = oag_pure::TITLE
        .pause_menu
        .expect("Pure authors pause screens");
    let layout = pause.layout.expect("Pure names where its screens are read");
    for name in ["pure-psp-eu.chd", "pure-psp-usa.chd"] {
        let Some(image) = image(name) else { continue };
        let mut archives = oag_pure::open(&image.display().to_string()).expect("opening the disc");
        let root = read(&mut archives, layout.definition);
        for screen in pause.screens {
            // The disc's rows: this build's own are not on the screen.
            let rows: Vec<&str> = screen
                .rows
                .iter()
                .filter(|row| !row.ours)
                .map(|row| row.disc_id)
                .collect();
            assert_eq!(
                entries(&root, screen.name, "Option"),
                rows,
                "{name}: {:?} against `Title::pause_menu`",
                screen.name
            );
        }
        let (rows, default) = redirect_rows(&root, "InGame", "Redirect");
        assert_eq!(default, pause.default_screen, "{name}: the default screen");
        let mut named: Vec<(String, String)> = rows
            .iter()
            .filter(|(item, _, _)| item.ends_with("->Mode"))
            .map(|(item, equals, goto)| (format!("{item}={equals}"), goto.clone()))
            .collect();
        named.sort();
        let mut want = vec![
            (
                "Main Menu->Mode=Multiplayer".to_string(),
                pause.screen_for("tournament").name.to_string(),
            ),
            (
                "Single Player->Mode=Free Play".to_string(),
                pause.screen_for("free_play").name.to_string(),
            ),
            (
                "Single Player->Mode=Tournament".to_string(),
                pause.screen_for("tournament").name.to_string(),
            ),
        ];
        want.sort();
        assert_eq!(named, want, "{name}: the redirect's rows against `by_mode`");
        for screen in pause.screens {
            assert_eq!(
                start_goes_to(&root, screen.name).as_deref(),
                Some("InGame"),
                "{name}: START resumes from {:?}",
                screen.name
            );
        }

        let screens = oag_ui::screen::Screens::from_xml(
            &fexml::text(&archives.read_name(layout.definition).expect("the file")).expect("text"),
        );
        for screen in pause.screens {
            let parsed = screens.by_name(screen.name).expect("the screen parses");
            let fills: Vec<(u32, [f32; 4])> = parsed
                .fills
                .iter()
                .map(|fill| {
                    (
                        fill.color,
                        [
                            fill.x,
                            fill.y,
                            fill.width.unwrap_or(0.0),
                            fill.height.unwrap_or(0.0),
                        ],
                    )
                })
                .collect();
            assert_eq!(
                fills,
                [
                    (0xc000_0010, [0.0, 75.0, 480.0, 120.0]),
                    (0xff31_92bb, [0.0, 75.0, 480.0, 1.0]),
                    (0xff31_92bb, [0.0, 175.0, 480.0, 1.0]),
                ],
                "{name}: {:?}'s band and its two rules",
                screen.name
            );
            let menu = parsed.menu.as_ref().expect("the screen's Menu widget");
            assert_eq!(
                (menu.x, menu.y, menu.middle, menu.align.as_str()),
                (240.0, 106.0, true, "centre"),
                "{name}: {:?}",
                screen.name
            );
            let scale = if screen.name == "InGame Main Menu" {
                1.2
            } else {
                1.0
            };
            assert!(
                (menu.scale - scale).abs() < 1e-6,
                "{name}: {:?}",
                screen.name
            );
        }
    }
}

/// The `idstring` of every live row of the HD-style pause screen `screen`: its `Block` and
/// `List` widgets in document order. The `aVertMenu` and `aBlock` elements the file spells with
/// an `a` prefix are switched off, and are not rows.
fn widget_rows(root: &Node, screen: &str) -> Vec<String> {
    fn find<'a>(node: &'a Node, screen: &str) -> Option<&'a Node> {
        if node.name.eq_ignore_ascii_case("Screen") && node.attr("name") == Some(screen) {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, screen))
    }
    let screen = find(root, screen).unwrap_or_else(|| panic!("no screen {screen:?}"));
    screen
        .children
        .iter()
        .filter(|node| {
            node.name.eq_ignore_ascii_case("Block") || node.name.eq_ignore_ascii_case("List")
        })
        .filter_map(|node| {
            let values = node
                .children
                .iter()
                .find(|child| child.name.eq_ignore_ascii_case("Values"))?;
            values.attr("idstring").or_else(|| values.attr("IDString"))
        })
        .map(str::to_string)
        .collect()
}

const HD_INGAME: &str = r"Data\Plugins\Frontend\Gui\ingame_definition.xml";

/// Every pause screen `pause` names, row for row, and the screen its pause redirect opens by
/// default, in `root`.
fn check_widget_pause_screens(pause: &oag_title::PauseMenu, root: &Node, what: &str) {
    // HD's and Omega's pause files hold no `<SceneBlur>`, 2048's item: their race stays sharp
    // under the tint (`docs/ghidra/functions/vita-2048-eu-v104/scene-blur.md`, checked, differs).
    assert!(
        !has_element(root, "SceneBlur"),
        "{what}: a widget pause file with a SceneBlur"
    );
    for screen in pause.screens {
        let rows: Vec<&str> = screen.rows.iter().map(|row| row.disc_id).collect();
        assert_eq!(
            widget_rows(root, screen.name),
            rows,
            "{what}: {:?} against `Title::pause_menu`",
            screen.name
        );
    }
    assert_eq!(
        default_goto(root, "InGame Pause Redirect").as_deref(),
        Some(pause.default_screen),
        "{what}: the screen the pause redirect opens by default"
    );
    for (_, screen) in pause.by_mode {
        assert!(
            pause.screen(screen).is_some(),
            "{what}: {screen:?} is a table row"
        );
    }
}

/// HD's pause screens are `Block` and `List` widgets, not an `Option` menu's entries. The file
/// the game reads (`Archives::read_name`) is the table. The other four copies are **checked,
/// differs**: `DATA05` has no `FE_GHOST` row, and the base game's `DATA02` and `DATA03` neither
/// that nor `ONL_VIEW_INV`, and their Speed Lap screen also has RESTART and QUIT. Everything else
/// agrees. The split-screen and network screens are the ones a race here never opens, so they
/// are not in the table.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hds_pause_screens_are_the_five_single_player_widget_lists() {
    let Some(image) = image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let pause = oag_hd::TITLE.pause_menu.expect("HD authors pause screens");
    let mut archives = oag_hd::open(&image.display().to_string()).expect("opening the disc");
    check_widget_pause_screens(
        pause,
        &read(&mut archives, HD_INGAME),
        "the file the game reads",
    );
    check_pause_layout(&mut archives, pause);
    let all = copies(&mut archives, HD_INGAME);
    assert_eq!(
        all.len(),
        5,
        "{:?}",
        all.iter().map(|c| &c.0).collect::<Vec<_>>()
    );
    for (label, root) in &all {
        for screen in pause
            .screens
            .iter()
            .filter(|screen| !screen.name.ends_with("Speed Lap"))
        {
            let rows: Vec<&str> = screen
                .rows
                .iter()
                .map(|row| row.disc_id)
                .filter(|id| !["ONL_VIEW_INV", "FE_GHOST"].contains(id))
                .collect();
            let found: Vec<String> = widget_rows(root, screen.name)
                .into_iter()
                .filter(|id| !["ONL_VIEW_INV", "FE_GHOST"].contains(&id.as_str()))
                .collect();
            assert_eq!(found, rows, "{label}: {:?}", screen.name);
        }
    }
}

/// The globals each archive's copy of the front end's `Skin.xml` declares, by archive label.
fn skin_globals(
    archives: &mut oag_assets::Archives,
) -> Vec<(String, std::collections::HashMap<String, String>)> {
    const SKIN: &str = r"Data\Plugins\Frontend\Gui\Skin.xml";
    let containers = std::iter::once(&mut archives.data)
        .chain(archives.patch.iter_mut())
        .chain(archives.fe.iter_mut())
        .chain(archives.extra.iter_mut());
    let mut out = Vec::new();
    for container in containers {
        if !container.contains(SKIN) {
            continue;
        }
        let label = container.label().to_string();
        let blob = container.read_entry(SKIN).expect("the skin");
        let xml = fexml::text(&blob).expect("text");
        out.push((label, oag_ui::screen::Screens::from_xml(&xml).globals));
    }
    out
}

/// Where HD's pause screens draw their rows, read off the file the game reads: every row of
/// every screen is a `Block` or `List` at `x = 480`, fifty apart from `y = 310`, in the table's
/// order, and the chrome screen behind them carries the two rules (`y = 292` and `790`, 960
/// wide). The focused row's ink is `HD_Blue`, which the HD-style archive resolves to
/// `0xff8ac0ca` and the Fury-style one to red: the original's pause screen on RPCS3 in the HD
/// style measured (138, 192, 202) on its focused row and (100, 100, 100) on the others.
fn check_pause_layout(archives: &mut oag_assets::Archives, pause: &oag_title::PauseMenu) {
    let layout = pause
        .layout
        .expect("HD names where its screens are drawn from");
    let blob = archives.read_name(layout.definition).expect("the file");
    let xml = fexml::text(&blob).expect("text");
    let skins = skin_globals(archives);
    let colour = |globals: &std::collections::HashMap<String, String>, name: &str| {
        oag_ui::screen::parse_argb(globals.get(name).unwrap_or_else(|| panic!("no {name}")))
    };
    let mut styles = (false, false);
    for (label, globals) in &skins {
        let blue = colour(globals, "HD_Blue");
        let grey = colour(globals, "HD_Grey");
        if label.contains("DATA06") {
            assert_eq!(
                blue,
                Some(0xff8a_c0ca),
                "{label}: the HD style's focused ink"
            );
            assert_eq!(
                grey,
                Some(0xff64_6464),
                "{label}: the HD style's resting ink"
            );
            styles.0 = true;
        } else if label.contains("DATA00") {
            assert_ne!(
                blue,
                Some(0xff8a_c0ca),
                "{label}: the Fury style is not cyan"
            );
            assert_eq!(
                grey,
                Some(0xff96_9696),
                "{label}: the Fury style's resting ink"
            );
            styles.1 = true;
        }
    }
    assert_eq!(
        styles,
        (true, true),
        "both styles' archives were read: {:?}",
        skins.iter().map(|s| &s.0).collect::<Vec<_>>()
    );
    // The focused row's ink is whatever `HD_Blue` the served front end declares: the page reads
    // the file with the skin's globals as fallbacks, so each style's own colours reach the row.
    for (label, globals) in skins {
        let fallback: Vec<(&str, &str)> = globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let read = oag_ui::screen::Screens::from_xml_with_fallback_globals(&xml, &fallback);
        let want = oag_ui::screen::parse_argb(&globals["HD_Blue"]).expect("a colour");
        let rows = read.by_name("InGame Pause SP").expect("the default screen");
        let focus = rows
            .blocks
            .iter()
            .find(|block| block.name.as_deref() == Some("Continue"))
            .expect("the CONTINUE block");
        assert_eq!(
            focus.active_color, want,
            "{label}: CONTINUE's focus ink is HD_Blue"
        );
        assert!(focus.selectable, "{label}");
    }
    let screens = oag_ui::screen::Screens::from_xml(&xml);
    let chrome_name = layout.chrome.expect("HD's screens share a chrome screen");
    let chrome = screens.by_name(chrome_name).expect("the chrome screen");
    let rules: Vec<[f32; 4]> = chrome
        .fills
        .iter()
        .map(|fill| {
            [
                fill.x,
                fill.y,
                fill.width.unwrap_or(0.0),
                fill.height.unwrap_or(0.0),
            ]
        })
        .collect();
    assert_eq!(
        rules,
        [[480.0, 292.0, 960.0, 4.0], [480.0, 790.0, 960.0, 4.0]],
        "{chrome_name}: the two rules"
    );
    for screen in pause.screens {
        let read = screens.by_name(screen.name).expect(screen.name);
        let mut at: Vec<(f32, f32)> = read
            .blocks
            .iter()
            .map(|block| (block.x, block.y))
            .chain(read.lists.iter().map(|list| (list.x, list.y)))
            .collect();
        at.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert!(at.len() >= screen.rows.len(), "{}", screen.name);
        for (index, (x, y)) in at.iter().take(screen.rows.len()).enumerate() {
            assert_eq!(*x, 480.0, "{}: row {index}", screen.name);
            assert_eq!(
                *y,
                310.0 + 50.0 * index as f32,
                "{}: row {index}",
                screen.name
            );
        }
    }
}

/// Omega's `ingame_definition.xml` (`data00`, `data08`, `data09`) is HD's file with the same five
/// pause screens **without `ONL_VIEW_INV`** (checked, differs): the table is the same rows less
/// that one, in all three copies.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omegas_pause_screens_are_hds_without_the_invites_row_in_every_archive() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let pause = oag_omega::pause_menu::PAUSE_MENU;
    let mut archives = oag_omega::open(&source.display().to_string()).expect("opening Omega");
    let all = copies(&mut archives, HD_INGAME);
    assert!(
        all.len() >= 3,
        "{:?}",
        all.iter().map(|c| &c.0).collect::<Vec<_>>()
    );
    for (label, root) in &all {
        check_widget_pause_screens(pause, root, label);
    }
    let hd = oag_hd::TITLE.pause_menu.expect("HD authors pause screens");
    for screen in hd.screens {
        let hd_rows: Vec<&str> = screen
            .rows
            .iter()
            .map(|row| row.disc_id)
            .filter(|id| *id != "ONL_VIEW_INV")
            .collect();
        let omega_rows: Vec<&str> = pause
            .screen(screen.name)
            .expect("the same screens")
            .rows
            .iter()
            .map(|row| row.disc_id)
            .collect();
        assert_eq!(omega_rows, hd_rows, "{:?}", screen.name);
    }
    assert_eq!(pause.by_mode, hd.by_mode, "the same mode switch");
}

/// The key of every `<TouchButton>` of the screen `screen`, in document order, not counting those
/// of the screens nested in it: the widget's `idstring`, else its `name`, else its `redirect`
/// (a confirm screen's tick and cross author neither).
fn touch_keys(root: &Node, screen: &str) -> Vec<String> {
    fn find<'a>(node: &'a Node, screen: &str) -> Option<&'a Node> {
        if node.name.eq_ignore_ascii_case("Screen") && node.attr("name") == Some(screen) {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, screen))
    }
    fn collect(node: &Node, out: &mut Vec<String>) {
        for child in &node.children {
            if child.name.eq_ignore_ascii_case("Screen") {
                continue;
            }
            if child.name.eq_ignore_ascii_case("TouchButton") {
                let key = child
                    .children
                    .iter()
                    .find(|values| values.name.eq_ignore_ascii_case("Values"))
                    .and_then(|values| values.attr("idstring"))
                    .or_else(|| child.attr("name"))
                    .or_else(|| {
                        child
                            .children
                            .iter()
                            .find(|values| values.name.eq_ignore_ascii_case("Values"))
                            .and_then(|values| values.attr("redirect"))
                    });
                out.push(key.unwrap_or_default().to_string());
            }
            if child.name.eq_ignore_ascii_case("Touchlist") {
                out.push(child.attr("name").unwrap_or_default().to_string());
            }
            collect(child, out);
        }
    }
    let node = find(root, screen).unwrap_or_else(|| panic!("no screen {screen:?}"));
    let mut out = Vec::new();
    collect(node, &mut out);
    out
}

fn has_screen(node: &Node, screen: &str) -> bool {
    (node.name.eq_ignore_ascii_case("Screen") && node.attr("name") == Some(screen))
        || node.children.iter().any(|child| has_screen(child, screen))
}

/// Wipeout 2048's pause screens are pages of `<TouchButton>` icon tiles, not HD's and Omega's
/// `Block` and `List` widgets: **checked, differs**. In the file the game reads (the v1.04 patch's
/// copy, served ahead of the base package's) the three screens a mode opens and the five confirm
/// screens their QUIT and RESTART tiles ask on are tile for tile the table's, in the file's order,
/// on both territories' packages, and the pause redirect's default is the page the table names.
/// The base package's own copy has no `PauseMenuTournament` and no `TournamentPauseQuitConfirm`
/// (the patch adds them) and the screens it does have read the same. Which mode opens which is the
/// executable's (`FUN_8112e050`), `oag_2048::pause_menu::tests`.
#[test]
#[ignore = "needs the extracted 2048 packages in data/extracted/vita/"]
fn y2048s_pause_screens_are_touch_pages_tile_for_tile_in_the_served_copy() {
    const NAME: &str = r"data\plugins\frontend\NEWGUI\InGame_Definition.xml";
    const PATCH_ONLY: [&str; 2] = ["PauseMenuTournament", "TournamentPauseQuitConfirm"];
    let pause = oag_2048::TITLE
        .pause_menu
        .expect("2048 authors pause screens");
    let mut packages = 0;
    for package in ["PCSF00007", "PCSA00015"] {
        let Some(source) = oag_testdata::exact(&format!("data/extracted/vita/{package}")) else {
            continue;
        };
        let mut archives = oag_2048::open(&source.display().to_string()).expect("opening 2048");
        let served = read(&mut archives, NAME);
        check_touch_pause(
            pause,
            &served,
            &format!("{package}: the file the game reads"),
            true,
        );
        let all = copies(&mut archives, NAME);
        assert_eq!(all.len(), 2, "{package}: the patch's copy and the base's");
        let (label, base) = all.first().expect("the base package's copy");
        assert!(label.ends_with("data.psarc"), "{label}");
        for name in PATCH_ONLY {
            assert!(
                !has_screen(base, name),
                "{package}: the base package has {name}"
            );
        }
        check_touch_pause(pause, base, &format!("{package}: the base copy"), false);
        check_scene_blur(&mut archives, pause, &format!("{package}: the served copy"));
        packages += 1;
    }
    assert!(packages > 0, "no 2048 package was read");
}

/// Whether `root` or an element under it is named `tag`.
fn has_element(root: &Node, tag: &str) -> bool {
    root.name.eq_ignore_ascii_case(tag) || root.children.iter().any(|c| has_element(c, tag))
}

/// 2048's pause blurs the race: `PauseMenuTop`, which every pause screen is nested in, holds a
/// `<SceneBlur>` with no `task` (on while it is open), as does the pause options' shell;
/// `Restart 2048`'s is `onenable`. Read through ours (`oag_ui::screen::Screens`,
/// `PauseScreen::blurs_scene`'s walk): `docs/ghidra/functions/vita-2048-eu-v104/scene-blur.md`.
fn check_scene_blur(archives: &mut oag_assets::Archives, pause: &oag_title::PauseMenu, what: &str) {
    use oag_ui::screen::{SceneBlur, Screens};
    let parse = |archives: &mut oag_assets::Archives, name: &str| {
        Screens::from_xml(&fexml::text(&archives.read_name(name).expect("the file")).expect("text"))
    };
    let ingame = parse(
        archives,
        r"Data\Plugins\Frontend\NEWGUI\InGame_Definition.xml",
    );
    let blur = |screens: &Screens, name: &str| screens.by_name(name).and_then(|s| s.scene_blur);
    assert_eq!(
        blur(&ingame, "PauseMenuTop"),
        Some(SceneBlur::Screen),
        "{what}"
    );
    assert_eq!(
        blur(&ingame, "Restart 2048"),
        Some(SceneBlur::OnEnable),
        "{what}"
    );
    for screen in pause.screens {
        let path = &ingame.by_name(screen.name).expect("the screen").path;
        let blurred = path
            .split("->")
            .filter_map(|name| blur(&ingame, name))
            .any(SceneBlur::blurs_while_open);
        assert!(blurred, "{what}: {} is not under a SceneBlur", screen.name);
    }
    let options = parse(
        archives,
        r"Data\Plugins\Frontend\NEWGUI\InGame_PauseOptions.xml",
    );
    assert_eq!(
        blur(&options, "pause_optionsshell"),
        Some(SceneBlur::Screen),
        "{what}"
    );
}

/// Every screen of `pause` that `root` has reads tile for tile as the table; with `all`, every
/// screen is there and the redirect's default is the table's.
fn check_touch_pause(pause: &oag_title::PauseMenu, root: &Node, what: &str, all: bool) {
    for screen in pause.screens {
        if !all && !has_screen(root, screen.name) {
            continue;
        }
        let rows: Vec<&str> = screen.rows.iter().map(|row| row.disc_id).collect();
        assert_eq!(
            touch_keys(root, screen.name),
            rows,
            "{what}: {:?} against `Title::pause_menu`",
            screen.name
        );
    }
    if all {
        assert_eq!(
            default_goto(root, "PauseMenuRedirect").as_deref(),
            Some(pause.default_screen),
            "{what}: the screen the pause redirect opens by default"
        );
    }
}

/// Omega ships 2048's `vita/vita_InGame_Definition.xml` too (`data00`, `data08`, `data09`) and its
/// `skin.xml` loads it, but as a stub: the in-race `InGame2048` screen alone, whose redirect names a
/// `ChoosePauseMenu` the file does not hold. None of 2048's pause screens is in it, so Omega's
/// pause is HD's `Block` and `List` file and the 2048 table is **checked, differs** for Omega.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omegas_copy_of_2048s_ingame_file_holds_none_of_its_pause_screens() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let pause = oag_2048::TITLE
        .pause_menu
        .expect("2048 authors pause screens");
    let mut archives = oag_omega::open(&source.display().to_string()).expect("opening Omega");
    let all = copies(
        &mut archives,
        r"Data\Plugins\Frontend\Gui\vita\vita_InGame_Definition.xml",
    );
    assert!(
        all.len() >= 3,
        "{:?}",
        all.iter().map(|c| &c.0).collect::<Vec<_>>()
    );
    fn screens(node: &Node, out: &mut Vec<String>) {
        if node.name.eq_ignore_ascii_case("Screen")
            && let Some(name) = node.attr("name")
        {
            out.push(name.to_string());
        }
        for child in &node.children {
            screens(child, out);
        }
    }
    for (label, root) in &all {
        let mut names = Vec::new();
        screens(root, &mut names);
        assert_eq!(names, ["InGame2048"], "{label}");
        for screen in pause.screens {
            assert!(!names.iter().any(|name| name == screen.name), "{label}");
        }
    }
}
