//! Which `.pob` effects draw their streak emitters (draw classes 6 and 7) on the procedural
//! white profile, per title, through the race loader's own entry point.
//!
//! **A sweep, not a gate:** `#[ignore]`d and a no-op unless `OAG_SWEEP` is set. It needs the HD
//! disc image, the unpacked 2048 and Omega packages, and the Pure and Pulse PS2 images.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_SWEEP_OUT=<file.tsv> cargo nextest run -p oag-raceplay \
//!     --run-ignored only --no-capture streak_census
//! ```
//!
//! Every effect the source's archives carry under the title's effect directory is loaded twice
//! with `assets::particle_effect`: once untouched (a source that keeps every Pulse PSP law), to
//! read each emitter's authored draw class, and once as the race loader loads it
//! (`assets::listed_particle_effect` with the title's own lists), to read what the class comes to.
//! A row is one effect; `docs/formats/pob.md`, "Streak emitters on the procedural profile",
//! reads the result.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use oag_assets::{Archives, Container};
use oag_fx::psys::{
    self,
    streak::{Kept, StreakDraw},
};
use oag_title::{Title, Trigger};

/// What a player sees an effect on, and how often: the rank the sweep sorts by (lower first).
/// 0 is a contact or a circuit's own placement, in every race and mode; 1 is what a weapon hit or
/// a pickup leaves on a craft; 2 a weapon in flight or detonating, fired many times a race; 3 a
/// wreck, which a race has rarely; 4 an effect no trigger plays.
fn exposure(trigger: Trigger) -> (u8, &'static str) {
    use Trigger as T;
    match trigger {
        T::CollisionSpark | T::CollisionSparkNoDamage => (0, "a wall or ship contact"),
        T::TrailHitship | T::TrailHitshipRed => (0, "flying through an engine trail"),
        T::EngineFlare => (0, "a craft's engine flare"),
        T::MagstripSparks | T::MagstripZone => (0, "a craft over a magstrip"),
        T::WaterTail => (0, "a craft over water"),
        T::HitSpark | T::WeaponSpark | T::LeachHitSpark => (1, "a weapon hit on a craft"),
        T::DamageMild | T::DamageModerate | T::DamageCritical => {
            (1, "a struck craft's damage smoke and fire")
        }
        T::ShieldAbsorb => (1, "absorbing a pickup"),
        T::WreckNode
        | T::WreckSparks
        | T::WreckExplosion
        | T::ZoneWreckExplosion
        | T::WreckBigNode
        | T::WreckDebris
        | T::WreckSmoke
        | T::WreckPlume
        | T::DebrisFire => (3, "a craft being destroyed"),
        T::RocketFlare
        | T::MissileFlare
        | T::PlasmaFlare
        | T::PlasmaBlast
        | T::PlasmaLightningExpand
        | T::PlasmaLightningCollapse
        | T::PlasmaCharging
        | T::PlasmaLaunch
        | T::ShurikenFlare
        | T::ShurikenTrail
        | T::ShurikenBounce
        | T::ShurikenExpire
        | T::TrackBlast
        | T::CraftBlast
        | T::MissileExplo
        | T::MissileBounce
        | T::MineExplo
        | T::BombSmokering
        | T::BombGlow
        | T::BombGlowFast
        | T::MineGlow
        | T::MineGlowFast
        | T::DisruptorHead
        | T::DisruptorExplo
        | T::DisruptorLaunch
        | T::BombRays
        | T::CannonSparks
        | T::CannonCasing
        | T::CannonSuperCasing
        | T::DetonatorMineExploDead
        | T::DetonatorMineExplo
        | T::DetonatorBombExplo
        | T::DetonatorCannonSparks
        | T::DetonatorEmp
        | T::Quake
        | T::RepulserBlast
        | T::Repulser
        | T::LeachbeamEnergy
        | T::LeachbeamCharging
        | T::LeachbeamAbsorb
        | T::LeachbeamBall
        | T::LeachbeamLaunch
        | T::LeachbeamHitTarget
        | T::LeachbeamBreak => (2, "a weapon in flight or detonating"),
    }
}

