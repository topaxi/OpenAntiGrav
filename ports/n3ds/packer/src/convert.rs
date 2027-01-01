//! [`convert`]: writes the console's data folder from the user's own disc. The three lists
//! are comma-separated ids as the disc names them (`16_Track`, `Assegai`, `VENOM`); the
//! first team and class are the menu's defaults.
//!
//! The folder holds `version`, `choices.txt` (what the menu offers, with the disc's own
//! names), `disc/` (what a race reads of the disc), `circuits/<id>/`, the craft packs,
//! `plans/<circuit>-<class>-<team>-<mode>-<weapons>.bin`. `version` is taken away first and
//! written last, so a folder a conversion did not finish has none.

use n3ds_drive::fx::{effect_entry, shield_entries};
use oag_raceplay::port_arming::{EffectModel, shield_file};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, anyhow, ensure};
use n3ds_drive::disc_offer;
use n3ds_drive::field::{self, Choice, Field};
use n3ds_drive::plans;
use n3ds_drive::sound::{self, Sound};
use oag_console_pack::DATA_VERSION;
use oag_raceplay::SlotWorn;
use oag_raceplay::front::tuning::{self, Tuning};
use oag_raceplay::front::{Circuits, Item, Offer};
use oag_source::extract::{self, MANIFEST, Manifest};

use crate::progress::{Meter, Stage};
use crate::{Listener, Store, music, pure_menu};

const GANTRY: &str = "/Data/Environments/321_Go/321Go_StartFinish.vex";

/// The project's official mods as this checkout holds them.
pub fn official_mods() -> Result<Vec<oag_mod::Manifest>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(oag_mod::OFFICIAL);
    // The mods are a git submodule, and a checkout may lack it.
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&root)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    folders.retain(|folder| folder.join("oag-mod.toml").is_file());
    if folders.is_empty() {
        println!("no mods in {}: racing the disc's numbers", root.display());
    }
    folders.sort();
    folders
        .iter()
        .map(|folder| Ok(oag_mod::Mod::open(folder)?.manifest))
        .collect()
}

/// What those of `mods` that are on unless switched off set on `title`'s weapon tables, as
/// the desktop applies them.
pub fn tuning_of(title: &oag_title::Title, mods: &[oag_mod::Manifest]) -> Tuning {
    let slug = oag_source::layers::slug(title);
    let mut set = Vec::new();
    for manifest in mods {
        let for_title = manifest.titles.is_empty()
            || manifest
                .titles
                .iter()
                .any(|t| t.eq_ignore_ascii_case(&slug));
        if manifest.default_enabled && for_title {
            set.extend(
                manifest
                    .weapon_stats
                    .iter()
                    .map(|patch| (manifest.id.clone(), *patch)),
            );
        }
    }
    Tuning(set)
}

/// A speed-plan file with no plan in it, at most.
const EMPTY_PLANS: usize = 64;

/// The disc's own offer ([`disc_offer`]), narrowed to the circuits, teams and classes the
/// command line names, in its order. A title whose Zone circuits are its own, apart from the
/// race ones, offers all of them where the command line names none. With `with_open`, the
/// circuits a fresh profile has open are packed too, whatever was named.
fn lists(
    image: &str,
    circuits: &str,
    teams: &str,
    classes: &str,
    with_open: bool,
    meter: &mut Meter<'_>,
) -> Result<Offer> {
    let mut offer = Offer::parse(&disc_offer::choices(image, None).map_err(|e| anyhow!(e))?)
        .map_err(|e| anyhow!(e))?;
    let picked = circuits_of(&offer.circuits, circuits)?;
    offer.circuits = if with_open {
        with_open_circuits(image, &offer, &picked, meter)
    } else {
        picked
    };
    if offer.circuits.zone.is_empty() {
        offer.modes.retain(|&mode| mode != oag_race::Mode::Zone);
    }
    offer.teams = named(&offer.teams, teams, "team")?;
    offer.classes = named(&offer.classes, classes, "class")?;
    Ok(offer)
}

/// In place of a list of ids: everything the disc's RACE page lists, locked or not.
pub const EVERYTHING: &str = "all";

/// What converting [`EVERYTHING`] of the disc at `image` packs.
///
/// # Errors
///
/// The disc does not read.
pub fn everything(image: &str) -> Result<Offer> {
    let mut quiet = crate::progress::Quiet;
    lists(
        image,
        EVERYTHING,
        EVERYTHING,
        EVERYTHING,
        true,
        &mut Meter::new(&mut quiet),
    )
}

/// `picked` and the circuits of `disc` a profile with no records may race, in the disc's
/// order.
fn with_open_circuits(
    image: &str,
    disc: &Offer,
    picked: &Circuits,
    meter: &mut Meter<'_>,
) -> Circuits {
    let (locks, unread) = n3ds_drive::locks::Locks::read(image, disc.title());
    if let Some(unread) = unread {
        meter.line(&unread);
        return picked.clone();
    }
    let shown = locks.offer(disc, &oag_records::Store::default(), "");
    let open = |all: &[Item]| -> Vec<Item> {
        all.iter()
            .filter(|item| shown.circuits.lock(&item.id).is_none())
            .cloned()
            .collect()
    };
    let merged = |all: &[Item], named: &[Item], open: &[Item]| -> Vec<Item> {
        all.iter()
            .filter(|item| named.contains(item) || open.contains(item))
            .cloned()
            .collect()
    };
    Circuits {
        race: merged(
            &disc.circuits.race,
            &picked.race,
            &open(&disc.circuits.race),
        ),
        zone: merged(
            &disc.circuits.zone,
            &picked.zone,
            &open(&disc.circuits.zone),
        ),
        ..Circuits::default()
    }
}

