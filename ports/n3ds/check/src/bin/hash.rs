//! The state hash of the console's race after holding thrust, for `same-as-desktop.sh`.
//! `n3ds-hash <image> <ticks> <track.vex> <team> <class> [ours] [difficulty] [saved=<file>]`

use anyhow::{Context, Result, anyhow};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::{Button, Input};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image, ticks, track, team, class, rest @ ..] = args.as_slice() else {
        return Err(anyhow!(
            "usage: hash <image> <ticks> <track.vex> <team> <class> [ours]"
        ));
    };
    let choice = Choice {
        track: track.clone(),
        team: team.clone(),
        class: class.clone(),
        ai_ours: rest.iter().any(|word| word == "ours"),
        difficulty: rest
            .iter()
            .find_map(|word| oag_ai::Difficulty::from_name(word))
            .unwrap_or_default(),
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
    let pad = Pad {
        held: Button::Cross.bit(),
        x: 0,
        y: 0,
    };
    let mut input = Input::default();
    for _ in 0..ticks.parse::<u32>().context("ticks")? {
        field.tick(pad.snapshot(&mut input));
    }
    println!("final_state_hash {:016x}", field.hash());
    Ok(())
}
