//! Re-reads `data09.psarc` directly rather than trusting `frontend.rs`'s
//! constants, and checks that Omega's own archive candidates neither match
//! nor are matched by HD's or 2048's - the collision question
//! `docs/formats/omega-frontend.md` and this lane's own report leave as
//! "checked, not argued".
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-omega --run-ignored all \
//!     -E 'test(/^omega_title_ground_truth::/)'
//! ```

fn source() -> Option<String> {
    oag_testdata::exact("data/extracted/ps4").map(|path| path.display().to_string())
}

/// `data09.psarc`'s own `skin.xml` still authors the ten globals
/// `frontend::MENU_SKIN` was read off, to the digit - a future patch or
/// region reshaping the file fails this loudly rather than leaving a
/// constant table quietly wrong.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn skin_xml_still_authors_the_menu_skin_globals() {
    let Some(source) = source() else { return };
    let mut archives = oag_omega::open(&source).expect("open the omega source");
    let bytes = archives
        .read_name(oag_omega::frontend::names::FRONTEND_ROOT)
        .expect("read skin.xml");
    let text = String::from_utf8(bytes).expect("skin.xml is not valid UTF-8");

    for needle in [
        r#"<Variable global="MenuXOffset">"#,
        r#"<Values String="800"></Values>"#,
        r#"<Variable global="TitleXOffset">"#,
        r#"<Values String="194"></Values>"#,
        r#"<Variable global="TextColor">"#,
        r#"<Values String="0xFFFFFFFF"></Values>"#,
        r#"<Screen name="2048_Colours">"#,
    ] {
        assert!(text.contains(needle), "{needle:?} not found in skin.xml");
    }
}

/// Nineteen grids (`grid_00.xml`..`grid_18.xml`), read by direct listing off
/// `data09.psarc` rather than trusted from the earlier sweep's count.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn data09_carries_nineteen_grids() {
    let Some(source) = source() else { return };
    let mut archives = oag_omega::open(&source).expect("open the omega source");
    let count = (0..=18)
        .filter(|n| {
            archives
                .read_name(&format!(r"Data\Plugins\Grids\grid_{n:02}.xml"))
                .is_ok()
        })
        .count();
    assert_eq!(count, 19);
    assert!(
        archives
            .read_name(r"Data\Plugins\Grids\grid_19.xml")
            .is_err(),
        "there is no twentieth grid"
    );
}

/// Every front-end file this crate reads is served by `data09.psarc` -
/// `Archives::locate` names the winning archive, so this is a tripwire
/// rather than a log line nobody kept: a future patch, or a reordering of
/// `oag_omega::EXTRA_CANDIDATES`, that changed which archive wins fails here
/// by name instead of only disagreeing with a boot report.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn data09_serves_every_front_end_file_this_crate_reads() {
    let Some(source) = source() else { return };
    let archives = oag_omega::open(&source).expect("open the omega source");
    for path in [
        oag_omega::frontend::names::FRONTEND_ROOT,
        oag_omega::campaign::SCREEN_ENTRY,
        oag_omega::campaign::DEFINITION_ENTRY,
        r"Data\Plugins\Frontend\Gui\MainMenu_Definition.xml",
        r"Data\Plugins\Frontend\Gui\RaceBox_Definition.xml",
    ] {
        let served = archives.locate(path);
        assert!(
            served.is_some_and(|label| label.contains("data09.psarc")),
            "{path} served by {served:?}, expected data09.psarc"
        );
    }
}

/// Neither `oag_hd` nor `oag_2048` opens Omega's own source directory as
/// their own title - the archive-name collision the brief asked to have
/// checked rather than argued.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn hd_and_2048_both_refuse_the_omega_source() {
    let Some(source) = source() else { return };
    assert!(
        oag_hd::open(&source).is_err(),
        "oag_hd::open should not recognise an Omega source"
    );
    assert!(
        oag_2048::open(&source).is_err(),
        "oag_2048::open should not recognise an Omega source"
    );
}

/// And the reverse: `oag_omega` does not open HD's PS3 image or 2048's own
/// Vita package directory as Omega.
#[test]
#[ignore = "needs hdfury-ps3-eu-dec.iso and the decrypted Vita package"]
fn omega_refuses_hd_and_2048_sources() {
    if let Some(hd) = oag_testdata::image("hdfury-ps3-eu-dec.iso") {
        assert!(oag_omega::open(&hd.display().to_string()).is_err());
    }
    if let Some(vita) = oag_testdata::exact("data/extracted/vita/PCSF00007/base") {
        assert!(oag_omega::open(&vita.display().to_string()).is_err());
    }
}