/// The circuits the comma-separated `ids` name, on whichever of the two lists holds each.
fn circuits_of(offered: &Circuits, ids: &str) -> Result<Circuits> {
    if ids.eq_ignore_ascii_case(EVERYTHING) {
        return Ok(offered.clone());
    }
    let holds = |list: &[Item], id: &str| list.iter().any(|item| item.id.eq_ignore_ascii_case(id));
    let mut picked = Circuits::default();
    for id in ids.split(',') {
        let mut found = false;
        for (from, to) in [
            (&offered.race, &mut picked.race),
            (&offered.zone, &mut picked.zone),
        ] {
            if let Some(item) = from.iter().find(|item| item.id.eq_ignore_ascii_case(id)) {
                to.push(item.clone());
                found = true;
            }
        }
        ensure!(
            found,
            "no circuit {id}; the disc has {:?}",
            ids_of(&offered.race)
        );
    }
    let apart = offered
        .race
        .iter()
        .all(|item| !holds(&offered.zone, &item.id));
    if apart && picked.zone.is_empty() {
        picked.zone.clone_from(&offered.zone);
    }
    ensure!(!picked.race.is_empty(), "no race circuit named");
    Ok(picked)
}

fn ids_of(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.id.as_str()).collect()
}

/// The `items` whose ids the comma-separated `ids` name, in that order.
fn named(items: &[Item], ids: &str, what: &str) -> Result<Vec<Item>> {
    if ids.eq_ignore_ascii_case(EVERYTHING) {
        return Ok(items.to_vec());
    }
    ids.split(',')
        .map(|id| {
            items
                .iter()
                .find(|item| item.id.eq_ignore_ascii_case(id))
                .cloned()
                .with_context(|| format!("no {what} {id}; the disc has {:?}", ids_of(items)))
        })
        .collect()
}

/// One circuit of a mode, and how many of the teams and classes to load it with.
struct Planned<'a> {
    mode: oag_race::Mode,
    circuit: &'a Item,
    teams: usize,
    classes: usize,
}

/// The races that between them read everything any race of `lists` reads.
///
/// A load's reads follow its choice along these axes, and no other pair of them:
///
/// - the circuit and mode: the track, its files and the mode's tables;
/// - the class: the handling and speed tables, the same for every circuit and team;
/// - the team: its handling, textures and sounds;
/// - the team with the hull it flies, [`oag_raceplay::hull_entry`]: the mode's own craft or
///   the hull the circuit's kind gives every craft (Pure's Classic league).
///
/// So every circuit of every mode is loaded once, every class once, and every team
/// once for each kind of hull, on the first circuit that flies it. A load with
/// another team or class on a circuit of a kind already covered reads nothing new.
fn race_plan<'a>(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    lists: &'a Offer,
) -> Vec<Planned<'a>> {
    let documents = oag_raceplay::catalogue::documents(archives, &[title.plugin_definition]);
    let tracks = n3ds_drive::disc_offer::tracks(title, &documents);
    let mut covered = Vec::new();
    let mut plan = Vec::new();
    for &mode in &lists.modes {
        for circuit in lists.circuits.of(mode) {
            let own =
                oag_raceplay::ship_select::livery_row::circuit_hull(title, &tracks, &circuit.entry);
            let hulls: Vec<String> = title
                .teams
                .iter()
                .map(|team| oag_raceplay::hull_entry(title, mode, team.id, own))
                .collect();
            let new_hull = !covered.contains(&hulls);
            if new_hull {
                covered.push(hulls);
            }
            plan.push(Planned {
                mode,
                circuit,
                teams: if new_hull { lists.teams.len() } else { 1 },
                classes: if plan.is_empty() {
                    lists.classes.len()
                } else {
                    1
                },
            });
        }
    }
    plan
}

/// `choices.txt` of `offer`.
fn choices_text(offer: &Offer, title: &oag_title::Title) -> String {
    let mut text = format!("title\t{0}\t{0}\n", title.name);
    for mode in &offer.modes {
        text += &format!("mode\t{0}\t{0}\n", mode.name());
    }
    for Item { id, .. } in &offer.kills {
        text += &format!("kills\t{id}\t{id}\n");
    }
    for (kind, items) in [
        ("circuit", &offer.circuits.race),
        ("zone", &offer.circuits.zone),
    ] {
        for Item { id, label, entry } in items {
            text += &format!("{kind}\t{id}\t{label}\t{entry}\n");
        }
    }
    for (kind, items) in [
        ("team", &offer.teams),
        ("class", &offer.classes),
        ("weapons", &offer.weapons),
    ] {
        for Item { id, label, .. } in items {
            text += &format!("{kind}\t{id}\t{label}\n");
        }
    }
    text
}

/// `offer` worded as `worded`, the whole disc's offer in another language, words the same ids.
fn relabelled(offer: &Offer, worded: &Offer) -> Offer {
    let mut offer = offer.clone();
    for (items, words) in [
        (&mut offer.circuits.race, &worded.circuits.race),
        (&mut offer.circuits.zone, &worded.circuits.zone),
        (&mut offer.teams, &worded.teams),
        (&mut offer.classes, &worded.classes),
        (&mut offer.weapons, &worded.weapons),
    ] {
        for item in items {
            if let Some(word) = words.iter().find(|word| word.id == item.id) {
                item.label.clone_from(&word.label);
            }
        }
    }
    offer
}

fn pack(
    store: &dyn Store,
    meter: &mut Meter<'_>,
    source: &mut crate::PackSource<'_>,
    circuit: Option<&crate::CircuitCache>,
    image: &str,
    entry: &str,
    to: &Path,
    more: &[&str],
) -> Result<()> {
    let mut args = vec![
        format!("{image}:PSP_GAME/USRDIR/Data.wad"),
        entry.to_string(),
        to.to_string_lossy().into_owned(),
    ];
    args.extend(more.iter().map(|arg| (*arg).to_string()));
    let was = crate::QUIET.replace(true);
    let done = crate::pack_model_with(&args, store, Some(source), circuit);
    crate::QUIET.set(was);
    done.with_context(|| format!("packing {entry}"))?;
    meter.line(&format!("  {}", to.display()));
    Ok(())
}