/// One loaded effect, as counted.
#[derive(Default)]
struct Row {
    dir: String,
    name: String,
    triggers: Vec<String>,
    /// Where each trigger's entry came from, in the same order.
    origins: Vec<String>,
    scenery: bool,
    tier: u8,
    sees: String,
    /// Own class 6 and class 7 emitters (templates are separate).
    own6: usize,
    own7: usize,
    /// What they come to after the title's lists.
    procedural6: usize,
    procedural7: usize,
    far6: usize,
    pool6: usize,
    capped7: usize,
    /// A far bar whose sprite did not read: its fill is still the procedural profile.
    far6_no_sprite: usize,
    /// A class 6 sprite template, and whether the title plays this effect's templates.
    template6: usize,
    templates_played: bool,
    in_far: bool,
    in_pool: bool,
    in_capped: bool,
    in_sprites: bool,
    /// The title draws every effect by Pulse's PSP laws, so the lists do not apply.
    exempt: bool,
    refused: Option<String>,
    /// Each emitter: its name, and for a streak its authored class and what it came to.
    emitters: Vec<String>,
}

impl Row {
    fn white(&self) -> usize {
        self.procedural6 + self.procedural7 + self.far6_no_sprite
    }
}

fn effect_names(archives: &mut Archives, title: &Title, dir: &str) -> Vec<&'static str> {
    let wanted: std::collections::BTreeSet<String> = title
        .effects
        .names()
        .into_iter()
        .chain(oag_title::engine_effects::WEATHER_EFFECTS.iter().copied())
        .map(str::to_string)
        .collect();
    let prefix = dir.replace('\\', "/").to_ascii_lowercase();
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let containers = std::iter::once(&mut archives.data)
        .chain(archives.patch.iter_mut())
        .chain(archives.fe.iter_mut())
        .chain(archives.extra.iter_mut())
        .chain(archives.packs.iter_mut());
    for container in containers {
        match container {
            Container::Psarc(archive) => {
                for path in archive.paths() {
                    let lower = path.replace('\\', "/").to_ascii_lowercase();
                    let lower = lower.trim_start_matches('/');
                    let Some(rest) = lower.strip_prefix(&prefix.to_ascii_lowercase()) else {
                        continue;
                    };
                    let Some(stem) = rest.trim_start_matches('/').strip_suffix(".pob") else {
                        continue;
                    };
                    if stem.contains('/') {
                        continue;
                    }
                    let canonical = wanted
                        .iter()
                        .find(|w| w.eq_ignore_ascii_case(stem))
                        .cloned()
                        .unwrap_or_else(|| stem.to_string());
                    found.entry(stem.to_string()).or_insert(canonical);
                }
            }
            Container::Wad(archive) => {
                for index in 0..archive.directory().entries.len() {
                    let Ok(head) = archive.peek(index, 4) else {
                        continue;
                    };
                    if !oag_pob::looks_like_particle_system(&head) {
                        continue;
                    }
                    let blob = archive.read(index).expect("a blob reads");
                    let system = oag_pob::ParticleSystem::parse(&blob).expect("a blob parses");
                    found
                        .entry(system.name.to_ascii_lowercase())
                        .or_insert(system.name);
                }
            }
        }
    }
    found
        .into_values()
        .map(|name| &*Box::leak(name.into_boxed_str()))
        .collect()
}

