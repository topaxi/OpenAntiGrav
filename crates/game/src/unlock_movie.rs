//! The ship-unlock movie behind 2048's unlock screens: whatever
//! [`oag_ui::frontend::Frontend::unlock_movie`] names is read off the disc and decoded on a
//! thread ([`crate::clip::Player`]), and its frames go into the front end's video planes.
//!
//! The clips carry no sound track and loop (`Unlocks_Definition.xml`, `loop="true"`). One
//! that will not open draws nothing and the log says why.

use std::path::PathBuf;

use anyhow::{Context, Result};
use oag_ui::frontend::Frontend;

use crate::render::Renderer;

/// Where the movies are read from, and the one on show.
pub(crate) struct UnlockMovie {
    source: String,
    dlc: Vec<PathBuf>,
    playing: Option<(String, crate::clip::Player)>,
}

impl UnlockMovie {
    pub(crate) fn new(source: String, dlc: Vec<PathBuf>) -> Self {
        Self {
            source,
            dlc,
            playing: None,
        }
    }

    /// Keeps the planes holding the frame the screen wants. Returns whether they hold a
    /// picture to draw.
    pub(crate) fn sync(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: &mut Renderer,
        frontend: &Frontend,
    ) -> bool {
        let Some(wanted) = frontend.unlock_movie() else {
            self.playing = None;
            return false;
        };
        if self.playing.as_ref().is_none_or(|(name, _)| name != wanted) {
            let (source, dlc, entry) = (self.source.clone(), self.dlc.clone(), wanted.to_string());
            let player = crate::clip::Player::spawn("ship unlock movie", move || {
                open(&source, &dlc, &entry)
            });
            self.playing = Some((wanted.to_string(), player));
        }
        let Some((_, player)) = self.playing.as_mut() else {
            return false;
        };
        let Some((format, (rate, per))) = player.shape() else {
            return false;
        };
        if let Err(why) = renderer.set_video(device, format) {
            log::warn!("ship unlock movie: {why:#}");
            return false;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a frame count from seconds on screen at a movie's rate"
        )]
        let position =
            (frontend.unlock_movie_seconds() * rate as f64 / per.max(1) as f64) as u64;
        player.pump(position, |frame| renderer.upload_frame(queue, frame))
    }
}

fn open(source: &str, dlc: &[PathBuf], entry: &str) -> Result<crate::movie::Movie> {
    let mut archives = crate::preview::open_archives(source, dlc)?;
    let blob = archives
        .read_name(entry)
        .with_context(|| format!("{entry} is not in the source"))?;
    crate::clip::open(entry, &blob)
}
