//! HD's particle sprites are `.gtf` entries under `/data/psys/tex/`, read for
//! the effects its `Title` lists and for no others - and the emitter extent
//! law, which Pulse on the PSP applies to every effect, is lifted for HD per
//! effect the same way.

use oag_fx::psys::streak::{Kept, KeptBar};
use oag_title::Title;

use crate::assets::particle_effect;

#[test]
fn only_hd_and_2048_walk_flipbooks_and_only_hd_ramps_sizes_while_every_title_steps_them() {
    let measured = Some(oag_title::Origin::Measured);
    assert_eq!(oag_hd::TITLE.effects.flipbooks, measured);
    assert_eq!(oag_hd::TITLE.effects.size_ramps, measured);
    assert_eq!(oag_hd::TITLE.effects.stepped_size, measured);
    assert_eq!(oag_omega::TITLE.effects.stepped_size, measured);
    assert_eq!(oag_omega::TITLE.effects.flipbooks, None);
    assert_eq!(oag_omega::TITLE.effects.size_ramps, None);
    assert_eq!(oag_2048::TITLE.effects.flipbooks, measured);
    assert_eq!(oag_2048::TITLE.effects.size_ramps, None);
    for title in [oag_pulse::TITLE, oag_pure::TITLE] {
        assert_eq!(title.effects.flipbooks, None, "{}", title.name);
        assert_eq!(title.effects.size_ramps, None, "{}", title.name);
    }
    assert_eq!(oag_pulse::TITLE.effects.stepped_size, measured);
    assert_eq!(oag_pure::TITLE.effects.stepped_size, measured);
    assert_eq!(oag_2048::TITLE.effects.stepped_size, measured);
    // The title that updates its particles at 30 Hz (`vita-2048-eu-v104/particle-bars.md`), and
    // the one that spawns the Missile's explosion through a quarter-length frame.
    assert_eq!(oag_2048::TITLE.effects.half_rate_particles, measured);
    assert_eq!(
        oag_2048::TITLE.effects.spawn_frames,
        [(oag_title::engine_effects::MISSILE_EXPLO_EFFECT, 0.25)]
    );
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_omega::TITLE,
    ] {
        assert_eq!(title.effects.half_rate_particles, None, "{}", title.name);
        assert!(title.effects.spawn_frames.is_empty(), "{}", title.name);
    }
}

#[test]
fn only_2048_turns_and_stretches_its_emitters_quads() {
    let measured = Some(oag_title::Origin::Measured);
    assert_eq!(oag_2048::TITLE.effects.rolled_quads, measured);
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_omega::TITLE,
    ] {
        assert_eq!(title.effects.rolled_quads, None, "{}", title.name);
    }
}

#[test]
fn only_hd_lists_effects_whose_gtf_sprites_play() {
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ] {
        assert!(title.effects.sprites.is_empty(), "{}", title.name);
    }
    assert_eq!(
        oag_hd::TITLE.effects.sprites,
        [
            oag_title::engine_effects::DETONATOR_CANNON_SPARKS_EFFECT,
            oag_title::engine_effects::TRACK_BLAST_EFFECT,
            oag_title::engine_effects::CRAFT_BLAST_EFFECT,
            oag_title::engine_effects::EXPLOSION_EFFECT,
            oag_title::engine_effects::QUAKE_EFFECT,
            oag_title::engine_effects::DETONATOR_EMP_EFFECT,
            oag_title::engine_effects::MISSILE_FLARE_EFFECT,
            oag_title::engine_effects::TRAIL_HITSHIP_EFFECT,
            oag_title::engine_effects::TRAIL_HITSHIP_RED_EFFECT,
            oag_title::engine_effects::PLASMA_FLARE_EFFECT,
            oag_title::engine_effects::PLASMA_CHARGING_EFFECT,
            oag_title::engine_effects::PLASMA_LAUNCH_EFFECT,
            oag_title::engine_effects::PLASMA_LIGHTNING_EXPAND_EFFECT,
            oag_title::engine_effects::PLASMA_LIGHTNING_COLLAPSE_EFFECT,
            oag_title::engine_effects::MINE_EXPLO_EFFECT,
            oag_title::engine_effects::BOMB_SMOKERING_EFFECT,
            oag_title::engine_effects::BOMB_RAYS_EFFECT,
            oag_title::engine_effects::MISSILE_EXPLO_EFFECT,
            oag_title::engine_effects::MISSILE_BOUNCE_EFFECT,
            oag_title::engine_effects::DETONATOR_MINE_EXPLO_DEAD_EFFECT,
            oag_title::engine_effects::DETONATOR_MINE_EXPLO_EFFECT,
            oag_title::engine_effects::DETONATOR_BOMB_EXPLO_EFFECT,
            oag_title::engine_effects::ROCKET_FLARE_EFFECT,
            oag_title::engine_effects::CANNON_SPARKS_EFFECT,
            oag_title::engine_effects::SHURIKEN_FLARE_EFFECT,
            oag_title::engine_effects::SHURIKEN_TRAIL_EFFECT,
            oag_title::engine_effects::SHURIKEN_BOUNCE_EFFECT,
            oag_title::engine_effects::SHURIKEN_EXPIRE_EFFECT,
            oag_title::engine_effects::REPULSER_BLAST_EFFECT,
            oag_title::engine_effects::ABSORB_EFFECT,
            oag_title::engine_effects::LEACHBEAM_HIT_SPARK_EFFECT,
            oag_title::engine_effects::WEAPON_SPARK_EFFECT,
            oag_title::engine_effects::LEACHBEAM_ABSORB_EFFECT,
            oag_title::engine_effects::COLLISION_SPARK_EFFECT,
            oag_title::engine_effects::NO_DAMAGE_COLLISION_SPARK_EFFECT,
            oag_title::engine_effects::DEATH_PLUME_EFFECT,
            oag_title::engine_effects::DEBRIS_FIRE_EFFECT,
            oag_title::engine_effects::DAMAGE_MILD_EFFECT,
            oag_title::engine_effects::DAMAGE_MODERATE_EFFECT,
            oag_title::engine_effects::DAMAGE_CRITICAL_EFFECT,
            oag_title::engine_effects::MODESTO_STEAM_EFFECT,
        ]
    );
    let names = oag_hd::TITLE.effects.names();
    for listed in oag_hd::TITLE.effects.sprites {
        assert!(names.contains(listed), "{listed} is loaded by the race");
    }
}