fn census_one(
    archives: &mut Archives,
    title: &'static Title,
    dir: &str,
    name: &'static str,
    wired: &BTreeMap<&'static str, Vec<Trigger>>,
) -> Row {
    let platform = archives.layout.platform;
    let effects = title.effects;
    let mut row = Row {
        dir: dir.to_string(),
        name: name.to_string(),
        scenery: effects.scenery.contains(&name),
        in_far: effects.far_bars.contains(&name),
        in_pool: effects.pool_bars.contains(&name),
        in_capped: effects.capped_bars.contains(&name),
        in_sprites: effects.sprites.contains(&name),
        templates_played: effects.templates.contains(&name),
        exempt: title.looks.particle_laws.applies(platform)
            || (title.looks.circuit_weather.applies(platform)
                && oag_title::engine_effects::WEATHER_EFFECTS.contains(&name)),
        tier: 4,
        sees: "nothing: no trigger wired".to_string(),
        ..Row::default()
    };
    if let Some(triggers) = wired.get(name) {
        row.triggers = triggers.iter().map(|t| format!("{t:?}")).collect();
        row.origins = triggers
            .iter()
            .filter_map(|t| title.effects.on(*t))
            .map(|spec| match spec.origin {
                oag_title::Origin::Measured => "measured".to_string(),
                oag_title::Origin::InheritedFrom(from) => format!("inherited from {from}"),
                oag_title::Origin::Chosen => "chosen".to_string(),
            })
            .collect();
        let (tier, sees) = triggers
            .iter()
            .map(|t| exposure(*t))
            .min_by_key(|(tier, _)| *tier)
            .expect("a wired effect has a trigger");
        row.tier = tier;
        row.sees = sees.to_string();
    } else if row.scenery {
        row.tier = 0;
        row.sees = "circuit scenery or weather".to_string();
    }
    // The authored classes: every Pulse PSP law kept.
    let raw = crate::assets::particle_effect(archives, dir, name, true, false, false, Kept::NONE);
    let (raw, _) = match raw {
        Ok(loaded) => loaded,
        Err(why) => {
            row.refused = Some(why);
            return row;
        }
    };
    for spec in raw.emitters.iter().filter(|e| !e.template) {
        match spec.streak {
            StreakDraw::Bar { .. } => row.own6 += 1,
            StreakDraw::Capped { .. } => row.own7 += 1,
            _ => {}
        }
    }
    row.template6 = raw
        .emitters
        .iter()
        .filter(|e| e.template && matches!(e.streak, StreakDraw::Wedge))
        .count();
    if row.exempt {
        row.pool6 = row.own6;
        row.capped7 = row.own7;
        return row;
    }
    let walk = effects.colour_walk;
    let loaded =
        crate::assets::listed_particle_effect(archives, dir, effects, name, false, walk, effects);
    let (loaded, _) = match loaded {
        Ok(loaded) => loaded,
        Err(why) => {
            row.refused = Some(why);
            return row;
        }
    };
    for (spec, authored) in loaded
        .emitters
        .iter()
        .zip(raw.emitters.iter())
        .filter(|(_, authored)| !authored.template)
    {
        row.emitters.push(match (authored.streak, spec.streak) {
            (StreakDraw::Bar { .. }, StreakDraw::FarBar { .. }) => {
                format!("{}[c6 far bar]", authored.name)
            }
            (StreakDraw::Bar { .. }, StreakDraw::Bar { .. }) => {
                format!("{}[c6 pool bar]", authored.name)
            }
            (StreakDraw::Bar { .. }, _) => format!("{}[c6 WHITE]", authored.name),
            (StreakDraw::Capped { .. }, StreakDraw::Capped { .. }) => {
                format!("{}[c7 capped]", authored.name)
            }
            (StreakDraw::Capped { .. }, _) => format!("{}[c7 WHITE]", authored.name),
            _ => authored.name.clone(),
        });
        match (authored.streak, spec.streak) {
            (StreakDraw::Bar { .. }, StreakDraw::FarBar { .. }) => {
                row.far6 += 1;
                if spec.sprite.is_none() {
                    row.far6_no_sprite += 1;
                }
            }
            (StreakDraw::Bar { .. }, StreakDraw::Bar { .. }) => row.pool6 += 1,
            (StreakDraw::Bar { .. }, _) => row.procedural6 += 1,
            (StreakDraw::Capped { .. }, StreakDraw::Capped { .. }) => row.capped7 += 1,
            (StreakDraw::Capped { .. }, _) => row.procedural7 += 1,
            _ => {}
        }
    }
    row
}

fn wired_by_effect(
    title: &Title,
    platform: oag_disc::Platform,
) -> BTreeMap<&'static str, Vec<Trigger>> {
    let mut wired: BTreeMap<&'static str, Vec<Trigger>> = BTreeMap::new();
    for trigger in Trigger::ALL {
        let gated_off = matches!(trigger, Trigger::TrailHitship | Trigger::TrailHitshipRed)
            && !title.effects.trail_hits_native;
        if let Some(spec) = title.effects.on(trigger)
            && spec.on.applies(platform)
            && !gated_off
        {
            wired.entry(spec.effect).or_default().push(trigger);
        }
    }
    wired
}

struct Source {
    label: &'static str,
    title: &'static Title,
    path: &'static str,
    open: fn(&str) -> oag_assets::Result<Archives>,
    /// The race's effect directories (`Title::race.effect_dir_for` by circuit).
    dirs: &'static [&'static str],
}

