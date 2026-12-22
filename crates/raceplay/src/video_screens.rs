//! The track screens that play a movie (`docs/formats/2048-status.md`, "Video screens").
//!
//! Each screen's `videobillboardN` stub is replaced by one texture per atlas cell, holding
//! cell N of the movie's picture; the screen's UVs are untouched. [`load`] decides on the load
//! worker what the screens show, [`Bound`] uploads it.

use std::cell::{Cell, RefCell};

use oag_display::display::AdvertCards;
use oag_title::video_screens::VideoScreens;

use super::*;
use crate::adverts::{HELD_SECONDS, Seen};
use crate::drawable::draw::ListDraw;
use crate::gpu_texture::texture_2d;
use crate::screen_video::{Levels, Pace, Picture, ScreenFrame, ScreenOpener, ScreenVideo};

/// What the load found for a circuit's screens.
pub struct Screens {
    atlas: VideoScreens,
    /// The track's texture slots holding a stub, with the atlas cell each shows.
    slots: Vec<(usize, (u32, u32))>,
    /// The `billboardN` numbers among [`Self::slots`], which the placeholder strip leaves in.
    billboards: Vec<(usize, u32)>,
    /// The picture's size as decoded, `graphics.advert_cards` applied.
    size: (u32, u32),
    /// Frames per second, as `(numerator, denominator)`.
    rate: (u32, u32),
    quality: AdvertCards,
    source: Source,
}

enum Source {
    /// Playing.
    Live(Box<dyn ScreenVideo>),
    /// `graphics.advert_cards = off`: one picture, drawn once.
    Still(ScreenFrame),
}

impl std::fmt::Debug for Screens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Screens")
            .field("movie", &self.atlas.movie)
            .field("slots", &self.slots.len())
            .finish_non_exhaustive()
    }
}

/// The movie frame at `seconds` on the scenery clock.
fn position_at(seconds: f32, (num, den): (u32, u32)) -> u64 {
    (f64::from(seconds.max(0.0)) * f64::from(num) / f64::from(den.max(1))) as u64
}

/// Where cell `(column, row)` of `cell`-sized cells starts in a picture of `stride` bytes a row.
fn cell_offset((column, row): (u32, u32), (width, height): (u32, u32), stride: u32) -> u64 {
    u64::from(row * height * stride + column * width * 4)
}

/// What the movie's bytes read as once they are in the original's atlas: drawn with a vertex
/// colour of `trunc(brightness * 255)` a channel onto a surface that encodes sRGB on write,
/// then sampled raw (`docs/formats/2048-material-params.md`, "The video screens' brightness").
fn levels(brightness: f32) -> Levels {
    let grey = f32::from((brightness.clamp(0.0, 1.0) * 255.0) as u8) / 255.0;
    std::array::from_fn(|byte| {
        let linear = byte as f32 / 255.0 * grey;
        let encoded = if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        (encoded * 255.0).round() as u8
    })
}

/// What a race asks of its screens.
pub(super) struct Wanted<'a> {
    pub title: &'a oag_title::Title,
    pub mode: Mode,
    /// The circuit's `track.vex` entry.
    pub track: &'a str,
    pub opener: Option<&'a ScreenOpener>,
    pub quality: AdvertCards,
    /// The circuit's `Lighting.Billboard brightness`.
    pub brightness: f32,
}

/// Finds the movie for `track_model`'s screens and opens it. A title whose movie is not known
/// keeps its stubs; a known movie that cannot be played removes the screen draws from
/// `track_model`. Either way a report line says so.
pub(super) fn load(
    archives: &mut oag_assets::Archives,
    wanted: Wanted<'_>,
    track_model: &mut Model,
    report: &mut Vec<String>,
) -> Option<Screens> {
    let Wanted {
        title,
        mode,
        track,
        opener,
        quality,
        brightness,
    } = wanted;
    if mode == Mode::Zone
        && title
            .video_screens
            .is_some_and(|atlas| !atlas.plays_in_zone(track))
    {
        report.push("video screens: none, a ported circuit's Zone plays no movie".to_string());
        return None;
    }
    let mut numbered = oag_render::gantry::video_screen_slots(track_model);
    // A title with a movie plays it on its `billboardN` stubs too, which are otherwise
    // placeholders for adverts.
    let billboards = if title.video_screens.is_some() {
        oag_render::gantry::billboard_screen_slots(track_model)
    } else {
        Vec::new()
    };
    numbered.extend(&billboards);
    let draws = oag_render::gantry::screen_draws(track_model, &numbered);
    if draws == 0 {
        return None;
    }
    let Some(&atlas) = title.video_screens else {
        report.push(format!(
            "{draws} video-screen draw(s) show the asset's videobillboard stub: this title's \
             screen movie is not known"
        ));
        return None;
    };
    let found = open(
        archives,
        atlas,
        mode,
        &numbered,
        opener,
        quality,
        levels(brightness),
    )
    .map(|(mut screens, l)| {
        screens.billboards = billboards;
        (screens, l)
    });
    match found {
        Ok((screens, line)) => {
            report.push(format!("{draws} video-screen draw(s) play {line}"));
            report.push(format!(
                "video screens: the movie at Lighting.Billboard brightness {brightness}"
            ));
            Some(screens)
        }
        Err(why) => {
            oag_render::gantry::strip_video_screens(track_model);
            report.push(format!(
                "{draws} video-screen draw(s) drawn as nothing: {why}"
            ));
            None
        }
    }
}

