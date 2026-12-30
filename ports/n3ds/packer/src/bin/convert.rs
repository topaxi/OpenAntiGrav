//! `convert <image> <outdir> <circuits> <teams> <classes>`: writes the console's data folder
//! from the user's own disc ([`n3ds_packer::convert`]). `OAG_MUSIC_SONGS` keeps a folder that
//! goes inside a program small.

use std::path::{Path, PathBuf};

use n3ds_packer::{Folder, Listener, Request, Step};

/// The report on stdout, and each step as it starts on stderr.
struct Terminal;

impl Listener for Terminal {
    fn step(&mut self, step: &Step<'_>) -> bool {
        eprintln!(
            "[{:3.0}%] {:?} {}/{} {}",
            step.fraction * 100.0,
            step.stage,
            (step.done + 1).min(step.total),
            step.total,
            step.name
        );
        true
    }

    fn line(&mut self, text: &str) {
        println!("{text}");
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mods = n3ds_packer::official_mods()?;
    // `tuning <image> <file>`: the weapon values alone, for `same-as-desktop.sh`.
    if let [command, image, file] = args.as_slice()
        && command == "tuning"
    {
        let title = oag_source::title::open_source(image, Vec::new(), Vec::new())?.title;
        std::fs::write(file, n3ds_packer::tuning_of(title, &mods).to_text())?;
        return Ok(());
    }
    let [image, out, circuits, teams, classes] = args.as_slice() else {
        anyhow::bail!("usage: convert <image> <outdir> <circuits> <teams> <classes>");
    };
    let request = Request {
        image,
        circuits,
        teams,
        classes,
        songs: std::env::var("OAG_MUSIC_SONGS")
            .ok()
            .and_then(|count| count.parse().ok()),
        mods: &mods,
    };
    n3ds_packer::convert(
        &request,
        &Folder(PathBuf::from(Path::new(out))),
        &mut Terminal,
    )
}