const SOURCES: &[Source] = &[
    Source {
        label: "HD/Fury",
        title: oag_hd::TITLE,
        path: "data/images/hdfury-ps3-eu-dec.iso",
        open: oag_hd::open,
        dirs: &[r"Data\Psys"],
    },
    Source {
        label: "2048",
        title: oag_2048::TITLE,
        path: "data/extracted/vita/PCSF00007",
        open: oag_2048::open,
        dirs: &[r"Data\Particles2048"],
    },
    Source {
        label: "Omega",
        title: oag_omega::TITLE,
        path: "data/extracted/ps4",
        open: oag_omega::open,
        dirs: &[r"Data\particles", r"Data\particles2048"],
    },
    Source {
        label: "Pure EU",
        title: oag_pure::TITLE,
        path: "data/images/pure-psp-eu.chd",
        open: oag_pure::open,
        dirs: &[r"Data\Psys"],
    },
    Source {
        label: "Pure USA",
        title: oag_pure::TITLE,
        path: "data/images/pure-psp-usa.chd",
        open: oag_pure::open,
        dirs: &[r"Data\Psys"],
    },
    Source {
        label: "Pulse PS2",
        title: oag_pulse::TITLE,
        path: "data/images/pulse-ps2-eu.chd",
        open: oag_pulse::open,
        dirs: &[r"Data\Psys"],
    },
    Source {
        label: "Pulse PSP",
        title: oag_pulse::TITLE,
        path: "data/images/pulse-psp-usa.chd",
        open: oag_pulse::open,
        dirs: &[r"Data\Psys"],
    },
];

/// `(label, effects, refused by name, effects with class 6 or 7 emitters, effects still on the
/// procedural profile)`: the counts the sweep found on the user's own images. A moved number is a
/// new effect or a list edit, and wants the table read again.
const EXPECTED: &[(&str, usize, usize, usize, usize)] = &[
    ("HD/Fury", 84, 1, 69, 41),
    ("2048", 100, 2, 51, 41),
    ("Omega", 209, 4, 115, 82),
    ("Pure EU", 37, 0, 13, 8),
    ("Pure USA", 37, 0, 13, 8),
    ("Pulse PS2", 44, 0, 24, 0),
    ("Pulse PSP", 35, 0, 22, 0),
];

/// HD's effects that are all streaks and sit in no list: the `SPRITES` doc comment's own account
/// (`crates/hd/src/effects.rs`), which the sweep has to find on the profile.
const HD_ALL_STREAK_UNLISTED: &[&str] = &[
    "WO_REPULSER",
    "WO_LEACHBEAM_ENERGY",
    "WO_LEACHBEAM_CHARGING",
    "WO_BLUE_WELDER",
];

fn header() -> String {
    [
        "source",
        "dir",
        "effect",
        "tier",
        "sees",
        "triggers",
        "origins",
        "scenery",
        "own6",
        "own7",
        "white6",
        "white7",
        "far6",
        "far6_no_sprite",
        "pool6",
        "capped7",
        "template6",
        "templates_played",
        "in_far",
        "in_pool",
        "in_capped",
        "in_sprites",
        "exempt",
        "refused",
        "emitters",
    ]
    .join("\t")
}

fn line(source: &str, row: &Row) -> String {
    let mut out = String::new();
    let cells: Vec<String> = vec![
        source.to_string(),
        row.dir.clone(),
        row.name.clone(),
        row.tier.to_string(),
        row.sees.clone(),
        row.triggers.join(","),
        row.origins.join(","),
        row.scenery.to_string(),
        row.own6.to_string(),
        row.own7.to_string(),
        row.procedural6.to_string(),
        row.procedural7.to_string(),
        row.far6.to_string(),
        row.far6_no_sprite.to_string(),
        row.pool6.to_string(),
        row.capped7.to_string(),
        row.template6.to_string(),
        row.templates_played.to_string(),
        row.in_far.to_string(),
        row.in_pool.to_string(),
        row.in_capped.to_string(),
        row.in_sprites.to_string(),
        row.exempt.to_string(),
        row.refused.clone().unwrap_or_default(),
        row.emitters.join(", "),
    ];
    write!(out, "{}", cells.join("\t")).expect("a string writes");
    out
}

