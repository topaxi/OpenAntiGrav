//! The texture packs the game draws with: the mods that are packs and on, opened for a load.

use std::path::Path;
use std::sync::Arc;

/// Sets `options.find_texture_packs` for a race: the load thread opens the packs that
/// `switches` leave on and the load picks the one that names its disc
/// (`oag_raceplay::texture_pack`). Nothing is read here; a pack's ini is read on the load
/// thread and its pictures as textures are decoded.
pub fn attach(options: &mut oag_raceplay::Options, switches: &crate::settings::Mods) {
    options.find_texture_packs = Some(finder(switches));
}

/// The [`oag_raceplay::texture_pack::Finder`] for the packs `switches` leave on and whose
/// `titles` admit the title being loaded: a race's load and the front end's boot
/// (`crate::boot::Options::find_texture_packs`) open them the same way. A pack for another
/// title, or any pack made for another platform than the source's, never reaches the load, so it is not
/// reported as unusable.
#[must_use]
pub fn finder(switches: &crate::settings::Mods) -> oag_raceplay::texture_pack::Finder {
    let switches = switches.clone();
    oag_raceplay::texture_pack::Finder(Arc::new(
        move |title, platform| match crate::mods::Mods::load(&switches) {
            Ok(mods) => packs_for(&mods, title, platform),
            Err(why) => vec![Err(format!("{why:#}"))],
        },
    ))
}

/// What each of `mods` that is on and made for `title` on `platform` gives in place of the
/// disc's pictures: its own texture file, the texture pack it is, or both. Other mods and packs
/// for other titles or platforms are left out. Each is opened again from its path, so the load
/// thread owns its readers.
#[must_use]
pub fn packs_for(
    mods: &crate::mods::Mods,
    title: &oag_title::Title,
    platform: oag_assets::Platform,
) -> oag_raceplay::texture_pack::Packs {
    for module in mods
        .player_for(title)
        .filter(|m| m.manifest.texture_pack.is_some() && !crate::mods::is_for_platform(m, platform))
    {
        log::debug!(
            "texture pack {}: a {} pack is for another source than {platform:?}, not used",
            module.label(),
            module
                .manifest
                .texture_pack
                .as_ref()
                .map_or("", |pack| pack.format.emulator())
        );
    }
    let slug = title.slug();
    let disc = oag_mod::texture_file::For {
        title: &slug,
        platform: table_of(platform),
    };
    // The load asks them in this order and the first with a picture wins: the load order of the
    // mods (`crate::mods::order`).
    mods.player_on(title, platform)
        .filter(|module| crate::mods::changes_pictures(module))
        .filter_map(|module| {
            let label = module.label();
            let keyed = crate::mods::pack_is_for(module, platform);
            let pack = oag_mod::Mod::open(Path::new(&label))
                .map_err(|why| format!("{label}: {why}"))
                .and_then(|module| oag_mod::texture_pack::replacements(module, disc, keyed));
            match pack {
                // A texture file with no table for this disc.
                Ok(pack) if !keyed && !pack.has_names() && pack.notes().is_empty() => None,
                other => Some(other.map(Arc::new)),
            }
        })
        .collect()
}

/// The table of a texture file that is `platform`'s alone.
fn table_of(platform: oag_assets::Platform) -> Option<&'static str> {
    use oag_assets::Platform;
    match platform {
        Platform::Psp => Some("psp"),
        Platform::Ps2 => Some("ps2"),
        Platform::Ps3 => Some("ps3"),
        Platform::Vita => Some("vita"),
        Platform::Ps4 => Some("ps4"),
        Platform::Unknown => None,
    }
}
