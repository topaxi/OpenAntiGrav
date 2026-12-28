//! Suggests the pictures of another disc of a track's host title for the ones it lacks there.
//!
//! `cargo run -p oag-raceplay --example suggest_host_textures -- <track file> <image> <other image> <out-dir>`
//!
//! `<image>` is the disc the track was made with, `<other image>` the one to make it work on
//! (Pulse on the PSP and on the PS2). For each borrowed picture the other disc does not have,
//! `<out-dir>/suggestions.toml` lists the nearest ones of all its circuits, and `<out-dir>/suggestions.png` shows them beside the original
//! (`docs/tools/blender.md`, "Another platform's disc").
//!
//! **Local use only**: the output is content from the discs, so write it under `data/` and
//! never commit it.

use oag_raceplay as race;

/// The entries of the circuits `image`'s title lists and the disc holds.
fn circuits(image: &str) -> anyhow::Result<Vec<String>> {
    use oag_raceplay::catalogue;
    let packs = oag_source::dlc::packs_from_defaults(
        &oag_source::source::resolve_dlc(&[], &[]),
        &oag_source::cache::default_dlc_cache_dir(),
    );
    let opened = oag_source::title::open_source(image, packs.pulse, packs.pure)?;
    let (mut archives, title) = (opened.archives, opened.title);
    let names = [
        title.plugin_definition,
        title
            .track_plugin_definition
            .unwrap_or(title.plugin_definition),
    ];
    let mut documents = catalogue::documents(&mut archives, &names);
    documents.extend(archives.manifests.iter().cloned());
    let mut entries: Vec<String> = catalogue::all_tracks(&documents)
        .iter()
        .map(catalogue::Track::entry_name)
        .filter(|entry| archives.locate(entry).is_some())
        .collect();
    entries.sort_unstable();
    entries.dedup();
    Ok(entries)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [track, image, other, out] = args.as_slice() else {
        anyhow::bail!("usage: suggest_host_textures <track file> <image> <other image> <out-dir>");
    };
    let options = |source: &String| race::Options {
        source: source.clone(),
        ..race::Options::default()
    };
    let out = std::path::Path::new(out);
    let loaded = oag_trackfile::read(std::path::Path::new(track))?;
    let Some(art) = loaded.track.art.as_ref() else {
        anyhow::bail!("{track} has no art section, so it borrows no texture");
    };
    let done = race::suggest_host_textures(
        art,
        &options(image),
        &options(other),
        &circuits(other)?,
        out,
    )?;
    for line in &done.notes {
        eprintln!("{line}");
    }
    if done.missing.is_empty() {
        println!("every borrowed picture is on the other disc");
    } else {
        println!(
            "{} picture(s) are not on the other disc: see suggestions.toml and suggestions.png \
             under {}",
            done.missing.len(),
            out.display()
        );
    }
    Ok(())
}
