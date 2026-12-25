//! The player's alternate paint job: which `.dat` a race flies, and putting
//! it on the hull.
//!
//! **A skin is a texture swap on the same geometry**, so this is not a second
//! model load: the hull is built exactly as it always was, and four of its
//! texture slots are then replaced from a `.dat` the *definition* names. The
//! format half is [`oag_texture::ship_skin`] and the applier half is
//! [`oag_mesh::mesh::ship_skin::apply`]; both landed with unit and
//! ground-truth coverage and neither had a caller until this module. See
//! `docs/ghidra/functions/psp-pulse-usa/ship-skin.md`.
//!
//! # Which skin a race flies is chosen, not measured
//!
//! **This build has the player name it, and applies it to the player's craft
//! alone. That is this project's choice and not the original's**, and it carries no
//! confidence score because nothing was measured to arrive at it.
//!
//! What the original does instead, and why it is not reproduced here:
//! `Skin_LoadForTeam` picks `ship_eliminator.dat` when a global compares equal
//! to `0x12` and consults no unlock at all on that path, while `ship_alt.dat`
//! is the `loyalty`-gated one. That split is confidence 75. **What `0x12`
//! denotes is a much weaker claim, confidence 55**: "Eliminator race mode" is
//! the natural reading, but no Pulse mode-id table has been recovered to check
//! it against and the enclosing function is multiplayer-lobby code, so a lobby
//! game-type id fits the same evidence. Building a mode gate on that number
//! would be a guess dressed as a reproduction, so this build does not.
//!
//! **No unlock is checked either.** What `loyalty` accumulates is untraced -
//! per-save or per-team, and what the `Team="any"` tier changes about the
//! check - so there is nothing to gate on yet, and every declared skin is
//! offered. That is part of what is chosen here rather than measured.
//!
//! What would replace the choice: resolving the `0x12` global's address with
//! `scripts/psp-relocate.py resolve <instruction-address>`, or tracing the six
//! non-lobby callers of `Skin_ApplyToModel` - `0x08825638`, `0x088256b8`,
//! `0x08828398`, `0x0882885c`, `0x08843804`, `0x088eaa84`. Both need the
//! Ghidra bridge.
//!
//! # The PS2 build swaps one whole atlas, and never reads the `.dat`
//!
//! A PS2 ship's `Ship.vex` names one 256x256 `ALL_Textures.tga` atlas where
//! the PSP one names four `texture1.tga`..`texture4.tga` slots, so the PSP's
//! block upload has nothing to land on. The PS2 port's own applier,
//! `Skin_SwapAtlasSibling` (`0x001dfb70` in `SCES_547.48`), takes only the
//! skin's **file name**: `ship_alt.dat` loads `livery.pct` beside the atlas,
//! `ship_eliminator.dat` loads `<stem>_eliminator.pct`, and the whole sibling
//! is copied over the atlas. Confidence 88; every sibling exists for all twelve
//! PS2 teams at the atlas's exact size. [`apply`] takes that path whenever the
//! hull carries the atlas, before and regardless of whether the `.dat` parses.
//! See `docs/ghidra/functions/ps2-pulse-eu/ship-skin.md`.
//!
//! **`ship.dat`'s `<stem>2.pct` baseline restore is not applied.** Whether the
//! original repaints every un-skinned craft with it is not traced, and for
//! Feisar and Harimau it differs from the atlas the hull already wears, so
//! applying it on a guess would change every PS2 race's picture.

use std::path::Path;

use oag_mesh::mesh::{self, Model};
use oag_title::player_skin::{PREFIX, PlayerSkins, Sheet};