/// One pack of a stage whose packs are listed before the first is made.
struct Job {
    entry: String,
    to: PathBuf,
    more: Vec<String>,
    name: String,
}

impl Job {
    fn new(entry: &str, to: String, more: &[&str], name: &str) -> Self {
        Self {
            entry: entry.to_string(),
            to: PathBuf::from(to),
            more: more.iter().map(|arg| (*arg).to_string()).collect(),
            name: name.to_string(),
        }
    }
}

fn run(
    store: &dyn Store,
    meter: &mut Meter<'_>,
    source: &mut crate::PackSource<'_>,
    image: &str,
    stage: Stage,
    jobs: &[Job],
) -> Result<()> {
    meter.expect(stage, jobs.len());
    for job in jobs {
        meter.step(stage, &job.name)?;
        let more: Vec<&str> = job.more.iter().map(String::as_str).collect();
        pack(
            store, meter, source, None, image, &job.entry, &job.to, &more,
        )?;
    }
    Ok(())
}

/// Each team's declared paints, `(team id, paint)`.
fn declared_skins(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
) -> Vec<(String, oag_raceplay::catalogue::ModelSkin)> {
    let documents = oag_raceplay::catalogue::documents(archives, &[title.plugin_definition]);
    oag_raceplay::catalogue::all_teams(&documents)
        .into_iter()
        .flat_map(|team| {
            let id = team.id.clone();
            team.skins.into_iter().map(move |skin| (id.clone(), skin))
        })
        .collect()
}

/// The adverts the draws of the circuit packed at `at` ask for.
fn pack_adverts(
    store: &dyn Store,
    meter: &mut Meter<'_>,
    source: &mut crate::PackSource<'_>,
    circuit: &crate::CircuitCache,
    image: &str,
    entry: &str,
    at: &Path,
) -> Result<()> {
    let moving = store.read(&at.join("circuit.move"))?;
    let moving = oag_console_pack::moving::read(&moving).context("circuit.move")?;
    let slots: BTreeSet<u16> = moving.card.draws.iter().map(|&(_, slot)| slot).collect();
    for slot in slots.into_iter().filter(|&slot| slot != 8) {
        pack(
            store,
            meter,
            source,
            Some(circuit),
            image,
            entry,
            &at.join(format!("advert{slot}.pack")),
            &["--advert", &slot.to_string()],
        )?;
    }
    Ok(())
}

/// What to convert, and what goes into it besides the disc.
pub struct Request<'a> {
    pub image: &'a str,
    pub circuits: &'a str,
    pub teams: &'a str,
    pub classes: &'a str,
    /// The first this many of the soundtrack's songs, or all of them.
    pub songs: Option<usize>,
    /// The official mods ([`official_mods`]).
    pub mods: &'a [oag_mod::Manifest],
}