/// The extent law is lifted per effect. HD and Pure lift it for the Quake's wave, the one effect
/// a matched capture of the original has shown spreading across the road on each (Pure's
/// `Quake_Update`, `psp-pure-usa/quake.md`); HD also for the Detonator EMP's wave, its blue
/// recolour (`ps3-hdfury-eu/detonator-emp.md`, "What HD draws for a fired EMP"), and the
/// Plasma blast's two lightning effects (`ps3-hdfury-eu/plasma.md`, "The pairs"), the Rocket's
/// craft blast (`docs/rendering/particle-fill.md`, "The trails start on the blast's
/// hemisphere") and the Bomb's smoke ring and rays (`docs/rendering/particle-fill.md`, "The
/// Bomb's and the Missile's explosions paired"). 2048 and Omega list the EMP's wave as
/// HD's does (`detonator-emp.md`, "2048 and Omega draw it"), and the Bomb's and Mine's effects they raise
/// themselves (`vita-2048-eu-v104/bomb-and-hit-effects.md`).
#[test]
fn the_extent_law_is_lifted_only_for_the_effects_each_title_lists() {
    use oag_title::engine_effects as n;
    assert!(oag_pulse::TITLE.effects.extents.is_empty());
    assert_eq!(
        oag_2048::TITLE.effects.extents,
        [
            n::DETONATOR_EMP_EFFECT,
            n::BOMB_SMOKERING_EFFECT,
            n::BOMB_RAYS_EFFECT,
            n::BOMB_HALO_EFFECT,
            n::BOMB_HALO_FAST_EFFECT,
            n::MINE_HALO_EFFECT,
            n::MINE_HALO_FAST_EFFECT,
            n::MISSILE_EXPLO_EFFECT,
            n::DAMAGE_MILD_EFFECT,
            n::CRAFT_BLAST_EFFECT,
            n::TRACK_BLAST_EFFECT,
        ]
    );
    assert_eq!(
        oag_omega::TITLE.effects.extents,
        [n::DETONATOR_EMP_EFFECT, n::BOMB_RAYS_EFFECT]
    );
    for title in [oag_2048::TITLE, oag_omega::TITLE] {
        assert_eq!(
            title.effects.turbulence,
            [n::DETONATOR_EMP_EFFECT],
            "{}",
            title.name
        );
    }
    assert_eq!(
        oag_pure::TITLE.effects.extents,
        [n::QUAKE_EFFECT, n::QUAKE_VR_EFFECT]
    );
    assert_eq!(
        oag_hd::TITLE.effects.extents,
        [
            n::QUAKE_EFFECT,
            n::DETONATOR_EMP_EFFECT,
            n::PLASMA_LIGHTNING_EXPAND_EFFECT,
            n::PLASMA_LIGHTNING_COLLAPSE_EFFECT,
            n::CRAFT_BLAST_EFFECT,
            n::BOMB_SMOKERING_EFFECT,
            n::BOMB_RAYS_EFFECT,
        ]
    );
    for title in [
        oag_hd::TITLE,
        oag_pure::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ] {
        let names = title.effects.names();
        for listed in title.effects.extents {
            assert!(names.contains(listed), "{listed} is loaded by the race");
        }
    }
}

/// Each title's executable reads the colour-mode word its own way (`docs/formats/pob.md`, "The
/// colour table is RGB-only"): HD blends toward the scene light, the others walk forward.
#[test]
fn each_title_names_how_its_particles_walk_the_colour_table() {
    use oag_title::ColourWalk::{Forward, LightBlend};
    for (title, walk) in [
        (oag_pulse::TITLE, Forward),
        (oag_pure::TITLE, Forward),
        (oag_hd::TITLE, LightBlend),
        (oag_2048::TITLE, Forward),
        (oag_omega::TITLE, Forward),
    ] {
        assert_eq!(title.effects.colour_walk, walk, "{}", title.name);
    }
}

/// The loader applies it: HD's ship explosion root, mode 3, blends.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_loader_gives_hds_ship_explosion_the_light_blend() {
    use oag_fx::psys::ColourMode;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let (effect, _) = crate::assets::listed_particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
        title.effects,
        oag_title::engine_effects::EXPLOSION_EFFECT,
        false,
        title.effects.colour_walk,
        title.effects,
    )
    .expect("the effect loads");
    assert_eq!(effect.emitters[0].authored_colour_mode, 3);
    assert_eq!(effect.emitters[0].colour_mode, ColourMode::LightBlend);
}

fn track_blast(listed: bool) -> Option<oag_fx::psys::Effect> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let (effect, _) = particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
        oag_title::engine_effects::TRACK_BLAST_EFFECT,
        false,
        false,
        listed,
        Kept::NONE,
    )
    .expect("the effect loads");
    Some(effect)
}

/// All nine emitters of HD's own `WO_ROCKET_EXPLO_TRACK` name a `.gtf` that
/// decodes, and the same effect not listed reads none of them.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_rocket_wall_burst_reads_nine_sprites_when_listed_and_none_when_not() {
    let Some(listed) = track_blast(true) else {
        return;
    };
    assert_eq!(listed.emitters.len(), 9);
    assert!(listed.emitters.iter().all(|e| e.sprite.is_some()));
    let unlisted = track_blast(false).expect("same image");
    assert!(unlisted.emitters.iter().all(|e| e.sprite.is_none()));
}

fn quake(extent_law: bool) -> Option<oag_fx::psys::Effect> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let (effect, _) = particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
        oag_title::engine_effects::QUAKE_EFFECT,
        false,
        extent_law,
        true,
        Kept::NONE,
    )
    .expect("the effect loads");
    Some(effect)
}

/// HD's own `WO_QUAKE` has five emitters, all five sprites decode, and its line
/// emitters spread across the road only when the title lists the effect: the
/// Quake's driver (`RaceView::advance_quake_visual`) keys its extent feed, frame and
/// severity on `has_extents`.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_quake_wave_spreads_by_the_extent_law_when_listed_and_stays_a_point_when_not() {
    let Some(listed) = quake(true) else {
        return;
    };
    assert_eq!(listed.emitters.len(), 5, "WO_QUAKE's five emitters");
    assert!(listed.emitters.iter().all(|e| e.sprite.is_some()));
    assert!(listed.has_extents());
    let unlisted = quake(false).expect("same image");
    assert!(!unlisted.has_extents());
}

