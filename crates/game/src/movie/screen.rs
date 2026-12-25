//! The track screens' movie (`oag_raceplay::screen_video`): the movie pipeline, with each
//! picture converted to RGBA on the decoding thread.

use std::path::PathBuf;

use anyhow::Result;
use log::debug;
use oag_raceplay::screen_video::{Levels, Pace, Picture, ScreenFrame, ScreenOpener, ScreenVideo};
use oag_video::mp4::{Index, ReadAt};
#[cfg(all(oag_libavcodec, not(target_arch = "wasm32")))]
use oag_video::packets::{Codec, Mp4Stream};

use crate::launcher::backdrop::i420_rgba;
use oag_ui_screens::shell::launcher::art::box_average;

#[cfg(all(oag_libavcodec, not(target_arch = "wasm32")))]
use super::libav;
use super::{Feed, FrameStore, Geometry, PixelFormat, VideoDecoder, VideoFrame};

/// The opener every race load is handed. `exact` forces [`Pace::Exact`], for a capture,
/// which draws one frame and must have the picture of its tick.
#[must_use]
pub fn opener(exact: bool) -> ScreenOpener {
    ScreenOpener::new(move |name, index, reader, picture, pace| {
        let pace = if exact { Pace::Exact } else { pace };
        decoder(name, index, reader, picture, pace).map_err(|e| format!("{e:#}"))
    })
}

/// The movie's frames, read from `reader` a sample at a time.
#[cfg(all(oag_libavcodec, not(target_arch = "wasm32")))]
fn store(name: &str, index: Index, reader: Box<dyn ReadAt>) -> Result<FrameStore> {
    let setup = libav::Setup {
        codec: Codec::H264,
        width: index.header.width,
        height: index.header.height,
        codec_tag: 0,
        extradata: index.avcc,
    };
    let frames = index.samples.len();
    let packets = Box::new(Mp4Stream::new(reader, index.samples));
    libav::frame_store_from(packets, &setup, name, frames)
}

/// The web decodes H.264 with the browser's own decoder, which takes the whole file.
#[cfg(not(all(oag_libavcodec, not(target_arch = "wasm32"))))]
fn store(name: &str, _: Index, mut reader: Box<dyn ReadAt>) -> Result<FrameStore> {
    let len = usize::try_from(reader.len())?;
    let blob = reader.read_at(0, len).map_err(|e| anyhow::anyhow!(e))?;
    let movie = super::open(
        &blob,
        name,
        super::Extent::Whole,
        super::Decode::default(),
        None,
    )?;
    movie.frames.ok_or_else(|| {
        anyhow::anyhow!(
            movie
                .no_picture_reason
                .unwrap_or_else(|| format!("{name} has no picture"))
        )
    })
}

fn decoder(
    name: &str,
    index: Index,
    reader: Box<dyn ReadAt>,
    picture: Picture,
    pace: Pace,
) -> Result<Box<dyn ScreenVideo>> {
    let size = picture.size;
    let store = as_rgba(store(name, index, reader)?, picture);
    debug!("video screens: {name} at {}x{}, {pace:?}", size.0, size.1);
    Ok(match pace {
        Pace::Live => Box::new(Live(Feed::spawn(store, true, size.0, size.1))),
        Pace::Exact => Box::new(Exact {
            store,
            last: None,
            error: None,
        }),
    })
}

/// `store`, handing out RGBA pictures as `picture` asks, converted on whichever thread asks.
fn as_rgba(store: FrameStore, picture: Picture) -> FrameStore {
    let (width, height) = picture.size;
    let geometry = Geometry::new(width, height);
    FrameStore {
        path: PathBuf::from(store.path()),
        len: store.len,
        luma_len: geometry.luma_len(),
        chroma_len: geometry.chroma_len(),
        chroma_width: geometry.chroma_width,
        chroma_height: geometry.chroma_height,
        source: Box::new(Rgba {
            planes: store,
            geometry,
            levels: picture.levels,
            scratch: VideoFrame::default(),
        }),
    }
}

#[derive(Debug)]
struct Rgba {
    planes: FrameStore,
    geometry: Geometry,
    levels: Levels,
    scratch: VideoFrame,
}

impl VideoDecoder for Rgba {
    fn label(&self) -> &'static str {
        self.planes.decoder_label()
    }

    fn geometry(&self) -> Geometry {
        self.geometry
    }

    fn codec(&self) -> Option<&'static str> {
        self.planes.source.codec()
    }

    fn coded_size(&self) -> (u32, u32) {
        self.planes.source.coded_size()
    }

    fn blocks_on_decode(&self) -> bool {
        self.planes.source.blocks_on_decode()
    }

    fn len(&self) -> usize {
        self.planes.len
    }

    fn frame(&mut self, index: usize, out: &mut VideoFrame) -> Result<()> {
        out.format = PixelFormat::Rgba8;
        (out.width, out.height) = (self.geometry.width, self.geometry.height);
        self.planes.source.frame(index, &mut self.scratch)?;
        let rgba = i420_rgba(&self.scratch)
            .ok_or_else(|| anyhow::anyhow!("a decoded picture is short of its planes"))?;
        let (width, height) = (self.geometry.width, self.geometry.height);
        out.bytes = if (width, height) == (self.scratch.width, self.scratch.height) {
            rgba
        } else {
            box_average(
                &rgba,
                self.scratch.width,
                self.scratch.height,
                width,
                height,
            )
        };
        for texel in out.bytes.as_chunks_mut::<4>().0 {
            for channel in &mut texel[..3] {
                *channel = self.levels[usize::from(*channel)];
            }
        }
        Ok(())
    }

    fn rewind(&mut self) {
        self.planes.source.rewind();
    }
}

fn screen_frame(picture: VideoFrame) -> ScreenFrame {
    ScreenFrame {
        width: picture.width,
        height: picture.height,
        rgba: picture.bytes,
    }
}

struct Live(Feed);

impl ScreenVideo for Live {
    fn frame(&mut self, position: u64) -> Option<ScreenFrame> {
        self.0.take_upto(position).map(|f| screen_frame(f.picture))
    }

    fn restart(&mut self) {
        self.0.restart();
    }

    fn take_error(&mut self) -> Option<String> {
        self.0.take_error()
    }
}

struct Exact {
    store: FrameStore,
    /// The position already handed out: asking again would decode from frame zero.
    last: Option<u64>,
    error: Option<String>,
}

impl ScreenVideo for Exact {
    fn frame(&mut self, position: u64) -> Option<ScreenFrame> {
        if self.last.replace(position) == Some(position) {
            return None;
        }
        let index = (position % self.store.len.max(1) as u64) as usize;
        let mut picture = VideoFrame::default();
        match self.store.read_frame(index, &mut picture) {
            Ok(()) => Some(screen_frame(picture)),
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                None
            }
        }
    }

    /// [`FrameStore`] seeks itself.
    fn restart(&mut self) {}

    fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }
}
