//! The decoder a race's track screens play their movie through, supplied by the composition
//! root (`oag-game`, which owns the movie pipeline); this crate only draws the pictures.
//! See [`crate::Options::screen_video`].

use std::sync::Arc;

pub use oag_video::mp4::{Index, ReadAt};

/// One decoded picture of the movie, `width * height` RGBA8 texels, row by row.
#[derive(Debug, Clone)]
pub struct ScreenFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A movie being decoded for the screens.
pub trait ScreenVideo: Send {
    /// The picture at `position`, a frame number counting every loop, when it is not one
    /// already handed out. `None` means keep what is shown.
    fn frame(&mut self, position: u64) -> Option<ScreenFrame>;

    /// Puts playback back to position zero.
    fn restart(&mut self);

    /// Why decoding stopped, once.
    fn take_error(&mut self) -> Option<String>;
}

/// How a movie is to be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// On a worker ahead of the playhead; a late picture is skipped, never waited for.
    Live,
    /// The picture at the asked position before [`ScreenVideo::frame`] returns.
    Exact,
}

/// What each colour byte of a picture becomes on its way to the screens (alpha is kept), see
/// [`crate::video_screens`].
pub type Levels = [u8; 256];

/// How a movie's pictures are wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture {
    /// The size they are scaled to.
    pub size: (u32, u32),
    pub levels: Levels,
}

/// Opens the movie `reader` reads, whose index is `index` (named `name` in logs), its
/// pictures made as `picture` asks.
type Open = dyn Fn(&str, Index, Box<dyn ReadAt>, Picture, Pace) -> Result<Box<dyn ScreenVideo>, String>
    + Send
    + Sync;

/// The composition root's movie decoder, as [`crate::Options`] carries it.
#[derive(Clone)]
pub struct ScreenOpener(Arc<Open>);

impl ScreenOpener {
    pub fn new(
        open: impl Fn(
            &str,
            Index,
            Box<dyn ReadAt>,
            Picture,
            Pace,
        ) -> Result<Box<dyn ScreenVideo>, String>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self(Arc::new(open))
    }

    /// Opens a movie. See the type.
    ///
    /// # Errors
    ///
    /// A movie this build cannot decode, with why.
    pub fn open(
        &self,
        name: &str,
        index: Index,
        reader: Box<dyn ReadAt>,
        picture: Picture,
        pace: Pace,
    ) -> Result<Box<dyn ScreenVideo>, String> {
        (self.0)(name, index, reader, picture, pace)
    }
}

impl std::fmt::Debug for ScreenOpener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScreenOpener")
    }
}
