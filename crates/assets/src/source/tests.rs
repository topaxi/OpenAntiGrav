//! What archive discovery and entry lookup in [`super`] are asserted to do.
//!
//! Split out of `source.rs` under the 200-line cap on inline `#[cfg(test)]`
//! modules; see `scripts/check-file-size.py`.

use super::*;
use oag_title::{ArchiveCandidates, ForeignSerial};

/// A stand-in for what a title crate supplies.
///
/// These are Pulse's real archive names, because the matching rules being
/// tested here - a serial-named parent directory, a case-insensitive tail,
/// a component boundary - were all derived from real pressings and a
/// synthetic name would test the rules against nothing. They are a
/// *fixture* rather than this crate's knowledge: `oag-assets` itself names
/// no archive, and swapping this table for Pure's would leave every
/// assertion below meaningful.
const TITLE: &Title = &Title {
    name: "Wipeout Pulse",
    released: &[],
    archives: ArchiveCandidates {
        patch: &[],
        data: &[
            ("PSP_GAME/USRDIR/Data.wad", Platform::Psp),
            ("WADS2.WAD", Platform::Ps2),
        ],
        fe: &[
            ("PSP_GAME/USRDIR/FE.wad", Platform::Psp),
            ("WADSP.WAD", Platform::Ps2),
        ],
        // The rules under test here are about *finding* archives, and a
        // candidate that is always present adds nothing to them. The set-shaped
        // role has its own test below.
        extra: &[],
        add_ons: &[],
        base_only: None,
    },
    other_serials: &[],
    online_by_default: true,
    network_tournament: false,
    mounts_pure_dlc: false,
    pressing_circuits: &[],
    race_pipelines: None,
    foreign_serials: &[ForeignSerial {
        serial: "UCUS-98612",
        title: "Wipeout Pure",
    }],
    // `None` rather than a filled-in fixture, and it costs these tests nothing:
    // `oag-assets` resolves archives and has no business in a menu layout or a
    // boot sequence, so neither half was ever read here. What it buys is that
    // the archive rules below are now exercised against a title shaped like the
    // one that has no front end, which is the case that motivated the field.
    front_end: None,
    exhaust: &oag_title::exhaust::Exhaust::Unread,
    // `Unread` on the same terms as the ribbon beside it: this crate resolves
    // archives and never draws an exhaust.
    wingtip: None,
    video_screens: None,
    weapon_pad_glow: &oag_title::weapon_pad::WeaponPadGlow::Authored,
    weapon_pad_sets: None,
    pickup_roster: None,
    sun_flare: None,
    weapon_lights: None,
    flare: &oag_title::flare::Flare::Unread,
    // Present for the same reason and equally unread: resolving archives has
    // nothing to do with which circuit a race opens on.
    race: &oag_title::RaceDefaults {
        track: r"Data\Environments\00_Nowhere\track.vex",
        team: "Nobody",
        // Named after nothing on any disc, for the reason `sounds` below is.
        ship_dir: r"Data\Nowhere",
        ship_hull: "Ship",
        handling_dir: r"Data\Nowhere",
        effect_dir: r"Data\Nowhere",
        effect_dir_by_circuit: &[],
        hull_by_track_type: &[],
        circuit_kinds: &["Race"],
        circuit_lineages: &[],
        class_rules: &[],
        class_names: &[],
        zone: oag_title::ZoneCircuit::Prefixed("zone_"),
        zone_craft: oag_title::ZoneCraft::ModelsInTeam {
            hull: "Zone",
            boost: "Zoneboost",
        },
        zone_team_step: oag_title::ZoneTeamStep::Offered,
        // Unread here too: resolving archives has nothing to do with which
        // boost model a race would load.
        boost: None,
        // Unread here too, and named after nothing on any disc so that a test
        // which started reading it would fail loudly rather than resolve.
        sounds: &oag_title::SoundBanks {
            group_mix: None,
            cue_level_law: oag_title::pre_race::Sourced::chosen(
                oag_title::group_volume::GroupVolumeLaw::Squared,
            ),
            hud: r"Data\Sound\nowhere.bnk",
            ship: r"Data\Sound\nowhere.bnk",
            ship_zone: r"Data\Sound\nowhere.bnk",
            weapons: r"Data\Sound\nowhere.bnk",
            speech: r"Data\Sound\nowhere.bnk",
            frontend: None,
            track: oag_title::TrackBanks {
                shared: &[r"Data\Sound\nowhere.bnk"],
                circuit: oag_title::CircuitBanks::BesideTrack,
                origin: oag_title::Origin::Chosen,
            },
            crossfade: None,
            wwise: None,
            vr: None,
            air_brake: false,
            autopilot_list_tick: None,
            pause_holds_loops: false,
            pad_refused: None,
            weapon_copies: None,
            streamed_speech: None,
            hashed_cues: None,
            hashed_contact_cues: None,
            leach_attach: oag_title::LeachAttachEmitter::BeamMidpoint,
            emitter_ranges: None,
        },
        // Unread here too: nothing in this crate reads the Zone ladder.
        zone_announcer: None,
        eliminator_skin: None,
        opponent_paint: None,
        player_skins: None,
        countdown_voice: None,
        look_back_hides_hud: oag_title::pre_race::Sourced::chosen(true),
        look_back_rig: oag_title::look_back::LookBackRig::PSP,
        hud_waits_for_go: oag_title::pre_race::Sourced::chosen(&[]),
        launch_hover: None,
        hover_rig: None,
        zone_hover_rig: None,
        later_collider_wins_tie: oag_title::pre_race::Sourced::chosen(false),
        exact_record_scale: false,
        grid_drop: None,
        free_lap_turbo: oag_title::pre_race::Sourced::chosen(false),
        zone_handling: None,
        craft_laws: None,
        hull_shake: None,
        autopilot_engine: oag_title::autopilot_engine::MEASURED,
        opponent_autopilot: oag_title::opponent_autopilot::ABSORBED,
        original_opponent: false,
        original_driver: None,
        ambient_skill_from_circuit: oag_title::Rule::UNREAD,
        zone_class_announcer: None,
        // Unread on the same terms: resolving archives has nothing to do with
        // the colour grade a Zone race climbs.
        zone_palette: None,
        zone_stages: None,
        zone_transition: None,
        zone_frame: None,
        zoom_ring: None,
        borrows_zoom_ring: false,
        game_options: oag_title::race::GameOptions::NONE,
        zone_stage_textures: None,
        zone_fallback: None,
        zone_sky: None,
        detonator: None,
        pad_donor: None,
        zone_battle: None,
        // Unread here too: nothing in this crate resolves a team's variant.
        team_variants: None,
        guest_roster: None,
        hull_variants: None,
        // A fixture: this test needs a `Title` to exist, not a real ladder.
        fresh_team: None,
        fresh_variant: None,
        speed_classes: None,
    },
    // Unread here for the same reason as the circuit above: an in-race HUD is
    // read *through* archives, and which layout a mode wants is nothing this
    // crate decides.
    hud: &oag_title::HudLayouts {
        arcade: r"Data\XML\Nothing_HUD.xml",
        time_trial: r"Data\XML\Nothing_HUD.xml",
        speed_lap: r"Data\XML\Nothing_HUD.xml",
        zone: r"Data\XML\Nothing_HUD.xml",
        elimination: r"Data\XML\Nothing_HUD.xml",
        detonator: r"Data\XML\Nothing_HUD.xml",
        zone_battle: r"Data\XML\Nothing_HUD.xml",
        split: None,
        split_layout: None,
        player_tags: None,
        skins: &[],
    },
    // And unread on the same terms: which widgets a HUD keeps up, and out of
    // which texture, is decided long after an archive has been found.
    weapons: &oag_title::weapons::Weapons {
        race: r"Data\XML\WeaponStats_Race.xml",
        elimination: None,
        gift_cannon_table: None,
        detonator: None,
        ai: None,
        leach_drain: oag_title::weapons::LeachDrain::PerTick,
        blast_push: oag_title::pre_race::Sourced::chosen(oag_title::weapons::BlastPush::Posted),
        bomb_reach: oag_title::pre_race::Sourced::chosen(oag_title::weapons::BombReach::Everyone),
        leach_beams: oag_title::pre_race::Sourced::chosen(8),
        weapon_shields: oag_title::pre_race::Sourced::chosen(
            oag_title::weapons::WeaponShields::NONE,
        ),
        quake_hit: oag_title::weapons::QuakeHit::WaveHeight {
            origin: oag_title::Origin::Chosen,
        },
        cannon_absorb_by_magazine: oag_title::pre_race::Sourced::chosen(false),
        autopilot_absorb_cancels: oag_title::pre_race::Sourced::chosen(true),
        autopilot_pad_grants: oag_title::pre_race::Sourced::chosen(false),
        pads_stamp_in_eliminator: oag_title::pre_race::Sourced::chosen(true),
        launch_normal_is_track_up: oag_title::pre_race::Sourced::chosen(false),
        floor_arms_steer_to_ride_point: oag_title::pre_race::Sourced::chosen(false),
        floor_arms_ride_launch_normal: oag_title::pre_race::Sourced::chosen(false),
        plasma_release_at_display_scale: oag_title::pre_race::Sourced::chosen(true),
        rocket_launch_at_display_scale: oag_title::pre_race::Sourced::chosen(true),
        own_craft_box_hides_track: oag_title::pre_race::Sourced::chosen(
            oag_title::weapons::OwnCraftBox::PlasmaWindow,
        ),
        surface_probe_lengths: oag_title::pre_race::Sourced::chosen(
            oag_title::weapons::ProbeLengths::PULSE,
        ),
        rocket_open_air: oag_title::pre_race::Sourced::chosen(
            oag_title::weapons::RocketOpenAir::Falls,
        ),
        plasma_fall: oag_title::pre_race::Sourced::chosen(
            oag_title::weapons::PlasmaFall::AlongCarriedNormal,
        ),
        missile_endings: oag_title::pre_race::Sourced::chosen(
            oag_title::weapons::MissileEndings::PULSE,
        ),
        opponent_fire: oag_title::pre_race::Sourced::chosen(
            oag_title::weapons::OpponentFire::PULSE,
        ),
        hit_shakes_from_table: oag_title::pre_race::Sourced::chosen(false),
        leach_hit_shakes: oag_title::pre_race::Sourced::chosen(true),
        cannon_release_zeroes_clock: oag_title::pre_race::Sourced::chosen(false),
    },
    // Unread on the same terms as `weapons` above: this fixture is about
    // archive discovery, not about any weapon's own model.
    weapon_models: &oag_title::weapons::WeaponModels::EMPTY,
    effects: &oag_title::Effects::NONE,
    looks: &oag_title::Looks::unread(oag_title::ShieldPalettes {
        ps2: oag_title::ShieldPalette::Pulse,
        elsewhere: oag_title::ShieldPalette::Pulse,
        origin: oag_title::Origin::Chosen,
    }),
    // A fixture: nothing here reads a campaign.
    main_menu: &oag_title::MainMenu {
        rows: &[],
        multiplayer: None,
        updated_rows: None,
        added_rows: &[],
        screen_tiles: &[],
        attached: oag_title::Attached::Inline,
        origin: oag_title::Origin::Chosen,
    },
    pause_menu: None,
    save_words: &oag_title::save_words::SaveWords::NONE,
    save_icon: &oag_title::save_icon::SaveIcon {
        art: oag_title::save_icon::SaveArt::Own,
        menu: oag_title::save_icon::Spot::CORNER,
        race: oag_title::save_icon::Spot::CORNER,
        pulse: oag_title::save_icon::Pulse::VITA,
        ps2: None,
    },
    campaign: &oag_title::Campaign {
        dialect: oag_title::CampaignDialect::Pulse,
        definition_entry: None,
        list_entry: None,
        flow: None,
        classes_at_start: None,
        main_row: None,
        silent_locked_grid: false,
        circuit_unlocks: false,
        loyalty_unlocks: false,
        model_unlocks: None,
        models_all_open: false,
        craft_unlocks: None,
        unlocks_origin: oag_title::Origin::Chosen,
        events_file_at_race_end: false,
        selection_strings: false,
        screen_archive: None,
        grid_archive: None,
        fury_card_gain: None,
        grid_card_pose: None,
        selection_card_scale: None,
        medal_tier_rows: None,
        counting_modes: &["Zone", "Elimination"],
        frontend_glow: None,
        origin: oag_title::Origin::Chosen,
        custom_campaigns: false,
        event_track_dir: None,
    },
    pressings: None,
    pre_race: None,
    adverts: None,
    teams: &[],
    loyalty: None,
    eliminator: oag_title::pre_race::Sourced::chosen(oag_title::eliminator::EliminatorRule::Kills),
    eliminator_flip: oag_title::pre_race::Sourced::chosen(None),
    eliminator_fury: None,
    score_pace: oag_title::pre_race::Sourced::chosen(
        oag_title::eliminator::ScorePaceTerms::WITH_REPULSER_AND_SHURIKEN,
    ),
    hud_ps2: None,
    hud_art: &oag_title::HudArt {
        span: oag_title::hud::span::SpanLimits::PLAIN,
        always_on: &[],
        raster: false,
        ink_aligned_text: false,
        half_unit_glyph_quads: false,
        ceiled_pens: false,
        lit_alpha: None,
        text_shadow: None,
        text_outline_alpha: None,
        whole_pixel_text: None,
        raster_text: None,
        sights: &oag_title::hud::Sights::Unread,
        pickup_backdrop_colour: None,
        pickup_colours: None,
        pickup_fade: None,
        pickup_icon_models: None,
        pickup_icon_backdrop_model: None,
        bar_models: None,
        time_ladder_captions: None,
        pickup_icon_uv: None,
        pad_refused_uv: None,
        state_widgets_2048: false,
        total_counts_up: false,
        ship_logos: &[],
        shield_drain_widget: None,
        zone_speed_classes: None,
        zone_score: oag_title::ZoneScore::Authored,
        zone_medal_badge: None,
        shield_percent: true,
        speed_full_kmh: 600,
        // Unread here too - this fixture is about archive discovery, not
        // about any language plugin's own font roles.
        hud_font_role: "HUD",
        hud_small_font_role: Some("HUDSmall"),
        total_time_timed_modes_only: false,
        total_time_hundredths: false,
        kill_column: false,
        message_slots: false,
        lap_hud: None,
        incoming_warnings: false,
        wrong_way: oag_title::hud::WrongWayArt::LINEAGE,
        runtime: None,
        lap_one_shift: None,
        trailing_one_shift: None,
        bar_tip: None,
        boost_smear: None,
        absorb_glow: None,
        sway: None,
        safe_area: None,
        dynamic_hud: None,
        resume_countdown: oag_title::hud::ResumeCountdown::Text,
        start_countdown: None,
        assist: None,
    },
    // Unread here for the fourth and fifth time, and the same reason both
    // times: an archive is found by name, and what is inside one is nothing
    // this crate looks at.
    // No prompt glyph of this title's has been read; the disc's own draw unchanged.
    prompts: &oag_title::prompts::Prompts::UNREAD,
    profile: oag_title::profile::Profile::NEITHER,
    photo: oag_title::photo::Strings::NONE,
    photo_shot: None,
    reset_enables: oag_title::recovery::ResetEnables::PULSE,
    reset_clocks: oag_title::recovery::CircuitClocks::everywhere(
        oag_title::pre_race::Sourced::measured(oag_title::recovery::ResetClocks::PULSE),
    ),
    destroyed: oag_title::pre_race::Sourced::measured(oag_title::destroyed::DestroyedCraft::PULSE),
    contact_cues: oag_title::contact_cue::ContactCues::Rearmed,
    floor_contact_sparks: false,
    effects_volume_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    speech_volume_law: oag_title::pre_race::Sourced::chosen(
        oag_title::group_volume::GroupVolumeLaw::Linear,
    ),
    speech_follows_effects: oag_title::pre_race::Sourced::chosen(false),
    master_trim_db: oag_title::pre_race::Sourced::chosen(0.0),
    rear_occlusion: None,
    plugin_definition: r"Data\Plugins\PI000\Definition.xml",
    track_plugin_definition: None,
    pack_string_table: None,
    // This crate opens archives; nothing here draws a loading screen.
    loading: None,
    music: None,
    launcher_card: None,
    cursor: "",
    original_shadows: oag_title::shadow::OriginalShadows::Unbuilt,
    hull_shade: oag_title::shadow::HullShade::RoadMaskTimesSelf,
    occlusion_clear: oag_title::shadow::OcclusionClear::BLACK,
    occlusion_box: oag_title::shadow::OcclusionBox::Square,
    weather: oag_title::weather::Weather::Unplayed,
    clouds: None,
    water: oag_title::water::Water::NONE,
    rumble: oag_title::rumble::Rumble::Absent,
    width_throttle: None,
    cross_play: None,
    demo: oag_title::demo::Demo::PULSE,
};

