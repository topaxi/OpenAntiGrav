//! What this table is asserted to be, without a disc.
//!
//! The archive-backed half is `crates/omega/tests/omega_title_ground_truth.rs`,
//! which re-reads `skin.xml` and the grid count off `data09.psarc` rather than
//! trusting the constants in `frontend.rs`.

use super::*;

/// Omega ships no archive name HD's or 2048's own candidates would match, so
/// there is nothing for a foreign-serial deny-list to rule out - a directory
/// source never reaches the serial check either way (see
/// [`crate::TITLE::foreign_serials`]'s own doc comment).
#[test]
fn foreign_serials_is_empty_on_the_same_terms_2048s_is() {
    assert!(TITLE.foreign_serials.is_empty());
}

/// All nine are named - the same "extra is a set, a missing row is nothing
/// mounted" check `oag_hd`'s own test runs. `data00` alone is named in two
/// roles, as the fallback bulk archive and as an extra; the asset layer mounts
/// it once (`the_base_package_alone_opens_and_says_what_it_lacks`).
#[test]
fn all_nine_archives_are_mounted_and_only_data00_is_named_twice() {
    let mut named = TITLE.archive_names();
    assert_eq!(named.len(), 10, "{named:?}");
    named.sort();
    named.dedup();
    assert_eq!(named.len(), 9, "{named:?}");
    assert_eq!(
        TITLE
            .archive_names()
            .iter()
            .filter(|n| n.ends_with("data00.psarc"))
            .count(),
        2
    );
    for name in &named {
        assert!(
            name.starts_with("uroot/data") && name.ends_with(".psarc"),
            "{name}"
        );
    }
}

/// `data09` - the newest layer of the front end - is the *bulk*
/// candidate, so it is searched before every other archive this title
/// mounts. This is the whole of what makes the patch-ahead-of-base design
/// work; a future edit that moved it into `extra` would compile fine and
/// silently stop winning collisions, which is exactly the failure this
/// assertion exists to catch.
#[test]
fn data09_is_the_bulk_candidate_not_an_extra_one() {
    // `data00` is the fallback for a source with no patch, never ahead.
    assert_eq!(
        TITLE.archives.data,
        [
            (archives::DATA09, Platform::Ps4),
            (archives::DATA00, Platform::Ps4)
        ]
    );
    assert!(
        !TITLE
            .archives
            .extra
            .iter()
            .any(|(name, _)| *name == archives::DATA09)
    );
}

/// The circuit-model table names Omega's own folders, finds a circuit by the
/// last component of its location and says nothing for one it has no row for:
/// HD's `03_Track` is not a folder on this disc.
#[test]
fn circuit_models_are_looked_up_by_omega_folder() {
    let front_end = frontend::FRONT_END;
    assert!(front_end.draws_circuit_models());
    assert_eq!(
        front_end
            .circuit_model(r"Data\Environments\03_Moa_Therma")
            .as_deref(),
        Some(r"Data\Environments\03_Moa_Therma\FE\track03.vex")
    );
    assert_eq!(
        front_end
            .circuit_model(r"Data\Environments2048\altima")
            .as_deref(),
        Some(r"Data\Environments2048\altima\FE\Track01.vex")
    );
    assert_eq!(front_end.circuit_model(r"Data\Environments\03_Track"), None);
    let mut folders: Vec<_> = front_end
        .circuit_models
        .iter()
        .map(|row| row.environment)
        .collect();
    folders.sort_unstable();
    folders.dedup();
    assert_eq!(
        folders.len(),
        front_end.circuit_models.len(),
        "one row each"
    );
}

/// Omega draws the two-player HUD its own disc ships, the way HD does: dropping the
/// row would put its two views back on the whole-screen layout scaled to fit.
#[test]
fn the_two_player_hud_is_the_one_the_disc_authors() {
    let split = TITLE.hud.split.expect("the split row");
    assert_eq!(split.view_height, 540);
    for root in split.arcade.iter().chain(&split.elimination) {
        assert!(
            root.starts_with("Data/xml/splitscreen_hud/splitscreen_"),
            "{root}"
        );
    }
    assert_eq!(split.arcade.len() + split.elimination.len(), 4);
}

