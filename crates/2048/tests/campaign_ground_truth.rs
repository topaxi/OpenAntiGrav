//! Reads the real `Data\xml\SP.xml` out of `PCSF00007`'s `data.psarc` and
//! checks it against the census `oag_tables::mjolnir`'s own module doc
//! comment records, plus `"2048 - Event 3"`'s specific fields - so a future
//! patch or region that reshapes the file is a loud failure here rather than
//! a doc comment nobody re-checks.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-2048 --run-ignored all \
//!     -E 'test(/^campaign_ground_truth::/)'
//! ```

use oag_tables::mjolnir::campaign::{EventKind, typedef};

fn open() -> Option<oag_assets::Archives> {
    let source = oag_testdata::exact("data/extracted/vita/PCSF00007/base")?;
    oag_2048::open(&source.display().to_string()).ok()
}

fn sp_xml_document(archives: &mut oag_assets::Archives) -> oag_tables::mjolnir::Document {
    let bytes = archives
        .read_name(oag_2048::campaign::SP_XML)
        .unwrap_or_else(|e| panic!("reading {}: {e}", oag_2048::campaign::SP_XML));
    let text = String::from_utf8(bytes).expect("SP.xml is not valid UTF-8");
    oag_tables::mjolnir::parse(&text)
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn sp_xml_carries_288_instances_across_the_eight_typedefs_this_crate_measured() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);

    assert_eq!(doc.instances.len(), 288);

    let counts = doc.typedef_counts();
    assert_eq!(
        counts,
        vec![
            (typedef::GAME_MODE_OBJECTIVE, 96),
            (typedef::RACE_A, 53),
            (typedef::RACE_B, 52),
            (typedef::ELIMINATION, 26),
            (typedef::SHIP_MODEL_DATA, 21),
            (typedef::WEAPON_SET_DEFINITION, 20),
            // Tied at 10; typedef_counts breaks ties by ascending id, and
            // 205052969 (TRACK_DEFINITION) sorts before 1018671239 (ZONE).
            (typedef::TRACK_DEFINITION, 10),
            (typedef::ZONE, 10),
        ],
        "typedef census drifted from oag_tables::mjolnir's own doc comment"
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn track_definition_names_the_same_ten_stems_the_tracks_plugin_does() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);

    let mut stems: Vec<String> = oag_tables::mjolnir::campaign::tracks(&doc)
        .into_iter()
        .map(|t| t.track_name)
        .collect();
    stems.sort();

    assert_eq!(
        stems,
        vec![
            "altima",
            "arena",
            "bridge",
            "cathedral",
            "mall",
            "park",
            "sol",
            "square",
            "subway",
            "tower",
        ]
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn event_3_is_park_flash_two_laps() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);

    let event = doc
        .instance_named("2048 - Event 3")
        .and_then(oag_tables::mjolnir::campaign::Event::from_instance)
        .expect("\"2048 - Event 3\" is not in SP.xml");

    assert_eq!(event.kind, EventKind::Race);
    assert_eq!(event.description.as_deref(), Some("2048_EVENT_3"));
    assert_eq!(event.speed_class, Some(1), "eClass 1 == Flash");
    assert_eq!(event.laps, Some(2));
    assert!(
        event.has_ghost_capacity,
        "\"2048 - Event 3\" is typedef::RACE_A on the real file"
    );

    let track = oag_tables::mjolnir::campaign::track_for(&doc, event.track.expect("no M_TRACKDEF"))
        .expect("M_TRACKDEF does not resolve inside SP.xml");
    assert_eq!(track.track_name, "park");
    assert_eq!(track.display_name, "METRO PARK");

    assert_eq!(
        oag_2048::campaign::event_class(&event),
        Some(oag_2048::campaign::EClass::Flash)
    );
    assert_eq!(oag_2048::campaign::engine_mode(&event), Some("time_trial"));
    assert_eq!(
        oag_2048::campaign::track_vex_entry(
            oag_2048::TITLE.campaign.event_track_dir.expect("events"),
            &track
        ),
        r"Data\art\published\environments\park\track.vex"
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn every_speed_lap_named_event_carries_laps_zero_and_no_other_race_event_does() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);

    let events = oag_tables::mjolnir::campaign::events(&doc);
    let (zero_laps, nonzero_laps): (Vec<_>, Vec<_>) = events
        .iter()
        .filter(|e| e.kind == EventKind::Race)
        .partition(|e| e.laps == Some(0));

    assert_eq!(
        zero_laps.len(),
        40,
        "one Speed Lap event per track per class, minus Venom"
    );
    assert!(
        zero_laps.iter().all(|e| e.name.contains("Speed Lap")),
        "every laps==0 race event should be a Speed Lap by name"
    );
    assert!(
        nonzero_laps.iter().all(|e| !e.name.contains("Speed Lap")),
        "no Speed Lap-named event should carry a nonzero lap count"
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn an_elimination_event_maps_to_the_eliminator_mode() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);

    let elimination = oag_tables::mjolnir::campaign::events(&doc)
        .into_iter()
        .find(|e| e.kind == EventKind::Elimination)
        .expect("SP.xml carries no Elimination event to test against");

    // Not "unsupported": `oag_race::Mode::Eliminator` is a real, simulated
    // mode and `--mode eliminator` loads end to end on this title (see
    // `oag_2048::campaign::engine_mode`'s own doc comment for the command
    // that proved it) - the CLI help text omitting the token from its list
    // was a stale string, not a restriction.
    assert_eq!(
        oag_2048::campaign::engine_mode(&elimination),
        Some("eliminator")
    );
}