fn open(
    archives: &mut oag_assets::Archives,
    atlas: VideoScreens,
    mode: Mode,
    numbered: &[(usize, u32)],
    opener: Option<&ScreenOpener>,
    quality: AdvertCards,
    levels: Levels,
) -> Result<(Screens, String), String> {
    let opener = opener.ok_or("this run has no movie decoder")?;
    let name = if mode == Mode::Zone {
        atlas.zone_movie
    } else {
        atlas.movie
    };
    let slots: Vec<(usize, (u32, u32))> = numbered
        .iter()
        .filter_map(|&(slot, number)| Some((slot, atlas.cell(number)?)))
        .collect();
    // Read a piece at a time: the box index here, the samples on the decoder's thread.
    let mut reader = archives.entry_reader(name).map_err(|e| format!("{e:#}"))?;
    let index = oag_video::mp4::index(reader.as_mut()).map_err(|e| format!("{name}: {e}"))?;
    let header = index.header.clone();
    let (width, height) = (header.width, header.height);
    if !width.is_multiple_of(atlas.columns * 2) || !height.is_multiple_of(atlas.rows * 2) {
        return Err(format!(
            "{name} is {width}x{height}, which does not cut into {}x{} cells",
            atlas.columns, atlas.rows
        ));
    }
    let size = quality.target((width, height));
    let pace = if quality == AdvertCards::Off {
        Pace::Exact
    } else {
        Pace::Live
    };
    let picture = Picture { size, levels };
    let mut video = opener.open(name, index, reader, picture, pace)?;
    let source = if quality == AdvertCards::Off {
        let held = position_at(HELD_SECONDS, header.frame_rate) % header.frame_count.max(1) as u64;
        Source::Still(video.frame(held).ok_or_else(|| {
            video
                .take_error()
                .unwrap_or_else(|| format!("{name} gave no picture"))
        })?)
    } else {
        Source::Live(video)
    };
    let (num, den) = header.frame_rate;
    let line = format!(
        "cell 1-{} of {name} ({width}x{height} as {}x{}, {}x{}, {:.2} fps, {:.0} s), \
         graphics.advert_cards={}",
        atlas.columns * atlas.rows,
        atlas.columns,
        atlas.rows,
        size.0,
        size.1,
        f64::from(num) / f64::from(den),
        header.seconds(),
        quality.name(),
    );
    Ok((
        Screens {
            atlas,
            slots,
            billboards: Vec::new(),
            size,
            rate: header.frame_rate,
            quality,
            source,
        },
        line,
    ))
}

/// The screens' textures, and what fills them.
pub(super) struct Bound {
    /// One per atlas cell a screen shows.
    cells: Vec<((u32, u32), wgpu::Texture)>,
    /// Each cell's draws in the track, for [`Self::upload`] to leave out a cell no view shows.
    draws: Vec<Vec<ListDraw>>,
    cell: (u32, u32),
    rate: (u32, u32),
    quality: AdvertCards,
    video: Option<RefCell<Box<dyn ScreenVideo>>>,
    last: Cell<Option<u64>>,
    /// Pictures uploaded, for the tests.
    uploads: Cell<usize>,
    /// Cells written, all pictures together.
    #[cfg(test)]
    cells_written: Cell<usize>,
}

impl std::fmt::Debug for Bound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bound")
            .field("cells", &self.cells.len())
            .finish_non_exhaustive()
    }
}

impl Screens {
    /// Screens playing `video`, one cell of a 3 by 4 atlas for each of the track's `slots`.
    #[cfg(test)]
    pub(super) fn playing(video: Box<dyn ScreenVideo>, slots: std::ops::Range<usize>) -> Self {
        let atlas = VideoScreens {
            movie: "movie",
            zone_movie: "movie",
            columns: 3,
            rows: 4,
            zone_circuit_dirs: &[],
        };
        Self {
            atlas,
            slots: slots.map(|slot| (slot, (0, slot as u32))).collect(),
            billboards: Vec::new(),
            size: (atlas.columns * 4, atlas.rows * 4),
            rate: (30, 1),
            quality: AdvertCards::On,
            source: Source::Live(video),
        }
    }