/// Omega's HUD always-on list is HD's, one definition: Omega's Eliminator authors `LapPanel2` too
/// (`omega_hud_ground_truth`), so a list of its own would drift again the way a copy did.
#[test]
fn omega_draws_hds_always_on_widgets() {
    assert_eq!(TITLE.hud_art.always_on, oag_hd::TITLE.hud_art.always_on);
    assert!(TITLE.hud_art.always_on.contains(&"LapPanel2"));
}

/// Omega and 2048 run HD's measured sight update by lineage (`oag_hd::hud::LIVE_SIGHT`): without
/// it their reticle chased an on-screen target at a quarter of HD's rate and the LeachBeam fell
/// back to the Missile's law.
#[test]
fn omega_and_2048_reticles_run_hds_live_sight() {
    for art in [TITLE.hud_art, oag_2048::TITLE.hud_art] {
        assert_eq!(
            art.sights.chase_gain(),
            oag_hd::TITLE.hud_art.sights.chase_gain()
        );
        assert!(art.sights.runs_leach_law());
        assert!(matches!(
            art.sights,
            oag_title::hud::Sights::Concentric { live: Some(live), .. }
                if *live == oag_hd::hud::LIVE_SIGHT
        ));
    }
}

/// Omega carries HD's grid hover, so its craft is held low on the grid and released after GO.
/// Dropping the `launch_hover` wiring from `race.rs` leaves a craft that floats at its race height.
#[test]
fn omega_carries_the_grid_hover_hd_does() {
    let hover = TITLE.race.launch_hover.expect("Omega's grid hover");
    assert_eq!(hover.grid_cap.value, 3.03825);
    assert_eq!(hover.release_rate.value, 1.0);
    assert_eq!(hover.release_rate.origin, oag_title::Origin::Measured);
    assert_eq!(
        hover.grid_cap.value,
        oag_hd::TITLE
            .race
            .launch_hover
            .expect("HD's")
            .grid_cap
            .value
    );
}

#[test]
fn omega_culls_by_the_material_state_bit_as_hd_does() {
    assert!(TITLE.looks.material_render_state.applies_everywhere());
    assert_eq!(
        TITLE.looks.material_render_state.origin,
        oag_title::Origin::InheritedFrom("Wipeout HD")
    );
}

/// Omega names a loading screen: five features and six marks as `.gnf`, one styling, a still per
/// mode and no clip. `loading: None` again fails here.
#[test]
fn omega_names_a_loading_screen_of_gnf_files() {
    let loading = TITLE.loading.expect("Omega names a loading screen");
    assert_eq!(loading.features.len(), 1);
    let style = &loading.features[0];
    assert_eq!(style.features.len(), 5);
    assert!(style.mode_icons.is_empty(), "no .bik ships on Omega");
    assert!(style.features.iter().all(|f| f.image.ends_with(".gnf")));
    assert_eq!(loading.chrome.len(), 6);
    assert!(loading.chrome.iter().all(|(_, e)| e.ends_with(".gnf")));
    assert!(style.mode_stills.entry(Some(3)).is_some(), "single race");
    assert_ne!(
        style.mode_stills.entry(Some(5)),
        style.mode_stills.entry(Some(8))
    );
    assert!(style.mode_stills.entry(Some(0xd)).is_none());
    assert_eq!(
        style.mode_stills.entries().count(),
        6,
        "five modes and single race"
    );
    assert!(loading.layout.is_some());
}