fn missile_head(listed: bool) -> Option<oag_fx::psys::Effect> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let (effect, _) = particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
        oag_title::engine_effects::MISSILE_FLARE_EFFECT,
        false,
        false,
        listed,
        Kept::NONE,
    )
    .expect("the effect loads");
    Some(effect)
}

/// HD's flying Missile plays `WO_MISSILE_HEAD`, whose two head emitters name
/// `vandergraf_balls_1024x512_missile`, an 8 x 4 atlas of red filament rings.
/// Drawn without it every particle is the procedural soft disc, which the
/// emitter's white-hot colour ramp blows out to a white blob; listed, the
/// rings are what a player sees (`docs/ghidra/functions/ps3-hdfury-eu/weapons.md`,
/// "The Missile's red rings").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_missile_head_draws_its_ring_atlas_when_listed_and_a_white_disc_when_not() {
    let Some(listed) = missile_head(true) else {
        return;
    };
    let rings = |effect: &oag_fx::psys::Effect| {
        effect
            .emitters
            .iter()
            .filter(|e| e.name == "WO_MISSILE_HEAD" || e.name == "MISSILE_HEAD_TRANSFORMED")
            .filter(|e| e.sprite.is_some())
            .count()
    };
    assert_eq!(rings(&listed), 2, "both head emitters read the atlas");
    let unlisted = missile_head(false).expect("same image");
    assert_eq!(rings(&unlisted), 0);
}

fn trail_hit_burst(listed: bool) -> Option<oag_fx::psys::Effect> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let (effect, _) = particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
        oag_title::engine_effects::TRAIL_HITSHIP_EFFECT,
        false,
        false,
        listed,
        if listed {
            Kept::bar(KeptBar::Far)
        } else {
            Kept::NONE
        },
    )
    .expect("the effect loads");
    Some(effect)
}

/// HD, 2048 and Omega list their streak effects for HD's class-6 bar and class-7 capped bar
/// draws; a per-effect choice, not a title-wide one.
#[test]
fn hd_2048_and_omega_list_their_streak_effects_for_the_bar_draws() {
    use oag_title::engine_effects as n;
    // 2048 and Omega: HD's streak effects they ship the same emitters for
    // (`docs/formats/pob.md`, "The 2048 and Omega check").
    assert_eq!(
        oag_2048::TITLE.effects.far_bars,
        [
            n::TRAIL_HITSHIP_EFFECT,
            n::TRAIL_HITSHIP_RED_EFFECT,
            n::DETONATOR_CANNON_SPARKS_EFFECT,
            n::DETONATOR_EMP_EFFECT,
            n::COLLISION_SPARK_EFFECT,
            n::NO_DAMAGE_COLLISION_SPARK_EFFECT,
            n::ROCKET_FLARE_EFFECT,
            n::BOMB_RAYS_EFFECT,
            n::DAMAGE_MODERATE_EFFECT,
            n::DAMAGE_CRITICAL_EFFECT,
            n::MISSILE_EXPLO_EFFECT,
            n::DAMAGE_MILD_EFFECT,
            n::CRAFT_BLAST_EFFECT,
            n::TRACK_BLAST_EFFECT,
        ]
    );
    assert_eq!(
        oag_omega::TITLE.effects.far_bars,
        [
            n::TRAIL_HITSHIP_EFFECT,
            n::TRAIL_HITSHIP_RED_EFFECT,
            n::DETONATOR_CANNON_SPARKS_EFFECT,
            n::DETONATOR_EMP_EFFECT,
            n::COLLISION_SPARK_EFFECT,
            n::NO_DAMAGE_COLLISION_SPARK_EFFECT,
            n::ABSORB_EFFECT,
            n::PLASMA_FLARE_EFFECT,
            n::PLASMA_CHARGING_EFFECT,
            n::PLASMA_LAUNCH_EFFECT,
            n::PLASMA_LIGHTNING_EXPAND_EFFECT,
            n::PLASMA_LIGHTNING_COLLAPSE_EFFECT,
            n::ROCKET_FLARE_EFFECT,
            n::TRACK_BLAST_EFFECT,
            n::QUAKE_EFFECT,
            n::MINE_EXPLO_EFFECT,
            n::LEACHBEAM_HIT_SPARK_EFFECT,
            n::DAMAGE_MODERATE_EFFECT,
            n::DAMAGE_CRITICAL_EFFECT,
            n::BOMB_RAYS_EFFECT,
        ]
    );
    let sparks = [
        n::COLLISION_SPARK_EFFECT,
        n::NO_DAMAGE_COLLISION_SPARK_EFFECT,
    ];
    assert_eq!(oag_2048::TITLE.effects.capped_bars, sparks);
    assert_eq!(
        oag_omega::TITLE.effects.capped_bars,
        [sparks[0], sparks[1], n::PLASMA_CHARGING_EFFECT]
    );
    assert_eq!(
        oag_hd::TITLE.effects.far_bars,
        [
            n::COLLISION_SPARK_EFFECT,
            n::NO_DAMAGE_COLLISION_SPARK_EFFECT,
            n::ABSORB_EFFECT,
            n::LEACHBEAM_HIT_SPARK_EFFECT,
            n::WEAPON_SPARK_EFFECT,
            n::DETONATOR_CANNON_SPARKS_EFFECT,
            n::TRAIL_HITSHIP_EFFECT,
            n::TRAIL_HITSHIP_RED_EFFECT,
            n::DETONATOR_EMP_EFFECT,
            n::PLASMA_FLARE_EFFECT,
            n::PLASMA_CHARGING_EFFECT,
            n::PLASMA_LAUNCH_EFFECT,
            n::PLASMA_LIGHTNING_EXPAND_EFFECT,
            n::PLASMA_LIGHTNING_COLLAPSE_EFFECT,
            n::BOMB_RAYS_EFFECT,
            n::ROCKET_FLARE_EFFECT,
            n::TRACK_BLAST_EFFECT,
            n::DAMAGE_MODERATE_EFFECT,
            n::DAMAGE_CRITICAL_EFFECT,
            n::QUAKE_EFFECT,
            n::MINE_EXPLO_EFFECT,
            n::MISSILE_FLARE_EFFECT,
            n::MISSILE_BOUNCE_EFFECT,
            n::LEACHBEAM_ABSORB_EFFECT,
            n::EXPLOSION_EFFECT,
            n::DEATH_PLUME_EFFECT,
            n::DEBRIS_FIRE_EFFECT,
            n::CANNON_SPARKS_EFFECT,
        ]
    );
    // The floor spark's and the contact spark's class-7 `bits`, the Plasma wind-up's and the
    // debris fire's `sparks` are the capped bar.
    assert_eq!(
        oag_hd::TITLE.effects.capped_bars,
        [
            n::COLLISION_SPARK_EFFECT,
            n::NO_DAMAGE_COLLISION_SPARK_EFFECT,
            n::PLASMA_CHARGING_EFFECT,
            n::DEBRIS_FIRE_EFFECT
        ]
    );
    // The head's and the wind-up's sprite templates play, and the Rocket's two blasts' (the
    // craft blast's screen wash, the track blast's flare), the absorb burst's glow and the Plasma
    // release's `FLASH`, the white road; the Plasma blast's flash stays muted.
    assert_eq!(
        oag_hd::TITLE.effects.templates,
        [
            n::ABSORB_EFFECT,
            n::PLASMA_FLARE_EFFECT,
            n::PLASMA_CHARGING_EFFECT,
            n::PLASMA_LAUNCH_EFFECT,
            n::CRAFT_BLAST_EFFECT,
            n::TRACK_BLAST_EFFECT
        ]
    );
}

