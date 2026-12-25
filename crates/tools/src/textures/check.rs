//! A mod's texture file against one disc: the lines that do nothing there, and the PNGs the
//! game refuses.

use std::collections::HashMap;

use oag_texture::replacer::named::{Names, Picture, Written};
use oag_texture::replacer::{MAX_NAMED_BYTES, MAX_NAMED_SIDE};

use super::Listing;

/// What is wrong, or worth saying, about a mod's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding(pub String);

/// Checks `module`'s texture file against `listing`. No finding: every line for this disc names
/// a picture it has and a PNG the game takes.
///
/// # Errors
///
/// The mod has no texture file, or one that will not read.
pub fn check(module: &oag_mod::Mod, listing: &Listing) -> Result<Vec<Finding>, String> {
    let disc = oag_mod::texture_file::For {
        title: &listing.title,
        platform: listing.platform,
    };
    let read = oag_mod::texture_file::read(module, disc)?
        .ok_or_else(|| format!("{}: no {}", module.label(), oag_mod::texture_file::FILE))?;
    let mut findings: Vec<Finding> = read.problems.iter().cloned().map(Finding).collect();
    let listed: HashMap<Written, ()> = listing
        .pictures
        .iter()
        .filter_map(|p| Written::parse(&p.line).ok())
        .map(|w| (w, ()))
        .collect();
    for (line, written, file) in &read.lines {
        let mut names = Names::default();
        names.add(written.clone(), file);
        let asked: bool = listed.contains_key(written)
            || listing.pictures.iter().any(|p| {
                let picture: Picture<'_> = p.asked.picture();
                names.file(&picture).is_some()
            });
        let at = format!("{} line {line}", oag_mod::texture_file::FILE);
        if !asked {
            let data = listing
                .data
                .iter()
                .any(|name| names.file(&Picture::path(name)).is_some());
            findings.push(Finding(if data {
                format!(
                    "{at}: the game reads this picture as data (a light map or the like) and \
                     keeps the disc's"
                )
            } else {
                format!("{at}: this disc has no such picture, so the line does nothing")
            }));
        }
        match module.read(file) {
            Ok(Some(bytes)) if bytes.len() > MAX_NAMED_BYTES => findings.push(Finding(format!(
                "{at}: {file} is over {} MiB",
                MAX_NAMED_BYTES >> 20
            ))),
            Ok(Some(bytes)) => match oag_texture::replacer::decode_png(&bytes) {
                None => findings.push(Finding(format!("{at}: {file} is not a PNG that reads"))),
                Some(image) if image.width.max(image.height) > MAX_NAMED_SIDE => {
                    findings.push(Finding(format!(
                        "{at}: {file} is {} x {}, over {MAX_NAMED_SIDE} a side",
                        image.width, image.height
                    )));
                }
                Some(_) => {}
            },
            _ => findings.push(Finding(format!("{at}: {file} will not read"))),
        }
    }
    Ok(findings)
}
