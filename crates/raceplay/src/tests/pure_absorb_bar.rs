//! Pure's absorb burst and collision spark draw as the PSP engine's pool bar (and the spark's debris
//! as its capped bar), wide and soft, where every other source's streak without a recovered draw
//! stays the procedural 1 to 2 px line. Its two
//! sprite templates, `ring1` and `glow`, stay muted on Pure until the burst's spawn pattern is read,
//! and play when an effect is loaded with [`Kept::templates`]
//! (`docs/rendering/weapon-absorb-pairs.md`, "Pure: the burst's streak draw").

use oag_core::Rng;
use oag_core::math::Vec3;
use oag_fx::psys::streak::{Kept, KeptBar, StreakDraw};
use oag_fx::psys::{System, TICK_HZ};
use oag_title::Title;
use oag_title::engine_effects::{
    ABSORB_EFFECT, COLLISION_SPARK_EFFECT, NO_DAMAGE_COLLISION_SPARK_EFFECT, PLASMA_FLARE_EFFECT,
};

use crate::assets::{listed_particle_effect, particle_effect};

#[test]
fn only_pure_lists_effects_for_the_pool_and_capped_bars() {
    for title in [
        oag_pulse::TITLE,
        oag_hd::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ] {
        assert!(title.effects.pool_bars.is_empty(), "{}", title.name);
    }
    // HD lists its Plasma head and wind-up for their templates (`hd_effect_sprites`), and HD,
    // 2048 and Omega the Rocket craft blast (`near_law`).
    assert!(oag_pulse::TITLE.effects.templates.is_empty());
    assert_eq!(
        oag_pure::TITLE.effects.pool_bars,
        [
            ABSORB_EFFECT,
            COLLISION_SPARK_EFFECT,
            NO_DAMAGE_COLLISION_SPARK_EFFECT,
            PLASMA_FLARE_EFFECT
        ]
    );
    assert_eq!(
        oag_pure::TITLE.effects.capped_bars,
        [COLLISION_SPARK_EFFECT]
    );
    assert!(oag_pure::TITLE.effects.templates.is_empty());
    assert!(oag_pure::TITLE.effects.names().contains(&ABSORB_EFFECT));
    for title in [
        oag_pulse::TITLE,
        oag_hd::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ] {
        assert!(!title.effects.pool_bars.contains(&COLLISION_SPARK_EFFECT));
    }
}

/// How the burst is loaded: as Pure's own table loads it, with nothing kept, or with the templates kept.
#[derive(Clone, Copy)]
enum Load {
    Table,
    Plain,
    WithTemplates,
}

fn absorb_burst(title: &Title, load: Load) -> Option<oag_fx::psys::Effect> {
    pure_effect(title, ABSORB_EFFECT, load)
}

fn pure_effect(title: &Title, name: &'static str, load: Load) -> Option<oag_fx::psys::Effect> {
    let image = oag_testdata::image("pure-psp-usa.chd")?;
    let mut archives = oag_pure::open(&image.display().to_string()).expect("Pure opens");
    let dir = title.race.effect_dir_for("");
    let kept = |kept| {
        particle_effect(
            &mut archives_for(&image),
            dir,
            name,
            false,
            false,
            false,
            kept,
        )
    };
    let (effect, _) = match load {
        Load::Table => listed_particle_effect(
            &mut archives,
            dir,
            title.effects,
            name,
            false,
            title.effects.colour_walk,
            title.effects,
        ),
        Load::Plain => kept(Kept::NONE),
        Load::WithTemplates => kept(Kept {
            bar: KeptBar::Mean,
            templates: true,
            flipbooks: false,
            size_ramps: false,
            stepped_size: false,
            rolled_quads: false,
            capped: false,
        }),
    }
    .expect("the burst loads");
    Some(effect)
}

fn archives_for(image: &std::path::Path) -> oag_assets::Archives {
    oag_pure::open(&image.display().to_string()).expect("Pure opens")
}