/// The EndRace screens Omega's copies of `EndRace_Definition.xml` author,
/// read off every archive that holds one - the census behind
/// `docs/formats/omega-status.md`'s "checked" line for HD's `Rewards`/
/// `Podium` findings. Omega's front end is HD's, so the question is whether
/// the screens HD authors (and HD's code builds only some of) are the same
/// ones here.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omega_endrace_definition_authors_the_screens_hd_does() {
    let Some(source) = source() else { return };
    let mut archives = oag_omega::open(&source).expect("open the omega source");
    let copies = archives.read_every_name(r"Data\Plugins\Frontend\Gui\EndRace_Definition.xml");
    assert!(!copies.is_empty(), "Omega ships an EndRace_Definition.xml");
    let screens = |xml: &str, name: &str| xml.contains(&format!("name=\"{name}\""));
    let mut seen = Vec::new();
    for (label, blob) in &copies {
        let xml = String::from_utf8_lossy(blob);
        seen.push(format!(
            "{label}: results={} menu={} rewards={} podium={}",
            screens(&xml, "EndRace Results"),
            screens(&xml, "EndRace Menu"),
            screens(&xml, "EndRace Rewards"),
            screens(&xml, "EndRace Podium"),
        ));
    }
    eprintln!("{}", seen.join("\n"));
    for (label, blob) in &copies {
        let xml = String::from_utf8_lossy(blob);
        assert!(
            screens(&xml, "EndRace Results") && screens(&xml, "EndRace Menu"),
            "{label}"
        );
        assert!(screens(&xml, "EndRace Podium"), "{label} has a Podium");
        assert!(
            !screens(&xml, "EndRace Rewards"),
            "{label}: no Rewards, like HD's DATA06"
        );
    }
}

/// The exhaust and flare axes name files Omega really ships: the ribbon
/// template, the sprite flare, and one `EngineFlare.vex` + `.rcsmodel` pair
/// beside a craft's hull. Dropping the wiring (back to `Unread`) fails here.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn exhaust_and_flare_axes_name_files_omega_ships() {
    let Some(source) = source() else { return };
    let archives = oag_omega::open(&source).expect("open the omega source");
    let title = &oag_omega::TITLE;
    let oag_title::exhaust::Exhaust::Authored { model: ribbon, .. } = title.exhaust else {
        panic!("Omega's executable names the bluered ribbon template");
    };
    let oag_title::flare::Flare::PerTeam(flare) = title.flare else {
        panic!("Omega ships a flare model beside every hull");
    };
    for path in [
        ribbon.to_string(),
        flare.sprite.to_string(),
        format!("/data/art/published/hdships/feisar/{}.vex", flare.stem),
        format!("/data/art/published/hdships/feisar/{}.rcsmodel", flare.stem),
    ] {
        assert!(archives.locate(&path).is_some(), "{path} not served");
    }
}

/// Every body `WEAPON_MODELS` names resolves to a `.vex` and its `.rcsmodel`
/// beside it in Omega's own archives, and every texture it names is served.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn weapon_models_resolve_against_omegas_archives() {
    let Some(source) = source() else { return };
    let mut archives = oag_omega::open(&source).expect("open the omega source");
    let m = oag_omega::weapons::WEAPON_MODELS;
    assert!(
        std::ptr::eq(m, oag_omega::TITLE.weapon_models),
        "the title does not carry this table"
    );
    let plasma = m.plasma_blast_hd.expect("the plasma blast trio");
    let bodies = [
        m.rocket.expect("the rocket"),
        m.mine.expect("the mine"),
        m.bomb.expect("the bomb"),
        m.cannon.expect("the muzzle flash"),
        plasma.ring,
        plasma.sphere,
        plasma.halo,
        m.missile_blast_hd.expect("the missile blast"),
        m.cockpit_shield.expect("the 2048 circuits' shield sphere"),
    ];
    let wake = m.magstrip_wake.expect("the arc wake's textures");
    let look = m.cannon_look.expect("the cannon's look");
    let mut missing = Vec::new();
    for entry in bodies {
        let geometry = entry.replace(".vex", ".rcsmodel");
        for name in [entry, geometry.as_str()] {
            if archives.read_name(name).is_err() {
                missing.push(name.to_string());
            }
        }
    }
    for name in [
        wake.atlas,
        wake.contact,
        look.bolt_texture,
        look.flash_texture,
    ] {
        if archives.read_name(name).is_err() {
            missing.push(name.to_string());
        }
    }
    assert!(
        missing.is_empty(),
        "absent from Omega's archives: {missing:?}"
    );
}

/// Omega ships the same `XPAwards.xml` row for row and an `XPRanks.xml` with the same 50 ranks at
/// half the thresholds (`docs/ghidra/functions/vita-2048-eu-v104/xp-award.md`, "Cross-check").
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn xp_tables_match_2048s_awards_and_halve_its_ranks() {
    let Some(source) = source() else { return };
    let mut archives = oag_omega::open(&source).expect("open the omega source");
    let mut read = |name: &str| {
        let bytes = archives.read_name(name).expect(name);
        oag_tables::fexml::text(&bytes).expect("text")
    };
    let awards = oag_tables::xp::Awards::parse(&read(r"Data\xml\XPAwards.xml")).expect("awards");
    let ranks = oag_tables::xp::Ranks::parse(&read(r"Data\xml\XPRanks.xml")).expect("ranks");
    assert_eq!(awards.awards.len(), 78);
    assert_eq!(ranks.thresholds.len(), 50);
    assert_eq!(ranks.thresholds[0], 15_000);
    assert_eq!(ranks.threshold_xp(50, 0), 1_790_000);
}

