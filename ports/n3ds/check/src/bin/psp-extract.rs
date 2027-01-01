//! `psp-extract <image> <outdir>`: the sparse copy of the disc the PSP's first race reads,
//! `<outdir>/disc`: what `field` records, and the exhaust's textures.

use std::path::Path;

use anyhow::{Context as _, Result, anyhow};
use n3ds_drive::field::{Choice, Field, TRACK};
use oag_source::extract::{self, MANIFEST, Manifest};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image, out] = args.as_slice() else {
        return Err(anyhow!("usage: psp-extract <image> <outdir>"));
    };
    let disc = Path::new(out).join("disc");
    std::fs::create_dir_all(&disc)?;
    let choice = Choice {
        weapons: false,
        ..Choice::default()
    };
    oag_assets::record::start(Path::new(image));
    let loaded = Field::load(image, &choice).map_err(|e| anyhow!("{e}"));
    let art = oag_source::title::open_source(image, Vec::new(), Vec::new()).map(|mut source| {
        oag_raceplay::craft_fx::exhaust_art(&mut source.archives, source.title, &mut Vec::new())
    });
    // The start gantry's manifest and model, for the recorder.
    let mut source = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
    let gantry =
        n3ds_drive::gantry::card_model(&mut source.archives, TRACK).map_err(|e| anyhow!("{e}"))?;
    println!("gantry {}", gantry.is_some());
    let sparks =
        oag_source::title::open_source(image, Vec::new(), Vec::new()).map(|mut source| {
            oag_raceplay::craft_fx::spark_art(
                &mut source.archives,
                source.title,
                TRACK,
                true,
                oag_race::Mode::SingleRace,
                &mut Vec::new(),
            )
        })?;
    let sheet = sparks.library.sheet().pixels().map_or(0, <[u8]>::len);
    println!("spark {}, sheet {sheet} B", sparks.spark.is_some());
    let recording = oag_assets::record::stop().context("the recorder stopped early")?;
    loaded?;
    let art = art?;
    println!(
        "flare {}, ribbon {}",
        art.flare.is_some(),
        art.ribbon.is_some()
    );
    let rows = extract::write_files(Path::new(image), &recording, &disc)?;
    let kept: u64 = rows.iter().map(|row| row.kept).sum();
    println!("{} files, {} KiB", rows.len(), kept >> 10);
    let manifest = Manifest {
        title: oag_pulse::TITLE.name.to_string(),
        extractor: "n3ds-check".to_string(),
        files: rows,
        ..Manifest::default()
    };
    std::fs::write(disc.join(MANIFEST), manifest.to_text())?;
    Ok(())
}
