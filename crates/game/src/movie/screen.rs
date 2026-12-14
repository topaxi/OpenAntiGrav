//! The track screens' movie (`oag_raceplay::screen_video`): the movie pipeline, with each
//! picture converted to RGBA on the decoding thread.

use std::path::PathBuf;

use anyhow::Result;
use log::debug;
use oag_raceplay::screen_video::{Pace, ScreenFrame, ScreenOpener, ScreenVideo};

use super::{
    Decode, Extent, Feed, FrameStore, Geometry, PixelFormat, VideoDecoder, VideoFrame, open,
};

/// The opener every race load is handed. `exact` forces [`Pace::Exact`], for a capture,
/// which draws one frame and must have the picture of its tick.
#[must_use]
pub fn opener(exact: bool) -> ScreenOpener {
    ScreenOpener::new(move |blob, name, size, pace| {
        let pace = if exact { Pace::Exact } else { pace };
        decoder(blob, name, size, pace).map_err(|e| format!("{e:#}"))
    })
}

fn decoder(
    blob: &[u8],
    name: &str,
    size: (u32, u32),
    pace: Pace,
) -> Result<Box<dyn ScreenVideo>> {
    let movie = open(blob, name, Extent::Whole, Decode::default(), None)?;
    let store = movie.frames.ok_or_else(|| {
        anyhow::anyhow!(
            movie
                .no_picture_reason
                .unwrap_or_else(|| format!("{name} has no picture"))
        )
    })?;
    let store = as_rgba(store, size);
    debug!(
        "video screens: {name} at {}x{}, {pace:?}",
        size.0, size.1
    );
    Ok(match pace {
        Pace::Live => Box::new(Live(Feed::spawn(store, true, size.0, size.1))),
        Pace::Exact => Box::new(Exact {
            store,
            error: None,
        }),
    })
}

/// `store`, handing out RGBA pictures of `size`, converted on whichever thread asks.
fn as_rgba(store: FrameStore, (width, height): (u32, u32)) -> FrameStore {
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
            scratch: VideoFrame::default(),
        }),
    }
}

#[derive(Debug)]
struct Rgba {
    planes: FrameStore,
    geometry: Geometry,
    scratch: VideoFrame,
}

impl VideoDecoder for Rgba {
    fn label(&self) -> &'static str {
        self.planes.decoder_label()
    }

    fn geometry(&self) -> Geometry {
        self.geometry
    }

    fn len(&self) -> usize {
        self.planes.len
    }

    fn frame(&mut self, index: usize, out: &mut VideoFrame) -> Result<()> {
        out.format = PixelFormat::Rgba8;
        (out.width, out.height) = (self.geometry.width, self.geometry.height);
        self.planes.source.frame(index, &mut self.scratch)?;
        i420_to_rgba(
            &self.scratch,
            (self.geometry.width, self.geometry.height),
            &mut out.bytes,
        );
        Ok(())
    }

    fn rewind(&mut self) {
        self.planes.source.rewind();
    }
}

/// BT.601 limited range into `out` at `(width, height)`, each texel the average luma of the
/// source block it covers and the chroma sample at its corner.
fn i420_to_rgba(frame: &VideoFrame, (width, height): (u32, u32), out: &mut Vec<u8>) {
    let (source_width, chroma_width) = (frame.width as usize, frame.chroma_width as usize);
    let luma_len = source_width * frame.height as usize;
    let chroma_len = chroma_width * frame.chroma_height as usize;
    let luma = &frame.bytes[..luma_len];
    let u = &frame.bytes[luma_len..luma_len + chroma_len];
    let v = &frame.bytes[luma_len + chroma_len..luma_len + 2 * chroma_len];
    let (step_x, step_y) = (
        (frame.width / width).max(1) as usize,
        (frame.height / height).max(1) as usize,
    );
    let samples = (step_x * step_y) as i32;
    out.clear();
    out.reserve((width * height * 4) as usize);
    for y in 0..height as usize {
        let sy = y * step_y;
        for x in 0..width as usize {
            let sx = x * step_x;
            let mut sum = 0;
            for row in sy..sy + step_y {
                for column in sx..sx + step_x {
                    sum += i32::from(luma[row * source_width + column]);
                }
            }
            let chroma = (sy / 2) * chroma_width + sx / 2;
            let c = 298 * (sum / samples - 16) + 128;
            let (d, e) = (i32::from(u[chroma]) - 128, i32::from(v[chroma]) - 128);
            let byte = |value: i32| (value >> 8).clamp(0, 255) as u8;
            out.extend_from_slice(&[
                byte(c + 409 * e),
                byte(c - 100 * d - 208 * e),
                byte(c + 516 * d),
                255,
            ]);
        }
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
    error: Option<String>,
}

impl ScreenVideo for Exact {
    fn frame(&mut self, position: u64) -> Option<ScreenFrame> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Limited-range white, black and BT.601 red, at full and at half size.
    #[test]
    fn i420_converts_as_bt601_limited_range() {
        for (luma, u, v, rgb) in [
            (235u8, 128u8, 128u8, [255u8, 255, 255]),
            (16, 128, 128, [0, 0, 0]),
            (81, 90, 240, [255, 0, 0]),
        ] {
            let mut bytes = vec![luma; 16];
            bytes.extend([u; 4]);
            bytes.extend([v; 4]);
            let frame = VideoFrame {
                format: PixelFormat::I420,
                width: 4,
                height: 4,
                chroma_width: 2,
                chroma_height: 2,
                bytes,
            };
            for size in [(4, 4), (2, 2)] {
                let mut out = Vec::new();
                i420_to_rgba(&frame, size, &mut out);
                assert_eq!(out.len(), (size.0 * size.1 * 4) as usize);
                for texel in out.chunks_exact(4) {
                    for (got, want) in texel[..3].iter().zip(rgb) {
                        assert!(got.abs_diff(want) <= 2, "{texel:?} for {rgb:?}");
                    }
                    assert_eq!(texel[3], 255);
                }
            }
        }
    }
}