/// A player's own picture ([`crate::user_skin::entry`]) on `hull`: the PSP hull's four slots,
/// or the quadrants of the PS2 atlas of the team `hull_name` belongs to. A file that will not
/// read leaves the hull's own paint and says why.
fn apply_picture(
    path: &Path,
    hull_name: &str,
    hull: &mut Model,
    player: Option<&PlayerSkins>,
    report: &mut Vec<String>,
) {
    let shown = path.display();
    let Some(player) = player else {
        report.push(format!(
            "{shown}: this title takes no player skins - the craft keeps its own paint"
        ));
        return;
    };
    let picture = match crate::user_skin::load_or_last(path) {
        Ok(picture) => picture,
        Err(why) => {
            report.push(format!("{shown}: {why} - the craft keeps its own paint"));
            return;
        }
    };
    let applied = match player.sheet {
        Sheet::NameOrder => {
            let applied = mesh::ship_skin::apply_quarters(hull, &picture);
            // The far hull has a texture of its own with no picture: a painted craft keeps the near
            // hull at every distance.
            if applied > 0 {
                hull.keep_nearest();
            }
            applied
        }
        Sheet::Editor { .. } => {
            let textures = picture.textures();
            let team = hull_name.rsplit(['\\', '/']).nth(1).unwrap_or_default();
            let atlas = hull
                .textures
                .iter()
                .flatten()
                .any(|slot| mesh::ship_skin::is_ps2_atlas(&slot.label));
            match player.atlas_of(team).filter(|_| atlas) {
                Some(order) => mesh::ship_skin::apply_picture_ps2(hull, &textures, order),
                None => mesh::ship_skin::apply_picture(hull, &textures),
            }
        }
    };
    report.push(format!(
        "{shown}: player skin at {0}x{0}, {applied} texture slot(s) repainted",
        picture.side()
    ));
    if applied == 0 {
        report.push(format!(
            "{shown}: this hull has no slot the picture fits - the craft keeps its own paint"
        ));
    }
}

/// Puts the skin `entry` names onto `hull`: the PS2 sibling atlas when the
/// hull carries the PS2 atlas, else `entry`'s own four blocks over the PSP
/// hull's matching texture slots.
///
/// Every outcome is reported and none is silent, on the module rule a missing
/// hull already follows: a race that quietly flew the baseline paint after
/// being asked for a skin looks exactly like one that was never asked.
///
/// **A file that will not read or will not parse leaves the hull's own
/// textures alone**, which is the disc's own data rather than a stand-in, and
/// says so. Nothing here invents a texture.
pub fn apply(
    archives: &mut oag_assets::Archives,
    entry: &str,
    hull_name: &str,
    hull: &mut Model,
    player: Option<&PlayerSkins>,
    report: &mut Vec<String>,
) {
    if let Some(path) = entry.strip_prefix(PREFIX) {
        apply_picture(Path::new(path), hull_name, hull, player, report);
        return;
    }
    if hull
        .textures
        .iter()
        .flatten()
        .any(|slot| mesh::ship_skin::is_ps2_atlas(&slot.label))
    {
        apply_ps2_atlas(archives, entry, hull_name, hull, report);
        return;
    }
    let blob = match archives.read_name(entry) {
        Ok(blob) => blob,
        Err(error) => {
            report.push(format!(
                "{entry}: not in the archive set ({error}) - the craft keeps its own paint"
            ));
            return;
        }
    };
    let skin = match oag_texture::ship_skin::parse(&blob) {
        Ok(skin) => skin,
        Err(error) => {
            report.push(format!("{entry}: {error} - the craft keeps its own paint"));
            return;
        }
    };
    // **The dimensions are the block's, and the original reads the target
    // texture's descriptor instead** - the file declares none. They agree on
    // every shipped pair, and a mismatch would stretch the paint rather than
    // fail, so it is worth a line of its own when it happens.
    let stretched: Vec<String> = hull
        .textures
        .iter()
        .flatten()
        .filter_map(|slot| {
            let block = &skin.blocks[mesh::ship_skin::slot_of(&slot.label)?];
            // A texture pack's slot is a whole multiple of the block it was cut from.
            let times = slot.width / block.width as u32;
            (slot.width != block.width as u32 * times.max(1)
                || slot.height != block.height as u32 * times.max(1))
            .then(|| {
                format!(
                    "{} is {}x{} and its block is {}x{}",
                    slot.label, slot.width, slot.height, block.width, block.height
                )
            })
        })
        .collect();
    let applied = mesh::ship_skin::apply(hull, &skin, entry);
    report.push(format!(
        "{entry}: {} ({applied} of {} texture slot(s) repainted)",
        skin.team_name,
        hull.textures.len()
    ));
    if applied == 0 {
        report.push(format!(
            "{entry}: no slot of this hull is named texture1.tga..texture4.tga - \
             the craft keeps its own paint"
        ));
    }
    if !stretched.is_empty() {
        report.push(format!(
            "{entry}: {} slot(s) whose size the skin does not match ({})",
            stretched.len(),
            stretched.join("; ")
        ));
    }
}

