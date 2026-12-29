//! The medal model a finished race's page turns over itself: Pulse's on `EndRace Rewards`,
//! Pure's cup on its own pages. A port draws it, the page places it.

use oag_assets::Archives;
use oag_core::math::Mat4;
use oag_display::space::Space;
use oag_ui_screens::endrace::Layout;
use oag_ui_screens::endrace::trophy::{self, TrophyPose};

/// The model on a results page, this frame.
pub struct Cup {
    pub entry: String,
    pub view_projection: Mat4,
    pub place: Mat4,
    /// Seconds into the model's own animation.
    pub seconds: f32,
    /// Pure's: strips that draw in and hold at their picture's edge, and an extra pass that
    /// flashes. Pulse's is a plain model.
    pub strips: bool,
}

impl Cup {
    pub(crate) fn of(pose: TrophyPose, strips: bool) -> Option<Self> {
        let (view_projection, place) = oag_raceplay::ship_select::show::mode3d_view_projection_fov(
            &pose.model,
            Space::PSP,
            pose.fov_y,
        )?;
        Some(Self {
            entry: pose.model.src,
            view_projection,
            place,
            seconds: pose.seconds,
            strips,
        })
    }
}

/// The disc files of a page's models, read with the page so the finish reads nothing.
#[derive(Default)]
pub struct Cups(Vec<(String, Vec<u8>)>);

impl Cups {
    /// The models `page` places. One that does not read is left out and draws nothing.
    pub(crate) fn read(archives: &mut Archives, page: &Layout) -> Self {
        Self(
            trophy::placed(page)
                .filter_map(|(_, placed)| {
                    let data = archives.read_name(&placed.model.src).ok()?;
                    Some((placed.model.src.clone(), data))
                })
                .collect(),
        )
    }

    /// The files, as `(pack name, disc entry)`: what a converter turns into models.
    #[must_use]
    pub fn entries(&self) -> Vec<(String, String)> {
        self.0
            .iter()
            .map(|(entry, _)| (pack(entry), entry.clone()))
            .collect()
    }

    /// The disc file of the model at `entry`.
    #[must_use]
    pub fn data(&self, entry: &str) -> Option<&[u8]> {
        self.0
            .iter()
            .find(|(name, _)| name == entry)
            .map(|(_, data)| data.as_slice())
    }
}

/// The name of the model a port converts the one at `entry` to.
#[must_use]
pub fn pack(entry: &str) -> String {
    let lower = entry.to_ascii_lowercase();
    let file = lower.rsplit(['\\', '/']).next().unwrap_or(&lower);
    format!("cup-{}", file.strip_suffix(".vex").unwrap_or(file))
}