/// The Rocket's three effects as HD's own lists load them: every class-6 emitter of the flare
/// and the track blast as HD's bar with its sprite, the craft blast's procedural
/// (`docs/rendering/particle-fill.md`, "A Rocket on the wall paired").
fn check_the_rockets_streaks(load: &mut impl FnMut(&'static str) -> oag_fx::psys::Effect) {
    use oag_fx::psys::streak::StreakDraw;
    use oag_title::engine_effects as n;
    let mut bars = |name: &'static str| -> Vec<String> {
        load(name)
            .emitters
            .iter()
            .filter(|e| matches!(e.streak, StreakDraw::FarBar { .. }))
            .map(|e| {
                assert!(e.sprite.is_some(), "{name} {}", e.name);
                e.name.clone()
            })
            .collect()
    };
    assert_eq!(
        bars(n::ROCKET_FLARE_EFFECT),
        ["WO_ROCKET_FIRE", "launch_flare"]
    );
    assert_eq!(
        bars(n::TRACK_BLAST_EFFECT),
        [
            "FIRESPIKES",
            "FIREBALL_PARENT",
            "SPARKS",
            "FIRE_TRAILS_ONEQUAD"
        ]
    );
    let craft = load(n::CRAFT_BLAST_EFFECT);
    let streaks: Vec<StreakDraw> = craft
        .emitters
        .iter()
        .filter(|e| e.name == "FIRESPIKES" || e.name == "SPARKS")
        .map(|e| e.streak)
        .collect();
    assert_eq!(streaks, [StreakDraw::Procedural; 2]);
}

/// The Bomb's two effects as HD's own lists load them: both spread by the extent the file
/// authors, the rays as HD's bar with their sprite, the ring's class-6 `sparks` still
/// procedural (`docs/rendering/particle-fill.md`, "The Bomb's and the Missile's explosions
/// paired"). The Rocket's streaks are checked on the same load.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_bombs_and_the_rockets_streaks_load_as_listed() {
    use oag_fx::psys::streak::StreakDraw;
    use oag_title::engine_effects as n;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let mut load = |name: &'static str| {
        crate::assets::listed_particle_effect(
            &mut archives,
            title.race.effect_dir_for("track"),
            title.effects,
            name,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };

    let rays = load(n::BOMB_RAYS_EFFECT);
    assert!(rays.has_extents(), "the rays start on the authored shell");
    assert_eq!(rays.emitters.len(), 1);
    assert_eq!(rays.emitters[0].streak, StreakDraw::FarBar { aspect: 1.0 });
    assert!(rays.emitters[0].sprite.is_some(), "bomb_spike");

    let ring = load(n::BOMB_SMOKERING_EFFECT);
    assert!(ring.has_extents(), "the smoke stands on the authored ring");
    let sparks = ring
        .emitters
        .iter()
        .find(|e| e.name == "sparks")
        .expect("the ring carries sparks");
    assert_eq!(sparks.streak, StreakDraw::Procedural);

    check_the_rockets_streaks(&mut load);
}

/// `WO_TRAIL_HITSHIP`'s two emitters are class 6 (`+0x4c8` aspect 1.0 and 2.0). Listed, both
/// load as HD's bar with their own aspect; unlisted, both stay procedural.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_trail_hit_burst_loads_as_far_bars_when_listed_and_procedural_when_not() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(listed) = trail_hit_burst(true) else {
        return;
    };
    let draws: Vec<StreakDraw> = listed.emitters.iter().map(|e| e.streak).collect();
    assert_eq!(
        draws,
        [
            StreakDraw::FarBar { aspect: 1.0 },
            StreakDraw::FarBar { aspect: 2.0 }
        ]
    );
    assert!(
        listed.emitters.iter().all(|e| e.sprite.is_some()),
        "HD authors both emitters' sprites, and the list reads them"
    );
    let scales: Vec<f32> = listed.emitters.iter().map(|e| e.colour_scale).collect();
    assert_eq!(scales, [0.7, 1.0], "`+0xc84` of the two class-6 emitters");
    let unlisted = trail_hit_burst(false).expect("same image");
    assert!(
        unlisted
            .emitters
            .iter()
            .all(|e| e.streak == StreakDraw::Procedural && e.sprite.is_none())
    );
}