/// [`oag_tables::mjolnir::campaign::WeaponSet::allowed_weapons`] against a
/// handful of the real file's 20 named sets - see
/// `docs/formats/2048-campaign.md`'s "The weapon set gate" section for the
/// full 20-set census this reading was pinned against, and
/// `docs/ghidra/functions/vita-2048-eu-v104/weapon-type-bits.md` for
/// `WeaponType`'s own declaration this now decodes all eleven bits from.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_named_weapon_set_decodes_to_what_its_own_name_says() {
    use oag_tables::weapons::Weapon;

    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);
    let sets = oag_tables::mjolnir::campaign::weapon_sets(&doc);
    assert_eq!(sets.len(), 20, "SP.xml's own WeaponSetDefinition census");

    let named = |name: &str| {
        sets.iter()
            .find(|set| set.name == name)
            .unwrap_or_else(|| panic!("{name:?} names no WeaponSetDefinition in SP.xml"))
    };

    assert_eq!(
        named("Rockets Only").allowed_weapons(),
        vec![Weapon::Rocket]
    );
    assert_eq!(
        named("Leech Beam Only").allowed_weapons(),
        vec![Weapon::LeachBeam]
    );
    // Bits 8 (`Bomb`) and 9 (`Mine`) together, in `WeaponType`'s own
    // declaration order - see `WeaponSet::allowed_weapons`'s own doc comment.
    assert_eq!(
        named("Mines Only").allowed_weapons(),
        vec![Weapon::Bomb, Weapon::Mine]
    );
    assert_eq!(
        named("Cannons, Missile, Plasma").allowed_weapons(),
        vec![Weapon::Missile, Weapon::Cannon, Weapon::Plasma]
    );
    // 1023 sets bit 4 (`Shield`) alongside every other bit below LeachBeam's
    // (10) - the discriminating case against the prior reading, which left
    // bit 4 out entirely.
    assert_eq!(
        named("DemoWeapons").allowed_weapons(),
        vec![
            Weapon::Rocket,
            Weapon::Missile,
            Weapon::Quake,
            Weapon::Turbo,
            Weapon::Shield,
            Weapon::Cannon,
            Weapon::Autopilot,
            Weapon::Plasma,
            Weapon::Bomb,
            Weapon::Mine,
        ]
    );
    // 1959 = every bit except Turbo (3), Shield (4) and Autopilot (6): `0x7A7`, the mask HD
    // resets its own to for an Eliminator, whose roster this title takes
    // (`docs/ghidra/functions/ps3-hdfury-eu/pickup-draw.md`, "Cross-title").
    assert_eq!(named("EliminatorWeapons").available_bits, Some(0x7a7));
    assert_eq!(
        named("EliminatorWeapons").allowed_weapons(),
        oag_hd::pickups::ROSTER.eliminator
    );
    assert_eq!(
        named("EliminatorWeapons").allowed_weapons(),
        vec![
            Weapon::Rocket,
            Weapon::Missile,
            Weapon::Quake,
            Weapon::Cannon,
            Weapon::Plasma,
            Weapon::Bomb,
            Weapon::Mine,
            Weapon::LeachBeam,
        ]
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_trophy_page_is_named_for_events_that_exist_and_every_cup_shape_has_a_year() {
    use oag_2048::campaign::trophy;
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);
    let events = oag_tables::mjolnir::campaign::events(&doc);
    for name in trophy::NAMED {
        assert!(
            events.iter().any(|event| event.name == name),
            "{name} is not an SP.xml event"
        );
    }
    let mut with_page = 0;
    let mut with_art = 0;
    for event in &events {
        let shape = doc
            .instance(event.instance_id)
            .and_then(|instance| instance.field("M_BUTTONSHAPE"))
            .and_then(oag_tables::mjolnir::Field::int);
        if trophy::has_page(shape) {
            with_page += 1;
        }
        if trophy::art_for(&event.name, shape).is_some() {
            if matches!(shape, Some(9..=11)) {
                eprintln!("cup: {}", event.name);
            }
            with_art += 1;
            assert!(trophy::has_page(shape) || trophy::NAMED.contains(&event.name.as_str()));
        }
    }
    assert_eq!(
        (with_page, with_art),
        (12, 12),
        "nine named elite trophies and three cups, each with art"
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_weapon_callout_census_over_every_event_is_pinned() {
    use oag_2048::campaign::callout::{Callout, for_event};
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);
    let mut census = std::collections::BTreeMap::<String, usize>::new();
    for event in oag_tables::mjolnir::campaign::events(&doc) {
        let key = match for_event(&doc, &event) {
            None => "no item (zone, speed lap)".to_string(),
            Some(Callout::Weapons(bits)) => format!("weapons {bits:?}"),
            Some(other) => format!("{other:?}"),
        };
        *census.entry(key).or_default() += 1;
    }
    let census: Vec<(&str, usize)> = census.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert_eq!(
        census,
        vec![
            ("DefensiveOff", 3),
            ("Nothing", 54),
            ("WeaponsOff", 2),
            ("no item (zone, speed lap)", 63),
            ("weapons [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]", 5),
            ("weapons [0, 1, 5, 7, 8, 9]", 5),
            ("weapons [0, 5, 7, 8, 9]", 1),
            ("weapons [0]", 2),
            ("weapons [1]", 3),
            ("weapons [5, 10]", 1),
            ("weapons [5, 8, 9]", 1),
            ("weapons [5]", 1),
        ],
        "141 events: 63 have no item, 54 offer everything, 24 say something"
    );
}

/// The original's chain walk (`TouchCampaign_PaintChainRings` `0x810ef5fe`) takes
/// 24 events down `M_PNEXTEVENT` from `"2048 - Event 1"`, 36 more through the
/// chain's `M_PBRANCHEVENT`s, and its second loop paints exactly the 40 `"<circuit>
/// Speed Lap - <class>"` events of the name table at `0x8151ea78` (ten circuits
/// by four classes). Every other event with a cell is a side challenge.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_chain_walk_finds_24_chain_36_branch_and_40_speed_lap_events() {
    use oag_title::MapRole;

    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);
    let roles = oag_2048::campaign::map_roles(&doc);
    let names = |wanted: MapRole| -> Vec<&str> {
        roles
            .iter()
            .filter(|(_, role)| *role == wanted)
            .map(|(name, _)| name.as_str())
            .collect()
    };
    assert_eq!(names(MapRole::Chain).len(), 24, "the main chain");
    assert_eq!(names(MapRole::Branch).len(), 36, "the branches");
    let laps = names(MapRole::SpeedLap);
    assert_eq!(laps.len(), 40, "the speed-lap table: {laps:?}");
    for class in ["Flash", "Rapier", "Phantom", "Super P"] {
        let of_class = laps
            .iter()
            .filter(|name| name.ends_with(&format!(" Speed Lap - {class}")))
            .count();
        assert_eq!(of_class, 10, "ten circuits of {class}: {laps:?}");
    }
}

