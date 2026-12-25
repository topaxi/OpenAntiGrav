//! The server extractor: records what the races a server can offer read from a title's
//! source, and writes only that into a folder `oag-server` opens in place of the source.
//!
//! The mechanism is `oag_assets::record` (every archive byte range a load reads),
//! `oag_assets::sparse` (an archive kept as just those ranges) and
//! `oag_source::extract` (the manifest and the files). This module is the part that knows
//! what a server offers: [`offer`] reads a title's circuits, teams and speed classes from its
//! own definitions, [`plan`] turns them into the races worth loading, and [`extract`] loads
//! them under the recorder.
//!
//! # What "every race the server can offer" is
//!
//! The lobby fixes the difficulty (`elite`), control scheme and weapons (on, the room's to change) of every race
//! (`online::rooms`), so the only axes are a room's settings and each seat's team: the
//! circuit, the speed class, the mode, how many people race and with what. The plan walks
//! each axis once with the others at their defaults, then crosses classes with modes on two
//! circuits, and [`extract`] closes by loading the whole plan again from the extraction and
//! requiring the same tick-0 state hash. A read the plan missed would fail there by name
//! (`NotExtracted`), not as a wrong race.
//!
//! **Not offered, so not extracted:** downloadable content (the server mounts none: its
//! race options carry no pack directory), and the asset layers' player override.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use oag_raceplay::{Race, catalogue, catalogue::modes};
use oag_source::extract::{MANIFEST, Manifest};

use crate::online::rooms::Offered;
use crate::wire::RaceParams;

/// What a title's source offers a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// `Title::name`.
    pub title: &'static str,
    /// The source's platform.
    pub platform: String,
    /// The source's serial, if it has one.
    pub serial: Option<String>,
    /// Every raceable circuit, as the entry name a room's `track` takes.
    pub tracks: Vec<String>,
    /// The circuits a Zone race is offered on.
    pub zone_tracks: Vec<String>,
    /// Every team a person can pick.
    pub teams: Vec<String>,
    /// The hull variants the title offers on Ship Select (`oag_title::RaceDefaults`).
    pub team_variants: Option<&'static oag_title::TeamVariants>,
    /// The variants of the teams another title brought (`oag_title::RaceDefaults::guest_roster`).
    pub guest_variants: Option<&'static oag_title::TeamVariants>,
    /// The combined ids of the variants this source does not ship, left out of what a lobby
    /// accepts: a race process could not load them.
    pub absent_variants: Vec<String>,
    /// Every team the title's plugin definition declares: the pool the AI fills the grid from,
    /// which is wider than [`Self::teams`] on a title that declares craft it cannot all race
    /// (2048's HD-era roster), and drawn from by the race's seed.
    pub pool: Vec<String>,
    /// The speed classes the ordinary RACE page offers.
    pub classes: Vec<String>,
    /// The modes a room may ask for: every one that seats more than one person and whose
    /// package is mounted.
    pub modes: Vec<oag_race::Mode>,
    /// The circuits the title's race box refuses in some speed classes.
    pub class_rules: &'static [oag_title::race::ClassRule],
}

impl Offer {
    /// The combined ids of every offered team in each of its variants, those [`Self::teams`]
    /// already lists aside: what a menu or a campaign's team screen can send. A bare id (an HD
    /// ship) and a craft slot's row (2048's `feisar2048\3`) both stand for their whole team.
    fn variant_teams(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for table in [self.team_variants, self.guest_variants]
            .into_iter()
            .flatten()
        {
            for team in &self.teams {
                let base = table
                    .teams
                    .iter()
                    .find(|base| base.eq_ignore_ascii_case(team))
                    .copied()
                    .or_else(|| table.split_ignore_case(team).map(|(base, _)| base));
                let Some(base) = base else {
                    continue;
                };
                for variant in table.variants {
                    let id = table.join.combine(base, variant.suffix);
                    let listed = |held: &String| held.eq_ignore_ascii_case(&id);
                    if !self.teams.iter().any(listed)
                        && !ids.iter().any(listed)
                        && !self.absent_variants.iter().any(listed)
                    {
                        ids.push(id);
                    }
                }
            }
        }
        ids
    }

