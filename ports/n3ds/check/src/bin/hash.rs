//! The state hash of the console's race after holding thrust, for `same-as-desktop.sh`.
//! `n3ds-hash <image> <ticks> <track.vex> <team> <class>`

use anyhow::{Context, Result, anyhow};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::replay::Pad;
use n3ds_drive::{Button, Input};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image, ticks, track, team, class] = args.as_slice() else {
        return Err(anyhow!(
            "usage: hash <image> <ticks> <track.vex> <team> <class>"
        ));
    };
    let choice = Choice {
        track: track.clone(),
        team: team.clone(),
        class: class.clone(),
        ..Choice::default()
    };
    let mut field = Field::load(image, &choice).map_err(|e| anyhow!("{e}"))?;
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