/// A 2048-era circuit (either slash, any case) is in the lineage that carries 2048's HUD set and
/// laps; an HD-era circuit and the Zone circuits are in none.
#[test]
fn only_the_2048_era_circuits_are_in_the_2048_lineage() {
    let race = TITLE.race;
    let found = race
        .circuit_lineage("Data/Environments2048/Altima/track.vex")
        .expect("a 2048-era circuit");
    assert_eq!(found.layouts.arcade, r"Data\XML\2048_hud\Arcade_HUD.xml");
    assert_eq!(found.laps_by_class, Some([3, 4, 4, 5, 6]));
    assert_eq!(found.grid, Some(oag_title::Platform::Vita));
    for hd in [
        r"Data\environments\tech_de_ra\track.vex",
        r"Data\environments\zone_1\track.vex",
    ] {
        assert!(race.circuit_lineage(hd).is_none(), "{hd}");
        assert!(TITLE.free_lap_turbo(hd, None), "{hd}");
    }
    assert!(!TITLE.free_lap_turbo(r"Data\Environments2048\Altima\track.vex", None));
}

/// A 2048 circuit reads the `_2048` pair, and an HD one the unsuffixed.
#[test]
fn each_circuit_family_reads_its_own_weapon_tables() {
    let tables = |circuit| TITLE.weapon_tables(circuit, None);
    for hd in [
        r"Data\environments\modesto_heights\track.vex",
        r"Data\Environments\01_Vineta_K\track.vex",
    ] {
        let own = tables(hd);
        assert_eq!(own.race, r"Data\XML\WeaponStats_Race.xml", "{hd}");
        assert_eq!(
            own.elimination,
            Some(r"Data\XML\WeaponStats_Elimination.xml"),
            "{hd}"
        );
    }
    let altima = tables(r"Data\Environments2048\Altima\track.vex");
    assert_eq!(altima.race, r"Data\XML\WeaponStats_Race_2048.xml");
    assert_eq!(
        altima.elimination,
        Some(r"Data\XML\WeaponStats_Elimination_2048.xml")
    );
}

/// Omega's weapon AI holds the use button itself after a fire
/// (`docs/ghidra/functions/ps4-omega-eu/opponent-cannon.md`).
#[test]
fn an_omega_opponents_cannon_trigger_is_the_decisions() {
    assert!(TITLE.weapons.opponent_fire.value.cannon_held_by_decision);
    assert!(TITLE.weapons.cannon_release_zeroes_clock.value);
}

/// Two ship classes, two damage-off recoveries: the HD ship's 4 a second and the 2048 ship's 10.
#[test]
fn each_circuit_family_recovers_as_its_own_ship_does() {
    let recovery = |circuit| {
        let recovery = TITLE.race.damage_off_recovery(circuit).expect("craft laws");
        (recovery.per_second, recovery.floor)
    };
    for hd in [
        r"Data\environments\modesto_heights\track.vex",
        r"Data\Environments\01_Vineta_K\track.vex",
    ] {
        assert_eq!(recovery(hd), (4.0, 20.0), "{hd}");
    }
    assert_eq!(
        recovery(r"Data\Environments2048\Altima\track.vex"),
        (10.0, 20.0)
    );
}

/// Omega's craft is posed by its screen update's rest values and framed by no fit: its fit's
/// result is written to fields nothing reads, so a step has no settle either. Dropping the pose
/// draws the widget's authored rotation and position.
#[test]
fn omega_poses_its_craft_by_rest_values_with_no_fit_and_no_settle() {
    let front_end = TITLE.front_end.expect("Omega's front end");
    let pose = front_end.ship_preview_pose.expect("the update's rest pose");
    assert_eq!(pose.position, [0.4, 0.1, -2.05]);
    assert_eq!(pose.scale, 0.1);
    assert_eq!(pose.fov_degrees, 100.0);
    assert!(front_end.ship_preview_fit.is_none());
}

/// Omega ships `SP.xml`'s event campaign under its own circuit directory; with the row gone
/// `load_event` refuses the title and no event launch carries `xp_awards`.
#[test]
fn the_sp_event_campaign_resolves_circuits_under_environments_2048() {
    assert_eq!(
        TITLE.campaign.event_track_dir,
        Some(r"Data\Environments2048")
    );
}

