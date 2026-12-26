//! What a disc's race page offers, read off the disc: the text [`oag_raceplay::front::Offer::parse`]
//! takes, as the converter writes it for a data folder.

use oag_race::Mode;

/// Every circuit, team, mode, class and weapons value of the disc at `image`, as the lines of
/// `choices.txt`.
///
/// # Errors
///
/// The image does not read, or its title names no front end or race setup.
pub fn choices(image: &str) -> Result<String, String> {
    let opened = oag_source::title::open_source(image, Vec::new(), Vec::new())
        .map_err(|e| format!("{e:#}"))?;
    let title = opened.title;
    let mut archives = opened.archives;
    let mut report = Vec::new();
    let front_end = title.front_end.ok_or("the title has no front end")?;
    let plugins = front_end.offered_languages(archives.layout.serial.as_deref());
    let languages = oag_ui::language::load::load_languages(
        &mut archives,
        plugins,
        front_end.disc_strings,
        &mut report,
    );
    let strings =
        oag_ui::language::load::load_strings(&mut archives, &languages, None, &mut report);
    let documents = oag_raceplay::catalogue::documents(&mut archives, &[title.plugin_definition]);
    let tracks = oag_raceplay::catalogue::all_tracks_of_kinds(&documents, title.race.circuit_kinds);
    let teams: Vec<_> = documents
        .iter()
        .flat_map(|document| oag_raceplay::catalogue::teams(document))
        .collect();
    // A title whose front end authors none offers no KILLS or WEAPONS row.
    let setup = match front_end.race_setup {
        Some(name) => {
            let blob = archives
                .read_name(name)
                .map_err(|e| format!("the race setup: {e}"))?;
            oag_tables::fexml::text(&blob).map_err(|e| format!("the race setup: {e}"))?
        }
        None => String::new(),
    };
    let classes = title
        .race
        .speed_classes
        .ok_or("the title names no speed classes")?;
    let held = oag_raceplay::catalogue::modes::mode_data_held(&archives, title);
    let modes: Vec<Mode> = oag_raceplay::catalogue::modes::offered_modes(title, &held);

    let mut choices = format!("title\t{0}\t{0}\n", title.name);
    for mode in &modes {
        choices += &format!("mode\t{0}\t{0}\n", mode.name());
    }
    for (value, _) in list_entries(&setup, "Eliminations") {
        choices += &format!("kills\t{value}\t{value}\n");
    }
    let names = Default::default();
    for track in &tracks {
        let label = oag_raceplay::catalogue::label(track, &names, &strings, &tracks);
        choices += &format!("circuit\t{}\t{label}\t{}\n", track.id, track.entry_name());
    }
    for team in &teams {
        choices += &format!("team\t{}\t{}\n", team.id, team.label(&strings));
    }
    for class in classes.names {
        choices += &format!("class\t{class}\t{class}\n");
    }
    // The circuits of the CIRCUIT row in Zone, as the desktop lists them.
    if modes.contains(&Mode::Zone) {
        let (zone, _) =
            oag_raceplay::catalogue::zone::tracks(&archives, title.race.zone, &documents);
        for track in &zone {
            let label = oag_raceplay::catalogue::label(track, &names, &strings, &zone);
            choices += &format!("zone\t{}\t{label}\t{}\n", track.id, track.entry_name());
        }
    }
    for (id, value) in list_entries(&setup, "Weapons") {
        if let Some(value) = value {
            choices += &format!("weapons\t{value}\t{}\n", strings.get_or_id(&id));
        }
    }
    Ok(choices)
}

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