/// `WO_SHIP_COLL_SPARK_DAMAGE`'s streaks: `WO_SHIP_COLL_SPARK` and `_TRAIL` are class 6 (aspect
/// 3.0 and 1.0), `bits` class 7. Listed, the class-6 pair loads as HD's bar and `bits` as the
/// capped bar, each with its sprite, where unlisted every streak is the procedural profile, which
/// samples no sprite, and the burst reads as a white blob (`ps3-hdfury-eu/ship-collision-fx.md`, "The spark's
/// look against ours").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_collision_spark_streaks_load_as_sprite_bars_where_the_title_lists_them() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let name = oag_title::engine_effects::COLLISION_SPARK_EFFECT;
    let mut load = |effects: &oag_title::Effects| {
        crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            name,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };
    let streaks = |effect: &oag_fx::psys::Effect| -> Vec<(String, StreakDraw, bool)> {
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| (e.name.clone(), e.streak, e.sprite.is_some()))
            .collect()
    };
    let listed = streaks(&load(title.effects));
    assert_eq!(
        listed,
        [
            (
                "WO_SHIP_COLL_SPARK".to_string(),
                StreakDraw::FarBar { aspect: 3.0 },
                true
            ),
            ("bits".to_string(), StreakDraw::Capped { aspect: 1.0 }, true),
            (
                "WO_SHIP_COLL_SPARK_TRAIL".to_string(),
                StreakDraw::FarBar { aspect: 1.0 },
                true
            ),
        ]
    );
    let mut bare = *title.effects;
    bare.far_bars = &[];
    bare.capped_bars = &[];
    assert!(
        streaks(&load(&bare))
            .iter()
            .all(|(_, draw, _)| *draw == StreakDraw::Procedural),
        "without the lists the streaks are the procedural profile, which samples no sprite"
    );
}

/// `WO_SHIP_COLL_SPARK_NODAMAGE`'s two streaks: the root is class 6 (aspect 1.0), `bits` class 7.
/// Listed, they load as HD's bar and capped bar with their sprites; unlisted both are the procedural
/// profile (`ps3-hdfury-eu/ship-collision-fx.md`, "The no-damage spark against the original").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_no_damage_spark_streaks_load_as_sprite_bars_where_the_title_lists_them() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let name = oag_title::engine_effects::NO_DAMAGE_COLLISION_SPARK_EFFECT;
    let mut load = |effects: &oag_title::Effects| {
        crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            name,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };
    let streaks = |effect: &oag_fx::psys::Effect| -> Vec<(String, StreakDraw, bool)> {
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| (e.name.clone(), e.streak, e.sprite.is_some()))
            .collect()
    };
    assert_eq!(
        streaks(&load(title.effects)),
        [
            (name.to_string(), StreakDraw::FarBar { aspect: 1.0 }, true),
            ("bits".to_string(), StreakDraw::Capped { aspect: 1.0 }, true),
        ]
    );
    let mut bare = *title.effects;
    bare.far_bars = &[];
    bare.capped_bars = &[];
    assert!(
        streaks(&load(&bare))
            .iter()
            .all(|(_, draw, _)| *draw == StreakDraw::Procedural),
        "without the lists the streaks are the procedural profile, which samples no sprite"
    );
}

/// `WO_PLASMA_CHARGING`'s `sparks` is class 7 with aspect 4. Listed, it is the capped bar with caps
/// of four sizes and a sprite; unlisted it is the procedural profile
/// (`ps3-hdfury-eu/engine-trail.md`, "The law").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_plasma_wind_up_sparks_load_as_capped_bars_of_four_sizes() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let mut load = |effects: &oag_title::Effects| {
        let (effect, _) = crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            oag_title::engine_effects::PLASMA_CHARGING_EFFECT,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads");
        let sparks = effect.emitters.iter().find(|e| e.name == "sparks");
        let sparks = sparks.expect("the file authors `sparks`");
        (sparks.streak, sparks.sprite.is_some())
    };
    assert_eq!(
        load(title.effects),
        (StreakDraw::Capped { aspect: 4.0 }, true)
    );
    let mut bare = *title.effects;
    bare.capped_bars = &[];
    assert_eq!(load(&bare).0, StreakDraw::Procedural);
}

/// `WO_WEAPON_ABSORB`'s root is class 6 (aspect 1.0) off its own sheet; its other two emitters are
/// billboards. Listed, the root is HD's bar, else the procedural profile, which samples nothing
/// (`docs/rendering/weapon-absorb-pairs.md`, "HD: the burst's streak is a sheet bar").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_absorb_burst_streak_loads_as_the_sheet_bar_where_the_title_lists_it() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let mut load = |effects: &oag_title::Effects| {
        crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            oag_title::engine_effects::ABSORB_EFFECT,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };
    let streaks = |effect: &oag_fx::psys::Effect| -> Vec<(StreakDraw, bool)> {
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| (e.streak, e.sprite.is_some()))
            .collect()
    };
    assert_eq!(
        streaks(&load(title.effects)),
        [(StreakDraw::FarBar { aspect: 1.0 }, true)]
    );
    let mut bare = *title.effects;
    bare.far_bars = &[];
    assert_eq!(
        streaks(&load(&bare)),
        [(StreakDraw::Procedural, true)],
        "without the list the streak is the procedural profile"
    );
}

/// The Quake's two, the Mine blast's three, the Missile head's two, the Missile bounce's two and the
/// absorb's one class-6 emitters all load as HD's bar with a sprite where HD lists them, and as the
/// procedural profile where it does not. The Detonator's blasts stay procedural
/// (`docs/rendering/particle-fill.md`, "The weapon effects' streaks against the original";
/// `docs/ghidra/functions/ps3-hdfury-eu/particle-channels.md`, "The pairs").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_weapon_effect_streaks_load_as_sprite_bars_where_the_title_lists_them() {
    use oag_fx::psys::streak::StreakDraw;
    use oag_title::engine_effects::{
        DETONATOR_BOMB_EXPLO_EFFECT, DETONATOR_MINE_EXPLO_EFFECT, LEACHBEAM_ABSORB_EFFECT,
        MINE_EXPLO_EFFECT, MISSILE_BOUNCE_EFFECT, MISSILE_FLARE_EFFECT, QUAKE_EFFECT,
    };
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let mut load = |effects: &oag_title::Effects, name: &'static str| {
        let (effect, _) = crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            name,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads");
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| {
                (
                    matches!(e.streak, StreakDraw::FarBar { .. }),
                    e.sprite.is_some(),
                )
            })
            .collect::<Vec<_>>()
    };
    let mut bare = *title.effects;
    bare.far_bars = &[];
    for (name, streaks) in [
        (QUAKE_EFFECT, 2),
        (MINE_EXPLO_EFFECT, 3),
        (MISSILE_FLARE_EFFECT, 2),
        (MISSILE_BOUNCE_EFFECT, 2),
        (LEACHBEAM_ABSORB_EFFECT, 1),
    ] {
        assert_eq!(
            load(title.effects, name),
            vec![(true, true); streaks],
            "{name}"
        );
        assert!(
            load(&bare, name).iter().all(|(bar, _)| !bar),
            "{name}: without the list the streaks are the procedural profile"
        );
    }
    for name in [DETONATOR_MINE_EXPLO_EFFECT, DETONATOR_BOMB_EXPLO_EFFECT] {
        assert!(
            load(title.effects, name).iter().all(|(bar, _)| !bar),
            "{name} stays procedural"
        );
    }
}

