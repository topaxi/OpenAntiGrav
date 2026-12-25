//! The start gantry's file, read for a port: slot 8 of the circuit's `trackstartup.xml`.

use oag_assets::Archives;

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
    // A manifest writes its paths under either separator, with or without the leading one.
    let trimmed = name.trim_start_matches(['/', '\\']);
    let mut first = None;
    for candidate in [name.as_str(), &trimmed.replace('/', "\\"), trimmed] {
        match archives.read_name(candidate) {
            Ok(blob) => return Ok(Some(blob)),
            Err(e) => first = first.or(Some(e.to_string())),
        }
    }
    Err(first.unwrap_or_else(|| format!("{name} is in no archive")))
}