/// The PS2 half of [`apply`]: `Skin_SwapAtlasSibling`'s whole-atlas swap.
///
/// The sibling's directory is the atlas node's own declared path, re-read
/// from `hull_name`'s `.vex` because a built [`Model`] keeps only each slot's
/// last path component. `entry`'s bytes are never read, as in the original.
fn apply_ps2_atlas(
    archives: &mut oag_assets::Archives,
    entry: &str,
    hull_name: &str,
    hull: &mut Model,
    report: &mut Vec<String>,
) {
    let atlas_path = match archives.read_name(hull_name) {
        Ok(blob) => mesh::ship_skin::ps2_atlas_path(&blob),
        Err(error) => {
            report.push(format!(
                "{entry}: re-reading {hull_name} failed ({error}) - the craft keeps its own paint"
            ));
            return;
        }
    };
    let Some(atlas_path) = atlas_path else {
        report.push(format!(
            "{entry}: {hull_name} declares no ALL_Textures.tga node path - the craft keeps \
             its own paint"
        ));
        return;
    };
    let Some(sibling) = mesh::ship_skin::ps2_atlas_sibling(&atlas_path, entry) else {
        report.push(format!(
            "{entry}: not a skin file name the PS2 applier knows (ship_alt.dat, \
             ship_eliminator.dat) - the craft keeps its own paint"
        ));
        return;
    };
    let name = oag_pulse::ps2_texture_name(&sibling).unwrap_or(sibling);
    let sibling_blob = archives.read_name(&name).map_err(|error| error.to_string());
    let decoded = sibling_blob
        .clone()
        .and_then(|blob| oag_texture::ps2_texture::parse(&blob).map_err(|e| e.to_string()));
    let texture = match decoded {
        Ok(texture) => texture,
        Err(error) => {
            report.push(format!(
                "{entry}: its PS2 atlas {name} will not load ({error}) - the craft keeps its \
                 own paint"
            ));
            return;
        }
    };
    let (width, height) = (u32::from(texture.width), u32::from(texture.height));
    let replacement = sibling_blob
        .as_deref()
        .ok()
        .and_then(|blob| {
            oag_texture::replacer::ps2(&oag_texture::replacer::Picture::path(&name), blob)
        });
    let applied = match &replacement {
        Some(image) => mesh::ship_skin::apply_ps2_atlas_replaced(hull, (width, height), image),
        None => mesh::ship_skin::apply_ps2_atlas(hull, width, height, &texture.to_rgba()),
    };
    let from = if replacement.is_some() {
        " (texture pack)"
    } else {
        ""
    };
    report.push(format!(
        "{entry}: PS2 skin swaps in {name}{from} ({width}x{height}) whole, as \
         Skin_SwapAtlasSibling does ({applied} atlas slot(s) repainted)"
    ));
    if applied == 0 {
        report.push(format!(
            "{entry}: {name} is not the size of this hull's atlas - the craft keeps its own paint"
        ));
    }
}
