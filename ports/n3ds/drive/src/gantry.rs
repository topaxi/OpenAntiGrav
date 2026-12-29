//! A circuit's cards, read for a port: the start gantry's model (slot 8 of
//! `trackstartup.xml`) and the adverts' (`oag_raceplay::advert_slots`), with the
//! circuit's textures whose quads show each.

use oag_assets::Archives;
use oag_mesh::gantry::slot_number;
use oag_title::Title;
use oag_vex::vex;

/// The gantry model the circuit of `track` asks for, or `None` where it asks for none. A
/// manifest or a model that does not read is an error.
pub fn card_model(archives: &mut Archives, track: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(cut) = track.rfind(['/', '\\']) else {
        return Ok(None);
    };
    let manifest = archives
        .read_name(&format!("{}/trackstartup.xml", &track[..cut]))
        .map_err(|e| e.to_string())?;
    let Some(name) = oag_raceplay::gantry::card_model_name(&String::from_utf8_lossy(&manifest))
    else {
        return Ok(None);
    };
    model(archives, &name).map(Some)
}

/// The model a manifest names. A manifest writes its paths under either separator,
/// with or without the leading one.
pub fn model(archives: &mut Archives, name: &str) -> Result<Vec<u8>, String> {
    let trimmed = name.trim_start_matches(['/', '\\']);
    let mut first = None;
    for candidate in [name, &trimmed.replace('/', "\\"), trimmed] {
        match archives.read_name(candidate) {
            Ok(blob) => return Ok(blob),
            Err(e) => first = first.or(Some(e.to_string())),
        }
    }
    Err(first.unwrap_or_else(|| format!("{name} is in no archive")))
}

/// Each texture's file name in a `.vex`, in the order materials name them.
pub fn texture_files(data: &[u8]) -> Result<Vec<Option<String>>, String> {
    let nodes = vex::nodes(data).map_err(|e| e.to_string())?;
    let classes = vex::classes_of(data).map_err(|e| e.to_string())?;
    Ok(nodes
        .iter()
        .filter(|node| Some(node.class_id) == classes.texture)
        .map(|node| {
            vex::texture_asset_path(&data[node.payload()])
                .map(|path| path.rsplit(['/', '\\']).next().unwrap_or(&path).into())
        })
        .collect())
}

/// Which of `files` are the placeholders of one of the billboard `slots`, by ordinal.
pub fn placeholders(files: &[Option<String>], slots: &[u32]) -> Vec<usize> {
    files
        .iter()
        .enumerate()
        .filter(|(_, file)| {
            let slot = file.as_deref().and_then(slot_number);
            slot.is_some_and(|slot| slots.contains(&slot))
        })
        .map(|(at, _)| at)
        .collect()
}

/// One advert model and everything on the circuit that shows it.
pub struct Advert {
    /// Its entry name.
    pub name: String,
    /// The billboard slots that name it: they show one picture.
    pub slots: Vec<u32>,
    /// The circuit's textures whose quads show it, by ordinal.
    pub textures: Vec<usize>,
}

/// The adverts the circuit `road` (the file of `track`) shows, on a title whose gantry is
/// a card (Pulse's). A model named by several slots is listed once, for [`model`] to read.
/// What does not read is said and left out.
pub fn adverts(
    archives: &mut Archives,
    title: &Title,
    track: &str,
    road: &[u8],
    mut say: impl FnMut(String),
) -> Result<Vec<Advert>, String> {
    let Some(spec) = title.adverts.filter(|spec| spec.gantry_card) else {
        return Ok(Vec::new());
    };
    let Some(cut) = track.rfind(['/', '\\']) else {
        return Ok(Vec::new());
    };
    let manifest = archives
        .read_name(&format!("{}/trackstartup.xml", &track[..cut]))
        .map_err(|e| e.to_string())?;
    let manifest =
        oag_tables::trackstartup::TrackStartup::parse(&String::from_utf8_lossy(&manifest));
    let files = texture_files(road)?;
    let mut report = Vec::new();
    // Pulse's pool is drawn in order, with no seed.
    let slots = oag_raceplay::advert_slots::slots(
        archives,
        &manifest,
        spec,
        0,
        |slot| !placeholders(&files, &[slot]).is_empty(),
        &mut report,
    );
    let mut out: Vec<Advert> = Vec::new();
    for slot in slots {
        report.extend(slot.note);
        let Some(name) = slot.model else {
            continue;
        };
        if let Some(held) = out.iter_mut().find(|a| a.name.eq_ignore_ascii_case(&name)) {
            held.slots.push(slot.slot);
            held.textures = placeholders(&files, &held.slots);
            continue;
        }
        out.push(Advert {
            name,
            slots: vec![slot.slot],
            textures: placeholders(&files, &[slot.slot]),
        });
    }
    report.into_iter().for_each(&mut say);
    Ok(out)
}

/// Where the scenery's clock stands at race tick `tick`: what the circuit's animated
/// nodes, scrolls and adverts are placed by, the desktop's between-ticks draw aside.
pub fn scenery_seconds(tick: u64) -> f32 {
    tick as f32 * crate::TICK_SECONDS
}
