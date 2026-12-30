//! `convert <image> <outdir> <circuits> <teams> <classes>`: writes the console's data
//! folder from the user's own disc. The three lists are comma-separated ids as the disc
//! names them (`16_Track`, `Assegai`, `VENOM`); the first team and class are the menu's
//! defaults.
//!
//! The folder holds `version`, `choices.txt` (what the menu offers, with the disc's own
//! names), `disc/` (what a race reads of the disc), `circuits/<id>/`, the craft packs,
//! `plans/<circuit>-<class>-<team>-<mode>-<weapons>.bin`.

use n3ds_drive::fx::{effect_entry, shield_entries};
use oag_raceplay::port_arming::{EffectModel, shield_file};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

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

#[path = "../music.rs"]
mod music;
#[path = "../pure_menu.rs"]
mod pure_menu;

const GANTRY: &str = "/Data/Environments/321_Go/321Go_StartFinish.vex";

/// What the project's official mods that are on unless switched off set on `title`'s weapon
/// tables, as the desktop applies them.
fn official_tuning(title: &oag_title::Title) -> Result<Tuning> {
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
    let slug = oag_source::layers::slug(title);
    let mut set = Vec::new();
    for folder in folders {
        let manifest = oag_mod::Mod::open(&folder)?.manifest;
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
    Ok(Tuning(set))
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
) -> Result<Offer> {
    let mut offer = Offer::parse(&disc_offer::choices(image, None).map_err(|e| anyhow!(e))?)
        .map_err(|e| anyhow!(e))?;
    let picked = circuits_of(&offer.circuits, circuits)?;
    offer.circuits = if with_open {
        with_open_circuits(image, &offer, &picked)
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

/// `picked` and the circuits of `disc` a profile with no records may race, in the disc's
/// order.
fn with_open_circuits(image: &str, disc: &Offer, picked: &Circuits) -> Circuits {
    let (locks, unread) = n3ds_drive::locks::Locks::read(image, disc.title());
    if let Some(unread) = unread {
        println!("{unread}");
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
        ensure!(found, "no circuit {id} on the disc");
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

/// The `items` whose ids the comma-separated `ids` name, in that order.
fn named(items: &[Item], ids: &str, what: &str) -> Result<Vec<Item>> {
    ids.split(',')
        .map(|id| {
            items
                .iter()
                .find(|item| item.id.eq_ignore_ascii_case(id))
                .cloned()
                .with_context(|| {
                    let all: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
                    format!("no {what} {id}; the disc has {all:?}")
                })
        })
        .collect()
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

fn pack(out: &Path, image: &str, entry: &str, to: PathBuf, more: &[&str]) -> Result<()> {
    let packer = std::env::current_exe()?.with_file_name("n3ds-packer");
    let done = Command::new(packer)
        .arg(format!("{image}:PSP_GAME/USRDIR/Data.wad"))
        .arg(entry)
        .arg(out.join(&to))
        .args(more)
        .output()
        .context("running n3ds-packer (build it beside this first)")?;
    ensure!(
        done.status.success(),
        "packing {entry}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
    println!("  {}", to.display());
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
fn pack_adverts(out: &Path, image: &str, entry: &str, at: &Path) -> Result<()> {
    let moving = std::fs::read(out.join(at).join("circuit.move"))?;
    let moving = oag_console_pack::moving::read(&moving).context("circuit.move")?;
    let slots: BTreeSet<u16> = moving.card.draws.iter().map(|&(_, slot)| slot).collect();
    for slot in slots.into_iter().filter(|&slot| slot != 8) {
        pack(
            out,
            image,
            entry,
            at.join(format!("advert{slot}.pack")),
            &["--advert", &slot.to_string()],
        )?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `tuning <image> <file>`: the weapon values alone, for `same-as-desktop.sh`.
    if let [command, image, file] = args.as_slice()
        && command == "tuning"
    {
        let title = oag_source::title::open_source(image, Vec::new(), Vec::new())?.title;
        std::fs::write(file, official_tuning(title)?.to_text())?;
        return Ok(());
    }
    let [image, out, circuits, teams, classes] = args.as_slice() else {
        anyhow::bail!("usage: convert <image> <outdir> <circuits> <teams> <classes>");
    };
    let out = Path::new(out);
    let out_marker = out.join("unlockall");
    let lists = lists(image, circuits, teams, classes, !out_marker.exists())?;
    let title = lists.title();
    let mods = official_tuning(title)?;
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
        std::fs::create_dir_all(out.join(folder))?;
    }

    // The hulls a circuit flies instead of a team's own, where the title has any.
    let mut circuit_hulls = BTreeSet::new();
    // Everything a race of any choice reads of the disc, recorded over one load of each.
    oag_assets::record::start(Path::new(image));
    let mut sound = Sound::new(sound::RATE);
    // Every team some grid has flown.
    let mut dealt = BTreeSet::new();
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    for &mode in &lists.modes {
        for Item { entry, .. } in lists.circuits.of(mode) {
            // The flight over the grid: a console's race reads it, this program's does not.
            oag_raceplay::load_flight(&mut disc.archives, title, entry, mode, &mut Vec::new());
            for Item { id: team, .. } in &lists.teams {
                for (index, class) in lists.classes.iter().enumerate() {
                    let choice = choice(mode, entry, team, &class.id);
                    let mut field = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
                    circuit_hulls.extend(field.circuit_hull);
                    dealt.extend(field.teams.iter().map(|team| team.to_lowercase()));
                    field
                        .load_effects(image, &choice)
                        .map_err(|e| anyhow!("{e}"))?;
                    // The banks do not follow the speed class.
                    if index == 0 {
                        sound
                            .load(image, &choice, &mut field)
                            .map_err(|e| anyhow!("{e}"))?;
                    }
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
        choice.hull = variant.stem.to_string();
        let mut field = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
        field
            .load_effects(image, &choice)
            .map_err(|e| anyhow!("{e}"))?;
    }
    // A player's race deals its grid afresh, out of a roster that may be larger than one.
    for team in title.teams {
        let entry = oag_raceplay::hull_entry(title, oag_race::Mode::SingleRace, team.id, None);
        if disc.archives.locate(&entry).is_some() && !dealt.contains(&team.id.to_lowercase()) {
            let choice = choice(
                oag_race::Mode::SingleRace,
                &lists.circuits.race[0].entry,
                team.id,
                &lists.classes[0].id,
            );
            let mut field = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
            field
                .load_effects(image, &choice)
                .map_err(|e| anyhow!("{e}"))?;
            dealt.extend(field.teams.iter().map(|team| team.to_lowercase()));
            dealt.insert(team.id.to_lowercase());
        }
    }
    // Read for the recorder: a team no field was dealt still needs its numbers in `disc/`.
    for Item { id: team, .. } in &lists.teams {
        let dir = title.race.handling_dir_for(team);
        disc.archives
            .read_name(&format!(r"{dir}\{team}\handlingstats.xml"))?;
    }
    // And what the menu draws with.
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
    // The front-end hulls `Team Selection` turns: each pack's entry and the race hull whose
    // hinges seat its flaps.
    let mut crafts = std::collections::BTreeMap::new();
    for language in &languages {
        let worded = n3ds_drive::shell::load(
            image,
            n3ds_drive::menu::SUPPORT,
            title,
            Some(language),
            &mut Vec::new(),
        )
        .map_err(|e| anyhow!("the disc's front end in {language}: {e}"))?;
        let hulls = [oag_race::Mode::SingleRace, oag_race::Mode::Zone];
        // Pulse's RACE CAMPAIGN screens read on the console what they read here.
        if title.name == oag_pulse::TITLE.name {
            n3ds_drive::campaign::Campaign::open(
                image,
                title,
                &worded.layout,
                &worded.strings,
                Default::default(),
            )
            .map_err(|e| anyhow!("the disc's campaign in {language}: {e}"))?;
        }
        // Pure's SINGLE PLAYER chain, every screen's art.
        if title.campaign.list_entry.is_some() {
            pure_menu::record(image, title, &worded)
                .with_context(|| format!("the disc's campaign in {language}"))?;
        }
        if title.name == oag_pulse::TITLE.name || title.campaign.list_entry.is_some() {
            // And the Team Selection a cell or an event opens, with each team's screen and hull.
            // What `Team Selection` may show: each team's ordinary hull, the row's other
            // hulls and its paints.
            let mut archives = oag_assets::Archives::open(image, title)?;
            let skins = declared_skins(&mut archives, title);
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
                {
                    let (mut page, _) = n3ds_drive::team_select::TeamSelect::open(
                        &n3ds_drive::team_select::Opening {
                            livery: "",
                            hulls_of: &|_| Vec::new(),
                            skins_of: &|_| Vec::new(),
                            source: image,
                            title,
                            layout: &worded.layout,
                            strings: &worded.strings,
                            records: &Default::default(),
                            teams: &lists.teams,
                            mode,
                            selected: &lists.teams[0].id,
                        },
                    )
                    .map_err(|e| anyhow!("the disc's Team Selection in {language}: {e}"))?;
                    // A team's still and stat bars, where its screen authors them.
                    for line in page.load_every(&mut archives, &worded.strings) {
                        println!("{line}");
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
                                    &mut archives,
                                    &worded.strings,
                                    oag_display::space::Space::PSP,
                                )
                                .map_err(|e| anyhow!("{}'s ship: {e}", team.id))?;
                            if let Some(craft) = craft {
                                crafts.insert(
                                    craft.pack,
                                    (craft.entry, craft.race_entry, craft.skin),
                                );
                            }
                        }
                    }
                }
            }
        }
        if title.name == oag_pulse::TITLE.name {
            let mut archives = oag_assets::Archives::open(image, title)?;
            // And `Track Creation`, with every circuit's stills, outline and length.
            let (locks, _) = n3ds_drive::locks::Locks::read(image, title);
            oag_raceplay::campaign::unlock::set_unlock_all(true);
            let classes = lists.classes.first().map_or("", |item| item.id.as_str());
            for mode in hulls.into_iter().filter(|mode| lists.modes.contains(mode)) {
                let circuits = lists.circuits.of(mode);
                let (mut page, _) = n3ds_drive::track_select::TrackSelect::open(
                    &n3ds_drive::track_select::Opening {
                        source: image,
                        title,
                        layout: &worded.layout,
                        strings: &worded.strings,
                        records: &Default::default(),
                        locks: &locks,
                        circuits,
                        mode,
                        class: classes,
                        selected: &circuits[0].id,
                    },
                )
                .map_err(|e| anyhow!("the disc's Track Select in {language}: {e}"))?;
                let (outlines, lines) = page.load_every(&mut archives, image);
                for line in lines {
                    println!("{line}");
                }
                for (name, entry) in outlines {
                    crafts.insert(name, (entry, None, None));
                }
            }
            oag_raceplay::campaign::unlock::set_unlock_all(false);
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
        Ok(picture) => std::fs::write(
            out.join(n3ds_drive::saving::STICK_FILE),
            n3ds_drive::saving::pack_stick(&picture),
        )?,
        Err(why) => println!("no save icon: {why}"),
    }
    for line in icon_lines {
        println!("{line}");
    }
    // The RACE page's locks read on the console what they read here.
    if let (_, Some(unread)) = n3ds_drive::locks::Locks::read(image, title) {
        println!("{unread}");
    }
    let recording = oag_assets::record::stop().context("the recorder stopped early")?;
    let rows = extract::write_files(Path::new(image), &recording, &out.join("disc"))?;
    println!("disc: {} files", rows.len());
    // Without it a folder of Pure's archives is taken for Pulse's, which share their names.
    let manifest = Manifest {
        title: title.name.to_string(),
        extractor: "n3ds-packer".to_string(),
        serial: disc.archives.layout.serial.clone().unwrap_or_default(),
        files: rows,
        ..Manifest::default()
    };
    std::fs::write(out.join("disc").join(MANIFEST), manifest.to_text())?;

    // Speed plans, learned here as the console would learn them. The original's driver reads
    // none on a closed lap; a forked circuit's routes still need theirs.
    let disc = out.join("disc");
    let disc = disc.to_str().context("a path")?;
    let first = lists.first();
    // The WEAPONS row's values, or the word a pick holds where the title has no such row.
    let weapons: Vec<String> = if lists.weapons.is_empty() {
        vec![first.weapons.clone()]
    } else {
        lists.weapons.iter().map(|item| item.id.clone()).collect()
    };
    for Item { id, entry, .. } in &lists.circuits.race {
        for Item { id: class, .. } in &lists.classes {
            for Item { id: team, .. } in &lists.teams {
                // Plans are learned for one race: each mode with opponents, and with weapons
                // and without where the mode lets the player pick.
                for &mode in lists.modes.iter().filter(|mode| mode.has_opponents()) {
                    let picks = if mode.weapons_choosable() {
                        weapons.len()
                    } else {
                        1
                    };
                    for value in &weapons[..picks] {
                        let mut race = choice(mode, entry, team, class);
                        race.weapons = value != "Off";
                        let parts = plans::parts(id, class, team, mode, value);
                        let file = out.join("plans").join(format!("{}.bin", parts.join("-")));
                        let mut field = Field::load(disc, &race)
                            .map_err(|e| anyhow!("from the extraction: {e}"))?;
                        let learned = field.bake_plans().map_err(|e| anyhow!("{e}"))?;
                        // With nothing to learn the file is its header alone.
                        if learned.len() > EMPTY_PLANS {
                            std::fs::write(file, learned)?;
                        }
                    }
                }
            }
        }
        println!("  plans of {id}");
    }

    // Which vertices the Quake's wave lifts, where the title ripples its road.
    let platform = oag_source::title::open_source(image, Vec::new(), Vec::new())?
        .archives
        .layout
        .platform;
    let ripple = circuit_args(title, platform);
    let cards = title.adverts.filter(|adverts| adverts.gantry_card);
    for Item { id, entry, .. } in &lists.circuits.race {
        let at = PathBuf::from("circuits").join(id);
        std::fs::create_dir_all(out.join(&at))?;
        pack(out, image, entry, at.join("circuit.pack"), ripple)?;
        pack(out, image, entry, at.join("sky.pack"), &["--sky"])?;
        if cards.is_some() {
            pack(
                out,
                image,
                entry,
                at.join("gantry.pack"),
                &["--gantry", GANTRY],
            )?;
        }
        if title.adverts.is_some() {
            pack_adverts(out, image, entry, &at)?;
        }
    }
    // Zone flies an environment of its own, which stands no gantry. A circuit that is its
    // own Zone environment is packed as one.
    let zoned = lists
        .modes
        .contains(&oag_race::Mode::Zone)
        .then_some(&lists.circuits.zone);
    for Item { id, entry, .. } in zoned.into_iter().flatten() {
        let zone = title.race.zone.variant_of(entry);
        let at = PathBuf::from("circuits")
            .join(id)
            .join(oag_console_pack::ZONE_FOLDER);
        std::fs::create_dir_all(out.join(&at))?;
        pack(out, image, &zone, at.join("circuit.pack"), ripple)?;
        pack(out, image, &zone, at.join("sky.pack"), &["--sky"])?;
        if title.adverts.is_some() {
            pack_adverts(out, image, &zone, &at)?;
        }
    }
    // The whole grid's hulls, whichever team the person flies.
    let kept = oag_source::title::open_source(disc, Vec::new(), Vec::new())?.archives;
    // Every paint a hull may wear: the row's, and what a mode forces over it.
    let paints = {
        let mut archives = oag_assets::Archives::open(image, title)?;
        let mut paints: Vec<(String, String)> = declared_skins(&mut archives, title)
            .into_iter()
            .map(|(id, skin)| (id, skin.location))
            .collect();
        paints.extend(oag_raceplay::offered_skins(
            &mut archives,
            title,
            &lists.modes,
            &mut Vec::new(),
        ));
        paints.sort();
        paints.dedup();
        paints
    };
    // Zone flies a hull of its own per team.
    let hulled = [oag_race::Mode::SingleRace, oag_race::Mode::Zone];
    for team in &dealt {
        for mode in hulled.into_iter().filter(|mode| lists.modes.contains(mode)) {
            let zone = mode == oag_race::Mode::Zone;
            // Zone's craft is the mode's, on whatever circuit.
            let circuits = circuit_hulls.iter().copied().filter(|_| !zone).map(Some);
            // And the VARIANT row's other hulls, where the team ships them.
            let ordinary = title.race.ships_for(&team).hull;
            let variants = title
                .race
                .hull_variants
                .into_iter()
                .flatten()
                .map(|variant| variant.stem)
                .filter(|stem| !zone && !stem.eq_ignore_ascii_case(ordinary))
                .filter(|stem| {
                    let ships = title.race.ships_for(&team);
                    let entry = ships.hull_entry_name(&team, None, Some(stem));
                    kept.locate(&entry).is_some()
                })
                .map(Some);
            let worn_paints: Vec<&str> = paints
                .iter()
                .filter(|(id, _)| !zone && id.eq_ignore_ascii_case(&team))
                .map(|(_, skin)| skin.as_str())
                .collect();
            // A picked hull takes no paint, so only what the field flies besides it is painted.
            let flown = std::iter::once(None)
                .chain(circuits)
                .map(|hull| (hull, true))
                .chain(variants.map(|hull| (hull, false)));
            // A craft's own hull is packed with its extra pass where the title draws one; its
            // wreck never wears it.
            let raced = hull_args(title, kept.layout.platform);
            for (hull, painted) in flown {
                let worn = SlotWorn {
                    hull: hull.map(String::from),
                    skin: None,
                };
                let to = PathBuf::from(format!("{}.pack", field::worn_file(mode, &team, &worn)));
                let entry = oag_raceplay::hull_entry(title, mode, &team, hull);
                pack(out, image, &entry, to, raced)?;
                // The boost plume that goes with this hull, the first of its names the disc ships.
                let plume = oag_raceplay::boost_entries(title, mode, &team, worn.hull.as_deref())
                    .into_iter()
                    .find(|name| kept.locate(name).is_some());
                if let Some(name) = plume {
                    let hull_file = field::hull_file(mode, &team, worn.hull.as_deref());
                    let to = PathBuf::from(format!("{hull_file}.plume.pack"));
                    pack(out, image, &name, to, &["--plume"])?;
                }
                // The absorb and LeachBeam glows over it, whatever it is painted.
                if oag_raceplay::craft_glow::overlays_worn(title)[0] {
                    let hull_file = field::hull_file(mode, &team, worn.hull.as_deref());
                    let to = PathBuf::from(format!("{hull_file}.glow.pack"));
                    pack(out, image, &entry, to, &["--glow"])?;
                }
                for &skin in worn_paints.iter().filter(|_| painted) {
                    let worn = SlotWorn {
                        skin: Some(skin.to_string()),
                        hull: worn.hull.clone(),
                    };
                    let to = format!("{}.pack", field::worn_file(mode, &team, &worn));
                    let more = [raced, &["--paint", skin]].concat();
                    pack(out, image, &entry, PathBuf::from(to), &more)?;
                }
            }
            // What the hull becomes once it has blown up; a team without one keeps its hull.
            let entry = field::wreck_entry(title, mode, &team);
            if kept.locate(&entry).is_some() {
                let to = PathBuf::from(format!("{}.pack", field::wreck_file(mode, &team)));
                pack(out, image, &entry, to, &["--hull"])?;
            }
        }
    }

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
        pack(
            out,
            image,
            entry,
            PathBuf::from(format!("{name}.pack")),
            &more,
        )?;
    }

    // The start countdown of a circuit with no gantry.
    let hud = Field::load(
        disc,
        &choice(
            oag_race::Mode::TimeTrial,
            &lists.circuits.race[0].entry,
            &lists.teams[0].id,
            &lists.classes[0].id,
        ),
    )
    .map_err(|e| anyhow!("{e}"))?
    .hud;
    std::fs::create_dir_all(out.join("countdown"))?;
    for (file, name) in [
        ("digits", n3ds_drive::countdown::DIGITS),
        ("ring", n3ds_drive::countdown::RING),
    ]
    .into_iter()
    .filter(|_| title.hud_art.start_countdown.is_some())
    {
        match n3ds_drive::countdown::widget(&hud, name) {
            Ok(widget) => {
                let to = PathBuf::from(format!("countdown/{file}.pack"));
                pack(out, image, &widget.src, to, &["--weapon"])?;
            }
            Err(error) => println!("  no countdown {file}: {error}"),
        }
    }

    // The weapons that fly as models, where the title names one.
    let models = title.weapon_models;
    for (name, entry) in [
        ("rocket", models.rocket),
        ("mine", models.mine),
        ("bomb", models.bomb),
    ] {
        let entry = entry.with_context(|| format!("the title names no {name} model"))?;
        let to = PathBuf::from(format!("weapon-{name}.pack"));
        pack(out, image, entry, to, &["--weapon"])?;
    }
    // A Cannon round's model, for a title whose round flies as one.
    if let Some(entry) = models.cannon {
        pack(
            out,
            image,
            entry,
            PathBuf::from("weapon-cannon.pack"),
            &["--weapon"],
        )?;
    }

    // The blasts' and the shields' models, each left out where the disc has none.
    for model in EffectModel::ALL {
        let Some(entry) = effect_entry(model, title).filter(|e| kept.locate(e).is_some()) else {
            println!("  no {} model", model.name());
            continue;
        };
        let to = PathBuf::from(format!("effect-{}.pack", model.name()));
        pack(out, image, entry, to, &["--weapon"])?;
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
            println!("  no shield shell for {team}");
            continue;
        };
        pack(
            out,
            image,
            entry,
            PathBuf::from(format!("{file}.pack")),
            &["--weapon"],
        )?;
    }

    std::fs::write(out.join("choices.txt"), choices_text(&lists, title))?;
    for language in &languages {
        let worded =
            Offer::parse(&disc_offer::choices(image, Some(language)).map_err(|e| anyhow!(e))?)
                .map_err(|e| anyhow!(e))?;
        std::fs::write(
            out.join(n3ds_drive::disc_offer::choices_file(language)),
            choices_text(&relabelled(&lists, &worded), title),
        )?;
    }
    std::fs::write(out.join(tuning::FILE), mods.to_text())?;
    match oag_source::art::read(image, |_| None) {
        Some(art) => std::fs::write(out.join(n3ds_drive::art::FILE), n3ds_drive::art::bytes(art))?,
        None => println!("  no picture on the disc"),
    }
    // Last: a folder a run did not finish has none.
    // `OAG_MUSIC_SONGS` keeps a folder that goes inside a program small.
    let songs = std::env::var("OAG_MUSIC_SONGS")
        .ok()
        .and_then(|count| count.parse().ok());
    for line in music::pack(out, image, songs)? {
        println!("{line}");
    }
    std::fs::write(out.join("version"), DATA_VERSION)?;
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
        let set = super::official_tuning(oag_pulse::TITLE).expect("official mods");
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
