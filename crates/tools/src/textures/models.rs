//! The PSARC titles (HD/Fury, 2048, Omega): files by path, and what their models ask the packs
//! for.
//!
//! Which picture a model draws as colour, and so takes a file for, is learnt from the loaders
//! themselves: a pack naming every picture is installed, every model is built, and the names the
//! matcher hands out are the ones asked. A picture a model only reads as data (a normal map, a
//! light map) is never asked for and is left out.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use oag_assets::{Archives, Container};
use oag_display::scene_store::SceneStore;
use oag_mesh::mesh::rcs;
use oag_texture::replacer::named::{Names, Written, stem};
use oag_texture::replacer::{self, Files, Replacements};

use super::{Asked, Found, Listing, Section, Thumbnails, containers, push, written};

const ENDINGS: [&str; 4] = [".gtf", ".gxt", ".gnf", ".fnt"];

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<BTreeSet<String>>>);

impl Files for Recorder {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        lock(&self.0).insert(name.to_string());
        None
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn list(
    archives: &mut Archives,
    past: &[String],
    listing: &mut Listing,
    thumbnails: &mut Thumbnails<'_>,
) -> Result<()> {
    let mut files: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut models = BTreeSet::new();
    for (at, container) in containers(archives).into_iter().enumerate() {
        let Container::Psarc(archive) = container else {
            continue;
        };
        for path in archive.paths() {
            let lower = path.to_ascii_lowercase().replace('\\', "/");
            if lower.ends_with(".rcsmodel") {
                models.insert(lower.trim_start_matches('/').to_string());
            } else if ENDINGS.iter().any(|ending| lower.ends_with(ending)) {
                let key = stem(path);
                // The first archive holding a name wins, except where the game reads every copy
                // and draws the last: HD's Ship Select thumbnails.
                if key.contains("/fe/thumb") {
                    files.insert(key, (at, path.clone()));
                } else {
                    files.entry(key).or_insert_with(|| (at, path.clone()));
                }
            }
        }
    }

    let (asked, read) = ask(archives, &files, &models)?;

    let mut containers = containers(archives);
    for (key, (at, path)) in &files {
        let Container::Psarc(archive) = &mut *containers[*at] else {
            continue;
        };
        let model = asked.contains(key);
        if !model && read.contains(key) {
            listing.data.push(key.clone());
            continue;
        }
        // Only a model's picture and a menu or HUD one is known to reach the packs.
        if !model && !path.to_ascii_lowercase().ends_with(".fnt") && !on_a_menu(key, past) {
            listing.unhooked.push(key.clone());
            continue;
        }
        let Some(index) = archive.index_of_path(path) else {
            continue;
        };
        let fnt = path.to_ascii_lowercase().ends_with(".fnt");
        let Some(blob) = (thumbnails.is_none() && (model || fnt))
            .then(Vec::new)
            .or_else(|| archive.read(index).ok())
        else {
            listing.left_out += 1;
            continue;
        };
        let font = path.to_ascii_lowercase().ends_with(".fnt");
        // A check asks a menu picture's size; of a model's only that the name exists.
        let unread = thumbnails.is_none() && (model || font);
        let picture = if unread {
            Some((0, 0, Vec::new()))
        } else if font {
            oag_texture::fnt::Font::parse(&blob).ok().map(|face| {
                let (width, height) = (u32::from(face.width), u32::from(face.height));
                (width, height, face.to_rgba())
            })
        } else {
            oag_texture::decode::decode_sniffed(&blob).ok().map(|p| {
                let (width, height) = (p.width, p.height);
                // A model picture is drawn with the file's own rows, a sheet picture turned
                // to read on screen.
                let rgba = if model {
                    p.rgba
                } else {
                    p.into_top_down_rgba()
                };
                (width, height, rgba)
            })
        };
        let Some((width, height, rgba)) = picture else {
            listing.left_out += 1;
            continue;
        };
        let section = if font {
            Section::Font
        } else if model {
            Section::Model
        } else {
            Section::Other
        };
        let found = Found {
            line: written(path),
            asked: Asked {
                path: Some(path.clone()),
                hash: None,
                model: None,
                block: None,
            },
            section,
            width,
            height,
        };
        push(listing, thumbnails, found, &rgba)?;
    }
    Ok(())
}

/// Whether the menus or the HUD draw the picture at `key` from its file.
fn on_a_menu(key: &str, past: &[String]) -> bool {
    let folders = [
        "/fe/",
        "/hud/",
        // `data/xml/<style>_hud/`, 2048's and Omega's HUD atlases.
        "_hud/",
        "/loading",
        "data/books/",
        "data/tex/engineflare/",
    ];
    folders.iter().any(|folder| key.contains(folder))
        && !past
            .iter()
            .any(|name| key == name || key.rsplit('/').next() == Some(name))
}

/// The names the models' loaders ask the packs for, and the ones they read from the disc.
fn ask(
    archives: &mut Archives,
    files: &BTreeMap<String, (usize, String)>,
    models: &BTreeSet<String>,
) -> Result<(BTreeSet<String>, BTreeSet<String>)> {
    let recorder = Recorder::default();
    let mut names = Names::default();
    for key in files.keys() {
        if let Ok(written) = Written::parse(key) {
            names.add(written, key);
        }
    }
    let previous = replacer::active().map_or_else(Vec::new, |stack| stack.packs().to_vec());
    replacer::install(vec![Arc::new(Replacements::by_name(
        "list",
        names,
        Box::new(recorder.clone()),
    ))]);
    let mut read = BTreeSet::new();
    let psarc_vex = matches!(archives.layout.platform, oag_assets::Platform::Ps3);
    for model in models {
        let Ok(blob) = archives.read_name(model) else {
            continue;
        };
        // No picture is read: the loader asks the packs before it reads the disc's.
        let mut textures = |path: &str| {
            read.insert(stem(path));
            None
        };
        if psarc_vex {
            let vex_name = format!("{}.vex", model.trim_end_matches(".rcsmodel"));
            let Ok(vex) = archives.read_name(&vex_name) else {
                continue;
            };
            let _ = rcs::build_scene(&vex_name, &vex, &blob, &mut textures, SceneStore::default());
            let _ = rcs::build(
                &vex_name,
                &vex,
                &blob,
                &mut textures,
                SceneStore::default(),
                |classes| classes.mesh,
            );
        } else {
            let _ = rcs::psp2::build(model, &blob, None, &mut textures);
        }
    }
    replacer::install(previous);
    let asked = lock(&recorder.0).clone();
    Ok((asked, read))
}
