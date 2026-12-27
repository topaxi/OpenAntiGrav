//! The texture pack the front end and a race draw with, chosen by whoever knows the disc.
//!
//! The composition root hands a load a [`Finder`] for the packs the player has on; the
//! load, which knows the disc's serial, makes the ones that name it active, in the finder's
//! order (`oag_texture::replacer::install`), before any texture is decoded, so the decoders ask
//! them as they go. The front end's boot keeps it ([`Engaged::keep`]) for as long as it is
//! enabled, so a menu's models draw it too; a race load uses its own and puts the previous
//! one back when it returns. Rendering only: no pack reaches `World`, a snapshot or a state
//! hash (`docs/formats/ppsspp-texture-pack.md`).

use std::sync::Arc;

use oag_assets::{Archives, Platform};
use oag_texture::replacer::{self, Replacements};
use oag_title::Title;

/// What a [`Finder`] returns: each pack that is on, or why it would not open.
pub type Packs = Vec<Result<Arc<Replacements>, String>>;

/// The closure behind a [`Finder`].
pub type FindPacks = dyn Fn(&Title, Platform) -> Packs + Send + Sync;

/// Opens the packs that are on and made for `title` on `platform`, on the load thread: the pack
/// list reads each pack's `textures.ini`, which a front end has no reason to do before a race is
/// asked for. A PPSSPP pack is the PSP's, so on any other platform the answer is empty.
#[derive(Clone)]
pub struct Finder(pub Arc<FindPacks>);

impl std::fmt::Debug for Finder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Finder")
    }
}

/// Installs the packs for the disc `archives` opened, in the finder's order, or none, and says
/// which in `report`. A pack already active under the same name is kept, so its cache is not read
/// twice.
///
/// A PPSSPP pack is keyed by the PSP's guest memory, so it applies to a PSP disc whose
/// serial the pack's `[games]` names; another platform is the [`Finder`]'s to leave out, and
/// another serial draws the disc's own textures. Asked for and not usable is an absence in
/// the report.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub fn engage(
    finder: Option<&Finder>,
    title: &Title,
    archives: &Archives,
    report: &mut Vec<String>,
) -> Engaged {
    let mut packs = Vec::new();
    let layout = &archives.layout;
    for pack in finder.map_or_else(Vec::new, |finder| (finder.0)(title, layout.platform)) {
        match pack {
            Ok(pack) => {
                report.extend(
                    pack.notes()
                        .iter()
                        .map(|note| format!("texture file: {}: {note}", pack.name())),
                );
                packs.push(pack);
            }
            Err(why) => report.push(format!("texture pack not used: {why}")),
        }
    }
    let serial = layout.serial.as_deref();
    let mut chosen = Vec::new();
    for mut pack in packs {
        let why = match serial {
            None => Some("this source has no readable disc serial to match".to_string()),
            Some(serial) if !pack.serves(serial) => {
                Some(format!("its [games] does not name {serial}"))
            }
            _ => None,
        };
        if let Some(why) = why {
            report.push(format!("texture pack not used: {}: {why}", pack.name()));
            // The serial is the emulator's; our own texture file says its title itself.
            match Arc::get_mut(&mut pack) {
                Some(unshared) if unshared.has_names() => unshared.drop_keys(),
                _ => continue,
            }
        }
        report.push(format!(
            "texture pack {}: {} key(s), {} name(s), pictures read as textures are decoded",
            pack.name(),
            pack.keys(),
            pack.names()
        ));
        chosen.push(pack);
    }
    switch_to(chosen)
}

/// The packs active now.
fn held() -> Vec<Arc<Replacements>> {
    replacer::active().map_or_else(Vec::new, |stack| stack.packs().to_vec())
}

/// Makes `chosen` the active packs, keeping each one that is active already, and returns what
/// undoes it. Only the packs in use hold decoded pictures, each under its own cache cap.
fn switch_to(chosen: Vec<Arc<Replacements>>) -> Engaged {
    let previous = held();
    let chosen: Vec<_> = chosen
        .into_iter()
        .map(|pack| {
            previous
                .iter()
                .find(|held| held.same_pack(&pack))
                .map_or(pack, Arc::clone)
        })
        .collect();
    for held in &previous {
        if !chosen.iter().any(|new| Arc::ptr_eq(new, held)) {
            held.release_cache();
        }
    }
    let replaced = chosen.iter().map(|pack| pack.replaced()).collect();
    replacer::install(chosen);
    Engaged {
        previous,
        replaced,
        restore: true,
    }
}

/// A load's use of the packs. Dropping it says how many textures each replaced (`debug`)
/// and puts the previously active ones back; [`Self::keep`] leaves these active.
#[derive(Debug)]
#[must_use = "the previous packs are restored when this is dropped"]
pub struct Engaged {
    previous: Vec<Arc<Replacements>>,
    /// Each engaged pack's count before the load.
    replaced: Vec<usize>,
    restore: bool,
}

impl Engaged {
    /// Leaves the packs (or their absence) active for as long as nothing else engages one.
    pub fn keep(mut self) {
        self.restore = false;
    }
}

impl Drop for Engaged {
    fn drop(&mut self) {
        if !self.restore {
            return;
        }
        for (pack, before) in held().iter().zip(&self.replaced) {
            log::debug!(
                "texture pack {}: {} texture(s) replaced",
                pack.name(),
                pack.replaced() - before
            );
        }
        replacer::install(std::mem::take(&mut self.previous));
    }
}

#[cfg(test)]
mod tests;