    /// Whether no stub is left to show the movie on.
    pub(super) fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Gives up the `billboardN` stubs of `taken` numbers, which an advert card or the Zone
    /// equaliser draws into, and says which numbers the screens keep.
    pub(super) fn release(&mut self, taken: &[u32]) -> Vec<u32> {
        let released: Vec<usize> = self
            .billboards
            .iter()
            .filter(|(_, number)| taken.contains(number))
            .map(|&(slot, _)| slot)
            .collect();
        self.slots.retain(|(slot, _)| !released.contains(slot));
        self.billboards
            .retain(|(_, number)| !taken.contains(number));
        self.billboards.iter().map(|&(_, number)| number).collect()
    }

    /// Creates the cell textures and points `track`'s stub materials at them.
    pub(super) fn bind_into(
        self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut track: Option<&mut crate::drawable::Drawable>,
    ) -> Bound {
        let cell = (
            self.size.0 / self.atlas.columns,
            self.size.1 / self.atlas.rows,
        );
        let mut cells: Vec<((u32, u32), wgpu::Texture)> = Vec::new();
        let mut draws: Vec<Vec<ListDraw>> = Vec::new();
        for &(slot, at) in &self.slots {
            let index = cells.iter().position(|(c, _)| *c == at).unwrap_or_else(|| {
                let texture = texture_2d(
                    device,
                    "video screen",
                    cell,
                    1,
                    crate::adverts::FORMAT,
                    wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_DST
                        | wgpu::TextureUsages::COPY_SRC,
                );
                cells.push((at, texture));
                draws.push(Vec::new());
                cells.len() - 1
            });
            if let Some(track) = track.as_deref_mut() {
                let view = cells[index].1.create_view(&Default::default());
                track.set_albedo(device, queue, slot, &view, crate::drawable::Rest::Kept);
                draws[index].extend(track.draws_of_texture(slot));
            }
        }
        let (video, still) = match self.source {
            Source::Live(video) => (Some(RefCell::new(video)), None),
            Source::Still(frame) => (None, Some(frame)),
        };
        let bound = Bound {
            cells,
            draws,
            cell,
            rate: self.rate,
            quality: self.quality,
            video,
            last: Cell::new(None),
            uploads: Cell::new(0),
            #[cfg(test)]
            cells_written: Cell::new(0),
        };
        if let Some(frame) = still {
            bound.write(queue, &frame, None, None);
        }
        bound
    }
}

impl Bound {
    /// Uploads the picture the movie has reached at `seconds` on the scenery clock: every
    /// cell, or with `seen` only those a track draw surviving the view's culling shows (the
    /// cards' own gate, [`crate::adverts::render`]) or `second`, a 3D frame's other eye, may:
    /// a movie frame is handed out once, so the first eye uploads it for both. A cell left out keeps its last picture
    /// until the next movie frame after it is shown again.
    pub(super) fn upload(
        &self,
        queue: &wgpu::Queue,
        seconds: f32,
        seen: Option<Seen<'_>>,
        second: Option<Seen<'_>>,
    ) {
        let Some(video) = &self.video else {
            return;
        };
        let position = position_at(seconds, self.rate);
        let mut video = video.borrow_mut();
        if self.last.replace(Some(position)) > Some(position) {
            video.restart();
        }
        // A skipped position is never asked for, so the next one drops it.
        if !self.quality.redraws(position as u32, 0) {
            return;
        }
        if let Some(frame) = video.frame(position) {
            self.write(queue, &frame, seen, second);
        }
        if let Some(why) = video.take_error() {
            log::warn!("the track screens stop on their last picture: {why}");
        }
    }

    fn write(
        &self,
        queue: &wgpu::Queue,
        frame: &ScreenFrame,
        seen: Option<Seen<'_>>,
        second: Option<Seen<'_>>,
    ) {
        let stride = frame.width * 4;
        for (((column, row), texture), draws) in self.cells.iter().zip(&self.draws) {
            let shown = |seen: Seen<'_>| seen.shows(draws);
            if !seen.is_none_or(shown) && !second.is_some_and(shown) {
                continue;
            }
            #[cfg(test)]
            self.cells_written.set(self.cells_written.get() + 1);
            let offset = cell_offset((*column, *row), self.cell, stride);
            queue.write_texture(
                texture.as_image_copy(),
                &frame.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
                texture.size(),
            );
        }
        self.uploads.set(self.uploads.get() + 1);
    }

    #[cfg(test)]
    pub(super) fn cells_written(&self) -> usize {
        self.cells_written.get()
    }

    /// How many pictures have been uploaded.
    #[cfg(test)]
    pub(super) fn uploads(&self) -> usize {
        self.uploads.get()
    }
}

#[cfg(test)]
mod tests;