pub fn convert(
    request: &Request<'_>,
    store: &dyn Store,
    listener: &mut dyn Listener,
) -> Result<()> {
    let image = request.image;
    let meter = &mut Meter::new(listener);
    store.remove(Path::new("version"))?;
    let lists = lists(
        image,
        request.circuits,
        request.teams,
        request.classes,
        !store.exists(Path::new("unlockall")),
        meter,
    )?;
    let title = lists.title();
    let mods = tuning_of(title, request.mods);
    let choice = |mode: oag_race::Mode, track: &str, team: &str, class: &str| Choice {
        mode,
        ai_ours: false,
        track: track.to_string(),
        team: team.to_string(),
        class: class.to_string(),
        // A race with weapons reads every file one without does.
        weapons: true,
        tuning: mods.clone(),
        ..Choice::default()
    };
    for folder in ["disc", "plans", "circuits"] {
        store.folder(Path::new(folder))?;
    }

    // The counts that are known before anything is read, and estimates for the rest.
    let variants = title
        .race
        .hull_variants
        .map_or(0, |v| v.len().saturating_sub(1));
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    let races = race_plan(&mut disc.archives, title, &lists);
    let loads: usize = races.iter().map(|race| race.teams * race.classes).sum();
    let per_team_modes: usize = lists
        .modes
        .iter()
        .filter(|mode| mode.has_opponents())
        .map(|mode| {
            if mode.weapons_choosable() {
                lists.weapons.len().max(1)
            } else {
                1
            }
        })
        .sum();
    // On titles with original AI tables, `bake_plans_for` checks once per `(circuit, class)`.
    let mut plan_loads: usize = lists.circuits.race.len() * lists.classes.len();
    // Zone flies an environment of its own, which stands no gantry. A circuit that is its
    // own Zone environment is packed as one.
    let zoned = lists
        .modes
        .contains(&oag_race::Mode::Zone)
        .then_some(&lists.circuits.zone);
    let zoned_count = zoned.map_or(0, Vec::len);
    const LANGUAGES: usize = 5;
    let reads = loads + variants + title.teams.len() + 1;
    meter.expect(Stage::Read, reads + LANGUAGES);
    meter.expect(Stage::Disc, 200);
    meter.expect(Stage::Plans, plan_loads);
    meter.expect(Stage::Circuits, lists.circuits.race.len() + zoned_count);
    meter.expect(Stage::Ships, title.teams.len() * 6);
    meter.expect(Stage::Models, 30);
    meter.expect(Stage::Menu, LANGUAGES);
    meter.expect(Stage::Music, 18);
    meter.expect(Stage::Voices, 30);

    // The hulls a circuit flies instead of a team's own, where the title has any.
    let mut circuit_hulls = BTreeSet::new();
    // Everything a race of any choice reads of the disc, recorded over the loads that add
    // to it (`race_plan`).
    oag_assets::record::start(Path::new(image));
    let mut sound = Sound::new(sound::RATE);
    // Every team some grid has flown.
    let mut dealt = BTreeSet::new();
    let mut record_cache = field::RecordCache::default();
    n3ds_drive::sound::memoise_waveforms(|| -> Result<()> {
        for Planned {
            mode,
            circuit: Item { entry, label, .. },
            teams,
            classes,
        } in &races
        {
            let mode = *mode;
            // The flight over the grid: a console's race reads it, this program's does not.
            oag_raceplay::load_flight(&mut disc.archives, title, entry, mode, &mut Vec::new());
            for Item { id: team, .. } in lists.teams.iter().take(*teams) {
                for (index, class) in lists.classes.iter().take(*classes).enumerate() {
                    meter.step(Stage::Read, label)?;
                    let choice = choice(mode, entry, team, &class.id);
                    let (recorded, mut archives, title) =
                        Field::record_read(image, &choice, &mut record_cache)
                            .map_err(|e| anyhow!("{e}"))?;
                    circuit_hulls.extend(recorded.circuit_hull);
                    dealt.extend(recorded.teams.iter().map(|team| team.to_lowercase()));
                    // The banks do not follow the speed class.
                    if index == 0 {
                        let from = n3ds_drive::sound::LoadFrom {
                            archives: &mut archives,
                            title,
                            source: image,
                            choice: &choice,
                            teams: &recorded.teams,
                            emitters: &recorded.emitters,
                        };
                        sound.load_from(from, None).map_err(|e| anyhow!("{e}"))?;
                    }
                }
            }
        }
        // A race in each of the VARIANT row's other hulls, whose files the folder's `disc/` keeps.
        for variant in title.race.hull_variants.into_iter().flatten().skip(1) {
            let mut choice = choice(
                oag_race::Mode::SingleRace,
                &lists.circuits.race[0].entry,
                &lists.teams[0].id,
                &lists.classes[0].id,
            );
            meter.step(Stage::Read, variant.stem)?;
            choice.hull = variant.stem.to_string();
            let _ = Field::record_read(image, &choice, &mut record_cache)
                .map_err(|e| anyhow!("{e}"))?;
        }
        // A player's race deals its grid afresh, out of a roster that may be larger than one.
        for team in title.teams {
            meter.step(Stage::Read, team.id)?;
            let entry = oag_raceplay::hull_entry(title, oag_race::Mode::SingleRace, team.id, None);
            if disc.archives.locate(&entry).is_some() && !dealt.contains(&team.id.to_lowercase()) {
                let choice = choice(
                    oag_race::Mode::SingleRace,
                    &lists.circuits.race[0].entry,
                    team.id,
                    &lists.classes[0].id,
                );
                let (recorded, ..) = Field::record_read(image, &choice, &mut record_cache)
                    .map_err(|e| anyhow!("{e}"))?;
                dealt.extend(recorded.teams.iter().map(|team| team.to_lowercase()));
                dealt.insert(team.id.to_lowercase());
            }
        }
        Ok(())
    })?;
    // Read for the recorder: a team no field was dealt still needs its numbers in `disc/`.
    for Item { id: team, .. } in &lists.teams {
        let dir = title.race.handling_dir_for(team);
        disc.archives
            .read_name(&format!(r"{dir}\{team}\handlingstats.xml"))?;
    }
    // And what the menu draws with.
    meter.step(Stage::Read, "the menu")?;
    let shell = n3ds_drive::shell::load(
        image,
        n3ds_drive::menu::SUPPORT,
        title,
        None,
        &mut Vec::new(),
    )
    .map_err(|e| anyhow!("the disc's front end: {e}"))?;
    // Every language the LANGUAGE row offers is loaded once, so the folder holds them all.
    let languages: Vec<String> = shell
        .languages
        .iter()
        .map(|language| language.value.clone())
        .collect();
    meter.expect(Stage::Read, reads + languages.len());
    meter.expect(Stage::Menu, languages.len());
    // The front-end hulls `Team Selection` turns: each pack's entry and the race hull whose
    // hinges seat its flaps.
    let mut crafts = std::collections::BTreeMap::new();
    // Language-independent front-end screens read once against the default shell.
    let hulls = [oag_race::Mode::SingleRace, oag_race::Mode::Zone];
    // Pulse's RACE CAMPAIGN screens read on the console what they read here.
    if title.name == oag_pulse::TITLE.name {
        n3ds_drive::campaign::Campaign::open(
            image,
            title,
            &shell.layout,
            &shell.strings,
            Default::default(),
        )
        .map_err(|e| anyhow!("the disc's campaign: {e}"))?;
    }
    if title.name == oag_pulse::TITLE.name || title.campaign.list_entry.is_some() {
        // And the Team Selection a cell or an event opens, with each team's screen and hull.
        // What `Team Selection` may show: each team's ordinary hull, the row's other
        // hulls and its paints.
        let skins = declared_skins(&mut disc.archives, title);
        let stems: Vec<&str> = std::iter::once("")
            .chain(
                title
                    .race
                    .hull_variants
                    .into_iter()
                    .flatten()
                    .skip(1)
                    .map(|variant| variant.stem),
            )
            .collect();
        for mode in hulls.into_iter().filter(|mode| lists.modes.contains(mode)) {
            let (mut page, _) =
                n3ds_drive::team_select::TeamSelect::open(&n3ds_drive::team_select::Opening {
                    livery: "",
                    hulls_of: &|_| Vec::new(),
                    skins_of: &|_| Vec::new(),
                    source: image,
                    title,
                    layout: &shell.layout,
                    strings: &shell.strings,
                    records: &Default::default(),
                    teams: &lists.teams,
                    mode,
                    selected: &lists.teams[0].id,
                })
                .map_err(|e| anyhow!("the disc's Team Selection: {e}"))?;
            // A team's still and stat bars, where its screen authors them.
            for line in page.load_every(&mut disc.archives, &shell.strings) {
                meter.line(&line);
            }
            for team in &lists.teams {
                let paints = skins
                    .iter()
                    .filter(|(id, _)| id.eq_ignore_ascii_case(&team.id))
                    .map(|(_, skin)| skin.name.as_str());
                for livery in stems.iter().copied().chain(paints) {
                    let craft = page
                        .craft_of(
                            &team.id,
                            livery,
                            &mut disc.archives,
                            &shell.strings,
                            oag_display::space::Space::PSP,
                        )
                        .map_err(|e| anyhow!("{}'s ship: {e}", team.id))?;
                    if let Some(craft) = craft {
                        crafts.insert(craft.pack, (craft.entry, craft.race_entry, craft.skin));
                    }
                }
            }
        }
    }
    if title.name == oag_pulse::TITLE.name {
        // And `Track Creation`, with every circuit's stills, outline and length.
        let (locks, _) = n3ds_drive::locks::Locks::read(image, title);
        oag_raceplay::campaign::unlock::set_unlock_all(true);
        let classes = lists.classes.first().map_or("", |item| item.id.as_str());
        for mode in hulls.into_iter().filter(|mode| lists.modes.contains(mode)) {
            let circuits = lists.circuits.of(mode);
            let (mut page, _) =
                n3ds_drive::track_select::TrackSelect::open(&n3ds_drive::track_select::Opening {
                    source: image,
                    title,
                    layout: &shell.layout,
                    strings: &shell.strings,
                    records: &Default::default(),
                    locks: &locks,
                    circuits,
                    mode,
                    class: classes,
                    selected: &circuits[0].id,
                })
                .map_err(|e| anyhow!("the disc's Track Select: {e}"))?;
            let (outlines, lines) = page.load_every(&mut disc.archives, image);
            for line in lines {
                meter.line(&line);
            }
            for (name, entry) in outlines {
                crafts.insert(name, (entry, None, None));
            }
        }
        oag_raceplay::campaign::unlock::set_unlock_all(false);
    }
    // The colours a tip card carries down the console's screen.
    let mut ground = None;
    for language in &languages {
        meter.step(Stage::Read, language)?;
        let worded = n3ds_drive::shell::load(
            image,
            n3ds_drive::menu::SUPPORT,
            title,
            Some(language),
            &mut Vec::new(),
        )
        .map_err(|e| anyhow!("the disc's front end in {language}: {e}"))?;
        // What a race load shows, in this language.
        {
            let mut notes = Vec::new();
            let carried = n3ds_drive::loading::read_every(
                &mut disc.archives,
                title,
                &worded.strings,
                &worded.language,
                &mut notes,
            )
            .map_err(|e| anyhow!("the disc's loading screen in {language}: {e}"))?;
            ground = ground.or(carried);
            for line in notes {
                meter.line(&line);
            }
        }
        // Pure's SINGLE PLAYER chain, every screen's art.
        if title.campaign.list_entry.is_some() {
            pure_menu::record(image, title, &worded, meter)
                .with_context(|| format!("the disc's campaign in {language}"))?;
        }
        // A campaign race of Pulse's shows its medal on the results.
        if let Some(screens) = &worded.end_race {
            for (name, entry) in screens.cups.entries() {
                crafts.insert(name, (entry, None, None));
            }
        }
        // A race of Pure's ends on pages of its own, which the console reads as it starts.
        if let Some(source) = &worded.pure_pages {
            let pages = source
                .read(image, title, &worded.strings)
                .map_err(|e| anyhow!("the disc's results pages: {e}"))?;
            for (name, entry) in pages.cups.entries() {
                crafts.insert(name, (entry, None, None));
            }
        }
    }
    // The save icon, untinted, for the console to tint: Pure's lives in the program the
    // folder does not hold.
    let mut icon_lines = Vec::new();
    match n3ds_drive::saving::stick(&mut disc.archives, title, &mut icon_lines) {
        Ok(picture) => store.write(
            Path::new(n3ds_drive::saving::STICK_FILE),
            &n3ds_drive::saving::pack_stick(&picture),
        )?,
        Err(why) => meter.line(&format!("no save icon: {why}")),
    }
    for line in icon_lines {
        meter.line(&line);
    }
    // The RACE page's locks read on the console what they read here.
    if let (_, Some(unread)) = n3ds_drive::locks::Locks::read(image, title) {
        meter.line(&unread);
    }
    let recording = oag_assets::record::stop().context("the recorder stopped early")?;
    // Outside the recording: the program a picture stands in is not the folder's to copy.
    let mut notes = Vec::new();
    let pictures = n3ds_drive::loading::program_files(&mut disc.archives, image, title, &mut notes);
    for (path, bytes) in pictures {
        store.write(Path::new(&path), &bytes)?;
    }
    if let Some(ground) = ground {
        store.write(Path::new(n3ds_drive::loading::GROUND_FILE), &ground)?;
    }
    for line in notes {
        meter.line(&line);
    }
    meter.expect(
        Stage::Disc,
        recording.files.len() + recording.loose.len() + 2,
    );
    let rows = extract::write_files_into(Path::new(image), &recording, &mut |path, bytes| {
        meter.step(Stage::Disc, path)?;
        store.write(&Path::new("disc").join(path), bytes)
    })?;
    meter.line(&format!("disc: {} files", rows.len()));
    // Without it a folder of Pure's archives is taken for Pulse's, which share their names.
    let manifest = Manifest {
        title: title.name.to_string(),
        extractor: "n3ds-packer".to_string(),
        serial: disc.archives.layout.serial.clone().unwrap_or_default(),
        files: rows,
        ..Manifest::default()
    };
    store.write(
        &Path::new("disc").join(MANIFEST),
        manifest.to_text().as_bytes(),
    )?;

    // Speed plans, learned here as the console would learn them. The original's driver reads
    // none on a closed lap; a forked circuit's routes still need theirs.
    let disc_path = store.readback(image);
    let disc_path = disc_path.as_str();
    let first = lists.first();
    // The WEAPONS row's values, or the word a pick holds where the title has no such row.
    let weapons: Vec<String> = if lists.weapons.is_empty() {
        vec![first.weapons.clone()]
    } else {
        lists.weapons.iter().map(|item| item.id.clone()).collect()
    };
    meter.expect(Stage::Plans, plan_loads);
    for Item { id, entry, label } in &lists.circuits.race {
        for Item { id: class, .. } in &lists.classes {
            let mut fell_back = false;
            'combos: for Item { id: team, .. } in &lists.teams {
                // Plans are learned for one race: each mode with opponents, and with weapons
                // and without where the mode lets the player pick.
                for &mode in lists.modes.iter().filter(|mode| mode.has_opponents()) {
                    let picks = if mode.weapons_choosable() {
                        weapons.len()
                    } else {
                        1
                    };
                    for value in &weapons[..picks] {
                        meter.step(Stage::Plans, label)?;
                        let mut race = choice(mode, entry, team, class);
                        race.weapons = value != "Off";
                        let parts = plans::parts(id, class, team, mode, value);
                        let file = Path::new("plans").join(format!("{}.bin", parts.join("-")));
                        let (learned, original_ai) =
                            Field::bake_plans_for(disc_path, &race).map_err(|e| anyhow!("{e}"))?;
                        // With nothing to learn the file is its header alone.
                        if learned.len() > EMPTY_PLANS {
                            store.write(&file, &learned)?;
                        }
                        // Whether the original AI is active depends only on `(title, class, circuit)`.
                        if original_ai {
                            break 'combos;
                        }
                        if !fell_back {
                            fell_back = true;
                            plan_loads += (lists.teams.len() * per_team_modes).saturating_sub(1);
                            meter.expect(Stage::Plans, plan_loads);
                        }
                    }
                }
            }
        }
        meter.line(&format!("  plans of {id}"));
    }

    // Which files of the disc the folder keeps.
    let kept = oag_source::title::open_source(disc_path, Vec::new(), Vec::new())?.archives;
    let platform = kept.layout.platform;
    let mut pack_source = crate::PackSource {
        archives: &mut disc.archives,
        title,
    };
    // Which vertices the Quake's wave lifts, where the title ripples its road.
    let ripple = circuit_args(title, platform);
    let cards = title.adverts.filter(|adverts| adverts.gantry_card);
    meter.expect(Stage::Circuits, lists.circuits.race.len() + zoned_count);
    for Item { id, entry, label } in &lists.circuits.race {
        meter.step(Stage::Circuits, label)?;
        let at = PathBuf::from("circuits").join(id);
        store.folder(&at)?;
        let cache = crate::CircuitCache::load(&mut pack_source, entry)?;
        pack(
            store,
            meter,
            &mut pack_source,
            Some(&cache),
            image,
            entry,
            &at.join("circuit.pack"),
            ripple,
        )?;
        pack(
            store,
            meter,
            &mut pack_source,
            Some(&cache),
            image,
            entry,
            &at.join("sky.pack"),
            &["--sky"],
        )?;
        if cards.is_some() {
            pack(
                store,
                meter,
                &mut pack_source,
                Some(&cache),
                image,
                entry,
                &at.join("gantry.pack"),
                &["--gantry", GANTRY],
            )?;
        }
        if title.adverts.is_some() {
            pack_adverts(store, meter, &mut pack_source, &cache, image, entry, &at)?;
        }
    }
    for Item { id, entry, label } in zoned.into_iter().flatten() {
        meter.step(Stage::Circuits, label)?;
        let zone = title.race.zone.variant_of(entry);
        let at = PathBuf::from("circuits")
            .join(id)
            .join(oag_console_pack::ZONE_FOLDER);
        store.folder(&at)?;
        let cache = crate::CircuitCache::load(&mut pack_source, &zone)?;
        pack(
            store,
            meter,
            &mut pack_source,
            Some(&cache),
            image,
            &zone,
            &at.join("circuit.pack"),
            ripple,
        )?;
        pack(
            store,
            meter,
            &mut pack_source,
            Some(&cache),
            image,
            &zone,
            &at.join("sky.pack"),
            &["--sky"],
        )?;
        if title.adverts.is_some() {
            pack_adverts(store, meter, &mut pack_source, &cache, image, &zone, &at)?;
        }
    }
    // Every paint a hull may wear: the row's, and what a mode forces over it.
    let paints = {
        let mut paints: Vec<(String, String)> = declared_skins(pack_source.archives, title)
            .into_iter()
            .map(|(id, skin)| (id, skin.location))
            .collect();
        paints.extend(oag_raceplay::offered_skins(
            pack_source.archives,
            title,
            &lists.modes,
            &mut Vec::new(),
        ));
        paints.sort();
        paints.dedup();
        paints
    };
    // Zone flies a hull of its own per team.
    let label_of = |team: &str| {
        lists
            .teams
            .iter()
            .find(|item| item.id.eq_ignore_ascii_case(team))
            .map_or_else(|| team.to_string(), |item| item.label.clone())
    };
    let mut ships = Vec::new();
    // A craft's own hull is packed with its extra pass where the title draws one; its wreck
    // never wears it.
    let raced = hull_args(title, platform);
    let hulled = [oag_race::Mode::SingleRace, oag_race::Mode::Zone];
    for team in &dealt {
        let shown = label_of(team);
        for mode in hulled.into_iter().filter(|mode| lists.modes.contains(mode)) {
            let zone = mode == oag_race::Mode::Zone;
            // Zone's craft is the mode's, on whatever circuit.
            let circuits = circuit_hulls.iter().copied().filter(|_| !zone).map(Some);
            // And the VARIANT row's other hulls, where the team ships them.
            let ordinary = title.race.ships_for(team).hull;
            let variants = title
                .race
                .hull_variants
                .into_iter()
                .flatten()
                .map(|variant| variant.stem)
                .filter(|stem| !zone && !stem.eq_ignore_ascii_case(ordinary))
                .filter(|stem| {
                    let ships = title.race.ships_for(team);
                    let entry = ships.hull_entry_name(team, None, Some(stem));
                    kept.locate(&entry).is_some()
                })
                .map(Some);
            let worn_paints: Vec<&str> = paints
                .iter()
                .filter(|(id, _)| !zone && id.eq_ignore_ascii_case(team))
                .map(|(_, skin)| skin.as_str())
                .collect();
            // A picked hull takes no paint, so only what the field flies besides it is painted.
            let flown = std::iter::once(None)
                .chain(circuits)
                .map(|hull| (hull, true))
                .chain(variants.map(|hull| (hull, false)));
            for (hull, painted) in flown {
                let worn = SlotWorn {
                    hull: hull.map(String::from),
                    skin: None,
                };
                let to = format!("{}.pack", field::worn_file(mode, team, &worn));
                let entry = oag_raceplay::hull_entry(title, mode, team, hull);
                ships.push(Job::new(&entry, to, raced, &shown));
                // The boost plume that goes with this hull, the first of its names the disc ships.
                let plume = oag_raceplay::boost_entries(title, mode, team, worn.hull.as_deref())
                    .into_iter()
                    .find(|name| kept.locate(name).is_some());
                if let Some(name) = plume {
                    let hull_file = field::hull_file(mode, team, worn.hull.as_deref());
                    let to = format!("{hull_file}.plume.pack");
                    ships.push(Job::new(&name, to, &["--plume"], &shown));
                }
                // The absorb and LeachBeam glows over it, whatever it is painted.
                if oag_raceplay::craft_glow::overlays_worn(title)[0] {
                    let hull_file = field::hull_file(mode, team, worn.hull.as_deref());
                    let to = format!("{hull_file}.glow.pack");
                    ships.push(Job::new(&entry, to, &["--glow"], &shown));
                }
                for &skin in worn_paints.iter().filter(|_| painted) {
                    let worn = SlotWorn {
                        skin: Some(skin.to_string()),
                        hull: worn.hull.clone(),
                    };
                    let to = format!("{}.pack", field::worn_file(mode, team, &worn));
                    let more = [raced, &["--paint", skin]].concat();
                    ships.push(Job::new(&entry, to, &more, &shown));
                }
            }
            // What the hull becomes once it has blown up; a team without one keeps its hull.
            let entry = field::wreck_entry(title, mode, team);
            if kept.locate(&entry).is_some() {
                let to = format!("{}.pack", field::wreck_file(mode, team));
                ships.push(Job::new(&entry, to, &["--hull"], &shown));
            }
        }
    }

    run(store, meter, &mut pack_source, image, Stage::Ships, &ships)?;

    let mut models = Vec::new();
    for (name, (entry, race, skin)) in &crafts {
        let mut more = vec!["--weapon"];
        if let Some(skin) = skin {
            more.extend(["--paint", skin]);
        }
        if let Some(race) = race {
            more.extend(["--seat", race]);
        }
        // Pure's medal cups flash through their extra pass.
        if name.starts_with("cup-") && shell.pure_pages.is_some() {
            more.push("--shine");
        }
        models.push(Job::new(entry, format!("{name}.pack"), &more, name));
    }

    // The start countdown of a circuit with no gantry.
    let hud = Field::load(
        disc_path,
        &choice(
            oag_race::Mode::TimeTrial,
            &lists.circuits.race[0].entry,
            &lists.teams[0].id,
            &lists.classes[0].id,
        ),
    )
    .map_err(|e| anyhow!("{e}"))?
    .hud;
    store.folder(Path::new("countdown"))?;
    for (file, name) in [
        ("digits", n3ds_drive::countdown::DIGITS),
        ("ring", n3ds_drive::countdown::RING),
    ]
    .into_iter()
    .filter(|_| title.hud_art.start_countdown.is_some())
    {
        match n3ds_drive::countdown::widget(&hud, name) {
            Ok(widget) => {
                let to = format!("countdown/{file}.pack");
                models.push(Job::new(&widget.src, to, &["--weapon"], file));
            }
            Err(error) => meter.line(&format!("  no countdown {file}: {error}")),
        }
    }

    // The weapons that fly as models, where the title names one.
    let weapon_models = title.weapon_models;
    for (name, entry) in [
        ("rocket", weapon_models.rocket),
        ("mine", weapon_models.mine),
        ("bomb", weapon_models.bomb),
    ] {
        let entry = entry.with_context(|| format!("the title names no {name} model"))?;
        let to = format!("weapon-{name}.pack");
        models.push(Job::new(entry, to, &["--weapon"], name));
    }
    // A Cannon round's model, for a title whose round flies as one.
    if let Some(entry) = weapon_models.cannon {
        let to = "weapon-cannon.pack".to_string();
        models.push(Job::new(entry, to, &["--weapon"], "cannon"));
    }

    // The blasts' and the shields' models, each left out where the disc has none.
    for model in EffectModel::ALL {
        let Some(entry) = effect_entry(model, title).filter(|e| kept.locate(e).is_some()) else {
            meter.line(&format!("  no {} model", model.name()));
            continue;
        };
        let to = format!("effect-{}.pack", model.name());
        models.push(Job::new(entry, to, &["--weapon"], model.name()));
    }
    let own_hulls = std::iter::once(None).chain(
        title
            .race
            .hull_variants
            .into_iter()
            .flatten()
            .map(|variant| Some(variant.stem)),
    );
    let mut shells = std::collections::BTreeSet::new();
    for (team, own) in dealt
        .iter()
        .flat_map(|team| own_hulls.clone().map(move |o| (team, o)))
    {
        let file = shield_file(team, own);
        if !shells.insert(file.clone()) {
            continue;
        }
        let names = shield_entries(title, kept.layout.platform, team, own);
        let Some(entry) = names.iter().find(|name| kept.locate(name).is_some()) else {
            meter.line(&format!("  no shield shell for {team}"));
            continue;
        };
        models.push(Job::new(entry, format!("{file}.pack"), &["--weapon"], team));
    }

    run(
        store,
        meter,
        &mut pack_source,
        image,
        Stage::Models,
        &models,
    )?;

    store.write(
        Path::new("choices.txt"),
        choices_text(&lists, title).as_bytes(),
    )?;
    for language in &languages {
        meter.step(Stage::Menu, language)?;
        let worded =
            Offer::parse(&disc_offer::choices(image, Some(language)).map_err(|e| anyhow!(e))?)
                .map_err(|e| anyhow!(e))?;
        store.write(
            Path::new(&n3ds_drive::disc_offer::choices_file(language)),
            choices_text(&relabelled(&lists, &worded), title).as_bytes(),
        )?;
    }
    store.write(Path::new(tuning::FILE), mods.to_text().as_bytes())?;
    match oag_source::art::read(image, |_| None) {
        Some(art) => store.write(
            Path::new(n3ds_drive::art::FILE),
            &n3ds_drive::art::bytes(art),
        )?,
        None => meter.line("  no picture on the disc"),
    }
    // Last: a folder a run did not finish has none.
    music::pack(store, meter, image, request.songs)?;
    store.write(Path::new("version"), DATA_VERSION.as_bytes())?;
    meter.finish();
    Ok(())
}

