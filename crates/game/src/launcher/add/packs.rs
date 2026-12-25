//! Where an added mod or texture pack ends up, and what it is called there
//! (`docs/ui/launcher.md`, "Adding a game").

use std::path::{Path, PathBuf};

use super::recognise;

/// Whether `file` is a pack's zip that carries no name of its own.
fn is_bare(file: &Path) -> bool {
    file.file_name().is_some_and(|name| {
        name.to_string_lossy()
            .eq_ignore_ascii_case(oag_mod::texture_pack::ZIP)
    })
}

/// What a bare `textures.zip` is called: the games its `textures.ini` names serials of, as
/// "Pulse and Pure textures", else "TEXTURES". Never the folder it was picked from, which is
/// where a browser left it.
fn bare_name(file: &Path) -> String {
    let serials = oag_mod::Mod::open(file)
        .ok()
        .and_then(|module| module.manifest.texture_pack)
        .map(|pack| pack.serials)
        .unwrap_or_default();
    let named: Vec<&str> = oag_source::title::ALL
        .into_iter()
        .filter(|title| {
            serials.iter().any(|serial| {
                oag_source::title::by_serial(serial).is_some_and(|found| found.name == title.name)
            })
        })
        .map(|title| title.name.trim_start_matches("Wipeout "))
        .collect();
    if named.is_empty() {
        "TEXTURES".to_string()
    } else {
        format!("{} textures", named.join(" and "))
    }
}

/// [`recognise::mods_in`] for a file the player picked, a bare `textures.zip` under the name
/// [`settle_packs`] will give it.
pub(super) fn picked(file: &Path) -> Option<recognise::Extra> {
    let mut found = recognise::mods_in(file)?;
    if is_bare(file)
        && let recognise::Extra::Mod { name, .. } = &mut found
    {
        *name = bare_name(file);
    }
    Some(found)
}

/// Gives each `textures.zip` of `placed` a folder of its own beside it, named for what is in it:
/// a pack of that name is called by its folder, and only one `textures.zip` per folder is listed.
/// `originals` are the files the player picked, in the order of `placed`, or empty for documents
/// that have no folder. A pack that cannot be moved stays where it was placed.
pub fn settle_packs(originals: &[PathBuf], placed: Vec<PathBuf>) -> Vec<PathBuf> {
    placed
        .into_iter()
        .enumerate()
        .map(|(at, file)| {
            if !originals
                .get(at)
                .map_or_else(|| is_bare(&file), |o| is_bare(o))
            {
                return file;
            }
            let name = bare_name(&file);
            match own_folder(&file, &name) {
                Ok(moved) => moved,
                Err(why) => {
                    log::warn!("{}: not given a folder of its own: {why}", file.display());
                    file
                }
            }
        })
        .collect()
}

fn own_folder(file: &Path, name: &str) -> std::io::Result<PathBuf> {
    let mods = file.parent().unwrap_or(Path::new("."));
    let mut folder = mods.join(name);
    let mut n = 1;
    while folder.exists() {
        n += 1;
        folder = mods.join(format!("{name} ({n})"));
    }
    std::fs::create_dir(&folder)?;
    let to = folder.join(oag_mod::texture_pack::ZIP);
    std::fs::rename(file, &to).inspect_err(|_| {
        let _ = std::fs::remove_dir(&folder);
    })?;
    Ok(to)
}

/// The names the MODS page gives the packs and mods at `placed`, joined; `None` when none opens.
pub fn placed_names(placed: &[PathBuf]) -> Option<String> {
    let names: Vec<String> = placed
        .iter()
        .filter_map(|file| recognise::mods_in(file))
        .filter_map(|extra| match extra {
            recognise::Extra::Mod { name, .. } => Some(name),
            recognise::Extra::Dlc { .. } | recognise::Extra::Skin { .. } => None,
        })
        .collect();
    (!names.is_empty()).then(|| names.join(", "))
}