/// The wreck's three effects as HD's lists load them: every class-6 emitter as the far bar with its
/// sprite and the debris fire's class-7 `sparks` as the capped bar, and procedural without the lists
/// (`docs/formats/pob.md`, "The wreck against the original").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_wreck_effect_streaks_load_as_sprite_bars_where_the_title_lists_them() {
    use oag_fx::psys::streak::StreakDraw;
    use oag_title::engine_effects::{DEATH_PLUME_EFFECT, DEBRIS_FIRE_EFFECT, EXPLOSION_EFFECT};
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let mut load = |effects: &oag_title::Effects, name: &'static str| {
        let (effect, _) = crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            name,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads");
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| (e.streak != StreakDraw::Procedural, e.sprite.is_some()))
            .collect::<Vec<_>>()
    };
    let mut bare = *title.effects;
    bare.far_bars = &[];
    bare.capped_bars = &[];
    for (name, streaks) in [
        (EXPLOSION_EFFECT, 3),
        (DEATH_PLUME_EFFECT, 2),
        (DEBRIS_FIRE_EFFECT, 2),
    ] {
        assert_eq!(
            load(title.effects, name),
            vec![(true, true); streaks],
            "{name}"
        );
        assert!(
            load(&bare, name).iter().all(|(bar, _)| !bar),
            "{name}: without the lists the streaks are the procedural profile"
        );
    }
    check_the_wrecks_big_streaks_live_to_tick_ten(&mut archives);
}

/// The original still draws the blast's `FIRESPIKES` and `FIRE_TRAILS_ONEQUAD` ten ticks after it
/// goes off. A pool of the instance's own 256 replaces both with later smoke by then; HD's shared
/// pool (`docs/ghidra/functions/ps3-hdfury-eu/particle-pool.md`) keeps them.
fn check_the_wrecks_big_streaks_live_to_tick_ten(archives: &mut oag_assets::Archives) {
    use oag_fx::psys::{System, TICK_HZ};
    let title: &Title = oag_hd::TITLE;
    let (effect, _) = crate::assets::listed_particle_effect(
        archives,
        title.race.effect_dir_for("track"),
        title.effects,
        oag_title::engine_effects::EXPLOSION_EFFECT,
        false,
        title.effects.colour_walk,
        title.effects,
    )
    .expect("the effect loads");
    assert_eq!(effect.pool, Some(8192));
    for name in ["FIRESPIKES", "FIRE_TRAILS_ONEQUAD"] {
        let alone = |effect: &oag_fx::psys::Effect| {
            let mut solo = effect.clone();
            for emitter in &mut solo.emitters {
                if emitter.name != name {
                    emitter.colour_divisor = f32::INFINITY;
                }
            }
            let (mut system, mut rng) = (System::new(), oag_core::Rng::new(1));
            system.ignite(&solo, oag_core::math::Vec3::ZERO, 1.0);
            for _ in 0..11 {
                system.advance(
                    &solo,
                    1.0 / TICK_HZ,
                    oag_core::math::Vec3::ZERO,
                    oag_core::math::Vec3::Y,
                    &mut rng,
                );
            }
            let (additive, over) =
                system.vertices(&solo, oag_core::math::Vec3::X, oag_core::math::Vec3::Y);
            additive
                .iter()
                .chain(&over)
                .filter(|v| v.colour[3] > 0.0)
                .count()
        };
        assert!(alone(&effect) > 0, "{name} is gone by tick ten");
        let mut own = effect.clone();
        own.pool = None;
        assert_eq!(
            alone(&own),
            0,
            "{name}: 256 slots keep it, the pool is no longer needed"
        );
    }
}

/// `WO_SHIP_SPARK_DAMAGE_LEACHBEAM`'s two emitters are class 6, `vandergraf_balls` off an 8x4
/// sheet. Listed, both load as HD's bar with a sprite; unlisted, as the procedural profile
/// (`ps3-hdfury-eu/particle-triggers.md`, "The LeachBeam hit spark against the original").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_leach_hit_spark_streaks_load_as_sprite_bars_where_the_title_lists_them() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let mut load = |effects: &oag_title::Effects| {
        crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            oag_title::engine_effects::LEACHBEAM_HIT_SPARK_EFFECT,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };
    let streaks = |effect: &oag_fx::psys::Effect| -> Vec<(StreakDraw, bool)> {
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| (e.streak, e.sprite.is_some()))
            .collect()
    };
    assert_eq!(
        streaks(&load(title.effects)),
        [
            (StreakDraw::FarBar { aspect: 1.0 }, true),
            (StreakDraw::FarBar { aspect: 1.0 }, true),
        ]
    );
    let mut bare = *title.effects;
    bare.far_bars = &[];
    bare.sprites = &[];
    assert!(
        streaks(&load(&bare))
            .iter()
            .all(|(draw, sprite)| *draw == StreakDraw::Procedural && !*sprite),
        "without the lists the streaks are the procedural profile"
    );
}

/// `WO_SHIP_SPARK_DAMAGE_WEAPON`'s three emitters are class 6: the `yellow_glow` root (cap `aspect`
/// 3) and two `spark_mblurred` bursts. Listed, all three load as HD's bar with a sprite; unlisted, as
/// the procedural profile (`ps3-hdfury-eu/ship-collision-fx.md`, "The Cannon's craft hit against the
/// original").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_cannon_craft_hit_spark_streaks_load_as_sprite_bars_where_the_title_lists_them() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let mut load = |effects: &oag_title::Effects| {
        crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            oag_title::engine_effects::WEAPON_SPARK_EFFECT,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };
    let streaks = |effect: &oag_fx::psys::Effect| -> Vec<(StreakDraw, bool)> {
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| (e.streak, e.sprite.is_some()))
            .collect()
    };
    assert_eq!(
        streaks(&load(title.effects)),
        [
            (StreakDraw::FarBar { aspect: 3.0 }, true),
            (StreakDraw::FarBar { aspect: 1.0 }, true),
            (StreakDraw::FarBar { aspect: 1.0 }, true),
        ]
    );
    let mut bare = *title.effects;
    bare.far_bars = &[];
    bare.sprites = &[];
    assert!(
        streaks(&load(&bare))
            .iter()
            .all(|(draw, sprite)| *draw == StreakDraw::Procedural && !*sprite),
        "without the lists the streaks are the procedural profile"
    );
}

