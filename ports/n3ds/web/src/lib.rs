//! What the converter's worker calls (`site/worker.js`). The disc is the file the player
//! picked, read through `oag_size` and `oag_read`; files, steps and report lines go back
//! through the other `oag_` functions, which the worker defines on its global object.

#![cfg(target_arch = "wasm32")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context as _, Result, anyhow};
use n3ds_packer::{Listener, Request, Step, Store};
use wasm_bindgen::prelude::*;

mod mods {
    include!(concat!(env!("OUT_DIR"), "/mods.rs"));
}

/// Where the picked file stands for the readers, which open sources by path.
const DISC: &str = "/oag-mounted/disc";

#[wasm_bindgen]
extern "C" {
    fn oag_size() -> f64;
    fn oag_read(offset: f64, into: &mut [u8]) -> u32;
    fn oag_write(path: &str, bytes: &[u8]);
    fn oag_remove(path: &str);
    fn oag_folder(path: &str);
    fn oag_step(stage: &str, done: u32, total: u32, name: &str, fraction: f32) -> bool;
    fn oag_line(text: &str);
    fn oag_panic(text: &str);
}

struct Disc;

impl oag_disc::mount::Blob for Disc {
    fn size(&self) -> u64 {
        oag_size() as u64
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        Ok(oag_read(offset as f64, buf) as usize)
    }
}

/// Files handed to the page, but for the few the converter reads back, which are kept.
#[derive(Default)]
struct Page(Mutex<HashMap<PathBuf, Vec<u8>>>);

impl Page {
    fn name(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }
}

impl Store for Page {
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        if path.extension().is_some_and(|ext| ext == "move") {
            let mut kept = self.0.lock().map_err(|_| anyhow!("a lock"))?;
            kept.insert(path.to_path_buf(), bytes.to_vec());
        }
        oag_write(&Self::name(path), bytes);
        Ok(())
    }

    fn folder(&self, path: &Path) -> Result<()> {
        oag_folder(&Self::name(path));
        Ok(())
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>> {
        let kept = self.0.lock().map_err(|_| anyhow!("a lock"))?;
        kept.get(path)
            .cloned()
            .with_context(|| format!("{} was not kept", path.display()))
    }

    fn exists(&self, _path: &Path) -> bool {
        false
    }

    fn remove(&self, path: &Path) -> Result<()> {
        oag_remove(&Self::name(path));
        Ok(())
    }

    fn readback(&self, image: &str) -> String {
        image.to_string()
    }

    fn cache(&self) -> PathBuf {
        PathBuf::from("cache")
    }
}

struct Report;

impl Listener for Report {
    fn step(&mut self, step: &Step<'_>) -> bool {
        oag_step(
            &format!("{:?}", step.stage),
            u32::try_from(step.done).unwrap_or(u32::MAX),
            u32::try_from(step.total).unwrap_or(u32::MAX),
            step.name,
            step.fraction,
        )
    }

    fn line(&mut self, text: &str) {
        oag_line(text);
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| oag_panic(&info.to_string())));
    oag_disc::mount::register(DISC, Arc::new(Disc));
}

/// The data folder format this module writes.
#[wasm_bindgen]
#[must_use]
pub fn data_version() -> String {
    oag_console_pack::DATA_VERSION.to_string()
}

/// What the picked disc offers, as `choices.txt` words it.
#[wasm_bindgen]
pub fn choices() -> Result<String, String> {
    n3ds_drive::disc_offer::choices(DISC, None)
}

/// Converts the picked disc: the comma-separated ids as the command line takes them.
#[wasm_bindgen]
pub fn convert(circuits: &str, teams: &str, classes: &str) -> Result<(), String> {
    let mods = mods::MANIFESTS
        .iter()
        .map(|text| oag_mod::Manifest::parse(text, &|_| true))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("an official mod: {error}"))?;
    let request = Request {
        image: DISC,
        circuits,
        teams,
        classes,
        songs: None,
        mods: &mods,
    };
    n3ds_packer::convert(&request, &Page::default(), &mut Report).map_err(|e| format!("{e:#}"))
}