/// The bulk archive's PSP and PS2 names, as the fixture spells them.
const PSP_DATA: &str = TITLE.archives.data[0].0;
const PS2_DATA: &str = TITLE.archives.data[1].0;

use crate::testing;

/// Builds `Archives` over hand-authored files, so the search order can be
/// tested without a disc. `Layout::resolve` is bypassed on purpose: what is
/// under test is which archive answers, not how a source is recognised.
pub(super) fn mounted(
    dir: &std::path::Path,
    data: &[(&str, &[u8])],
    packs: Vec<crate::dlc::Pack>,
) -> Archives {
    let spec = testing::write_wad(dir, "Data.wad", data);
    let mut manifests = Vec::new();
    let mut mounted = Vec::new();
    for pack in packs {
        manifests.extend(pack.manifests);
        mounted.extend(
            pack.archives
                .into_iter()
                .map(|archive| Container::Wad(Box::new(archive))),
        );
    }
    Archives {
        layout: Layout {
            platform: Platform::Psp,
            data: spec.clone(),
            patch: Vec::new(),
            update: None,
            fe: None,
            extra: Vec::new(),
            serial: None,
        },
        data: Container::open(&spec).expect("the test archive"),
        patch: Vec::new(),
        fe: None,
        extra: Vec::new(),
        packs: mounted,
        manifests,
        add_ons: Vec::new(),
        read_memo: None,
        read_ahead: None,
        pinned: Vec::new(),
        overrides: None,
        mods: Vec::new(),
        fallback: None,
        layer_hits: Vec::new(),
        home: crate::program_picture::Home {
            source: spec,
            disc: None,
        },
    }
}

