//! The state hash of the console's race after holding thrust, for `same-as-desktop.sh`.
//! `n3ds-hash <image> <ticks> <track.vex> <team> <class> [ours] [difficulty] [saved=<file>]
//! [autopilot] [unplanned] [every=<ticks>] [mode=<name>] [weapons=off] [kills=<n>] [tuning=<weapon-mods.txt>]`: `autopilot` flies the person's craft,
//! `unplanned` tells the race it has its plans without learning any, `every` prints a hash so often.

use anyhow::{Context, Result, anyhow};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::{Button, Input};
use oag_raceplay::front::tuning::Tuning;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image, ticks, track, team, class, rest @ ..] = args.as_slice() else {
        return Err(anyhow!(
            "usage: hash <image> <ticks> <track.vex> <team> <class> [ours]"
        ));
    };
    let value = |name: &str| rest.iter().find_map(|word| word.strip_prefix(name));
    let mode = match value("mode=") {
        Some(name) => oag_race::Mode::from_name(name).with_context(|| format!("mode {name}"))?,
        None => oag_race::Mode::SingleRace,
    };
    let choice = Choice {
        mode,
        weapons: value("weapons=") != Some("off"),
        kill_target: value("kills=")
            .map(str::parse)
            .transpose()
            .context("kills")?,
        track: track.clone(),
        team: team.clone(),
        class: mode
            .fixed_class()
            .map_or_else(|| class.clone(), |class| class.as_str().to_uppercase()),
        ai_ours: rest.iter().any(|word| word == "ours"),
        difficulty: rest
            .iter()
            .find_map(|word| oag_ai::Difficulty::from_name(word))
            .unwrap_or_default(),
        tuning: match value("tuning=") {
            Some(file) => Tuning::parse(&std::fs::read_to_string(file).context("tuning")?)
                .map_err(|e| anyhow!("{e}"))?,
            None => Tuning::default(),
        },
        ..Choice::default()
    };
    let mut field = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
    // As the console: the saved file's plans where it holds this race's, else learned and saved.
    if let Some(file) = rest.iter().find_map(|word| word.strip_prefix("saved=")) {
        let file = std::path::Path::new(file);
        let key = field
            .plans_key(image, &choice)
            .map_err(|e| anyhow!("{e}"))?;
        if field.race.core.speed_plans_built() {
            println!("plans not read");
        } else if field.take_saved(file, key) {
            println!("plans taken");
        } else {
            field
                .learn_and_save(file, key)
                .map_err(|e| anyhow!("{e}"))?;
            println!("plans learned");
        }
    }
    let word = |name: &str| rest.iter().any(|word| word == name);
    if word("unplanned") {
        let none = field.bake_plans().map_err(|e| anyhow!("{e}"))?;
        field.take_plans(&none).map_err(|e| anyhow!("{e}"))?;
    }
    field.race.core.sim.set_autopilot(word("autopilot"));
    let every = rest
        .iter()
        .find_map(|word| word.strip_prefix("every=")?.parse::<u32>().ok());
    let pad = Pad {
        held: Button::Cross.bit(),
        x: 0,
        y: 0,
        brake: false,
    };
    let mut input = Input::default();
    for tick in 1..=ticks.parse::<u32>().context("ticks")? {
        field.tick(pad.snapshot(&mut input));
        if every.is_some_and(|every| tick % every == 0) {
            println!("tick {tick} {:016x}", field.hash());
        }
    }
    println!("ships {}", field.race.core.sim.world.ship_count);
    println!("final_state_hash {:016x}", field.hash());
    Ok(())
}
