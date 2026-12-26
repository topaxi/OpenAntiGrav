//! `convert <image> <outdir> <circuits> <teams> <classes>`: writes the console's data
//! folder from the user's own disc. The three lists are comma-separated ids as the disc
//! names them (`16_Track`, `Assegai`, `VENOM`); the first team and class are the menu's
//! defaults.
//!
//! The folder holds `version`, `choices.txt` (what the menu offers, with the disc's own
//! names), `disc/` (what a race reads of the disc), `circuits/<id>/`, the craft packs,
//! `handling/<team>.xml` and `plans/<circuit>-<class>-<team>-<mode>-<weapons>.bin`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, anyhow, ensure};
use n3ds_drive::field::{self, Choice, Field};
use n3ds_drive::plans;
use n3ds_drive::sound::{self, Sound};
use oag_console_pack::DATA_VERSION;
use oag_raceplay::front::tuning::{self, Tuning};
use oag_source::extract;

const GANTRY: &str = "/Data/Environments/321_Go/321Go_StartFinish.vex";

struct Lists {
    title: &'static oag_title::Title,
    /// Circuit id, `.vex` entry and the disc's name for it.
    circuits: Vec<(String, String, String)>,
    /// Team id and the disc's name.
    teams: Vec<(String, String)>,
    classes: Vec<String>,
    /// The front end's `Weapons` list: each value and the disc's word for it.
    weapons: Vec<(String, String)>,
    /// The race page's modes on this disc.
    modes: Vec<oag_race::Mode>,
    /// The front end's `Eliminations` list.
    kills: Vec<String>,
}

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

/// Each entry's string id (or plain text) and value in the front end's `list` (`oag-game`'s
/// `list_entries`, which a port cannot link). The row's own `<Values>` label is no entry.
fn list_entries(xml: &str, list: &str) -> Vec<(String, Option<String>)> {
    let Some(at) = xml.find(&format!("name=\"{list}\"")) else {
        return Vec::new();
    };
    let body = &xml[at..];
    let body = &body[..body.find("</List>").unwrap_or(body.len())];
    body.split('<')
        .filter_map(|tag| {
            let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
            if tag.split_whitespace().next() == Some("Values") {
                return None;
            }
            let attribute = |key: &str| {
                let rest = tag.split(&format!(" {key}=\"")).nth(1)?;
                rest.split('"').next().map(str::to_string)
            };
            Some((
                attribute("string").or_else(|| attribute("idstring"))?,
                attribute("value"),
            ))
        })
        .collect()
}