/// `WO_CANNON_SPARKS`'s `thin_streaks` and `plasma_goo` are class 6, the round that misses: HD lists
/// the effect for the bar and its sprites, so they are sprite quads and not the white strip
/// (`docs/formats/pob.md`, "The Cannon's wall spark against the original").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_cannon_wall_spark_streaks_load_as_sprite_bars_where_the_title_lists_them() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let mut load = |effects: &oag_title::Effects| {
        crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            oag_title::engine_effects::CANNON_SPARKS_EFFECT,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };
    let streaks = |effect: &oag_fx::psys::Effect| -> Vec<(bool, bool)> {
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| {
                (
                    matches!(e.streak, StreakDraw::FarBar { .. }),
                    e.sprite.is_some(),
                )
            })
            .collect()
    };
    assert_eq!(streaks(&load(title.effects)), [(true, true), (true, true)]);
    let mut bare = *title.effects;
    bare.far_bars = &[];
    bare.sprites = &[];
    assert!(
        streaks(&load(&bare))
            .iter()
            .all(|(bar, sprite)| !*bar && !*sprite),
        "without the lists the streaks are the procedural profile"
    );
}

/// `WO_DAMAGE_MODERATE`'s `sparks` and `WO_DAMAGE_CRITICAL`'s one emitter are class 6. HD lists both
/// for the bar draw and the critical effect for its sprite, so the white block of the procedural
/// profile at the nozzle is a sprite quad; without the lists every streak is the procedural strip
/// (`docs/formats/pob.md`, "The HD hit fire").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_damage_state_streaks_load_as_sprite_bars_where_the_title_lists_them() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let dir = title.race.effect_dir_for("track");
    let mut load = |name: &'static str, effects: &oag_title::Effects| {
        crate::assets::listed_particle_effect(
            &mut archives,
            dir,
            effects,
            name,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };
    let streaks = |effect: &oag_fx::psys::Effect| -> Vec<(StreakDraw, bool)> {
        effect
            .emitters
            .iter()
            .filter(|e| e.render != oag_fx::psys::Render::Billboard)
            .map(|e| (e.streak, e.sprite.is_some()))
            .collect()
    };
    let mut bare = *title.effects;
    bare.far_bars = &[];
    bare.capped_bars = &[];
    bare.sprites = &[];
    for name in [
        oag_title::engine_effects::DAMAGE_MODERATE_EFFECT,
        oag_title::engine_effects::DAMAGE_CRITICAL_EFFECT,
    ] {
        let listed = streaks(&load(name, title.effects));
        assert!(!listed.is_empty(), "{name} holds a streak emitter");
        assert!(
            listed
                .iter()
                .all(|(draw, sprite)| matches!(draw, StreakDraw::FarBar { .. }) && *sprite),
            "{name}: {listed:?}"
        );
        assert!(
            streaks(&load(name, &bare))
                .iter()
                .all(|(draw, sprite)| *draw == StreakDraw::Procedural && !*sprite),
            "{name}: without the lists the streaks are the procedural profile"
        );
    }
}

/// The EMP's `SPARKS` author no speed and move only by their noise force (modifier type
/// `0x11`): HD lists the effect, so it loads with the force on and the sparks drawn as HD's
/// bar; without the list the force stays off (`ps3-hdfury-eu/detonator-emp.md`, "The grey
/// rows were sparks that never moved").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn the_emp_sparks_feel_their_noise_force_only_where_the_title_lists_it() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("HD opens");
    let title: &Title = oag_hd::TITLE;
    let name = oag_title::engine_effects::DETONATOR_EMP_EFFECT;
    let dir = title.race.effect_dir_for("track");
    let load = |archives: &mut oag_assets::Archives, effects: &oag_title::Effects| {
        crate::assets::listed_particle_effect(
            archives,
            dir,
            effects,
            name,
            false,
            title.effects.colour_walk,
            title.effects,
        )
        .expect("the effect loads")
        .0
    };
    let listed = load(&mut archives, title.effects);
    assert_eq!(oag_hd::TITLE.effects.turbulence, [name]);
    let sparks = listed
        .emitters
        .iter()
        .find(|e| e.name == "SPARKS")
        .expect("the wave carries SPARKS");
    assert_eq!(sparks.speed_per_tick, (0.0, 0.0));
    let force = sparks.turbulence.expect("SPARKS authors modifier 0x11");
    assert!(force.on);
    assert_eq!(force.frequency, [0.3, 0.1, 0.3]);
    assert_eq!(force.amplitude, [0.1, 0.1, 0.1]);
    assert!(force.timed && !force.on_position);
    assert_eq!(sparks.streak, StreakDraw::FarBar { aspect: 1.0 });
    let mut unlisted_effects = *title.effects;
    unlisted_effects.turbulence = &[];
    assert!(!load(&mut archives, &unlisted_effects).has_turbulence());
}

/// A Rocket that reaches a craft plays HD's `WO_ROCKET_EXPLO` with the disc's own
/// sprites, every one of the twelve on the particle sheet.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn a_forced_rocket_hit_plays_the_craft_blast_with_its_sprites() {
    use oag_gameplay::input::{Button, Input};
    use oag_gameplay::{InputSnapshot, PlayerInputs};

    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading an HD race");
    let mut race = crate::Race::start(loaded.setup, loaded.view, loaded.modules);
    let held = |before: u32, now: u32| {
        let mut buttons = Input::new();
        buttons.begin_frame(before);
        buttons.begin_frame(now);
        PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::new()
        })
    };
    for _ in 0..oag_race::COUNTDOWN_TICKS + 10 {
        race.tick(&held(0, 0));
    }
    race.core.sim.world.ships[0].pickup.weapon = Some(oag_tables::weapons::Weapon::Rocket);
    race.tick(&held(0, Button::Square.bit()));
    for _ in 0..3 {
        race.tick(&held(0, 0));
    }
    let blast = race
        .effect_for_tests(oag_title::Trigger::CraftBlast)
        .expect("HD loads the craft blast");
    assert_eq!(race.view.stage.alive_of_effect(&blast), 0, "no blast yet");
    assert_eq!(
        blast.emitters.len(),
        15,
        "WO_ROCKET_EXPLO's twelve emitters and its three root templates"
    );
    for spec in &blast.emitters {
        assert!(spec.sprite.is_some(), "{} has no sprite", spec.name);
    }
    assert_eq!(
        blast.unplaced_sprites().collect::<Vec<_>>(),
        Vec::<&str>::new()
    );
    let before = race.core.sim.world.ships[1].physics.shield;
    assert!(race.core.sim.force_rocket_hit(1), "a Rocket is in flight");
    for _ in 0..3 {
        race.tick(&held(0, 0));
    }
    assert!(
        race.core.sim.world.ships[1].physics.shield < before,
        "rival 1 took no damage"
    );
    assert!(
        race.view.stage.alive_of_effect(&blast) > 0,
        "the craft blast is not playing"
    );
    check_hds_flipbooks_walk(&race, &blast);
    check_a_forced_shot_stands_the_players_bomb_where_asked(&mut race, &held);
}