    /// What the lobby holds a server room's picks against.
    #[must_use]
    pub fn into_offered(self) -> Offered {
        let mut teams = self.variant_teams();
        teams.extend(self.teams);
        Offered {
            title: self.title.to_string(),
            tracks: self.tracks.into_iter().chain(self.zone_tracks).collect(),
            classes: self.classes,
            teams,
            absent: self.absent_variants,
            modes: self.modes.iter().map(|m| m.name().to_string()).collect(),
            class_rules: self.class_rules,
        }
    }
}

/// Reads what `source` offers. Under the recorder, this is also the first thing recorded:
/// the definition files.
///
/// # Errors
///
/// A source that will not open as a title.
pub fn offer(source: &str) -> Result<Offer> {
    let mut opened = oag_source::title::open_source(source, Vec::new(), Vec::new())
        .with_context(|| format!("{source} is not a disc or folder of a title this build knows"))?;
    Ok(offer_of(&mut opened))
}

/// [`offer`] for a source already open.
pub fn offer_of(opened: &mut oag_source::title::Opened) -> Offer {
    let title = opened.title;
    let definition = title.plugin_definition;
    let documents = catalogue::documents(
        &mut opened.archives,
        &[
            definition,
            title.track_plugin_definition.unwrap_or(definition),
        ],
    );
    let archives = &opened.archives;
    let raceable = |track: &catalogue::Track| archives.locate(&track.entry_name()).is_some();
    let race_tracks = catalogue::all_tracks(&documents);
    let zone_tracks: Vec<String> = title
        .race
        .zone
        .menu_tracks(
            &race_tracks,
            |track| track.available_in_zone,
            |names| catalogue::all_tracks_named(&documents, names),
        )
        .iter()
        .filter(|track| raceable(track))
        .map(catalogue::Track::entry_name)
        .collect();
    let tracks = catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds)
        .iter()
        .filter(|track| raceable(track))
        .map(catalogue::Track::entry_name)
        .collect();
    let pool = documents
        .first()
        .map(|document| {
            catalogue::teams(document)
                .into_iter()
                .map(|t| t.id)
                .collect()
        })
        .unwrap_or_default();
    let raceable_teams =
        catalogue::raceable_teams(archives, title.race, catalogue::all_teams(&documents));
    let absent_variants = raceable_teams
        .iter()
        .flat_map(|team| team.absent_variants.iter().cloned())
        .collect();
    let teams = raceable_teams
        .into_iter()
        .map(|team| team.id)
        // A guest team whose craft are subdirectories (Omega's 2048 teams) has no files under
        // its bare id, so a server offers none of them.
        .filter(|id| {
            !title.race.guest_roster.is_some_and(|guest| {
                guest.variants.join == oag_title::VariantJoin::Subdirectory
                    && guest.variants.teams.contains(&id.as_str())
            })
        })
        .collect();
    // A title that has not listed its ladder (`speed_classes: None`) is offered the ordinary
    // four, the rungs every title's `handlingstats.xml` carries.
    let classes = title.race.speed_classes.map_or_else(
        || {
            oag_title::SpeedClasses::PULSE_LADDER
                .iter()
                .map(|name| (*name).to_string())
                .collect()
        },
        |classes| {
            classes
                .names
                .iter()
                .filter(|name| !classes.union_only.contains(name))
                .map(|name| (*name).to_string())
                .collect()
        },
    );
    Offer {
        team_variants: title.race.team_variants,
        guest_variants: title.race.guest_roster.map(|guest| guest.variants),
        absent_variants,
        title: title.name,
        platform: opened.archives.layout.platform.to_string(),
        serial: opened.archives.layout.serial.clone(),
        tracks,
        zone_tracks,
        teams,
        pool,
        classes,
        modes: room_modes(opened),
        class_rules: title.race.class_rules,
    }
}

