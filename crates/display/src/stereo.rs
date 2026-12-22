//! How a stereo frame's two eyes share the screen (ADR-0129 decision 4;
//! `docs/rendering/stereo.md`, "Wired"): the outputs on offer and where each eye lands.
//!
//! Every output shows the same picture for each eye, laid out at the size of
//! [`Layout::canvas`] and drawn with the pixels of [`Layout::eye_size`]; the last pass places it. A pointer maps back the same way ([`Layout::to_canvas`]).

use serde::{Deserialize, Serialize};

/// The original's frame-packed buffer: two 1280x720 eyes around a 30-line gap
/// (`docs/rendering/stereo.md`, "The switch").
pub const FRAME_PACKED_EYE: (u32, u32) = (1280, 720);
/// The blank lines between a frame-packed buffer's eyes.
pub const FRAME_PACKED_GAP: u32 = 30;

/// A rectangle of the screen in physical pixels, `(x, y, width, height)`.
pub type Rect = (f32, f32, f32, f32);

/// The output a stereo frame is laid into.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// Each eye in half the width. Ours, chosen, and the desktop default.
    #[default]
    SideBySide,
    /// Each eye in half the height. Ours, chosen.
    TopBottom,
    /// HD's own: two 1280x720 eyes around a 30-line gap, letterboxed into a window of another
    /// size. Whether a desktop can put a display into this mode is unproven.
    FramePacked,
    /// The left eye in red, the right in green and blue. Ours, chosen.
    Anaglyph,
}

impl Layout {
    pub const ALL: [Self; 4] = [
        Self::SideBySide,
        Self::TopBottom,
        Self::FramePacked,
        Self::Anaglyph,
    ];

    /// The name the settings file and `OAG_STEREO` take.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SideBySide => "side-by-side",
            Self::TopBottom => "top-bottom",
            Self::FramePacked => "frame-packed",
            Self::Anaglyph => "anaglyph",
        }
    }

    /// The size each eye is laid out at, on a screen of `screen` pixels.
    #[must_use]
    pub fn canvas(self, screen: (u32, u32)) -> (u32, u32) {
        match self {
            Self::FramePacked => FRAME_PACKED_EYE,
            _ => screen,
        }
    }

    /// The pixels each eye is drawn with on a screen of `screen` pixels: its slot's side by side
    /// and top and bottom, whose other half no screen shows, and the canvas's own otherwise. The
    /// layout stays the canvas's.
    #[must_use]
    pub fn eye_size(self, screen: (u32, u32)) -> (u32, u32) {
        let (width, height) = self.canvas(screen);
        match self {
            Self::SideBySide => ((width / 2).max(1), height),
            Self::TopBottom => (width, (height / 2).max(1)),
            Self::FramePacked | Self::Anaglyph => (width, height),
        }
    }

    /// Where each half of a packed output lands on a screen of `screen` pixels, the left eye's
    /// first unless the eyes are swapped. `None` for an output that is not packed.
    #[must_use]
    pub fn slots(self, screen: (u32, u32)) -> Option<[Rect; 2]> {
        let (width, height) = (screen.0.max(1), screen.1.max(1));
        match self {
            Self::SideBySide => {
                let half = (width / 2).max(1) as f32;
                let height = height as f32;
                Some([(0.0, 0.0, half, height), (half, 0.0, half, height)])
            }
            Self::TopBottom => {
                let half = (height / 2).max(1) as f32;
                let width = width as f32;
                Some([(0.0, 0.0, width, half), (0.0, half, width, half)])
            }
            Self::FramePacked => {
                let (eye_width, eye_height) = FRAME_PACKED_EYE;
                let packed_height = eye_height * 2 + FRAME_PACKED_GAP;
                let scale =
                    (width as f32 / eye_width as f32).min(height as f32 / packed_height as f32);
                // Whole pixels, so both eyes are sampled alike.
                let left = ((width as f32 - eye_width as f32 * scale) / 2.0).round();
                let top = ((height as f32 - packed_height as f32 * scale) / 2.0).round();
                let size = (
                    (eye_width as f32 * scale).round(),
                    (eye_height as f32 * scale).round(),
                );
                let second = top + ((eye_height + FRAME_PACKED_GAP) as f32 * scale).round();
                Some([(left, top, size.0, size.1), (left, second, size.0, size.1)])
            }
            Self::Anaglyph => None,
        }
    }

    /// The point of the canvas that a screen point shows, whichever eye's half it is in. A point
    /// in no half (a letterbox bar, the frame-packed gap) comes back off the canvas, so it hits
    /// nothing. The point itself for an output that is not packed.
    #[must_use]
    pub fn to_canvas(self, screen: (u32, u32), point: (f32, f32)) -> (f32, f32) {
        let Some(slots) = self.slots(screen) else {
            return point;
        };
        let canvas = self.canvas(screen);
        for (x, y, width, height) in slots {
            let (u, v) = ((point.0 - x) / width, (point.1 - y) / height);
            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                return (u * canvas.0 as f32, v * canvas.1 as f32);
            }
        }
        (-1.0, -1.0)
    }
}

impl std::str::FromStr for Layout {
    type Err = String;

    /// [`Layout::name`], or the short forms `sbs` and `tb`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.to_ascii_lowercase().as_str() {
            "sbs" => Ok(Self::SideBySide),
            "tb" => Ok(Self::TopBottom),
            name => Self::ALL
                .into_iter()
                .find(|layout| layout.name() == name)
                .ok_or_else(|| {
                    format!(
                        "{text:?} is not a 3D output; try side-by-side, top-bottom, \
                         frame-packed or anaglyph"
                    )
                }),
        }
    }
}

#[cfg(test)]
mod tests;