pub(super) fn pack(
    dir: &std::path::Path,
    name: &str,
    entries: &[(&str, &[u8])],
) -> crate::dlc::Pack {
    let sub = dir.join(name);
    std::fs::create_dir_all(&sub).expect("a test pack directory");
    let _ = testing::write_wad(&sub, "PACK.edat", entries);
    crate::dlc::open_dir(&sub).expect("a pack")
}

/// The rule from [`Archives::open_with_packs`]: a pack cannot shadow the
/// disc, whatever it carries.
#[test]
fn the_source_wins_a_collision_with_a_pack() {
    let dir = testing::temp_dir("mount-disc-wins");
    let mut archives = mounted(
        &dir,
        &[("shared.bin", b"from the disc")],
        vec![pack(&dir, "one", &[("shared.bin", b"from the pack")])],
    );

    assert_eq!(archives.read_name("shared.bin").unwrap(), b"from the disc");
}

#[test]
fn every_mounted_pack_has_one_dlc_label() {
    let dir = testing::temp_dir("mount-dlc-labels");
    let archives = mounted(
        &dir,
        &[("base.bin", b"disc")],
        vec![
            pack(&dir, "one", &[("a.bin", b"a")]),
            two_archive_pack(&dir, "two"),
        ],
    );

    let labels = archives.dlc_labels();
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert!(labels[0].ends_with("one"), "{labels:?}");
    assert!(labels[1].ends_with("two"), "{labels:?}");
}