/// Whether a room of `opened` may ask for a Tournament: its title runs one, or it holds its
/// family's content and the family's rules do.
fn runs_tournament(opened: &oag_source::title::Opened) -> bool {
    let mounted = opened.archives.add_ons.iter().map(|add_on| add_on.archive);
    opened.title.network_tournament
        || oag_title::cross_play::Half::of(opened.title, mounted)
            .and_then(|half| half.play().rules)
            .is_some_and(|rules| rules.network_tournament)
}

/// The modes a room of `opened` may ask for: what the game's own menus offer on it, less the
/// modes a craft cannot fly together.
fn room_modes(opened: &oag_source::title::Opened) -> Vec<oag_race::Mode> {
    let held = modes::mode_data_held(&opened.archives, opened.title);
    let withheld = modes::network_modes_withheld(&opened.archives, opened.title);
    modes::offered_modes(opened.title, &held)
        .into_iter()
        .filter(|mode| mode.max_people() != Some(1) && !withheld.contains(mode))
        .chain(runs_tournament(opened).then_some(oag_race::Mode::Tournament))
        .collect()
}

/// A race to load, named for the report.
#[derive(Debug, Clone)]
pub struct Planned {
    /// Which axis it walks.
    pub label: String,
    /// The race.
    pub params: RaceParams,
}

/// The class a plan holds fixed while it walks the other axes: the second rung, the lobby's
/// ordinary pick (`VENOM`), else the first.
fn base_class(offer: &Offer) -> String {
    offer
        .classes
        .iter()
        .find(|class| class.eq_ignore_ascii_case("VENOM"))
        .or_else(|| offer.classes.first())
        .cloned()
        .unwrap_or_default()
}

/// Seeds (ascending) whose grids, against a player on `player`, put every other team of `pool`
/// in a slot at least once: the grid is `oag_race::roster::teams_for_slots`, the loader's own
/// draw wherever a team is one id (not a 2048-era pick, `docs/gameplay/2048-grid-field.md`).
fn covering_seeds(pool: &[String], player: &str) -> Vec<u64> {
    let mut uncovered: Vec<&String> = pool.iter().filter(|team| *team != player).collect();
    let mut seeds = Vec::new();
    for seed in 1..=4096u64 {
        if uncovered.is_empty() {
            break;
        }
        let grid = oag_race::roster::teams_for_slots(player, pool, oag_gameplay::MAX_SHIPS, seed);
        let before = uncovered.len();
        uncovered.retain(|team| !grid.contains(team));
        if uncovered.len() < before {
            seeds.push(seed);
        }
    }
    seeds
}

/// The races worth loading to cover what a room can ask for; see the module docs.
#[must_use]
pub fn plan(offer: &Offer) -> Vec<Planned> {
    let base = RaceParams {
        title: offer.title.to_string(),
        class: base_class(offer),
        mode: oag_race::Mode::SingleRace.name().to_string(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        seed: 1,
        people: 1,
        opponents: true,
        weapons: true,
        ..RaceParams::default()
    };
    let with = |label: String, edit: &dyn Fn(&mut RaceParams)| {
        let mut params = base.clone();
        edit(&mut params);
        Planned { label, params }
    };
    let mut out = Vec::new();
    for track in &offer.tracks {
        out.push(with(format!("circuit {track}"), &|p| {
            p.track.clone_from(track)
        }));
    }
    for track in &offer.zone_tracks {
        out.push(with(format!("zone {track}"), &|p| {
            p.track.clone_from(track);
            p.mode = oag_race::Mode::Zone.name().to_string();
        }));
    }
    for (at, team) in offer.teams.iter().enumerate() {
        out.push(with(format!("team {team}"), &|p| p.team.clone_from(team)));
        let seats: Vec<String> = (0..offer.teams.len().min(8))
            .map(|seat| offer.teams[(at + seat) % offer.teams.len()].clone())
            .collect();
        out.push(with(format!("grid from {team}"), &|p| {
            p.team = seats[0].clone();
            p.people = u8::try_from(seats.len()).unwrap_or(8);
            p.teams.clone_from(&seats);
        }));
    }
    for team in &offer.variant_teams() {
        out.push(with(format!("team {team}"), &|p| p.team.clone_from(team)));
    }
    let crossed = [
        offer.tracks.first(),
        offer.tracks.get(offer.tracks.len() / 2),
    ];
    for track in crossed.into_iter().flatten() {
        for class in &offer.classes {
            // A room cannot ask for a single-player mode (`rooms::validate`).
            for mode in oag_race::Mode::ALL
                .into_iter()
                .filter(|m| m.max_people() != Some(1))
            {
                out.push(with(format!("{class} {} on {track}", mode.name()), &|p| {
                    p.track.clone_from(track);
                    p.class.clone_from(class);
                    p.mode = mode.name().to_string();
                }));
            }
        }
    }
    // The AI's teams are drawn from the whole pool by the race's seed, and every team's craft,
    // handling and engine sound are read when it flies a slot. Per player team, pick seeds until
    // every pool team has flown a grid slot against them.
    for team in &offer.teams {
        for seed in covering_seeds(&offer.pool, team) {
            out.push(with(format!("opponents of {team}, seed {seed}"), &|p| {
                p.team.clone_from(team);
                p.seed = seed;
            }));
        }
    }
    out.push(with("no opponents".into(), &|p| p.opponents = false));
    out
}

/// How one planned race loaded.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// The plan entry's label.
    pub label: String,
    /// The tick-0 state hash, or why the race did not load.
    pub result: std::result::Result<u64, String>,
}