#[test]
#[ignore = "a sweep: needs the discs, and OAG_SWEEP set"]
fn streak_census() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let mut table = vec![header()];
    let mut blobs: Blobs = BTreeMap::new();
    for source in SOURCES {
        let Some(path) = oag_testdata::exact(source.path) else {
            println!("{}: {} is not here, skipped", source.label, source.path);
            continue;
        };
        let mut archives = (source.open)(&path.display().to_string())
            .unwrap_or_else(|why| panic!("{}: {why}", source.label));
        let platform = archives.layout.platform;
        let wired = wired_by_effect(source.title, platform);
        let (mut found, mut refused, mut with_streaks, mut white) = (0, 0, 0, 0);
        let mut white_names: Vec<&str> = Vec::new();
        for dir in source.dirs {
            for name in effect_names(&mut archives, source.title, dir) {
                let row = census_one(&mut archives, source.title, dir, name, &wired);
                if row.white() > 0 {
                    white_names.push(name);
                }
                found += 1;
                refused += usize::from(row.refused.is_some());
                with_streaks += usize::from(row.own6 + row.own7 > 0);
                white += usize::from(row.white() > 0);
                table.push(line(source.label, &row));
            }
        }
        if source.label == "HD/Fury" {
            for name in HD_ALL_STREAK_UNLISTED {
                assert!(
                    white_names.contains(name),
                    "{name} is not on the white profile"
                );
            }
            assert!(
                !white_names.contains(&"WO_SHIP_COLL_SPARK_DAMAGE"),
                "the collision spark is listed for the far bar"
            );
        }
        let want = EXPECTED
            .iter()
            .find(|row| row.0 == source.label)
            .unwrap_or_else(|| panic!("{}: no expected counts", source.label));
        assert_eq!(
            (found, refused, with_streaks, white),
            (want.1, want.2, want.3, want.4),
            "{}: effects, refused, with streaks, white",
            source.label
        );
        if let Some(sides) = compared_dirs(source) {
            for dir in sides {
                for name in hd_listed() {
                    let Ok(blob) = archives.read_name(&psys::effect_path_in(dir, name)) else {
                        continue;
                    };
                    let key = (source.label, dir.to_string(), name);
                    blobs.insert(key, blob);
                }
            }
        }
        println!(
            "{}: {found} effect(s), {refused} refused by name, {with_streaks} with class 6 or 7 \
             emitters, {white} still on the procedural profile",
            source.label
        );
    }
    print!("{}", lineage_report(&blobs));
    let text = table.join("\n");
    match std::env::var_os("OAG_SWEEP_OUT") {
        Some(out) => std::fs::write(out, text).expect("the table writes"),
        None => println!("{text}"),
    }
}

/// `(source label, effect directory, effect name)` to its `.pob` bytes.
type Blobs = BTreeMap<(&'static str, String, &'static str), Vec<u8>>;

/// Every effect HD draws a streak of, by its own two lists.
fn hd_listed() -> std::collections::BTreeSet<&'static str> {
    let effects = oag_hd::TITLE.effects;
    effects
        .far_bars
        .iter()
        .chain(effects.capped_bars)
        .copied()
        .collect()
}

/// The directories of a source whose copy of an HD effect is compared with HD's.
fn compared_dirs(source: &Source) -> Option<&'static [&'static str]> {
    ["HD/Fury", "2048", "Omega"]
        .contains(&source.label)
        .then_some(source.dirs)
}

/// The named fields of two emitter records that differ, never their values.
fn emitter_differences(
    ours: (&oag_pob::ParticleSystem, &[u8], &oag_pob::Emitter),
    theirs: (&oag_pob::ParticleSystem, &[u8], &oag_pob::Emitter),
) -> Vec<String> {
    let (a, b) = (ours.2, theirs.2);
    let mut out = Vec::new();
    macro_rules! field {
        ($($name:ident),*) => {
            $(if a.$name != b.$name {
                out.push(stringify!($name).to_string());
            })*
        };
    }
    field!(
        flags,
        duration_ticks,
        shape,
        extent,
        radius_mode,
        velocity_mode,
        speed_per_tick,
        elevation,
        azimuth,
        cone_degrees,
        lifetime_ticks,
        interval_ticks,
        per_emission,
        gravity_per_tick2,
        live_cap,
        render_mode,
        colour_mode,
        blend_class,
        colours,
        size,
        alpha,
        rotation_speed,
        stretch,
        aspect,
        distort_strength,
        colour_scale,
        near_cap,
        frame_range,
        size_span,
        frame_rate,
        emission_scale,
        playback_rate,
        child_velocity_inherit,
        child_spawn_probability,
        animated_attributes,
        attribute_animations,
        atlas_grid,
        atlas_frames,
        modifiers,
        death_child,
        particle_child
    );
    let stem = |side: &(&oag_pob::ParticleSystem, &[u8], &oag_pob::Emitter)| {
        side.0.texture_path(side.1, side.2).map(|path| {
            let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
            name.rsplit_once('.')
                .map_or(name, |(stem, _)| stem)
                .to_ascii_lowercase()
        })
    };
    if stem(&ours) != stem(&theirs) {
        out.push("texture".to_string());
    }
    if a.initial_particles.len() != b.initial_particles.len() {
        out.push("initial_particles".to_string());
    } else {
        for (x, y) in a.initial_particles.iter().zip(&b.initial_particles) {
            for each in emitter_differences((ours.0, ours.1, x), (theirs.0, theirs.1, y)) {
                out.push(format!("template {}.{each}", x.name));
            }
        }
    }
    out
}