/// What a circuit's pack is asked for beyond its draws: the map of the vertices the Quake's
/// wave lifts, where the title ripples its road.
fn circuit_args(
    title: &oag_title::Title,
    platform: oag_title::Platform,
) -> &'static [&'static str] {
    match title.looks.road_ripple.applies(platform) {
        true => &["--ripple"],
        false => &[],
    }
}

/// The packer's arguments for a craft's race hull.
fn hull_args(title: &oag_title::Title, platform: oag_title::Platform) -> &'static [&'static str] {
    match title.looks.hull_shine.applies(platform) {
        true => &["--hull", "--shine"],
        false => &["--hull"],
    }
}

#[cfg(test)]
mod tests {
    use super::{Circuits, Item, circuits_of};

    fn items(ids: &[&str]) -> Vec<Item> {
        ids.iter()
            .map(|id| Item {
                id: (*id).into(),
                label: String::new(),
                entry: String::new(),
            })
            .collect()
    }

    fn ids(items: &[Item]) -> Vec<&str> {
        items.iter().map(|item| item.id.as_str()).collect()
    }

    #[test]
    fn a_pulse_circuit_is_packed_with_its_road_map_and_a_pure_one_is_not() {
        let psp = oag_title::Platform::Psp;
        assert_eq!(super::circuit_args(oag_pulse::TITLE, psp), ["--ripple"]);
        assert!(super::circuit_args(oag_pure::TITLE, psp).is_empty());
    }

