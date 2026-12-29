//! The rows that shape the race HUD on the screen: SCREEN SIZE (`[graphics] hud_safe_area`),
//! HUD WIDTH and HUD HEIGHT (`[graphics] hud_width` and `hud_height`,
//! `docs/ui/hud.md`, "HUD WIDTH and HUD HEIGHT").

use oag_display::space::Space;
use oag_hud::anchor::{self, Span};
use oag_title::hud::span::SpanLimits;
use oag_ui::menu::Value;

use super::Graphics;

/// The rows as a race takes them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HudRows {
    /// SCREEN SIZE, `None` for the title's own default.
    pub safe_area: Option<u8>,
    /// HUD WIDTH and HUD HEIGHT.
    pub span: Span,
}

/// The HUD WIDTH row's setting.
pub const WIDTH: &str = "graphics.hud_width";
/// The HUD HEIGHT row's setting.
pub const HEIGHT: &str = "graphics.hud_height";

impl Graphics {
    /// The three rows as they are saved.
    #[must_use]
    pub fn hud_rows(&self) -> HudRows {
        HudRows {
            safe_area: self.hud_safe_area,
            span: self.hud_span,
        }
    }
}

/// What the three rows show in a `title`'s menus before the screen is known: SCREEN SIZE the
/// value the title draws at, the other two what a 16:9 screen gives.
#[must_use]
pub fn seeds(graphics: &Graphics, title: &oag_title::Title) -> [(&'static str, Value); 3] {
    let text = |percent: u8| Value::Text(percent.to_string());
    [
        (
            "graphics.hud_safe_area",
            text(title.hud_art.safe_area_percent(graphics.hud_safe_area)),
        ),
        (WIDTH, text(graphics.hud_span.hud_width.unwrap_or(100))),
        (HEIGHT, text(graphics.hud_span.hud_height.unwrap_or(100))),
    ]
}

/// What the row `setting` shows while nothing is saved for it, on a screen of `target` pixels.
/// HUD HEIGHT reaches both edges of every screen.
#[must_use]
pub fn untouched(setting: &str, limits: SpanLimits, space: Space, target: (f32, f32)) -> u8 {
    if setting == WIDTH {
        anchor::default_width(limits, space, target)
    } else {
        100
    }
}

/// What the row `setting` shows for `span` on a screen of `target` pixels.
#[must_use]
pub fn shown(
    span: Span,
    setting: &str,
    limits: SpanLimits,
    space: Space,
    target: (f32, f32),
) -> u8 {
    let saved = if setting == WIDTH {
        span.hud_width
    } else {
        span.hud_height
    };
    let lowest = if setting == WIDTH {
        anchor::lowest_width(limits, space, target)
    } else {
        anchor::MIN_HEIGHT
    };
    saved.map_or_else(
        || untouched(setting, limits, space, target),
        |p| p.clamp(lowest, 100),
    )
}

/// Takes the row `setting` stepped to `percent`. Stepping back onto what it showed untouched
/// forgets the value, so the HUD follows the screen's shape again. `false` for another row.
pub fn set(
    span: &mut Span,
    setting: &str,
    percent: u8,
    limits: SpanLimits,
    space: Space,
    target: (f32, f32),
) -> bool {
    let slot = match setting {
        WIDTH => &mut span.hud_width,
        HEIGHT => &mut span.hud_height,
        _ => return false,
    };
    *slot = (percent != untouched(setting, limits, space, target)).then_some(percent);
    true
}

impl super::Settings {
    /// These settings as the menu rows read them on a `size` pixel window of `platform`'s
    /// grid, for a still of a page: an untouched HUD WIDTH reads as its shape's step.
    #[must_use]
    pub(crate) fn as_shown(
        &self,
        title: &oag_title::Title,
        platform: oag_disc::Platform,
        size: (u32, u32),
    ) -> Self {
        let mut shown = self.clone();
        let space = Space::of(platform);
        let target = (size.0 as f32, size.1 as f32);
        let span = &mut shown.graphics.hud_span;
        span.hud_width = Some(self::shown(*span, WIDTH, title.hud_art.span, space, target));
        shown
    }
}

#[cfg(test)]
mod tests;
