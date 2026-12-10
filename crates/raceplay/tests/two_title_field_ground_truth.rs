//! A two-title race fields every craft in its own team's hull, with the roster
//! the front end passes: the booted title's, packs included.
//!
//! **`#[ignore]`d and never run in CI.** It needs the Pulse and Pure discs and
//! the four Pulse packs under `data/cache/dlc/`. Run with `just test-data`.

use oag_raceplay as race;

/// Pulse's roster with its four packs mounted, as the booted shell passes it.
const PULSE_WITH_PACKS: [&str; 12] = [
    "AG_Systems",
    "Assegai",
    "EGX",
    "Feisar",
    "Goteki",
    "Piranha",
    "Qirex",
    "Triakis",
    "Auricom",
    "Harimau",
    "Icaras",
    "Mantis",
];
const PACK_TEAMS: [&str; 4] = ["Auricom", "Harimau", "Icaras", "Mantis"];

fn image(name: &str) -> Option<String> {
    oag_testdata::image(name).map(|path| path.display().to_string())
}

fn packs() -> Option<Vec<std::path::PathBuf>> {
    let cache = oag_testdata::repo_root().join("data/cache/dlc");
    let dirs: Vec<_> = ["Auricom", "Harimau", "Icaras", "Mirage"]
        .iter()
        .map(|name| cache.join(format!("WipEout Pulse - {name} Pack (Europe) (DLC)")))
        .collect();
    if dirs.iter().all(|dir| dir.is_dir()) {
        return Some(dirs);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but the Pulse packs are not under {}",
        cache.display()
    );
    println!("skipping: no Pulse packs under {}", cache.display());
    None
}

/// The grid's teams, one per craft, after asserting every one loaded its own hull.
fn field(options: race::Options) -> Vec<String> {
    let loaded = race::load(&options).unwrap_or_else(|e| panic!("loading: {e:#}"));
    let teams: Vec<String> = loaded.liveries.iter().map(|l| l.team.clone()).collect();
    assert!(
        !loaded
            .report
            .iter()
            .any(|line| line.contains("has no usable hull")),
        "a slot wears the player's hull: {teams:?}"
    );
    let mut distinct = teams.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), teams.len(), "a team repeats: {teams:?}");
    assert_eq!(teams.len(), 8, "{teams:?}");
    teams
}

fn options(source: String, craft: String, team: &str) -> race::Options {
    race::Options {
        source,
        craft_source: Some(craft),
        team: Some(team.to_string()),
        mode: oag_race::Mode::SingleRace,
        opponents: true,
        opponent_teams: PULSE_WITH_PACKS.map(str::to_string).to_vec(),
        ..race::Options::default()
    }
}

#[test]
#[ignore = "needs the Pulse and Pure discs and the Pulse packs"]
fn pulse_craft_on_a_pure_circuit_load_the_pack_hulls() {
    let (Some(pulse), Some(pure), Some(dlc)) = (
        image("data/images/pulse-psp-eu.chd"),
        image("data/images/pure-psp-eu.chd"),
        packs(),
    ) else {
        return;
    };
    let teams = field(race::Options {
        dlc,
        ..options(pure, pulse, "Assegai")
    });
    assert!(
        teams.iter().any(|t| PACK_TEAMS.contains(&t.as_str())),
        "no pack team drawn, so this proves nothing about the packs: {teams:?}"
    );
}

#[test]
#[ignore = "needs the Pulse and Pure discs"]
fn another_titles_craft_fly_their_own_roster_not_the_booted_one() {
    let (Some(pulse), Some(pure)) = (
        image("data/images/pulse-psp-eu.chd"),
        image("data/images/pure-psp-eu.chd"),
    ) else {
        return;
    };
    field(options(pulse, pure, oag_pure::TITLE.race.team));
}