/// `XPAwards.xml` and `XPRanks.xml` parse off the disc: 78 award rows whose indices are 0-77, the
/// completion and finishing rows this crate pays carry the names they are read for, and the 50
/// rank thresholds ascend through the ranks the campaign map gates on.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn xp_tables_parse_off_the_disc() {
    use oag_tables::xp::{Column, award};
    let Some(mut archives) = open() else {
        return;
    };
    let (awards, ranks) = oag_2048::campaign::xp_tables(&mut archives).expect("both XP tables");

    assert_eq!(awards.awards.len(), 78);
    assert!(
        awards
            .awards
            .iter()
            .enumerate()
            .all(|(i, a)| a.index as usize == i)
    );
    assert_eq!(awards.class_multipliers, [1.0; 5]);
    assert_eq!(awards.skill_multipliers, [1.0; 3]);
    let name = |index| awards.get(index).map(|a| a.name.as_str());
    assert_eq!(name(award::EVENT_PASS), Some("Event complete- PASS"));
    assert_eq!(name(award::EVENT_ELITE), Some("Event complete- ELITE"));
    assert_eq!(name(award::FINISHED_1ST), Some("Finished 1st!"));
    assert_eq!(name(award::FINISHED_8TH), Some("Finished 8th!"));
    assert_eq!(awards.xp(award::EVENT_PASS, Column::Race), 10_000);
    assert_eq!(awards.xp(award::FINISHED_1ST, Column::Race), 50);

    assert_eq!(ranks.maximum, 50);
    assert_eq!(ranks.thresholds.len(), 50);
    assert!(ranks.thresholds.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(ranks.threshold_xp(10, 0), 420_000);
    assert_eq!(ranks.threshold_xp(20, 0), 1_020_000);
    assert_eq!(ranks.threshold_xp(30, 0), 1_720_000);
    assert_eq!(ranks.threshold_xp(50, 0), 3_580_000);
    assert_eq!(ranks.rank(419_999), 9);
    assert_eq!(ranks.rank(420_000), 10);
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn exactly_the_thirteen_time_trial_events_map_to_time_trial() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);
    let events = oag_tables::mjolnir::campaign::events(&doc);
    let trials: Vec<_> = events
        .iter()
        .filter(|e| oag_2048::campaign::engine_mode(e) == Some("time_trial"))
        .collect();
    assert_eq!(trials.len(), 13, "the card's TIME TRIAL class");
    for event in &trials {
        let objectives = oag_2048::campaign::event_objectives(&doc, event)
            .unwrap_or_else(|| panic!("{} authors no objectives", event.name));
        assert_eq!(
            objectives.pass.objective_type,
            Some(oag_2048::campaign::objective_type::BEAT_VALUE),
            "{} is a BEAT M:SS event",
            event.name
        );
    }
}

