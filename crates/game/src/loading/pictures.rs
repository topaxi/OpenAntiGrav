//! The pictures and colours a loading layout names that are neither a feature's nor the
//! title's chrome: [`oag_title::loading::Picture`] and the `@Name` colour roles.

use oag_assets::Archives;
use oag_hud::loading_layout::LoadingLayouts;
use oag_texture::texture::{HEADER_LEN, mip_chain_len};
use oag_title::loading::{Picture, PictureSource};

/// The language a `{language}` picture falls back to when the chosen one has none.
const FALLBACK_LANGUAGE: &str = "english";

/// Each picture's `.mip` under the name the layout gives it. One that is not there is left
/// out, with a note, and its elements draw nothing.
pub(super) fn read(
    archives: &mut Archives,
    source: &str,
    pictures: &[Picture],
    language: Option<&str>,
    notes: &mut Vec<String>,
) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    // The executable is read once, however many pictures are in it.
    let mut executable: Option<(&str, Vec<u8>)> = None;
    for picture in pictures {
        let blob = match picture.source {
            PictureSource::Entry(name) => entry(archives, name, language, notes),
            PictureSource::Executable { file, header } => {
                if executable.as_ref().is_none_or(|(read, _)| *read != file) {
                    match oag_assets::source::read_loose_file(source, &[file]) {
                        Ok(Some((_, bytes))) => executable = Some((file, bytes)),
                        Ok(None) => notes.push(format!("{file}: not in this source")),
                        Err(e) => notes.push(format!("{file}: {e}")),
                    }
                }
                executable
                    .as_ref()
                    .filter(|(read, _)| *read == file)
                    .and_then(|(_, bytes)| compiled_in(bytes, header))
            }
        };
        match blob {
            Some(blob) => out.push((picture.asset.to_string(), blob)),
            None => notes.push(format!(
                "loading screen: no `{}` picture; it is not drawn",
                picture.asset
            )),
        }
    }
    out
}

fn entry(
    archives: &mut Archives,
    name: &str,
    language: Option<&str>,
    notes: &mut Vec<String>,
) -> Option<Vec<u8>> {
    let chosen = language.map_or_else(|| FALLBACK_LANGUAGE.to_string(), str::to_ascii_lowercase);
    let mut read = |language: &str| {
        let name = name.replace("{language}", language);
        archives
            .read_name(&name)
            .map_err(|e| notes.push(format!("{name}: {e}")))
            .ok()
    };
    read(&chosen).or_else(|| (chosen != FALLBACK_LANGUAGE).then(|| read(FALLBACK_LANGUAGE))?)
}

/// The `.mip` in `bytes` whose first eight header bytes are `header`: `None` unless exactly
/// one place matches and the size the header implies is inside the file.
fn compiled_in(bytes: &[u8], header: [u8; 8]) -> Option<Vec<u8>> {
    let mut found = bytes
        .windows(header.len())
        .enumerate()
        .filter(|(_, window)| *window == header)
        .map(|(at, _)| at);
    let at = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let [w0, w1, h0, h1, depth, _, levels, _] = header;
    let (width, height) = (u16::from_le_bytes([w0, w1]), u16::from_le_bytes([h0, h1]));
    let palette = 4usize << depth;
    let length = HEADER_LEN + palette + mip_chain_len(width, height, depth, levels.max(1));
    bytes.get(at..at + length).map(<[u8]>::to_vec)
}

/// The colour of every `@Name` role `layouts` names, as the front end's `FEGlobals` variable
/// `Name` holds it. One the file does not declare draws nothing.
pub(super) fn colours(
    archives: &mut Archives,
    title: &'static oag_title::Title,
    layouts: &LoadingLayouts,
    notes: &mut Vec<String>,
) -> Vec<(String, [f32; 4])> {
    let mut wanted: Vec<&str> = layouts
        .layouts
        .iter()
        .flat_map(|layout| {
            layout.ground.as_deref().into_iter().chain(
                layout
                    .elements
                    .iter()
                    .filter_map(|element| element.colour.as_deref()),
            )
        })
        .filter_map(|role| role.strip_prefix('@'))
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    if wanted.is_empty() {
        return Vec::new();
    }
    // Read as the front end reads it: the root and the globals of the style skins it
    // activates, which is where Pure declares these.
    let served = title.front_end.and_then(|front_end| {
        oag_ui_screens::shell::screens::load_screens(
            archives,
            front_end.root,
            title.plugin_definition,
            front_end.boot,
            Default::default(),
            "",
            &mut Vec::new(),
        )
        .map_err(|e| notes.push(format!("loading screen colours: {e:#}")))
        .ok()
    });
    wanted
        .into_iter()
        .filter_map(|name| {
            let colour = served
                .as_ref()
                .and_then(|screens| argb(screens.globals.get(name)?));
            if colour.is_none() {
                notes.push(format!(
                    "loading screen: no `{name}` colour in the front end"
                ));
            }
            Some((name.to_string(), colour?))
        })
        .collect()
}

/// `0xAARRGGBB` as red, green, blue, alpha.
pub(super) fn argb(raw: &str) -> Option<[f32; 4]> {
    let hex = raw.trim().trim_start_matches("0x").trim_start_matches("0X");
    let argb = u32::from_str_radix(hex, 16).ok()?;
    let byte = |shift: u32| ((argb >> shift) & 0xff) as f32 / 255.0;
    Some([byte(16), byte(8), byte(0), byte(24)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_taken_only_where_its_header_occurs_once() {
        let header = [4, 0, 2, 0, 4, 0, 1, 1];
        // 16 of header, 64 of palette, 4 of pixels.
        let mut mip = vec![0; 84];
        mip[..8].copy_from_slice(&header);
        let mut file = vec![0xaa; 10];
        file.extend_from_slice(&mip);
        assert_eq!(compiled_in(&file, header), Some(mip.clone()));
        file.extend_from_slice(&mip);
        assert_eq!(compiled_in(&file, header), None);
        assert_eq!(compiled_in(&mip[..40], header), None);
    }
}
