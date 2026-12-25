//! A skin's info file written into its picture, so one file is the whole skin
//! (`docs/gameplay/player-skins.md`, "One file").

use std::path::Path;

use oag_texture::skin_picture::{MAX_BYTES, Picture};

use super::{Info, info, info_file, place};

/// Writes the `.toml` beside `picture` into it and returns what it says. Every other chunk of
/// the picture stays as it is.
///
/// # Errors
///
/// In words: no info file, one with a field that would not be accepted, a picture that is not a
/// skin's, or a file that cannot be written.
pub fn pack(picture: &Path) -> Result<Info, String> {
    let beside = info_file(picture);
    let named = |path: &Path, why: String| format!("{}: {why}", path.display());
    let text = super::read_text(&beside).map_err(|why| named(&beside, why))?;
    let (said, problems) = info::parse(&text);
    if !problems.is_empty() {
        return Err(named(&beside, problems.join("; ")));
    }
    let bytes = place::read(picture, MAX_BYTES).map_err(|why| named(picture, why))?;
    Picture::parse(&bytes).map_err(|why| named(picture, why.to_string()))?;
    let packed = oag_texture::png::with_text_chunk(&bytes, info::KEYWORD, &text)
        .map_err(|why| named(picture, why.to_string()))?;
    oag_io::write(picture, &packed).map_err(|why| named(picture, why.to_string()))?;
    Ok(said)
}

#[cfg(test)]
mod tests;