/// `m_activeWeaponPads` per event kind: an Elimination event arms the elimination pad sets
/// (`12`) on 24 of 26, a race the race sets (`3`) or the offensive ones alone (`1`)
/// (`docs/gameplay/pickups.md`, "2048's pad sets"). `MPElimination`, the multiplayer template,
/// keeps the constructor's `3`; `2050 - Event 3-2` authors `4`.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_weapon_pad_masks_per_event_kind_are_pinned() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);
    let mut seen = std::collections::BTreeMap::<(String, u8), usize>::new();
    for event in oag_tables::mjolnir::campaign::events(&doc) {
        let pads = oag_2048::campaign::callout::active_pads(&doc, &event);
        *seen.entry((format!("{:?}", event.kind), pads)).or_default() += 1;
    }
    let expected: Vec<((String, u8), usize)> = [
        ("Elimination", 3, 1),
        ("Elimination", 4, 1),
        ("Elimination", 12, 24),
        ("Race", 0, 55),
        ("Race", 1, 8),
        ("Race", 3, 42),
        ("Zone", 0, 10),
    ]
    .into_iter()
    .map(|(kind, pads, n)| ((kind.to_string(), pads), n))
    .collect();
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), expected);
}

/// `M_TIMELIMIT` of the 15 single-player events, seconds; the multiplayer templates leave it
/// empty.
fn check_time_limits(doc: &oag_tables::mjolnir::Document) {
    let mut limits: Vec<(String, u32)> = oag_tables::mjolnir::campaign::events(doc)
        .into_iter()
        .filter_map(|event| {
            let limit = oag_2048::campaign::race_terms(doc, &event)?.time_limit?;
            Some((event.name, limit))
        })
        .collect();
    limits.sort_by_key(|(_, limit)| *limit);
    let by_limit = |seconds| {
        let mut names: Vec<&str> = limits
            .iter()
            .filter(|(_, limit)| *limit == seconds)
            .map(|(name, _)| name.as_str())
            .collect();
        names.sort_unstable();
        names
    };
    println!("{limits:?}");
    assert_eq!(limits.len(), 15, "{limits:?}");
    assert_eq!(by_limit(120).len(), 3);
    assert_eq!(by_limit(150).len(), 1);
    assert_eq!(by_limit(180).len(), 10);
    assert_eq!(by_limit(300).len(), 1);
}