fn lists(image: &str, circuits: &str, teams: &str, classes: &str) -> Result<Lists> {
    let opened = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    let title = opened.title;
    let mut archives = opened.archives;
    let mut report = Vec::new();
    let definition = title.plugin_definition;
    let front_end = title.front_end.context("the title has no front end")?;
    let plugins = front_end.offered_languages(archives.layout.serial.as_deref());
    let languages = oag_ui::language::load::load_languages(
        &mut archives,
        plugins,
        front_end.disc_strings,
        &mut report,
    );
    let strings =
        oag_ui::language::load::load_strings(&mut archives, &languages, None, &mut report);
    let documents = oag_raceplay::catalogue::documents(&mut archives, &[definition]);
    let tracks = oag_raceplay::catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds);
    let names = Default::default();
    let found = circuits
        .split(',')
        .map(|id| {
            let track = tracks
                .iter()
                .find(|t| t.id.eq_ignore_ascii_case(id))
                .with_context(|| {
                    let all: Vec<&str> = tracks.iter().map(|t| t.id.as_str()).collect();
                    format!("no circuit {id}; the disc has {all:?}")
                })?;
            let label = oag_raceplay::catalogue::label(track, &names, &strings, &tracks);
            Ok((track.id.clone(), track.entry_name(), label.to_string()))
        })
        .collect::<Result<_>>()?;
    let declared: Vec<_> = documents
        .iter()
        .flat_map(|document| oag_raceplay::catalogue::teams(document))
        .collect();
    let teams = teams
        .split(',')
        .map(|id| {
            let team = declared
                .iter()
                .find(|t| t.id.eq_ignore_ascii_case(id))
                .with_context(|| format!("no team {id}"))?;
            Ok((team.id.clone(), team.label(&strings).to_string()))
        })
        .collect::<Result<_>>()?;
    let setup = front_end
        .race_setup
        .context("the title names no race setup")?;
    let setup = oag_tables::fexml::text(&archives.read_name(setup)?)
        .map_err(|e| anyhow!("the race setup: {e}"))?;
    let weapons = list_entries(&setup, "Weapons")
        .into_iter()
        .filter_map(|(id, value)| Some((value?, strings.get_or_id(&id).to_string())))
        .collect::<Vec<_>>();
    ensure!(
        !weapons.is_empty(),
        "the race setup lists no Weapons values"
    );
    let kills: Vec<String> = list_entries(&setup, "Eliminations")
        .into_iter()
        .map(|(value, _)| value)
        .collect();
    ensure!(!kills.is_empty(), "the race setup lists no Eliminations");
    let held = oag_raceplay::catalogue::modes::mode_data_held(&archives, title);
    let modes = oag_raceplay::catalogue::modes::offered_modes(title, &held);
    Ok(Lists {
        title,
        modes,
        kills,
        weapons,
        circuits: found,
        teams,
        classes: classes.split(',').map(str::to_uppercase).collect(),
    })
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
    let lists = lists(image, circuits, teams, classes)?;
    let mods = official_tuning(lists.title)?;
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
    for folder in ["disc", "handling", "plans", "circuits"] {
        std::fs::create_dir_all(out.join(folder))?;
    }

    // Everything a race of any choice reads of the disc, recorded over one load of each.
    oag_assets::record::start(Path::new(image));
    let mut handling = Vec::new();
    let mut sound = Sound::new(sound::RATE);
    for &mode in &lists.modes {
        for (_, entry, _) in &lists.circuits {
            for (team, _) in &lists.teams {
                for (index, class) in lists.classes.iter().enumerate() {
                    let choice = choice(mode, entry, team, class);
                    let mut field = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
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
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    for (team, _) in &lists.teams {
        let file = disc
            .archives
            .read_name(&format!(r"Data\Ships\{team}\handlingstats.xml"))?;
        handling.push((team.clone(), file));
    }
    // And what the menu draws with.
    n3ds_drive::shell::load(
        image,
        n3ds_drive::menu::SUPPORT,
        oag_pulse::TITLE,
        &mut Vec::new(),
    )
        .map_err(|e| anyhow!("the disc's front end: {e}"))?;
    let recording = oag_assets::record::stop().context("the recorder stopped early")?;
    let rows = extract::write_files(Path::new(image), &recording, &out.join("disc"))?;
    println!("disc: {} files", rows.len());
    for (team, file) in handling {
        std::fs::write(out.join(format!("handling/{team}.xml")), file)?;
    }

    // Speed plans, learned here as the console would learn them. The original's driver reads
    // none on a closed lap; a forked circuit's routes still need theirs.
    let disc = out.join("disc");
    let disc = disc.to_str().context("a path")?;
    for (id, entry, _) in &lists.circuits {
        for class in &lists.classes {
            for (team, _) in &lists.teams {
                // Plans are learned for one race: each mode with opponents, and with weapons
                // and without where the mode lets the player pick.
                for &mode in lists.modes.iter().filter(|mode| mode.has_opponents()) {
                    let picks = if mode.weapons_choosable() {
                        lists.weapons.len()
                    } else {
                        1
                    };
                    for (value, _) in &lists.weapons[..picks] {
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

    for (id, entry, _) in &lists.circuits {
        let at = PathBuf::from("circuits").join(id);
        std::fs::create_dir_all(out.join(&at))?;
        pack(out, image, entry, at.join("circuit.pack"), &[])?;
        pack(out, image, entry, at.join("sky.pack"), &["--sky"])?;
        pack(
            out,
            image,
            entry,
            at.join("gantry.pack"),
            &["--gantry", GANTRY],
        )?;
        pack_adverts(out, image, entry, &at)?;
        // Zone flies an environment of its own, which stands no gantry.
        let zone = lists.title.race.zone.variant_of(entry);
        if lists.modes.contains(&oag_race::Mode::Zone) && zone != *entry {
            let at = at.join(oag_console_pack::ZONE_FOLDER);
            std::fs::create_dir_all(out.join(&at))?;
            pack(out, image, &zone, at.join("circuit.pack"), &[])?;
            pack(out, image, &zone, at.join("sky.pack"), &["--sky"])?;
            pack_adverts(out, image, &zone, &at)?;
        }
    }
    // The whole grid's hulls, whichever team the person flies.
    let grid = Field::load(
        disc,
        &choice(
            oag_race::Mode::SingleRace,
            &lists.circuits[0].1,
            &lists.teams[0].0,
            &lists.classes[0],
        ),
    )
    .map_err(|e| anyhow!("{e}"))?
    .teams;
    // Zone flies a hull of its own per team.
    let hulled = [oag_race::Mode::SingleRace, oag_race::Mode::Zone];
    for team in grid {
        for mode in hulled.into_iter().filter(|mode| lists.modes.contains(mode)) {
            let to = PathBuf::from(format!("{}.pack", field::hull_file(mode, &team)));
            let entry = field::hull_entry(lists.title, mode, &team, None);
            pack(out, image, &entry, to, &["--hull"])?;
        }
    }

    // The start countdown of a circuit with no gantry.
    let hud = Field::load(
        disc,
        &choice(
            oag_race::Mode::TimeTrial,
            &lists.circuits[0].1,
            &lists.teams[0].0,
            &lists.classes[0],
        ),
    )
    .map_err(|e| anyhow!("{e}"))?
    .hud;
    std::fs::create_dir_all(out.join("countdown"))?;
    for (file, name) in [
        ("digits", n3ds_drive::countdown::DIGITS),
        ("ring", n3ds_drive::countdown::RING),
    ] {
        match n3ds_drive::countdown::widget(&hud, name) {
            Ok(widget) => {
                let to = PathBuf::from(format!("countdown/{file}.pack"));
                pack(out, image, &widget.src, to, &["--weapon"])?;
            }
            Err(error) => println!("  no countdown {file}: {error}"),
        }
    }

    // The weapons that fly as models, where the title names one.
    let models = oag_pulse::TITLE.weapon_models;
    for (name, entry) in [
        ("rocket", models.rocket),
        ("mine", models.mine),
        ("bomb", models.bomb),
    ] {
        let entry = entry.with_context(|| format!("the title names no {name} model"))?;
        let to = PathBuf::from(format!("weapon-{name}.pack"));
        pack(out, image, entry, to, &["--weapon"])?;
    }

    let mut choices = format!("title\t{0}\t{0}\n", lists.title.name);
    for mode in &lists.modes {
        choices += &format!("mode\t{0}\t{0}\n", mode.name());
    }
    for value in &lists.kills {
        choices += &format!("kills\t{value}\t{value}\n");
    }
    for (id, entry, label) in &lists.circuits {
        choices += &format!("circuit\t{id}\t{label}\t{entry}\n");
    }
    for (id, label) in &lists.teams {
        choices += &format!("team\t{id}\t{label}\n");
    }
    for class in &lists.classes {
        choices += &format!("class\t{class}\t{class}\n");
    }
    for (value, label) in &lists.weapons {
        choices += &format!("weapons\t{value}\t{label}\n");
    }
    std::fs::write(out.join("choices.txt"), choices)?;
    std::fs::write(out.join(tuning::FILE), mods.to_text())?;
    // Last: a folder a run did not finish has none.
    std::fs::write(out.join("version"), DATA_VERSION)?;
    Ok(())
}

#[cfg(test)]
mod tests {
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
