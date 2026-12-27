//! Prints every circuit and craft a source offers a race on and in, as `scripts/record-race-pipelines.py` reads it.
//!
//! `cargo run -p oag-raceplay --example circuits -- <image>`
//!
//! One `<race|zone><tab><entry>` line per circuit and per kind of race the menus offer on it, the
//! mounted packs' included, then one `craft<tab><team><tab><hull>` line per craft, `<hull>` empty
//! where the title offers no choice of one (`oag-game --team`, `--variant`).

use oag_raceplay::catalogue;

fn main() -> anyhow::Result<()> {
    let Some(image) = std::env::args().nth(1) else {
        anyhow::bail!("usage: circuits <image>");
    };
    let packs = oag_source::dlc::packs_from_defaults(
        &oag_source::source::resolve_dlc(&[], &[]),
        &oag_source::cache::default_dlc_cache_dir(),
    );
    let opened = oag_source::title::open_source(&image, packs.pulse, packs.pure)?;
    let (mut archives, title) = (opened.archives, opened.title);
    let names = [
        title.plugin_definition,
        title
            .track_plugin_definition
            .unwrap_or(title.plugin_definition),
    ];
    let mut documents = catalogue::documents(&mut archives, &names);
    documents.extend(archives.manifests.iter().cloned());
    let race: Vec<_> = catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds)
        .into_iter()
        .map(|track| (track, String::new()))
        .collect();
    // Without the circuits only a Zone race is offered on.
    let (race, _) = catalogue::direction_rows(title, oag_race::Mode::SingleRace, &race);
    let race: Vec<_> = race.into_iter().map(|(track, _)| track).collect();
    let zone = title.race.zone.menu_tracks(
        &catalogue::all_tracks(&documents),
        |track| track.available_in_zone,
        |names| catalogue::all_tracks_named(&documents, names),
    );
    for (kind, tracks) in [("race", race), ("zone", zone)] {
        for track in tracks {
            let entry = track.entry_name();
            if archives.locate(&entry).is_some() {
                println!("{kind}\t{entry}");
            }
        }
    }
    let teams = catalogue::raceable_teams(&archives, title.race, catalogue::all_teams(&documents));
    for team in teams {
        // A team whose id already names one of its numbered craft offers them all.
        let id = team.id.split('\\').next().unwrap_or(&team.id);
        let crafts = title.race.team_variants_for(id).map_or_else(
            || vec![team.id.clone()],
            |offered| {
                let suffixes = offered.variants.iter().map(|variant| variant.suffix);
                suffixes
                    .filter(|suffix| !team.absent_variants.iter().any(|gone| gone == suffix))
                    .map(|suffix| offered.join.combine(id, suffix))
                    .collect()
            },
        );
        let hulls = title.race.hull_variants.map_or_else(
            || vec![""],
            |offered| offered.iter().map(|variant| variant.stem).collect(),
        );
        for (craft, hull) in crafts
            .iter()
            .flat_map(|craft| hulls.iter().map(move |hull| (craft, hull)))
        {
            println!("craft\t{craft}\t{hull}");
        }
    }
    Ok(())
}