/// Which events switch the speed pads off (`m_options` bit `0`): Elimination events alone.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn fifteen_elimination_events_switch_the_speed_pads_off() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);
    let off: Vec<_> = oag_tables::mjolnir::campaign::events(&doc)
        .into_iter()
        .filter(|event| {
            oag_2048::campaign::race_terms(&doc, event).is_some_and(|terms| !terms.speed_pads)
        })
        .collect();
    assert_eq!(off.len(), 15);
    assert!(off.iter().all(|event| event.kind == EventKind::Elimination));
    check_time_limits(&doc);
}

/// Each class's cell list as its builder stores it: the column fold the
/// builder of `0x810f041e` applies first, then offsets of `column + 401 * row`
/// (`campaign-map-projection.md`, "The button's shape").
fn built(button_shape: i64) -> Vec<(i32, i32)> {
    let span = |first: i32, last: i32| first..=last;
    let (fold, offsets): (i32, Vec<i32>) = match button_shape {
        0 => (0, vec![0, 1, 2, 401, 402, 403]),
        1 | 2 | 9 | 10 => (
            -1,
            span(1, 5)
                .chain(span(401, 407))
                .chain(span(802, 808))
                .chain(span(1204, 1208))
                .collect(),
        ),
        3 => (
            -1,
            span(3, 3)
                .chain(span(403, 405))
                .chain(span(803, 807))
                .chain(span(1203, 1209))
                .collect(),
        ),
        4 => (0, vec![0, 400, 401, 402]),
        5 => (0, vec![0, 1]),
        6 => (0, vec![-1, 0]),
        8 => (0, vec![-1, 0, 400, 401]),
        11 => (
            0,
            span(2, 8)
                .chain(span(402, 410))
                .chain(span(802, 812))
                .chain(span(1203, 1213))
                .chain(span(1605, 1613))
                .chain(span(2007, 2013))
                .collect(),
        ),
        other => panic!("m_buttonShape {other} has no read cell list"),
    };
    let mut cells: Vec<(i32, i32)> = offsets
        .into_iter()
        .map(|offset| {
            let row = (offset + 200).div_euclid(401);
            (offset - 401 * row + fold, row)
        })
        .collect();
    cells.sort_unstable();
    cells
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn every_event_takes_the_cells_its_button_shape_builds() {
    let Some(mut archives) = open() else {
        return;
    };
    let doc = sp_xml_document(&mut archives);
    let mut census = std::collections::BTreeMap::new();
    for event in oag_tables::mjolnir::campaign::events(&doc) {
        let shape = doc
            .instance(event.instance_id)
            .and_then(|instance| instance.field("M_BUTTONSHAPE"))
            .and_then(oag_tables::mjolnir::Field::int);
        // The multiplayer playlists author none and are not on the map.
        let Some(shape) = shape.filter(|_| !event.name.contains("Demo")) else {
            continue;
        };
        let mut cells: Vec<(i32, i32)> = oag_2048::campaign::shapes::of(Some(shape))
            .cells_at((0, 0))
            .collect();
        cells.sort_unstable();
        assert_eq!(cells, built(shape), "{} (shape {shape})", event.name);
        if event.name.contains("Speed Lap") {
            assert!(matches!(shape, 5 | 6), "{}: shape {shape}", event.name);
            assert_eq!(cells.len(), 2, "{} is two cells, not a hexagon", event.name);
        }
        *census.entry(shape).or_insert(0) += 1;
    }
    assert_eq!(
        census.into_iter().collect::<Vec<_>>(),
        [
            (0, 45),
            (1, 5),
            (2, 4),
            (3, 3),
            (4, 5),
            (5, 20),
            (6, 20),
            (8, 10),
            (9, 1),
            (10, 1),
            (11, 1),
        ],
        "115 events carry a button shape"
    );
}