fn two_archive_pack(dir: &std::path::Path, name: &str) -> crate::dlc::Pack {
    let sub = dir.join(name);
    std::fs::create_dir_all(&sub).expect("a test pack directory");
    let _ = testing::write_wad(&sub, "PACK.edat", &[("b.bin", b"b")]);
    let _ = testing::write_wad(&sub, "PACK_UI1.edat", &[("c.bin", b"c")]);
    let pack = crate::dlc::open_dir(&sub).expect("a pack");
    assert_eq!(pack.archives.len(), 2);
    pack
}

#[test]
fn a_disc_with_no_dlc_has_no_dlc_label() {
    let dir = testing::temp_dir("mount-no-dlc-labels");
    let archives = mounted(&dir, &[("base.bin", b"disc")], Vec::new());

    assert!(archives.dlc_labels().is_empty());
}

#[test]
fn a_pack_answers_for_a_name_the_source_does_not_have() {
    let dir = testing::temp_dir("mount-pack-only");
    let mut archives = mounted(
        &dir,
        &[("base.bin", b"disc")],
        vec![pack(&dir, "one", &[("extra.bin", b"pack")])],
    );

    assert_eq!(archives.read_name("extra.bin").unwrap(), b"pack");
    assert_eq!(
        archives.locate("extra.bin"),
        Some(archives.packs[0].label()),
        "and it reports which archive answered"
    );
}

/// The rule from [`ArchiveCandidates::patch`](oag_title::ArchiveCandidates::patch):
/// an update archive is searched before the bulk archive, in the order the
/// layout lists them, so a replaced entry reads as its newer copy while an
/// entry only the base holds is still the base's.
#[test]
fn a_patch_archive_shadows_the_source_and_the_first_listed_patch_wins() {
    let dir = testing::temp_dir("mount-patch-first");
    let mut archives = mounted(
        &dir,
        &[
            ("shared.bin", b"base"),
            ("both_patches.bin", b"base"),
            ("untouched.bin", b"base"),
        ],
        Vec::new(),
    );
    for (name, entries) in [
        (
            "newer",
            &[
                ("shared.bin", &b"newer"[..]),
                ("both_patches.bin", b"newer"),
            ][..],
        ),
        ("older", &[("both_patches.bin", &b"older"[..])][..]),
    ] {
        let sub = dir.join(name);
        std::fs::create_dir_all(&sub).expect("a patch directory");
        let spec = testing::write_wad(&sub, "Data.wad", entries);
        archives
            .patch
            .push(Container::open(&spec).expect("a patch archive"));
    }

    assert_eq!(archives.read_name("shared.bin").unwrap(), b"newer");
    assert_eq!(archives.read_name("both_patches.bin").unwrap(), b"newer");
    assert_eq!(archives.read_name("untouched.bin").unwrap(), b"base");
    assert_eq!(
        archives.locate("shared.bin"),
        Some(archives.patch[0].label()),
        "and it reports the patch as the archive that answered"
    );
    assert_eq!(
        archives.locations("both_patches.bin"),
        [
            archives.patch[0].label(),
            archives.patch[1].label(),
            archives.data.label()
        ],
        "locations lists the same order locate searches"
    );
}