/// Loads every planned race from `source`, calling `each` after every one.
pub fn run(source: &str, plan: &[Planned], each: impl FnMut(&Outcome)) -> Vec<Outcome> {
    run_keeping(source, plan, false, each).0
}

/// As [`run`], and with `keep` also hands back each loaded race (`None` for a race that did not
/// load, or for all of them when `keep` is off) instead of dropping it, so a caller that flies
/// the races does not load them a second time.
fn run_keeping(
    source: &str,
    plan: &[Planned],
    keep: bool,
    mut each: impl FnMut(&Outcome),
) -> (Vec<Outcome>, Vec<Option<Box<Race>>>) {
    let mut kept = Vec::new();
    let outcomes = plan
        .iter()
        .map(|planned| {
            let loaded = crate::race::load(&planned.params, source);
            let result = loaded
                .as_ref()
                .map(|(race, _)| crate::race::fingerprint(race, &planned.params))
                .map_err(|e| format!("{e:#}"));
            kept.push(loaded.ok().filter(|_| keep).map(|(race, _)| race));
            let outcome = Outcome {
                label: planned.label.clone(),
                result,
            };
            each(&outcome);
            outcome
        })
        .collect();
    (outcomes, kept)
}

/// SHA-256 of a file, streamed, as lowercase hex.
///
/// # Errors
///
/// The file will not read.
pub fn sha256_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file =
        std::fs::File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        context.update(&buf[..n]);
    }
    Ok(hex(context.finish().as_ref()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What an extraction did.
#[derive(Debug)]
pub struct Report {
    /// The manifest as written.
    pub manifest: Manifest,
    /// Planned races that loaded from the source.
    pub loaded: usize,
    /// Planned races the source itself refused (not an extraction gap), with why.
    pub refused: Vec<Outcome>,
    /// Races that loaded from the source and not, or differently, from the extraction.
    pub gaps: Vec<String>,
}

/// Extracts what the races `races` names read of `source` (`oag-server extract` passes [`plan`]),
/// into `out`, and checks the result by loading the same races from it.
///
/// # Errors
///
/// A source or output that cannot be read or written. A gap is reported in [`Report::gaps`],
/// not as an error, so the caller can say what is missing.
pub fn extract(
    source: &str,
    out: &Path,
    build: &str,
    races: &dyn Fn(&Offer) -> Vec<Planned>,
    progress: impl FnMut(&str),
) -> Result<Report> {
    extract_keeping(source, out, build, races, false, progress).map(|(report, _)| report)
}

/// The same race loaded from the source and from the extraction.
pub struct Pair {
    /// Loaded from the source the extraction was made of.
    pub source: Box<Race>,
    /// Loaded from the extraction.
    pub extraction: Box<Race>,
}

impl std::fmt::Debug for Pair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pair").finish_non_exhaustive()
    }
}