/// One line per `(title, directory, effect)`: how its emitter records compare with HD's.
fn lineage_report(blobs: &Blobs) -> String {
    let mut out = String::new();
    let parse = |blob: &'static [u8]| {
        let system = oag_pob::ParticleSystem::parse(blob).expect("a blob parses");
        let emitters = system.emitters(blob).expect("the emitters read");
        (system, blob, emitters)
    };
    for name in hd_listed() {
        let Some(hd) = blobs
            .iter()
            .find(|((label, _, n), _)| *label == "HD/Fury" && *n == name)
        else {
            continue;
        };
        let hd = parse(Box::leak(hd.1.clone().into_boxed_slice()));
        for ((label, dir, n), blob) in blobs {
            if *n != name || *label == "HD/Fury" {
                continue;
            }
            let other = parse(Box::leak(blob.clone().into_boxed_slice()));
            let mut parts: Vec<String> = Vec::new();
            for a in &hd.2 {
                let Some(b) = other.2.iter().find(|e| e.name == a.name) else {
                    parts.push(format!("{}: HD only", a.name));
                    continue;
                };
                let found = emitter_differences((&hd.0, hd.1, a), (&other.0, other.1, b));
                parts.push(if found.is_empty() {
                    format!("{}: identical", a.name)
                } else {
                    format!("{}: {}", a.name, found.join(" "))
                });
            }
            parts.extend(
                other
                    .2
                    .iter()
                    .filter(|b| !hd.2.iter().any(|a| a.name == b.name))
                    .map(|b| format!("{}: {label} only", b.name)),
            );
            let what = parts.join("; ");
            writeln!(out, "LINEAGE {name} | {label} {dir} | {what}").expect("a string writes");
        }
    }
    out
}

