use super::*;

const CHOICES: &str = "title\tWipeout Pulse\tWipeout Pulse\n\
                       mode\ttime_trial\tTIME TRIAL\n\
                       mode\tsingle_race\tSINGLE RACE\n\
                       kills\t5\t5\n\
                       kills\t10\t10\n\
                       circuit\t16_Track\tTALON\ttrack.vex\n\
                       circuit\t03_Track\tMOA\ttrack.vex\n\
                       team\tAssegai\tASSEGAI\n\
                       team\tFeisar\tFEISAR\n\
                       class\tVENOM\tVENOM\n\
                       class\tFLASH\tFLASH\n\
                       weapons\tOn\tON\n\
                       weapons\tOff\tOFF\n";

fn offer() -> Offer {
    Offer::parse(CHOICES).expect("choices")
}

#[test]
fn a_settings_file_without_the_paint_keys_reads_as_classic() {
    let offer = offer();
    let file = "[race]\nmode = \"single_race\"\nteam = \"Feisar\"\n";
    let kept = Kept::read(file).expect("reads");
    let pick = Pick::kept(&offer, &kept.race, &kept.ai);
    assert_eq!(pick.team, "Feisar");
    assert!(pick.variant.is_empty() && pick.skin.is_empty());
}

#[test]
fn the_picks_come_back_from_the_settings_they_were_kept_in() {
    let offer = offer();
    let pick = Pick {
        mode: "single_race".into(),
        kills: "10".into(),
        circuit: "03_Track".into(),
        team: "Feisar".into(),
        variant: "extra".into(),
        hull: String::new(),
        skin: String::new(),
        worn: String::new(),
        class: "FLASH".into(),
        weapons: "Off".into(),
        driver: "openantigrav".into(),
        difficulty: "ace".into(),
    };
    let mut kept = Kept::default();
    pick.store(offer.title(), &mut kept.race, &mut kept.ai);
    let back = Kept::read(&kept.text_over("").expect("writes")).expect("reads");
    assert_eq!(Pick::kept(&offer, &back.race, &back.ai), pick);
    assert_eq!(back.race.variant, "extra");
    assert!(back.race.skin.is_empty());
    assert_eq!(back.race.class, "flash");
}

#[test]
fn a_port_without_the_driver_row_leaves_the_files_driver() {
    let offer = offer();
    let mut kept = Kept::default();
    kept.ai.driver = "openantigrav".into();
    let mut pick = Pick::kept(&offer, &kept.race, &kept.ai);
    pick.driver.clear();
    pick.store(offer.title(), &mut kept.race, &mut kept.ai);
    assert_eq!(kept.ai.driver, "openantigrav");
}

#[test]
fn a_kept_value_the_data_does_not_offer_gives_the_first_one() {
    let offer = offer();
    let mut kept = Kept::default();
    kept.race.mode = "eliminator".into();
    kept.race.track = "99_Track".into();
    kept.race.team = "Nobody".into();
    let pick = Pick::kept(&offer, &kept.race, &kept.ai);
    assert_eq!(
        (&*pick.mode, &*pick.circuit, &*pick.team),
        ("time_trial", "16_Track", "Assegai")
    );
    assert_eq!(pick.weapons, "On");
}

#[test]
fn a_time_trial_has_no_driver_to_choose() {
    let offer = offer();
    let mut pick = offer.first();
    pick.driver = "openantigrav".into();
    pick.mode = "time_trial".into();
    assert!(!pick.ai_ours(offer.title()));
    pick.mode = "single_race".into();
    assert!(pick.ai_ours(offer.title()));
}

#[test]
fn words_the_picks_have_no_field_for_survive_a_save() {
    let previous =
        "power = \"battery\"\n# mine\n[race]\nmode = \"zone\"\nfrom_later = 7\n\n[video]\nx = 1\n";
    let mut kept = Kept::read(previous).expect("reads");
    kept.race.mode = "time_trial".into();
    let written = kept.text_over(previous).expect("writes");
    for word in [
        "power = \"battery\"",
        "# mine",
        "from_later = 7",
        "[video]",
        "x = 1",
        "mode = \"time_trial\"",
    ] {
        assert!(written.contains(word), "{word} is missing from {written}");
    }
    assert!(!written.contains("mode = \"zone\""));
}

#[test]
fn a_title_with_no_race_setup_offers_no_kills_or_weapons_and_keeps_the_files_words() {
    let pure = CHOICES
        .replace(
            "title\tWipeout Pulse\tWipeout Pulse",
            "title\tWipeout Pure\tWipeout Pure",
        )
        .lines()
        .filter(|line| !line.starts_with("kills") && !line.starts_with("weapons"))
        .collect::<Vec<_>>()
        .join("\n");
    let offer = Offer::parse(&pure).expect("Pure reads no lists");
    let mut kept = Kept::default();
    kept.race.weapons = "Off".into();
    kept.race.kill_target = "10".into();
    let pick = Pick::kept(&offer, &kept.race, &kept.ai);
    assert_eq!((&*pick.weapons, &*pick.kills), ("Off", "10"));
    pick.store(offer.title(), &mut kept.race, &mut kept.ai);
    assert_eq!(kept.race.weapons, "Off");

    let pulse_without = CHOICES
        .lines()
        .filter(|line| !line.starts_with("kills"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        Offer::parse(&pulse_without).is_err(),
        "Pulse's kills list is required"
    );
}

/// Pure keeps Zone's circuits apart from the race ones; Pulse's are some of them.
const PURE_ZONE: &str = "mode\tzone\tZONE\n\
                         zone\tZone 1\tZONE 1\ta/track.vex\n\
                         zone\tZone 2\tZONE 2\tb/track.vex\n";

#[test]
fn zone_lists_its_own_circuits_and_the_pick_follows_the_mode() {
    let offer = Offer::parse(&format!("{CHOICES}{PURE_ZONE}")).expect("choices");
    let ids = |mode| -> Vec<&str> {
        offer
            .circuits
            .of(mode)
            .iter()
            .map(|item| item.id.as_str())
            .collect()
    };
    assert_eq!(ids(oag_race::Mode::Zone), ["Zone 1", "Zone 2"]);
    assert_eq!(ids(oag_race::Mode::TimeTrial), ["16_Track", "03_Track"]);

    let kept = |mode: &str, track: &str| {
        let race = Race {
            mode: mode.into(),
            track: track.into(),
            ..Race::default()
        };
        Pick::kept(&offer, &race, &Ai::default()).circuit
    };
    assert_eq!(kept("zone", "Zone 2"), "Zone 2");
    assert_eq!(kept("zone", "03_Track"), "Zone 1");
    assert_eq!(kept("time_trial", "03_Track"), "03_Track");

    let definition = oag_ui::menu::Definition::built_in(&StringTable::default()).expect("menu");
    let mut menu = Menu::new(definition);
    let mut pick = offer.first();
    pick.circuit = "03_Track".into();
    for (mode, circuit) in [("zone", "Zone 1"), ("time_trial", "16_Track")] {
        assert!(pick.change(
            &mut menu,
            offer.title(),
            (&offer.circuits, &StringTable::default()),
            "race.mode",
            mode.into(),
        ));
        assert_eq!(pick.circuit, circuit, "{mode}");
    }
}

/// A folder converted before lists no Zone circuits, and offers Zone on what it holds.
#[test]
fn a_folder_without_zone_lines_flies_zone_from_the_race_list() {
    let offer = offer();
    assert_eq!(
        offer.circuits.of(oag_race::Mode::Zone),
        offer.circuits.race.as_slice()
    );
}
