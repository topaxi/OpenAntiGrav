//! Where an added mod or texture pack ends up, and what it is called there
//! (`docs/ui/launcher.md`, "Adding a game").

use std::path::{Path, PathBuf};

use super::recognise;

/// Gives each `textures.zip` of `placed` a folder of its own beside it, named after the folder
/// the player's file lay in: a pack of that name is called by its folder, and only one
/// `textures.zip` per folder is listed. `originals` are the files the player picked, in the order
/// of `placed`, or empty for documents that have no folder. A pack that cannot be moved stays
/// where it was placed.
pub fn settle_packs(originals: &[PathBuf], placed: Vec<PathBuf>) -> Vec<PathBuf> {
    placed
        .into_iter()
        .enumerate()
        .map(|(at, file)| {
            let original = originals.get(at);
            let bare = |path: &Path| {
                path.file_name().is_some_and(|name| {
                    name.to_string_lossy()
                        .eq_ignore_ascii_case(oag_mod::texture_pack::ZIP)
                })
            };
            if !original.map_or_else(|| bare(&file), |o| bare(o)) {
                return file;
            }
            let name = original
                .and_then(|o| o.parent()?.file_name())
                .map(|n| n.to_string_lossy().trim_start_matches('.').to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "textures".to_string());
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
            recognise::Extra::Dlc { .. } => None,
        })
        .collect();
    (!names.is_empty()).then(|| names.join(", "))
}