/// `WO_WEAPON_ABSORB.POB` on Pure holds the streak emitter and two template billboards, `ring1` and `glow`.
/// Loaded by Pure's table the streak is the pool bar with its own `res+0x4c8` aspect (2.0) and its embedded
/// sprite placed, and the templates stay muted; dropping the table's entry puts the thin procedural line back;
/// asking for the templates keeps their emission, their roll and their sprite, which is what a title listing
/// them in `Effects::templates` gets.
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn pure_loads_its_absorb_burst_as_the_pool_bar_and_can_play_its_templates() {
    let Some(table) = absorb_burst(oag_pure::TITLE, Load::Table) else {
        return;
    };
    let names: Vec<&str> = table.emitters.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, [ABSORB_EFFECT, "ring1", "glow"]);
    let streak = &table.emitters[0];
    assert_eq!(streak.streak, StreakDraw::Bar { aspect: 2.0 });
    assert!(streak.sprite.is_some(), "the file's own sprite is read");
    for template in &table.emitters[1..] {
        assert_eq!(template.per_emission, (0, 0), "{} is muted", template.name);
    }

    let plain = absorb_burst(oag_pure::TITLE, Load::Plain).expect("same image");
    assert!(
        plain
            .emitters
            .iter()
            .all(|e| e.streak == StreakDraw::Procedural)
    );

    let played = absorb_burst(oag_pure::TITLE, Load::WithTemplates).expect("same image");
    assert_eq!(played.emitters[0].streak, StreakDraw::Bar { aspect: 2.0 });
    for template in &played.emitters[1..] {
        assert!(template.template, "{}", template.name);
        assert_ne!(template.per_emission, (0, 0), "{} emits", template.name);
        assert!(template.rotation.is_some(), "{} rolls", template.name);
        assert!(
            template.sprite.is_some(),
            "{} has its own sprite",
            template.name
        );
        assert_eq!(template.streak, StreakDraw::Procedural, "{}", template.name);
    }

    // Played, the templates are what is drawn on the first tick besides the streak's own spawn.
    let alive = |effect: &oag_fx::psys::Effect| {
        let mut system = System::new();
        system.ignite(effect, Vec3::ZERO, 1.0);
        system.advance(effect, 1.0 / TICK_HZ, Vec3::ZERO, Vec3::Y, &mut Rng::new(1));
        system.alive_count()
    };
    assert_eq!(alive(&played), alive(&table) + 2);
}

/// `WO_SHIP_COLL_SPARK_DAMAGE.POB` authors two class-6 emitters (the spark and its trail) and one
/// class-7 (`bits`); `WO_SHIP_COLL_SPARK_NODAMAGE.POB` the two class-6 alone. Loaded by Pure's table
/// the class-6 pair is the pool bar and the class-7 the capped bar, as a wall scrape's GE list draws
/// them (six and ten vertices a particle); the plain load, and any title that does not list the
/// effect, keeps every one procedural.
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn pure_loads_its_collision_spark_streaks_as_the_pool_and_capped_bars() {
    let Some(table) = pure_effect(oag_pure::TITLE, COLLISION_SPARK_EFFECT, Load::Table) else {
        return;
    };
    let draws: Vec<StreakDraw> = table
        .emitters
        .iter()
        .map(|e| e.streak)
        .filter(|draw| *draw != StreakDraw::Procedural)
        .collect();
    let bars = draws
        .iter()
        .filter(|draw| matches!(draw, StreakDraw::Bar { .. }))
        .count();
    let capped = draws
        .iter()
        .filter(|draw| matches!(draw, StreakDraw::Capped { .. }))
        .count();
    assert_eq!((bars, capped), (2, 1), "{draws:?}");

    let plain =
        pure_effect(oag_pure::TITLE, COLLISION_SPARK_EFFECT, Load::Plain).expect("same image");
    assert!(
        plain
            .emitters
            .iter()
            .all(|e| e.streak == StreakDraw::Procedural)
    );

    let undamaged = pure_effect(
        oag_pure::TITLE,
        NO_DAMAGE_COLLISION_SPARK_EFFECT,
        Load::Table,
    )
    .expect("same image");
    let bars = undamaged
        .emitters
        .iter()
        .filter(|e| matches!(e.streak, StreakDraw::Bar { .. }))
        .count();
    assert_eq!(bars, 2);
    assert!(
        undamaged
            .emitters
            .iter()
            .all(|e| !matches!(e.streak, StreakDraw::Capped { .. }))
    );
}

/// `WO_PLASMA_HEAD.POB` authors one class-6 emitter (the head's arcs): Pure's table loads it as the pool
/// bar; the plain load keeps it procedural.
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn pure_loads_its_plasma_head_arcs_as_the_pool_bar() {
    let Some(table) = pure_effect(oag_pure::TITLE, PLASMA_FLARE_EFFECT, Load::Table) else {
        return;
    };
    let bars = table
        .emitters
        .iter()
        .filter(|e| matches!(e.streak, StreakDraw::Bar { .. }))
        .count();
    assert_eq!(bars, 1);
    let plain = pure_effect(oag_pure::TITLE, PLASMA_FLARE_EFFECT, Load::Plain).expect("same image");
    assert!(
        plain
            .emitters
            .iter()
            .all(|e| e.streak == StreakDraw::Procedural)
    );
}
