//! The PS2 launcher card's backdrop, decoded in process: frame
//! [`oag_source::art::TITLE_SCREEN_FRAME`] of the title screen's `.IPF` movie
//! as the card's 480x272 RGBA (`docs/ui/launcher.md`, "The PS2 card").
//!
//! `oag-source` cannot link `oag-avcodec` - `oag-net`, `oag-hud` and the rest
//! reach it, and the web build has no `libavcodec` at all - so the decode is
//! injected: [`crate::launcher::art::load`] hands [`oag_source::art::read`] this
//! function. Where this build links no `libavcodec` it answers `None` and the
//! logo sits on black.

use crate::movie::VideoFrame;
use oag_ui_screens::shell::launcher::art::box_average;

/// The card's raster, `title_screen`'s in `oag-source`.
#[cfg(oag_libavcodec)]
const WIDTH: u32 = 480;
#[cfg(oag_libavcodec)]
const HEIGHT: u32 = 272;

/// `ipf` bytes -> `WIDTH`x`HEIGHT` straight-alpha RGBA, `None` when the movie
/// will not demux, decode or come out at its declared size.
pub fn decode(movie: &[u8]) -> Option<Vec<u8>> {
    decode_frame(movie)
}

#[cfg(oag_libavcodec)]
fn decode_frame(movie: &[u8]) -> Option<Vec<u8>> {
    let frame_index = oag_source::art::TITLE_SCREEN_FRAME;
    let mut store =
        crate::movie::libav::frame_store(movie, "launcher card backdrop", frame_index + 1).ok()?;
    let mut frame = VideoFrame::default();
    store.read_frame(frame_index, &mut frame).ok()?;
    let rgba = i420_rgba(&frame)?;
    Some(box_average(&rgba, frame.width, frame.height, WIDTH, HEIGHT))
}

#[cfg(not(oag_libavcodec))]
fn decode_frame(_movie: &[u8]) -> Option<Vec<u8>> {
    None
}

/// `frame`'s tightly packed I420 planes as straight-alpha RGBA8888, BT.601
/// limited range - what swscale's `ipu -> rgba` assumed for the `ffmpeg`
/// child this replaced, and the law `video.wesl` draws with on the GPU. Chroma is
/// nearest-sampled (pixel parity with swscale is not aimed at).
pub(crate) fn i420_rgba(frame: &VideoFrame) -> Option<Vec<u8>> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let (y_len, c_len) = (w * h, cw * ch);
    let planes = &frame.bytes;
    if planes.len() < y_len + 2 * c_len {
        return None;
    }
    let (y, u, v) = (
        &planes[..y_len],
        &planes[y_len..y_len + c_len],
        &planes[y_len + c_len..y_len + 2 * c_len],
    );
    let mut rgba = Vec::with_capacity(w * h * 4);
    for py in 0..h {
        for px in 0..w {
            let yy = i32::from(y[py * w + px]) - 16;
            let uu = i32::from(u[(py / 2) * cw + px / 2]) - 128;
            let vv = i32::from(v[(py / 2) * cw + px / 2]) - 128;
            // 1.164 is 298/256, 1.596 is 409/256, 0.392 is 100/256,
            // 0.813 is 208/256 and 2.017 is 516/256.
            let r = (298 * yy + 409 * vv + 128) >> 8;
            let g = (298 * yy - 100 * uu - 208 * vv + 128) >> 8;
            let b = (298 * yy + 516 * uu + 128) >> 8;
            rgba.extend([r, g, b, 255].map(|channel| channel.clamp(0, 255) as u8));
        }
    }
    Some(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, height: u32, planes: Vec<u8>) -> VideoFrame {
        VideoFrame {
            format: crate::movie::PixelFormat::I420,
            width,
            height,
            chroma_width: width.div_ceil(2),
            chroma_height: height.div_ceil(2),
            bytes: planes,
        }
    }

    #[test]
    fn limited_range_grey_is_neutral_and_colour_converts() {
        // A 1x1 picture: one luma sample, one chroma sample per plane.
        let mut planes = vec![126, 90, 200];
        let rgba = i420_rgba(&frame(1, 1, planes.clone())).unwrap();
        assert_eq!(rgba, [243, 84, 51, 255]);
        // The same chroma at mid luma is neutral grey.
        planes[0] = 126;
        planes[1] = 128;
        planes[2] = 128;
        let rgba = i420_rgba(&frame(1, 1, planes)).unwrap();
        assert_eq!(rgba, [128, 128, 128, 255]);
    }

    #[test]
    fn the_planes_must_cover_the_picture() {
        assert!(i420_rgba(&frame(2, 2, vec![0; 3])).is_none());
        assert!(i420_rgba(&frame(2, 2, vec![0; 6])).is_some());
    }
}