/// The destroyed-craft sequence is HD's `Ship_SetState` twin (`ship-destroy.md`, the 2048 and
/// Omega columns): `shipwreck.vex` at the blast, `WO_SHIP_EXPLOSION` and the death plume, and
/// none of Pulse's two per-locator wreck effects.
#[test]
fn omega_destroyed_craft_runs_hds_sequence() {
    use oag_title::Trigger;
    use oag_title::destroyed::DestroyedCraft;
    assert_eq!(TITLE.destroyed.value, DestroyedCraft::HD_BLOWUP);
    assert!(TITLE.looks.hull_wreck.applies_everywhere());
    assert!(TITLE.effect_on(Trigger::WreckExplosion).is_some());
    assert!(TITLE.effect_on(Trigger::WreckPlume).is_some());
    assert!(TITLE.effect_on(Trigger::WreckNode).is_none());
    assert!(TITLE.effect_on(Trigger::WreckSparks).is_none());
}

/// Omega's `Team Selection` update carries HD's craft control with the same constants and a push
/// scale of 3.5; dropping the row leaves the craft fixed.
#[test]
fn omega_lets_the_player_turn_zoom_and_pan_its_craft() {
    let law = TITLE
        .front_end
        .and_then(|front_end| front_end.ship_control)
        .expect("the update's control law");
    assert_eq!((law.idle_frames, law.push_scale), (181, 3.5));
    assert_eq!(law.fov_per_zoom, -60.0);
    assert!(law.pan_scale[0] < 1.0, "Omega's pan stays inside its frame");
}

/// Omega's craft take the shade of the circuit's pieces in their light column and of the craft
/// itself, 755 units toward the sun (`docs/ghidra/functions/ps4-omega-eu/track-shadow.md`,
/// "The circuit's pieces cast onto craft").
#[test]
fn hull_shade_is_the_circuit_and_the_craft_at_755() {
    assert_eq!(
        TITLE.hull_shade,
        oag_title::shadow::HullShade::CircuitAndSelf { reach: 755.0 }
    );
}

/// Omega's race box opens Sol in A and A+ alone, in every mode of 2048's but Zone; its other
/// circuits, HD's Sol 2 among them, open in every class.
#[test]
fn sol_is_raced_in_a_and_a_plus_alone() {
    let hint = |circuit: &str, mode, class| {
        let rule = TITLE.race.class_refusal(circuit, mode, class);
        rule.map(|rule| rule.hint)
    };
    const SOL: &str = r"data\environments2048\sol";
    for mode in [
        "single_race",
        "tournament",
        "time_trial",
        "speed_lap",
        "eliminator",
    ] {
        for class in ["VENOM", "Flash", "RAPIER"] {
            assert_eq!(hint(SOL, mode, class), Some("SolHint"), "{mode} {class}");
        }
        for class in ["PHANTOM", "SUPERPHANTOM"] {
            assert_eq!(hint(SOL, mode, class), None, "{mode} {class}");
        }
    }
    assert_eq!(hint(SOL, "zone", "VENOM"), None);
    // A race's own file, either slash.
    let file = "Data/Environments2048/Sol/track.vex";
    assert_eq!(hint(file, "single_race", "VENOM"), Some("SolHint"));
    for open in [
        r"Data\Environments\12_Sol_2",
        r"data\environments2048\tower",
        r"data\environments2048\solar",
    ] {
        assert_eq!(hint(open, "single_race", "VENOM"), None, "{open}");
    }
}

/// 2048's circuits give every craft 2048's eight seconds, HD's their four
/// (`docs/gameplay/leaving-the-track.md`, "The circuit decides").
#[test]
fn the_circuit_decides_when_a_craft_is_put_back() {
    use oag_title::recovery::ResetClocks;
    let on = |circuit| TITLE.reset_clocks.on(circuit);
    assert_eq!(
        on("data/environments2048/altima/track.vex"),
        ResetClocks::OWN_2048
    );
    for hd in [r"Data\Environments\12_Sol_2\track.vex", "foreign:x"] {
        assert_eq!(on(hd), ResetClocks::HD_EVENTS, "{hd}");
    }
}