/// First mounted wins. The shipped packs only ever overlap on
/// byte-identical entries, so this rule never has to choose between two
/// different pictures - see `docs/formats/dlc-pack.md`.
#[test]
fn the_first_mounted_pack_wins_between_packs() {
    let dir = testing::temp_dir("mount-first-wins");
    let mut archives = mounted(
        &dir,
        &[("base.bin", b"disc")],
        vec![
            pack(&dir, "first", &[("shared.bin", b"first")]),
            pack(&dir, "second", &[("shared.bin", b"second")]),
        ],
    );

    assert_eq!(archives.read_name("shared.bin").unwrap(), b"first");
}

/// Directory position is per archive. Flattening the mounted archives into
/// one sequence would hand a PS2 model the tail of the previous archive and
/// decode it as a texture set, so the neighbour must come from the archive
/// that held the entry.
#[test]
fn a_neighbour_comes_from_the_archive_that_held_the_entry() {
    let dir = testing::temp_dir("mount-neighbour");
    let mut archives = mounted(
        &dir,
        &[("base.bin", b"disc last entry")],
        vec![pack(
            &dir,
            "one",
            &[("before.bin", b"the neighbour"), ("model.bin", b"model")],
        )],
    );

    assert_eq!(
        archives.read_preceding("model.bin").unwrap(),
        b"the neighbour",
        "not the disc's last entry"
    );
}

/// An entry in nothing at all still fails against the bulk archive, so the
/// message names the file a reader would open first rather than whichever
/// pack happened to be mounted last.
#[test]
fn a_miss_is_reported_against_the_source() {
    let dir = testing::temp_dir("mount-miss");
    let mut archives = mounted(
        &dir,
        &[("base.bin", b"disc")],
        vec![pack(&dir, "one", &[("extra.bin", b"pack")])],
    );

    let error = archives.read_name("absent.bin").unwrap_err();
    let Error::NoSuchEntry { archive, .. } = error else {
        panic!("expected a missing entry, got {error:?}");
    };
    assert!(archive.ends_with("Data.wad"), "{archive}");
}

#[test]
fn a_disc_image_is_joined_with_a_colon() {
    assert_eq!(
        archive_spec("data/images/pulse-psp-usa.chd", PSP_DATA),
        "data/images/pulse-psp-usa.chd:PSP_GAME/USRDIR/Data.wad"
    );
}

#[test]
fn an_extracted_directory_is_joined_with_a_separator() {
    // The current directory always exists, so it stands in for an extract.
    let spec = archive_spec(".", PSP_DATA);
    assert_eq!(spec, "./PSP_GAME/USRDIR/Data.wad");
}

/// A directory shaped like an extract, under a name of its own so two tests
/// never collide.
fn extract(name: &str, files: &[&str]) -> oag_testdata::scratch::TempDir {
    let root = oag_testdata::scratch::dir(&format!("assets-layout-{name}"));
    std::fs::remove_dir_all(&root).ok();
    for file in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Never opened: resolving a layout is a question about paths, so
        // these do not have to be WADs to answer it.
        std::fs::write(&path, b"").unwrap();
    }
    root
}

#[test]
fn a_psp_extract_resolves_to_the_psp_archives() {
    let root = extract(
        "psp",
        &[
            "UMD_DATA.BIN",
            "PSP_GAME/USRDIR/Data.wad",
            "PSP_GAME/USRDIR/FE.wad",
            "PSP_GAME/USRDIR/BEData.wad",
        ],
    );
    let source = root.to_str().unwrap();

    let layout = Layout::resolve(source, TITLE).unwrap();
    assert_eq!(layout.platform, Platform::Psp);
    assert_eq!(layout.data, format!("{source}/PSP_GAME/USRDIR/Data.wad"));
    assert_eq!(
        layout.fe.as_deref(),
        Some(format!("{source}/PSP_GAME/USRDIR/FE.wad").as_str())
    );

    std::fs::remove_dir_all(&root).ok();
}

