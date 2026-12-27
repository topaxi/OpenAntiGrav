//! What each title's behaviour data answers, pinned against the five titles
//! the way `oag-game` used to ask by name (ADR-0058). No disc needed: these are
//! the `Title` consts themselves. A title that stops answering as it did turns
//! a test red here rather than moving a screen silently.

use oag_title::{CampaignDialect, Title};

const ALL: [&Title; 5] = [
    oag_pulse::TITLE,
    oag_pure::TITLE,
    oag_hd::TITLE,
    oag_2048::TITLE,
    oag_omega::TITLE,
];

#[test]
fn campaign_dialect_is_pulse_for_pulse_and_2048_pure_for_pure_hd_for_hd_omega_for_omega() {
    let dialects: Vec<(&str, CampaignDialect)> = ALL
        .iter()
        .map(|title| (title.name, title.campaign.dialect))
        .collect();
    assert_eq!(
        dialects,
        [
            ("Wipeout Pulse", CampaignDialect::Pulse),
            ("Wipeout Pure", CampaignDialect::Pure),
            ("Wipeout HD", CampaignDialect::Hd),
            ("Wipeout 2048", CampaignDialect::Pulse),
            ("Wipeout: Omega Collection", CampaignDialect::Omega),
        ]
    );
}

/// `--campaign-cell` reads Pulse's and HD's grids and refuses everyone else.
#[test]
fn only_pulse_and_hd_name_a_grids_file() {
    let named: Vec<&str> = ALL
        .iter()
        .filter(|title| title.campaign.definition_entry.is_some())
        .map(|title| title.name)
        .collect();
    assert_eq!(named, ["Wipeout Pulse", "Wipeout HD"]);
    assert_eq!(
        oag_pulse::TITLE.campaign.definition_entry,
        Some(oag_pulse::campaign::DEFINITION_ENTRY)
    );
    assert_eq!(
        oag_hd::TITLE.campaign.definition_entry,
        Some(oag_hd::campaign::DEFINITION_ENTRY)
    );
}

/// Circuit and loyalty gates are Pulse's alone; `Campaign Selection`'s ids are
/// overlaid on HD alone (not Omega).
#[test]
fn unlock_gates_are_pulses_and_the_selection_overlay_is_hds() {
    for title in ALL {
        let pulse = title.name == "Wipeout Pulse";
        assert_eq!(title.campaign.circuit_unlocks, pulse, "{}", title.name);
        assert_eq!(title.campaign.loyalty_unlocks, pulse, "{}", title.name);
        assert_eq!(
            title.campaign.selection_strings,
            title.name == "Wipeout HD",
            "{}",
            title.name
        );
        assert_eq!(oag_raceplay::campaign::unlock::gates_variants(title), pulse);
    }
}

/// HD alone opens a fresh profile on a model of its own.
#[test]
fn only_hd_has_a_fresh_profile_variant() {
    for title in ALL {
        assert_eq!(
            title.race.fresh_variant.map(|fresh| fresh.variant),
            (title.name == "Wipeout HD").then_some(oag_hd::race::FRESH_PROFILE_VARIANT),
            "{}",
            title.name
        );
    }
}

/// Pure alone opens a fresh profile's Team Selection on a team other than the stored default.
#[test]
fn only_pure_has_a_fresh_profile_team() {
    for title in ALL {
        assert_eq!(
            title.race.fresh_team.map(|fresh| fresh.team),
            (title.name == oag_pure::TITLE.name).then_some("Feisar"),
            "{}",
            title.name
        );
    }
}

/// 2048 reships HD's roster and names HD by its own name, which a title package
/// cannot read from `oag-hd`. Omega carries 2048's five teams the other way
/// round, as its own re-textured 2048-era craft.
#[test]
fn only_2048_and_omega_reship_a_roster() {
    for title in ALL {
        let expected = if title.name == oag_2048::TITLE.name {
            Some(oag_hd::TITLE.name)
        } else if title.name == oag_omega::TITLE.name {
            Some(oag_2048::TITLE.name)
        } else {
            None
        };
        assert_eq!(
            title.race.guest_roster.map(|guest| guest.reships),
            expected,
            "{}",
            title.name
        );
    }
}

/// Only Pure resolves anything per pressing.
#[test]
fn only_pure_carries_pressings() {
    for title in ALL {
        assert_eq!(
            title.pressings.is_some(),
            title.name == oag_pure::TITLE.name
        );
    }
}

/// Only the Fury disc's HD reads its screen file from `DATA06`; the PSN
/// download has no such archive and reads the copy its mounts serve.
#[test]
fn only_the_hd_disc_names_a_screen_archive() {
    for title in ALL {
        assert_eq!(
            title.campaign.screen_archive,
            (title.name == "Wipeout HD").then_some(oag_hd::campaign::SELECTION_SCREEN_ARCHIVE),
            "{}",
            title.name
        );
    }
    assert_eq!(oag_hd::psn::PSN.campaign.screen_archive, None);
}

/// A campaign read as a list rather than a grid is Wipeout Pure's alone, and
/// the dialect and the entry agree.
#[test]
fn only_pure_reads_its_campaign_as_a_list() {
    for title in ALL {
        let list = title.campaign.dialect == CampaignDialect::Pure;
        assert_eq!(title.campaign.list_entry.is_some(), list, "{}", title.name);
    }
    assert_eq!(
        oag_pure::TITLE.campaign.list_entry,
        Some(oag_pure::campaign::DEFINITION_ENTRY)
    );
}