/// `--force-shot-at` moves the player's own laid Bomb, and moves nothing when the player has
/// no weapon out.
fn check_a_forced_shot_stands_the_players_bomb_where_asked(
    race: &mut crate::Race,
    held: &dyn Fn(u32, u32) -> oag_gameplay::PlayerInputs,
) {
    use oag_gameplay::input::Button;
    let player = race.core.player_slot();
    let own = |race: &crate::Race| {
        race.core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .filter(|shot| shot.kind.is_some() && usize::from(shot.owner) == player)
            .map(|shot| shot.position)
            .collect::<Vec<_>>()
    };
    for _ in 0..1200 {
        if own(race).is_empty() {
            break;
        }
        race.tick(&held(0, 0));
    }
    assert!(own(race).is_empty(), "the Rocket's own shots have retired");
    let point = oag_core::math::Vec3::new(12.0, -34.0, 56.0);
    assert!(!race.core.sim.force_shot_at(player, point), "nothing out");
    race.core.sim.world.ships[player].pickup.weapon = Some(oag_tables::weapons::Weapon::Bomb);
    race.tick(&held(0, Button::Square.bit()));
    for _ in 0..5 {
        race.tick(&held(0, 0));
    }
    let laid = own(race);
    assert!(!laid.is_empty(), "the Bomb is on the road");
    assert!(race.core.sim.force_shot_at(player, point), "a Bomb is out");
    assert_eq!(own(race).first(), Some(&point));
}

/// HD's update walks its flipbooks: the craft blast's root over its life, the wall blast's
/// root at its rate from a frame in `0..=10`, held on the last cell
/// (`docs/ghidra/functions/ps3-hdfury-eu/particle-render.md`, "The atlas frame"). The craft
/// blast's `trail` alone is also drawn smaller the later in its run a particle is born
/// ("The per-particle size multiplier").
fn check_hds_flipbooks_walk(race: &crate::Race, craft: &oag_fx::psys::Effect) {
    use oag_fx::psys::frames::FrameAdvance;
    assert_eq!(craft.emitters[0].frames, FrameAdvance::OverLife);
    let ramped: Vec<_> = craft
        .emitters
        .iter()
        .filter_map(|spec| Some((spec.name.as_str(), spec.size_ramp?)))
        .collect();
    assert_eq!(ramped, [("trail", (0.2, 1.0))]);
    let wall = race
        .effect_for_tests(oag_title::Trigger::TrackBlast)
        .expect("HD loads the wall blast");
    let root = &wall.emitters[0];
    assert!(
        matches!(root.frames, FrameAdvance::Rate(_)),
        "{:?}",
        root.frames
    );
    assert_eq!(
        root.frame_range.map(|range| (range.spawn, range.hold)),
        Some(((0, 10), (31, 31)))
    );
}

/// HD, 2048 and Omega ship `WO_SHIP_COLL_SPARK_DAMAGE` with the same draw classes: the smoke
/// puffs a camera-facing quad (render mode 2), the bright spark class 6 (mode 5, aspect 3.0), `bits`
/// class 7 (mode 6) and, on HD and 2048 only, the `_TRAIL` embers class 6 (aspect 1.0). HD lists the effect for the bar draws; 2048 and Omega
/// do not (checked, applies, not wired: neither has had a frame of its spark paired).
#[test]
#[ignore = "needs the HD disc image and the unpacked 2048 and Omega packages in data/"]
fn hd_2048_and_omega_ship_the_collision_spark_with_the_same_draw_classes() {
    let name = oag_title::engine_effects::COLLISION_SPARK_EFFECT;
    let sources = [
        (
            "HD",
            oag_testdata::exact("data/images/hdfury-ps3-eu-dec.iso"),
            oag_hd::TITLE,
        ),
        (
            "2048",
            oag_testdata::exact("data/extracted/vita/PCSF00007"),
            oag_2048::TITLE,
        ),
        (
            "Omega",
            oag_testdata::exact("data/extracted/ps4"),
            oag_omega::TITLE,
        ),
    ];
    for (label, source, title) in sources {
        let Some(source) = source else {
            continue;
        };
        let source = source.display().to_string();
        let mut archives = match label {
            "HD" => oag_hd::open(&source),
            "2048" => oag_2048::open(&source),
            _ => oag_omega::open(&source),
        }
        .expect("the source opens");
        let dir = title.race.effect_dir_for("track");
        let path = oag_fx::psys::effect_path_in(dir, name);
        let blob = archives
            .read_name(&path)
            .unwrap_or_else(|why| panic!("{label}: {path}: {why}"));
        let system = oag_pob::ParticleSystem::parse(&blob).expect("parses");
        let emitters = system.emitters(&blob).expect("walks");
        let modes: Vec<(String, u32, f32)> = emitters
            .iter()
            .map(|e| (e.name.clone(), e.render_mode, e.aspect))
            .collect();
        let mut want = vec![
            ("WO_SHIP_COLL_SPARK_DAMAGE".to_string(), 2, 1.0),
            ("WO_SHIP_COLL_SPARK".to_string(), 5, 3.0),
            ("bits".to_string(), 6, 1.0),
        ];
        // Omega's file has no `_TRAIL` ember emitter.
        if label != "Omega" {
            want.push(("WO_SHIP_COLL_SPARK_TRAIL".to_string(), 5, 1.0));
        }
        assert_eq!(modes, want, "{label}");
    }
}