/// Detonator's three layout files resolve through the title axis on Omega's mounted archives.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_detonator_layout_entries_resolve() {
    let Some(source) = source() else { return };
    let mut archives = oag_omega::open(&source).expect("open the omega source");
    let layouts = oag_omega::TITLE
        .race
        .detonator
        .and_then(|d| d.layouts)
        .expect("Omega names the layout files");
    let patterns = archives
        .read_name(layouts.pattern_file)
        .expect("PatternFile");
    assert!(String::from_utf8_lossy(&patterns).contains("<Pattern"));
    let values = archives
        .read_name(layouts.gameplay_values)
        .expect("GamePlayValues");
    assert!(String::from_utf8_lossy(&values).contains("MineCountStage14"));
    let scoring = archives
        .read_name(layouts.scoring)
        .expect("DetonatorScoring");
    let scoring = oag_tables::detonator_layout::parse_scoring(&String::from_utf8_lossy(&scoring));
    assert_eq!(
        (
            scoring.new_mine_score,
            scoring.old_mine_score,
            scoring.bomb_score,
            scoring.bomb_increment
        ),
        (100, 50, 2000, 500)
    );
}

/// Detonator's hull, handling file and object models resolve through Omega's title data
/// (`oag_omega::race::DEFAULTS`), and its livery key is the Zone one, `zoneship_team`.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_detonator_hull_handling_and_object_entries_resolve() {
    let Some(source) = source() else { return };
    let mut archives = oag_omega::open(&source).expect("open the omega source");
    let race = oag_omega::TITLE.race;
    let detonator = race.detonator.expect("Omega races Detonator");
    let craft = detonator.craft.expect("Omega names the Detonator craft");
    let ships = race.ships_for("Qirex");
    let hull = ships.hull_entry_name("Qirex", Some(craft.hull), None);
    assert!(hull.ends_with(r"hdships\Detonator\Ship.vex"), "{hull}");
    assert!(archives.read_name(&hull).is_ok(), "{hull}");
    assert_eq!(craft.hull.livery_key(), Some("zoneship_team"));
    let handling = detonator.handling.expect("Omega names the handling file");
    let text = archives
        .read_name(handling.entry.value)
        .expect("Detonator's handlingstats.xml");
    let text = String::from_utf8_lossy(&text);
    assert!(text.contains(r#"width="4.0""#), "Detonator's Misc.width");
    assert!(!text.contains("<Class"), "a classless file, as HD's");
    let objects = detonator.objects.expect("Omega names the object models");
    for entry in objects
        .mine
        .iter()
        .chain(&objects.bomb)
        .chain([&objects.pad])
        .chain(&objects.cannon)
    {
        assert!(archives.read_name(entry).is_ok(), "{entry}");
    }
}

/// Omega's copy authors the same 15 Eliminator clocks 2048's does.
fn check_time_limits(doc: &oag_tables::mjolnir::Document) {
    let mut limits: Vec<u32> = oag_tables::mjolnir::campaign::events(doc)
        .iter()
        .filter_map(|event| oag_2048::campaign::race_terms(doc, event)?.time_limit)
        .collect();
    limits.sort_unstable();
    let expected: Vec<u32> = [(120, 3), (150, 1), (180, 10), (300, 1)]
        .iter()
        .flat_map(|&(seconds, count)| std::iter::repeat_n(seconds, count))
        .collect();
    assert_eq!(limits, expected);
}

/// Omega carries 2048's `SP.xml` weapon sets, and its `EliminatorWeapons` is `0x7A7`, HD's
/// Eliminator mask, whose roster this title takes
/// (`docs/ghidra/functions/ps3-hdfury-eu/pickup-draw.md`, "Cross-title").
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_eliminator_weapon_set_is_hds_eliminator_mask() {
    let Some(source) = source() else { return };
    let mut archives = oag_omega::open(&source).expect("open the omega source");
    let bytes = archives
        .read_name(oag_2048::campaign::SP_XML)
        .expect("read SP.xml");
    let doc = oag_tables::mjolnir::parse(&String::from_utf8(bytes).expect("UTF-8"));
    check_time_limits(&doc);
    let sets = oag_tables::mjolnir::campaign::weapon_sets(&doc);
    assert_eq!(sets.len(), 20);
    let eliminator = sets
        .iter()
        .find(|set| set.name == "EliminatorWeapons")
        .expect("SP.xml names EliminatorWeapons");
    assert_eq!(eliminator.available_bits, Some(0x7a7));
    assert_eq!(
        eliminator.allowed_weapons(),
        oag_omega::TITLE
            .pickup_roster
            .expect("Omega's roster")
            .value
            .eliminator
    );
}