/// The SINGLE PLAYER chain, the fresh profile's two classes and the main menu's
/// campaign wording are Wipeout Pure's alone: each is data a title names, never a
/// comparison against its name.
#[test]
fn only_pure_names_a_single_player_chain_a_class_gate_and_a_campaign_row() {
    for title in ALL {
        let pure = title.campaign.dialect == CampaignDialect::Pure;
        assert_eq!(title.campaign.flow.is_some(), pure, "{}", title.name);
        assert_eq!(
            title.campaign.classes_at_start.is_some(),
            pure,
            "{}",
            title.name
        );
        assert_eq!(title.campaign.main_row.is_some(), pure, "{}", title.name);
    }
    assert_eq!(
        oag_pure::TITLE.campaign.classes_at_start,
        Some(oag_title::ClassGate {
            at_start: &["Vector", "Venom"],
            opened_by: "Championship",
        })
    );
}

/// Pure's sun lens flare (`docs/rendering/lens-flare.md`) is the one title's: a PSP disc of Pure
/// draws it where a circuit authors a `lensflare` node, and no other title or platform does. Omega's
/// archives carry `lensflare_*` nodes too, so the node alone must not switch the law on; HD, 2048 and
/// Omega ship a rays texture and a flag whose law is unread.
#[test]
fn only_pure_on_a_psp_draws_the_sun_lens_flare() {
    use oag_title::Platform;
    for title in ALL {
        for platform in [
            Platform::Psp,
            Platform::Ps2,
            Platform::Ps3,
            Platform::Vita,
            Platform::Ps4,
        ] {
            let drawn = title.looks.lens_flare.applies(platform);
            let pure_psp = title.name == "Wipeout Pure" && platform == Platform::Psp;
            assert_eq!(drawn, pure_psp, "{} on {platform:?}", title.name);
        }
    }
}

/// The 2048-lineage sun flare (`docs/ghidra/functions/ps4-omega-eu/lens-flare.md`) is 2048's
/// and Omega's alone: 2048 finds the sun with a smoothed visibility query and draws the H ray or
/// fan, Omega with a `SunMask`-weighted depth cone and its authored scale keys. Pulse, Pure and HD
/// have none, so Pure's own law never meets it.
#[test]
fn only_2048_and_omega_draw_the_2048_lineage_sun_flare() {
    use oag_title::sun_flare::Occlusion;
    for title in ALL {
        match title.sun_flare {
            Some(flare) if title.name == oag_2048::TITLE.name => {
                assert!(matches!(flare.occlusion, Occlusion::Query { .. }));
                assert!(flare.reads_h_ray && !flare.authored_scale);
            }
            Some(flare) if title.name == oag_omega::TITLE.name => {
                assert!(matches!(
                    flare.occlusion,
                    Occlusion::Cone { stale, .. } if stale == 0.0
                ));
                assert!(!flare.reads_h_ray && flare.authored_scale);
            }
            Some(_) => panic!("{} draws the 2048-lineage sun flare", title.name),
            None => assert!(
                title.name != oag_2048::TITLE.name && title.name != oag_omega::TITLE.name,
                "{} lost its sun flare",
                title.name
            ),
        }
    }
}

/// Pure alone steps its front end's text pens up to whole pixels (PPSSPP, `docs/ui/menus-original.md`,
/// "Pure's text pens step up to whole pixels"): the other titles draw the pen in fractions.
#[test]
fn only_pure_snaps_its_front_end_pens() {
    for title in ALL {
        assert_eq!(
            title
                .front_end
                .and_then(|front_end| front_end.menu)
                .is_some_and(|skin| skin.snapped_pens),
            title.name == oag_pure::TITLE.name,
            "{}",
            title.name
        );
    }
}

/// Pulse alone starts a front-end text's first ink at its x and steps every pen by bearing (PPSSPP,
/// `docs/ui/menus-original.md`, "A text's pen starts at its first glyph's ink"; its PS2 skin inherits
/// the law from the PSP): every other title's front end lays the pen out on the advance.
#[test]
fn only_pulse_lays_its_front_end_pens_out_by_bearing() {
    for title in ALL {
        let skins = [
            title.front_end.and_then(|front_end| front_end.menu),
            title.front_end.and_then(|front_end| front_end.menu_ps2),
        ];
        for skin in skins.into_iter().flatten() {
            assert_eq!(
                skin.bearing_pens,
                title.name == oag_pulse::TITLE.name,
                "{}",
                title.name
            );
        }
    }
}

/// Only Pulse's PS2 pressing sets its text on the console's raster and in one pass, in the race
/// and in the menus (`docs/ghidra/functions/ps2-pulse-eu/hud-text.md`).
#[test]
fn only_pulse_ps2_sets_its_text_on_the_raster_in_one_pass() {
    for title in ALL {
        let pulse = title.name == oag_pulse::TITLE.name;
        assert!(title.hud_art.raster_text.is_none(), "{}", title.name);
        assert_eq!(title.hud_ps2.is_some(), pulse, "{}", title.name);
        if let Some(hud) = title.hud_ps2 {
            let raster = |art: &oag_title::HudArt| art.raster_text.map(|text| text.value.raster);
            assert_eq!(raster(hud.art), Some([640, 448]));
            assert_eq!(raster(hud.art_50hz), Some([512, 512]));
        }
        let Some(front_end) = title.front_end else {
            continue;
        };
        assert!(front_end.menu.is_none_or(|skin| !skin.one_pass_text));
        assert_eq!(
            front_end.menu_ps2.is_some_and(|skin| skin.one_pass_text),
            pulse
        );
    }
}

/// Only a console build drops the list (`oag_title::recorded_pipelines`).
#[test]
fn every_title_carries_its_recorded_pipelines_off_the_consoles() {
    for title in ALL {
        let list = title.race_pipelines.unwrap_or_default();
        assert!(list.lines().count() > 1, "{}: no pipelines", title.name);
    }
}