/// Every `.pob` count a source's own archives carry, per archive, and every archive the title
/// ships that its mounted source does not reach, so a patch, DLC or update copy is counted too.
const ARCHIVES: &[(&str, &[&str])] = &[
    (
        "HD base",
        &[
            "data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/DATA00.PSARC",
            "data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/DATA01.PSARC",
            "data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/DATA02.PSARC",
            "data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/DATA03.PSARC",
            "data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/DATA04.PSARC",
            "data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/DATA05.PSARC",
            "data/extracted/ps3/hdfury-eu/PS3_GAME/USRDIR/DATA06.PSARC",
        ],
    ),
    (
        "HD updates, Fury (BCES00664) and PSN (NPEA00057)",
        &[
            "data/extracted/ps3-update-chain/BCES00664/installed/USRDIR/data07.psarc",
            "data/extracted/ps3-update-chain/BCES00664/installed/USRDIR/data08.psarc",
            "data/extracted/ps3-update-chain/NPEA00057/02.01/data04.psarc",
            "data/extracted/ps3-update-chain/NPEA00057/02.01/data05.psarc",
            "data/extracted/ps3-update-chain/NPEA00057/02.01/data06.psarc",
            "data/extracted/ps3-update-chain/NPEA00057/02.10/data07.psarc",
            "data/extracted/ps3-update-chain/NPEA00057/02.20/data08.psarc",
            "data/extracted/ps3-update-chain/NPEA00057/02.30/data08.psarc",
            "data/extracted/ps3-update-chain/NPEA00057/02.50/data08.psarc",
            "data/extracted/ps3/hd-psn-eu/USRDIR/data01.psarc",
            "data/extracted/ps3/hd-psn-eu/USRDIR/data02.psarc",
            "data/extracted/ps3/hd-psn-eu/USRDIR/data03.psarc",
            "data/extracted/ps3/hd-psn-eu/USRDIR/data04.psarc",
            "data/extracted/ps3/hd-psn-trial-asia/USRDIR/data01.psarc",
            "data/extracted/ps3/hd-psn-trial-asia/USRDIR/data02.psarc",
        ],
    ),
    (
        "2048 EU PCSF00007: base, patch, DLC",
        &[
            "data/extracted/vita/PCSF00007/base/PSP2/data.psarc",
            "data/extracted/vita/PCSF00007/patch-v104/PSP2/data1.psarc",
            "data/extracted/vita/PCSF00007/patch-v104/PSP2/data2.psarc",
            "data/extracted/vita/PCSF00007/dlc1/PSP2/dlc1.psarc",
            "data/extracted/vita/PCSF00007/dlc2/PSP2/dlc2.psarc",
        ],
    ),
    (
        "2048 USA PCSA00015: base, patch, DLC",
        &[
            "data/extracted/vita/PCSA00015/base/PSP2/data.psarc",
            "data/extracted/vita/PCSA00015/patch-v104/PSP2/data1.psarc",
            "data/extracted/vita/PCSA00015/patch-v104/PSP2/data2.psarc",
            "data/extracted/vita/PCSA00015/dlc1/PSP2/dlc1.psarc",
        ],
    ),
    (
        "2048 PCSF00110",
        &["data/extracted/vita/PCSF00110/base/PSP2/data.psarc"],
    ),
    (
        "Omega base and patch",
        &[
            "data/extracted/ps4/omega-eu/uroot/data00.psarc",
            "data/extracted/ps4/omega-eu/uroot/data01.psarc",
            "data/extracted/ps4/omega-eu/uroot/data02.psarc",
            "data/extracted/ps4/omega-eu/uroot/data03.psarc",
            "data/extracted/ps4/omega-eu/uroot/data04.psarc",
            "data/extracted/ps4/omega-eu-patch/uroot/data05.psarc",
            "data/extracted/ps4/omega-eu-patch/uroot/data07.psarc",
            "data/extracted/ps4/omega-eu-patch/uroot/data08.psarc",
            "data/extracted/ps4/omega-eu-patch/uroot/data09.psarc",
        ],
    ),
];

#[test]
#[ignore = "a sweep: needs the extracted packages, and OAG_SWEEP set"]
fn streak_census_archives() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let mut seen: BTreeMap<&str, std::collections::BTreeSet<String>> = BTreeMap::new();
    for (group, files) in ARCHIVES {
        let (mut total, mut not_sysp) = (0usize, 0usize);
        let mut stems = std::collections::BTreeSet::new();
        let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
        for rel in *files {
            let Some(path) = oag_testdata::exact(rel) else {
                println!("{group}: {rel} is not here, skipped");
                continue;
            };
            let mut archive =
                oag_assets::psarc::Archive::open_file(&path).expect("the archive opens");
            let pobs: Vec<String> = archive
                .paths()
                .iter()
                .filter(|p| p.to_ascii_lowercase().ends_with(".pob"))
                .cloned()
                .collect();
            for entry in &pobs {
                let blob = archive.read_path(entry).expect("the entry reads");
                if !oag_pob::looks_like_particle_system(&blob) {
                    not_sysp += 1;
                }
                let lower = entry.to_ascii_lowercase();
                let dir = lower
                    .rsplit_once('/')
                    .map_or("", |(dir, _)| dir)
                    .to_string();
                *dirs.entry(dir).or_default() += 1;
                stems.insert(lower);
            }
            println!(
                "{group}: {rel}: {} entries, {} .pob",
                archive.paths().len(),
                pobs.len()
            );
            total += pobs.len();
        }
        println!(
            "{group}: {total} .pob entries, {} distinct paths, {not_sysp} without the SYSP magic, \
             by directory {dirs:?}",
            stems.len()
        );
        // A group the title's own first group does not already hold: what a patch, a DLC or a
        // second region adds.
        let reference = match *group {
            "HD updates, Fury (BCES00664) and PSN (NPEA00057)" => Some("HD base"),
            "2048 USA PCSA00015: base, patch, DLC" | "2048 PCSF00110" => {
                Some("2048 EU PCSF00007: base, patch, DLC")
            }
            _ => None,
        };
        if let Some(reference) = reference
            && let Some(base) = seen.get(reference)
        {
            let new: Vec<&String> = stems.difference(base).collect();
            println!("{group}: {} path(s) not in {reference}: {new:?}", new.len());
        }
        seen.insert(group, stems);
    }
}