/// The set-shaped third role: every candidate present is resolved, and one
/// that is absent is skipped rather than reported.
///
/// A title with seven archives is what forced this - see
/// `ArchiveCandidates::extra`. Asserted against a fixture title rather than
/// Wipeout HD's own, because this crate names no archive.
#[test]
fn every_extra_archive_present_resolves_and_a_missing_one_is_skipped() {
    const SEVEN: &Title = &Title {
        archives: ArchiveCandidates {
            patch: &[],
            data: &[("USRDIR/DATA00.PSARC", Platform::Ps3)],
            fe: &[("USRDIR/DATA02.PSARC", Platform::Ps3)],
            extra: &[
                ("USRDIR/DATA01.PSARC", Platform::Ps3),
                ("USRDIR/DATA03.PSARC", Platform::Ps3),
                // Not in the extract below, and therefore not in the layout.
                ("USRDIR/DATA99.PSARC", Platform::Ps3),
            ],
            add_ons: &[],
            base_only: None,
        },
        ..*TITLE
    };

    let root = extract(
        "extra",
        &[
            "USRDIR/DATA00.PSARC",
            "USRDIR/DATA01.PSARC",
            "USRDIR/DATA02.PSARC",
            "USRDIR/DATA03.PSARC",
        ],
    );
    let source = root.to_str().unwrap();

    let layout = Layout::resolve(source, SEVEN).unwrap();
    assert_eq!(layout.data, format!("{source}/USRDIR/DATA00.PSARC"));
    assert_eq!(
        layout.fe.as_deref(),
        Some(format!("{source}/USRDIR/DATA02.PSARC").as_str())
    );
    assert_eq!(
        layout.extra,
        [
            format!("{source}/USRDIR/DATA01.PSARC"),
            format!("{source}/USRDIR/DATA03.PSARC"),
        ],
        "in candidate order, with the absent one left out entirely"
    );
    // And the report says how many, so a source that mounted fewer than
    // expected is visible without reading the field.
    assert!(
        layout.describe().ends_with("and 2 more"),
        "{}",
        layout.describe()
    );

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn wipeout_pure_s_serial_is_rejected_by_name() {
    let error = reject_foreign_title("pure-psp-usa.chd", "UCUS-98612", TITLE).unwrap_err();
    let message = error.to_string();
    assert!(message.contains("UCUS-98612"), "{message}");
    assert!(message.contains("Wipeout Pure"), "{message}");
    // **Points at the call that chooses, not at a milestone.** This asserted
    // "M8" until Pure actually opened: `oag_source::title::open_source` catches
    // this error and opens the disc as Pure, so the advice to wait for a
    // milestone became wrong while the error itself stayed right.
    assert!(message.contains("open_source"), "{message}");
}

#[test]
fn an_unrecognised_serial_is_not_rejected() {
    // The deny-list only rules a source *out*; an uncatalogued serial is
    // not assumed to be Pulse either, so it gets no verdict here and is
    // left to archive-name matching, same as before this check existed.
    assert!(reject_foreign_title("some.chd", "ULUS-99999", TITLE).is_ok());
}

#[test]
fn pulse_s_own_serials_are_not_rejected() {
    // Regression guard: this table must never grow a Pulse serial by
    // mistake, or a legitimately-owned disc would hard-reject.
    for serial in ["UCUS-98712", "SCES-54748"] {
        assert!(
            reject_foreign_title("pulse.chd", serial, TITLE).is_ok(),
            "{serial}"
        );
    }
}

#[test]
fn an_extracted_directory_is_never_checked_against_a_title() {
    // An extract carries no disc header, so it has no serial to reject -
    // ADR-0004's "load from your own already-unpacked originals" stays
    // permitted unconditionally, even for a title `OTHER_TITLES` names.
    let root = extract(
        "no-title-check",
        &[
            "UMD_DATA.BIN",
            "PSP_GAME/USRDIR/Data.wad",
            "PSP_GAME/USRDIR/FE.wad",
        ],
    );
    let source = root.to_str().unwrap();

    assert!(Layout::resolve(source, TITLE).is_ok());

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_ps2_extract_resolves_through_its_serial_directory() {
    // The directory is named after the disc's serial, so nothing may depend
    // on `54748` in particular: the archive is found by its own name.
    let root = extract(
        "ps2",
        &[
            "SYSTEM.CNF",
            "12345/WADS2.WAD",
            "12345/WADSP.WAD",
            "12345/PS2MUSIC.WAD",
        ],
    );
    let source = root.to_str().unwrap();

    let layout = Layout::resolve(source, TITLE).unwrap();
    assert_eq!(layout.platform, Platform::Ps2);
    assert_eq!(layout.data, format!("{source}/12345/WADS2.WAD"));
    assert_eq!(
        layout.fe.as_deref(),
        Some(format!("{source}/12345/WADSP.WAD").as_str())
    );

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn an_archive_alone_identifies_a_partial_extract() {
    // `oag-unpack` can be pointed at one directory, so the file that names
    // the console is often absent. The archive that matched is then the only
    // thing that knows which one it is.
    let root = extract("partial", &["WADS2.WAD"]);
    let source = root.to_str().unwrap();

    let layout = Layout::resolve(source, TITLE).unwrap();
    assert_eq!(layout.platform, Platform::Ps2);
    assert_eq!(layout.data, format!("{source}/WADS2.WAD"));
    assert_eq!(layout.fe, None);

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_source_with_no_archive_says_what_it_looked_for() {
    let root = extract("empty", &["SYSTEM.CNF", "IOP/LIBSD.IRX"]);
    let source = root.to_str().unwrap();

    let error = Layout::resolve(source, TITLE).unwrap_err().to_string();
    assert!(error.contains("PS2"), "{error}");
    assert!(error.contains(PSP_DATA), "{error}");
    assert!(error.contains(PS2_DATA), "{error}");

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn an_archive_name_is_matched_on_a_component_boundary() {
    assert!(names("54748/WADS2.WAD", PS2_DATA));
    assert!(names("54748/wads2.wad", PS2_DATA));
    assert!(names("WADS2.WAD", PS2_DATA));
    assert!(names(r"54748\WADS2.WAD", PS2_DATA));
    assert!(names("PSP_GAME/USRDIR/Data.wad", PSP_DATA));

    // A name that merely ends with the candidate's characters is not that
    // candidate, which is the whole reason this is not `ends_with`.
    assert!(!names("54748/NOTWADS2.WAD", PS2_DATA));
    assert!(!names("WADS2.WADX", PS2_DATA));
    // The PSP candidate is a path, so a bare file of the same name in some
    // other directory does not answer for it.
    assert!(!names("elsewhere/Data.wad", PSP_DATA));
}

/// [`Archives::memoising_reads`]: the second read of a name is answered from
/// memory with the same bytes, and a name that does not read is never kept.
#[test]
fn a_memoised_read_answers_the_second_ask_with_the_same_bytes() {
    let dir = testing::temp_dir("mount-read-memo");
    let mut archives = mounted(&dir, &[("a.bin", b"disc bytes")], Vec::new()).memoising_reads();

    assert_eq!(archives.read_name("a.bin").unwrap(), b"disc bytes");
    assert_eq!(archives.read_name("a.bin").unwrap(), b"disc bytes");
    assert!(archives.read_name("missing.bin").is_err());
    assert!(archives.read_name("missing.bin").is_err());
    let memo = archives.read_memo.as_ref().expect("asked for");
    assert_eq!((memo.hits, memo.misses), (1, 3));
}

/// [`Archives::filling_read_ahead`] and [`Archives::taking_read_ahead`]: what one handle read
/// is the other's first read, once, from the archive it came out of and no other, so a source
/// whose bytes differ is read off its own disc.
#[test]
fn a_read_ahead_answers_the_load_only_from_the_archive_it_was_read_out_of() {
    let dir = testing::temp_dir("mount-read-ahead");
    let ahead = crate::read_ahead::ReadAhead::new();
    let mut filling =
        mounted(&dir, &[("a.bin", b"disc bytes")], Vec::new()).filling_read_ahead(ahead.clone());
    assert_eq!(filling.read_name("a.bin").unwrap(), b"disc bytes");
    assert!(filling.read_name("missing.bin").is_err());
    assert_eq!(ahead.stats().held, 1);

    let mut taking = mounted(&dir, &[("a.bin", b"disc bytes")], Vec::new())
        .taking_read_ahead(ahead.clone())
        .memoising_reads();
    assert_eq!(taking.read_name("a.bin").unwrap(), b"disc bytes");
    let stats = ahead.stats();
    assert_eq!((stats.held, stats.taken), (0, 1));
    // The memo kept what the store handed over, so a repeat read is its own.
    assert_eq!(taking.read_name("a.bin").unwrap(), b"disc bytes");
    let memo = taking.read_memo.as_ref().expect("asked for");
    assert_eq!((memo.hits, memo.misses), (1, 1));

    // Another disc image under the same entry name: the store holds the first one's bytes, and
    // the handle on the second reads its own.
    let other = testing::temp_dir("mount-read-ahead-other");
    let mut filling =
        mounted(&dir, &[("a.bin", b"first disc")], Vec::new()).filling_read_ahead(ahead.clone());
    filling.read_name("a.bin").unwrap();
    let mut taking =
        mounted(&other, &[("a.bin", b"other disc")], Vec::new()).taking_read_ahead(ahead.clone());
    assert_eq!(taking.read_name("a.bin").unwrap(), b"other disc");
    assert_eq!(ahead.stats().taken, 1);
}

/// A memoised archive answers the second ask for a neighbour with the same bytes,
/// and a neighbour that does not exist is never kept.
#[test]
fn a_memoised_neighbour_is_read_once() {
    let dir = testing::temp_dir("mount-neighbour-memo");
    let mut archives = mounted(
        &dir,
        &[("base.bin", b"disc")],
        vec![pack(
            &dir,
            "one",
            &[("before.bin", b"the neighbour"), ("model.bin", b"model")],
        )],
    )
    .memoising_reads();

    assert_eq!(
        archives.read_preceding("model.bin").unwrap(),
        b"the neighbour"
    );
    assert_eq!(
        archives.read_preceding("model.bin").unwrap(),
        b"the neighbour"
    );
    assert!(archives.read_preceding("before.bin").is_err());
    let memo = archives.read_memo.as_ref().expect("asked for");
    assert_eq!((memo.hits, memo.misses), (1, 2));
}

const UPDATED: &Title = &Title {
    archives: ArchiveCandidates {
        patch: &[
            ("USRDIR/data08.psarc", Platform::Ps3),
            ("USRDIR/data07.psarc", Platform::Ps3),
        ],
        data: &[("USRDIR/data00.psarc", Platform::Ps3)],
        ..TITLE.archives
    },
    ..*TITLE
};

/// A `PARAM.SFO` holding one `TITLE_ID`.
fn sfo_naming(title_id: &str) -> Vec<u8> {
    let (key, value) = (b"TITLE_ID\0", [title_id.as_bytes(), &[0]].concat());
    let length = u32::try_from(value.len()).unwrap().to_le_bytes();
    let mut out = b"\0PSF".to_vec();
    out.extend_from_slice(&0x101_u32.to_le_bytes());
    out.extend_from_slice(&36_u32.to_le_bytes());
    out.extend_from_slice(&45_u32.to_le_bytes());
    out.extend_from_slice(&1_u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 4, 2]);
    out.extend_from_slice(&length);
    out.extend_from_slice(&length);
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(key);
    out.extend_from_slice(&value);
    out
}

fn touch(root: &std::path::Path, files: &[&str]) {
    for file in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, b"").expect("a file");
    }
}

/// The patch role comes from the update folder of the source's own release and
/// nothing else does, candidate order held whichever root supplies what.
#[test]
fn an_update_folder_of_the_same_release_fills_the_patch_role() {
    let dir = testing::temp_dir("update-folder");
    let (source, update) = (dir.join("base"), dir.join("update"));
    touch(&source, &["USRDIR/data00.psarc", "USRDIR/data07.psarc"]);
    std::fs::write(source.join("PARAM.SFO"), sfo_naming("BCES00664")).expect("a file");
    touch(&update, &["USRDIR/data08.psarc", "USRDIR/data07.psarc"]);
    let source = source.to_str().expect("utf-8");
    let root = update.to_str().expect("utf-8").to_string();

    let folder = |serial: &str| UpdateFolder {
        serial: serial.to_string(),
        root: root.clone(),
    };
    let (layout, _) = Layout::resolve_on(source, UPDATED, &[folder("BCES-00664")]).unwrap();
    assert_eq!(
        layout.patch,
        [
            format!("{root}/USRDIR/data08.psarc"),
            format!("{root}/USRDIR/data07.psarc"),
        ]
    );
    assert_eq!(layout.update.as_ref(), Some(&root));
    assert_eq!(layout.update_gap(UPDATED), None);

    let (other, _) = Layout::resolve_on(source, UPDATED, &[folder("NPEA-00057")]).unwrap();
    assert_eq!(other.patch, [format!("{source}/USRDIR/data07.psarc")]);
    assert_eq!(other.update, None);
    assert!(
        other.update_gap(UPDATED).is_some(),
        "one of two update archives is a partial chain"
    );
}

/// An update folder with no archive is the mistake worth a warning; a source with
/// no update at all, and a title with no update role, are not.
#[test]
fn only_a_partial_update_is_a_gap() {
    let dir = testing::temp_dir("update-gap");
    let (source, update) = (dir.join("base"), dir.join("update"));
    touch(&source, &["USRDIR/data00.psarc"]);
    std::fs::write(source.join("PARAM.SFO"), sfo_naming("BCES00664")).expect("a file");
    touch(&update, &["USRDIR/EBOOT.BIN"]);
    let source = source.to_str().expect("utf-8");

    let plain = Layout::resolve(source, UPDATED).unwrap();
    assert_eq!(plain.update_gap(UPDATED), None);

    let folder = UpdateFolder {
        serial: "BCES-00664".to_string(),
        root: update.to_str().expect("utf-8").to_string(),
    };
    let (empty, _) = Layout::resolve_on(source, UPDATED, &[folder]).unwrap();
    assert!(empty.update_gap(UPDATED).is_some());
    assert_eq!(empty.update_gap(TITLE), None);
}

/// An update folder that cannot be read is dropped whole and the source opens as its own
/// release, with its own patch archive; a sound one is mounted.
#[test]
fn a_damaged_update_folder_is_dropped_whole() {
    let dir = testing::temp_dir("update-damaged");
    let (source, update) = (dir.join("base"), dir.join("update"));
    let sound = testing::psarc(100);
    let put = |path: std::path::PathBuf, bytes: &[u8]| {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, bytes).expect("a file");
    };
    put(source.join("USRDIR/data00.psarc"), &sound);
    put(source.join("USRDIR/data07.psarc"), &sound);
    put(source.join("PARAM.SFO"), &sfo_naming("BCES00664"));
    let source = source.to_str().expect("utf-8");
    let folder = UpdateFolder {
        serial: "BCES-00664".to_string(),
        root: update.to_str().expect("utf-8").to_string(),
    };
    let open = || Archives::open_updated(source, UPDATED, std::slice::from_ref(&folder));

    let damage: [(&str, Vec<u8>); 4] = [
        ("cut short", sound[..sound.len() - 1].to_vec()),
        ("cut inside the table of contents", sound[..40].to_vec()),
        ("encrypted", vec![0x5a; 4096]),
        ("a WAD", testing::wad(&[("a", b"b")])),
    ];
    for (what, bytes) in damage {
        // `data08` is sound each time: dropping only the damaged archive is half an update.
        put(update.join("USRDIR/data08.psarc"), &sound);
        put(update.join("USRDIR/data07.psarc"), &bytes);
        let layout = open().expect(what).layout;
        assert_eq!(layout.update, None, "{what}");
        assert_eq!(
            layout.patch,
            [format!("{source}/USRDIR/data07.psarc")],
            "{what}"
        );
    }

    put(update.join("USRDIR/data07.psarc"), &sound);
    let layout = open().expect("a sound update").layout;
    assert_eq!(layout.update.as_ref(), Some(&folder.root));
    assert_eq!(layout.patch.len(), 2);
}

/// [`Archives::read_name_authoring`] picks past an earlier copy for one that
/// holds the needle, and an update archive's copy answers whatever it holds.
#[test]
fn a_copy_authoring_the_needle_is_picked_unless_an_update_replaces_the_name() {
    let dir = testing::temp_dir("mount-authoring");
    let mut archives = mounted(&dir, &[("a.xml", b"plain")], Vec::new());
    let add = |name: &str, entry: &[u8]| {
        let sub = dir.join(name);
        std::fs::create_dir_all(&sub).expect("an archive directory");
        Container::open(&testing::write_wad(&sub, "Data.wad", &[("a.xml", entry)]))
            .expect("an archive")
    };
    let extra = add("extra", b"has <Widget>");
    let patch = add("patch", b"updated");
    archives.extra.push(extra);

    assert_eq!(archives.read_name("a.xml").unwrap(), b"plain");
    assert_eq!(
        archives.read_name_authoring("a.xml", "Widget").unwrap(),
        b"has <Widget>"
    );
    assert_eq!(
        archives.read_name_authoring("a.xml", "Absent").unwrap(),
        b"plain"
    );
    archives.patch.push(patch);
    assert_eq!(
        archives.read_name_authoring("a.xml", "Widget").unwrap(),
        b"updated"
    );
}

/// A title whose later bulk candidate is not a whole release says what is
/// missing when that is what resolved, and nothing when the first one did.
#[test]
fn a_bulk_archive_resolved_to_a_later_candidate_reports_the_titles_gap() {
    const NEWER_FIRST: &Title = &Title {
        archives: ArchiveCandidates {
            patch: &[],
            data: &[
                ("uroot/data09.psarc", Platform::Ps4),
                ("uroot/data00.psarc", Platform::Ps4),
            ],
            base_only: Some("no patch (not mounted)"),
            ..TITLE.archives
        },
        ..*TITLE
    };
    let gap_of = |files: &[&str]| {
        let dir = testing::temp_dir("base-only-gap");
        touch(&dir, files);
        let (layout, _) =
            Layout::resolve_on(dir.to_str().expect("utf-8"), NEWER_FIRST, &[]).unwrap();
        layout.update_gap(NEWER_FIRST)
    };

    assert_eq!(
        gap_of(&["base/uroot/data00.psarc"]).as_deref(),
        Some("no patch (not mounted)")
    );
    assert_eq!(
        gap_of(&["base/uroot/data00.psarc", "patch/uroot/data09.psarc"]),
        None
    );
}
