//! Reading a `.vpk` as a row, and indexing one before a run with no screen
//! (`docs/formats/vita-package.md`).

use std::path::Path;

use oag_disc::Platform;
use oag_disc::vpk::IndexError;

use oag_ui_screens::shell::launcher::package::{Refusal, index_size};
use oag_ui_screens::shell::launcher::{Candidate, State};

/// What a `.vpk` at `path` is: playable, in need of indexing, or refused.
pub(super) fn examine(source: String, name: String) -> Candidate {
    let path = Path::new(&source);
    let (serial, state) = match oag_disc::vpk::check(path) {
        Err(problem) => {
            log::warn!("{name}: {problem}");
            // The serial is a courtesy; a damaged file has none to give.
            let serial = oag_disc::DiscImage::open(path)
                .and_then(|mut disc| disc.identify())
                .ok()
                .and_then(|info| info.serial);
            (serial, State::Refused(Refusal::of(&problem)))
        }
        Ok(checked) if checked.index > 0 => (
            checked.title_id,
            State::NeedsIndex {
                bytes: checked.index,
                failed: None,
            },
        ),
        Ok(checked) => {
            let state = match oag_source::title::identify(&source) {
                Some(title) => State::Playable(title),
                None => {
                    let id = checked.title_id.clone().unwrap_or_else(|| "no ID".into());
                    State::Refused(match oag_source::title::by_serial(&id) {
                        Some(_) => Refusal::NoFiles(id),
                        None => Refusal::Unknown(id),
                    })
                }
            };
            (checked.title_id, state)
        }
    };
    Candidate {
        source,
        name,
        platform: Platform::Vita,
        serial,
        state,
    }
}

/// Indexes `source` before a run that has no chooser to show progress on.
///
/// # Errors
///
/// [`IndexError`].
pub fn ensure_indexed(source: &str) -> Result<(), IndexError> {
    if !oag_source::title::is_vpk(source) {
        return Ok(());
    }
    let path = Path::new(source);
    // A refused file is left for the open to say why.
    let Ok(checked) = oag_disc::vpk::check(path) else {
        return Ok(());
    };
    if checked.index == 0 {
        return Ok(());
    }
    log::info!(
        "{source}: preparing it once, a seek index of about {} in {}",
        index_size(checked.index),
        oag_disc::vpk::cache_dir().display()
    );
    let (done, cancel) = Default::default();
    let started = web_time::Instant::now();
    oag_disc::vpk::index_set(
        path,
        oag_disc::vpk::Watch {
            done: &done,
            cancel: &cancel,
        },
    )?;
    log::info!(
        "{source}: prepared in {:.1} s",
        started.elapsed().as_secs_f32()
    );
    Ok(())
}