/// As [`extract`], and with `keep` also returns, for each planned race that loaded from both,
/// the two loaded races. A test that flies both loads each once instead of twice; both stay
/// resident until the caller drops them. The source race is loaded while the recorder runs and
/// the extraction race while the misses are collected, so flying either afterwards reads
/// nothing the extraction was built from.
///
/// # Errors
///
/// As [`extract`].
pub fn extract_keeping(
    source: &str,
    out: &Path,
    build: &str,
    races: &dyn Fn(&Offer) -> Vec<Planned>,
    keep: bool,
    mut progress: impl FnMut(&str),
) -> Result<(Report, Vec<Pair>)> {
    if out.join(MANIFEST).exists() {
        return Err(anyhow!(
            "{} already holds an extraction; remove it first",
            out.display()
        ));
    }
    let root = Path::new(source);
    oag_assets::record::start(root);
    let sweep = offer(source).map(|offer| {
        progress(&format!(
            "{}: {} circuits, {} zone circuits, {} teams, classes {:?}",
            offer.title,
            offer.tracks.len(),
            offer.zone_tracks.len(),
            offer.teams.len(),
            offer.classes
        ));
        let plan = races(&offer);
        progress(&format!("loading {} races", plan.len()));
        let mut widest = 0;
        let (outcomes, source_races) = run_keeping(source, &plan, keep, |o| {
            if let Some((archive, len)) = oag_assets::record::largest_range()
                && len > widest.max(64 << 20)
            {
                widest = len;
                progress(&format!(
                    "  WIDE {o} read {} MiB of {archive} in one range",
                    len >> 20,
                    o = o.label
                ));
            }
            progress(&format!(
                "  {} {}",
                if o.result.is_ok() { "ok " } else { "ERR" },
                o.label
            ));
        });
        (offer, outcomes, source_races)
    });
    let recording =
        oag_assets::record::stop().ok_or_else(|| anyhow!("the recorder stopped early"))?;
    let (offered, outcomes, source_races) = sweep?;
    let swept = vec![
        format!(
            "{} circuits, {} zone circuits, {} teams, classes {}",
            offered.tracks.len(),
            offered.zone_tracks.len(),
            offered.teams.len(),
            offered.classes.join(" ")
        ),
        format!(
            "{} races loaded of {} planned",
            outcomes.iter().filter(|o| o.result.is_ok()).count(),
            outcomes.len()
        ),
    ];
    let mut rows = oag_source::extract::write_files(root, &recording, out)?;
    for row in &mut rows {
        row.sha256 = sha256_file(&out.join(&row.path))?;
    }
    let manifest = Manifest {
        title: offered.title.to_string(),
        platform: offered.platform.clone(),
        serial: offered.serial.clone().unwrap_or_default(),
        source: root
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        source_sha256: if root.is_dir() {
            "folder".into()
        } else {
            sha256_file(root)?
        },
        extractor: build.to_string(),
        swept,
        files: rows,
    };
    std::fs::write(out.join(MANIFEST), manifest.to_text())?;

    let extraction = out.to_string_lossy().into_owned();
    let planned = races(&offered);
    progress("checking the extraction");
    let (again, extraction_races) = run_keeping(&extraction, &planned, keep, |_| {});
    let mut gaps: Vec<String> = oag_assets::record::take_misses()
        .into_iter()
        .map(|miss| format!("a read the extraction could not answer: {miss}"))
        .collect();
    for (before, after) in outcomes.iter().zip(&again) {
        if let Ok(hash) = before.result
            && after.result != Ok(hash)
        {
            gaps.push(format!("{}: {:?}", after.label, after.result));
        }
    }
    let refused = outcomes
        .iter()
        .filter(|o| o.result.is_err())
        .cloned()
        .collect();
    let pairs = source_races
        .into_iter()
        .zip(extraction_races)
        .filter_map(|(source, extraction)| {
            Some(Pair {
                source: source?,
                extraction: extraction?,
            })
        })
        .collect();
    let report = Report {
        manifest,
        loaded: outcomes.iter().filter(|o| o.result.is_ok()).count(),
        refused,
        gaps,
    };
    Ok((report, pairs))
}