    #[test]
    fn a_pulse_race_hull_is_packed_with_its_extra_pass() {
        let args = super::hull_args(oag_pulse::TITLE, oag_title::Platform::Psp);
        assert_eq!(args, ["--hull", "--shine"]);
    }

    #[test]
    fn a_zone_list_apart_from_the_race_one_comes_whole() {
        let offered = Circuits {
            race: items(&["Vineta K", "Sol 2"]),
            zone: items(&["Zone 1", "Zone 2"]),
            ..Circuits::default()
        };
        let picked = circuits_of(&offered, "vineta k").expect("circuits");
        assert_eq!(ids(&picked.race), ["Vineta K"]);
        assert_eq!(ids(&picked.zone), ["Zone 1", "Zone 2"]);
        let one = circuits_of(&offered, "Vineta K,Zone 2").expect("circuits");
        assert_eq!(ids(&one.zone), ["Zone 2"]);
        assert!(circuits_of(&offered, "Zone 2").is_err());
    }

    #[test]
    fn a_zone_list_of_race_circuits_takes_only_the_named_ones() {
        let offered = Circuits {
            race: items(&["16_Track", "07_Track"]),
            zone: items(&["16_Track"]),
            ..Circuits::default()
        };
        let picked = circuits_of(&offered, "07_Track").expect("circuits");
        assert_eq!(ids(&picked.race), ["07_Track"]);
        assert!(picked.zone.is_empty());
        let both = circuits_of(&offered, "16_Track,07_Track").expect("circuits");
        assert_eq!(ids(&both.zone), ["16_Track"]);
    }

    #[test]
    fn the_folder_takes_the_rebalance_from_its_own_manifest() {
        let mods = super::official_mods().expect("official mods");
        let set = super::tuning_of(oag_pulse::TITLE, &mods);
        let paths: Vec<String> = set.0.iter().map(|(_, patch)| patch.path()).collect();
        assert!(
            set.0.iter().all(|(id, _)| id == "oag.rebalance"),
            "{paths:?}"
        );
        for path in [
            "elimination.leachbeam.damage",
            "elimination.leachbeam.active_time",
            "elimination.leachbeam.slowShipFactor",
            "elimination.shield.time",
        ] {
            assert!(paths.iter().any(|p| p == path), "{path} in {paths:?}");
        }
    }
}
