//! Our own shield's shells are built on a thread each: every slot of a grid still wears the
//! shell that building its hull alone gives, byte for byte.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-livery own_shield_ground_truth:: --run-ignored all
//! ```

use oag_mesh::mesh::Model;

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_psp_grid_wears_the_shells_built_one_at_a_time() {
    grid("data/images/pulse-psp-eu.chd", oag_pulse::TITLE, "Goteki");
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn pulse_ps2_grid_wears_the_shells_built_one_at_a_time() {
    grid("data/images/pulse-ps2-eu.chd", oag_pulse::TITLE, "Goteki");
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_grid_wears_the_shells_built_one_at_a_time() {
    grid("data/images/pure-psp-eu.chd", oag_pure::TITLE, "Harimau");
}

/// A grid with a repeated team (slot 6 wears slot 1's craft) and a team the disc does not carry
/// (slot 7 wears the player's). `sixth` is a team only this title's disc carries.
fn grid(image: &str, title: &'static oag_title::Title, sixth: &str) {
    let Some(path) = oag_testdata::image(image) else {
        return;
    };
    let mut archives =
        oag_assets::Archives::open(&path.display().to_string(), title).expect("the archives open");
    let teams = [
        "Assegai",
        "Piranha",
        "Feisar",
        "Qirex",
        "AG_Systems",
        sixth,
        "Piranha",
        "NoSuchTeam",
    ]
    .map(str::to_string);
    let mut report = Vec::new();
    let liveries = oag_livery::load(
        &mut archives,
        &teams,
        &oag_livery::LoadContext {
            store: Default::default(),
            race: title.race,
            mode: oag_race::Mode::SingleRace,
            flare: title.flare,
            hull_overlay: false,
            leach_overlay: false,
            hull_shine: false,
            hull_wreck: false,
            absorb_shell: false,
            own_shield: true,
            zone_liveries: &[],
            painted_field: false,
            slot_paints: &[],
            circuit_hull: None,
            player_livery: None,
        },
        None,
        None,
        &[],
        &mut report,
    )
    .expect("the liveries load");
    assert_eq!(liveries.len(), teams.len());
    assert_eq!(liveries[7].team, "Assegai", "{image}: the fallback slot");

    for (slot, livery) in liveries.iter().enumerate() {
        let name = title
            .race
            .ships_for(&livery.team)
            .hull_entry_name(&livery.team, None, None);
        let blob = archives.read_name(&name).expect("the hull");
        let alone = oag_livery::own_shield::shell(&livery.hull, &blob, &mut Vec::new())
            .expect("a shell from this hull alone");
        let worn = livery
            .shield
            .as_ref()
            .unwrap_or_else(|| panic!("{image}: slot {slot} has no shell: {report:#?}"));
        identical(worn, &alone, &format!("{image}: slot {slot} {name}"));
    }
    let shell = |slot: usize| {
        &liveries[slot]
            .shield
            .as_ref()
            .expect("checked above")
            .indices
    };
    assert_ne!(
        shell(0),
        shell(1),
        "{image}: two hulls with one shell would hide a mix-up"
    );
    let named = report
        .iter()
        .filter(|line| line.contains("our own shield shell"))
        .count();
    assert_eq!(named, 6, "{image}: one report line per hull built");
}

fn identical(worn: &Model, alone: &Model, what: &str) {
    assert_eq!(worn.label, alone.label, "{what}");
    assert!(worn.own_shield, "{what}");
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&worn.vertices),
        bytemuck::cast_slice::<_, u8>(&alone.vertices),
        "{what}: vertices"
    );
    assert_eq!(worn.indices, alone.indices, "{what}: indices");
    let bounds = |model: &Model| {
        (
            model.centre.map(f32::to_bits),
            model.radius.to_bits(),
            model
                .transparent_draws
                .iter()
                .map(|draw| draw.range.clone())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(bounds(worn), bounds(alone), "{what}: bounds and batches");
}
