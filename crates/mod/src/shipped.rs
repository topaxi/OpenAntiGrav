//! Which of a mod's files are the mod: what a package holds (`crate::share`), and what two
//! copies of a mod are compared by.

use std::collections::BTreeSet;

use crate::Mod;

/// Directories that are a mod author's working files, left out of a package unless the
/// manifest names a file in one. A dot-file or dot-directory is left out too.
const BUILD_DIRS: &[&str] = &["guest", "node_modules", "target"];

/// The files a manifest names, which travel wherever they lie.
fn named_files(module: &Mod) -> BTreeSet<String> {
    let manifest = &module.manifest;
    let mut named: BTreeSet<String> = manifest
        .icons
        .values()
        .chain(manifest.shaders.values())
        .chain(manifest.sounds.values())
        .cloned()
        .collect();
    named.extend(manifest.effects.values().map(|e| e.file.clone()));
    if let Some(extension) = &manifest.extension {
        named.extend(extension.rules.iter().map(|r| r.module.clone()));
        if let Some(track) = &extension.track {
            named.extend([track.module.clone(), track.track.clone()]);
        }
    }
    named
}

fn working_file(name: &str) -> bool {
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        if part.starts_with('.') || (parts.peek().is_some() && BUILD_DIRS.contains(&part)) {
            return true;
        }
    }
    false
}

/// The files of `module` a package of it holds, sorted: every file but an author's working
/// files, a file the manifest names always included.
#[must_use]
pub fn shipped_files(module: &Mod) -> Vec<String> {
    let named = named_files(module);
    let mut names = module.names();
    names.retain(|name| named.contains(name) || !working_file(name));
    names
}
