//! The front end's craft hull: `Team_Definition.xml`'s `<Model name="ShipModel">` on Select
//! Team, and `Profile_Definition.xml`'s on `Profile`, which settles on the same pose
//! (`docs/ghidra/functions/vita-2048-eu-v104/profile-panel.md`).
//!
//! A 3-D craft drawn over a 2-D front-end screen, the same pass
//! ([`crate::preview::Preview`]) every other menu mesh draws through. Evidence page:
//! `docs/ghidra/functions/vita-2048-eu-v104/team-grid.md` ("The hull preview").
//!
//! **Authored** (`Team_Definition.xml`): `OriginX=1400 OriginY=264` (a point in a
//! grid twice the screen's, so (700, 132) of 960 x 544), `x=0 y=0 z=-25`, `nearZ=1`.
//! **Read off the executable** (the screen's update, `0x8113a3b0`): the hull is
//! `<ship dir>/ship_lod.vex` (`"%s/ship_lod.vex"`), and its rotation settles at
//! (`0.546`, `-0.932`) radians (`0x3f0bc01a`-ish literals eased at 1/6 per tick
//! from 1.57 and -1.57); the field at `+0xd8` is set to `40.0`, read here as the
//! vertical field of view in degrees (confidence about 50, fitted by eye against
//! the frame). **Chosen, not measured**: the far plane, and drawing the hull over
//! the 2-D list rather than between its widgets (nothing the hull covers is
//! drawn over it on the frame).
//!
//! **Nothing here reads the disc, parses or compiles on the frame thread.** The read, the
//! mesh decode, the upload and the pipelines are one worker job; the front end asks for the
//! craft the screen will open on while the menus that lead to it are still up
//! ([`TeamHull::warm`]), and the hull of a craft still loading is the one last shown
//! (`docs/rendering/frame-thread-cpu.md`, "2048's Select Team hull"). The web build loads in
//! place: wgpu's types are not `Send` there.
//!
//! Not drawn: the touch turntable (`+0xa8..+0xb0` follow a drag), the livery
//! skin the player picked (`livery1` is the model's own default), and the
//! screen's slide-in.

use std::path::PathBuf;

use anyhow::{Context, Result};
use oag_core::math::{Mat4, Vec3, camera};
use oag_display::space::Space;
use oag_mesh_render::mesh_render::{Anisotropy, KeptBuildCache};
use oag_thread::prepared::Prepared;
use oag_title::ScreenModel;

use crate::preview::Preview;

/// The vertical field of view, radians: `40.0` at `+0xd8`, read as degrees.
pub const FOV_Y: f32 = 40.0 * std::f32::consts::PI / 180.0;
/// The settled pitch (`+0xb4`) and yaw (`+0xb8`), radians.
pub const ROT_X: f32 = 0.546;
pub const ROT_Y: f32 = -0.932;
/// The authored near plane.
pub const NEAR: f32 = 1.0;
/// The far plane: **chosen** (the widget authors none).
pub const FAR: f32 = 1000.0;

/// The model's entry for `team`'s craft numbered `suffix`: the screen's own
/// `<ship dir>/ship_lod.vex`.
#[must_use]
pub fn entry(race: &oag_title::RaceDefaults, team: &str, suffix: &str) -> String {
    // The guest roster keeps one directory per craft (`Feisar_c1`), the native one a numbered
    // subdirectory per team.
    match race
        .guest_roster
        .filter(|guest| guest.variants.teams.contains(&team))
    {
        Some(guest) => format!(r"{}\{team}{suffix}\Ship_LOD.vex", guest.dir),
        None => format!(r"{}\{team}\{suffix}\Ship_LOD.vex", race.ship_dir),
    }
}

/// The camera and model matrices for the widget `at`, whose origin is in a grid twice
/// `space`'s size.
#[must_use]
pub fn matrices(at: ScreenModel, space: Space) -> (Mat4, Mat4) {
    let origin = at.origin;
    let projection = camera::perspective(FOV_Y, space.display_aspect, NEAR, FAR);
    let shift = Vec3::new(
        origin.0 / space.size.0 - 1.0,
        1.0 - origin.1 / space.size.1,
        0.0,
    );
    let model = Mat4::from_translation(Vec3::new(0.0, 0.0, at.z))
        * Mat4::from_rotation_x(ROT_X)
        * Mat4::from_rotation_y(ROT_Y);
    (Mat4::from_translation(shift) * projection, model)
}

/// The screens' authored model widgets.
#[derive(Debug, Clone, Copy)]
pub struct Models {
    /// `Team_Definition.xml`'s.
    pub team: ScreenModel,
    /// `Profile_Definition.xml`'s, on a title that has one.
    pub profile: Option<ScreenModel>,
}

impl Models {
    /// The models of a touch front end that previews craft.
    #[must_use]
    pub fn of(touch: &oag_title::TouchFrontEnd) -> Option<Self> {
        touch.team_model.map(|team| Self {
            team,
            profile: touch.profile_model,
        })
    }
}

/// A craft as the front end names it, `(team, craft suffix)`.
pub type Craft = (&'static str, &'static str);

/// The GPU handles a hull is built on. They are clones, so a worker can hold them.
#[derive(Debug, Clone, Copy)]
pub struct Target<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub format: wgpu::TextureFormat,
}

/// What reads and builds a hull: owned by whichever side is loading.
struct Reader {
    source: String,
    dlc: Vec<PathBuf>,
    /// The title's race data: where its native and guest hulls sit.
    race: &'static oag_title::RaceDefaults,
    archives: Option<oag_assets::Archives>,
    /// Pipelines kept between craft, which share them.
    pipelines: KeptBuildCache,
    /// The source would not open: never asked again.
    gave_up: bool,
}

impl Reader {
    fn model(&mut self, craft: Craft) -> Result<oag_mesh::mesh::Model> {
        if self.archives.is_none() {
            match crate::preview::open_archives(&self.source, &self.dlc) {
                Ok(archives) => self.archives = Some(archives),
                Err(error) => {
                    self.gave_up = true;
                    return Err(error);
                }
            }
        }
        let archives = self.archives.as_mut().expect("opened above");
        let entry = entry(self.race, craft.0, craft.1);
        crate::preview::psp2_scene::model(archives, &entry)
            .with_context(|| format!("reading the Select Team hull {entry}"))
    }

    fn build(&mut self, target: Target<'_>, craft: Craft) -> Result<Preview> {
        let started = web_time::Instant::now();
        let model = self.model(craft)?;
        let read = started.elapsed();
        let built = self.pipelines.build(|| {
            Preview::new(
                target.device,
                target.queue,
                target.format,
                Anisotropy::default(),
                model,
            )
        });
        log::debug!(
            "Select Team hull {craft:?}: read in {:.0} ms, built in {:.0} ms",
            read.as_secs_f64() * 1e3,
            (started.elapsed() - read).as_secs_f64() * 1e3
        );
        built
    }
}

/// A finished load: the reader back, and what it built.
struct Loaded {
    reader: Box<Reader>,
    craft: Craft,
    built: Result<Preview>,
}

/// Who holds the reader.
enum Load {
    Idle(Box<Reader>),
    Busy(Prepared<Loaded>),
    /// The worker panicked and took the reader with it.
    Lost,
}

/// The hull on its way to the screen: one model, the craft the cursor was last on.
pub struct TeamHull {
    /// Craft that would not read or build: never asked for again.
    failed: Vec<Craft>,
    /// Where `Team` and `Profile` put their model widgets.
    models: Models,
    load: Load,
    shown: Option<(Craft, Preview)>,
    started: u32,
}

impl std::fmt::Debug for TeamHull {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TeamHull")
            .field("shown", &self.shown.as_ref().map(|(craft, _)| craft))
            .finish_non_exhaustive()
    }
}

impl TeamHull {
    #[must_use]
    pub fn new(
        source: String,
        dlc: Vec<PathBuf>,
        race: &'static oag_title::RaceDefaults,
        models: Models,
    ) -> Self {
        Self {
            failed: Vec::new(),
            models,
            load: Load::Idle(Box::new(Reader {
                source,
                dlc,
                race,
                archives: None,
                pipelines: KeptBuildCache::default(),
                gave_up: false,
            })),
            shown: None,
            started: 0,
        }
    }

    /// The craft whose hull is built, if any.
    #[must_use]
    pub fn shown(&self) -> Option<Craft> {
        self.shown.as_ref().map(|(craft, _)| *craft)
    }

    /// How many loads have been started.
    #[must_use]
    pub fn loads_started(&self) -> u32 {
        self.started
    }

    /// Takes in a finished load and, if `craft` is neither shown nor refused and no load is
    /// running, starts reading it. Never waits.
    pub fn warm(&mut self, target: Target<'_>, craft: Craft) {
        self.poll();
        if self.shown() == Some(craft) || self.failed.contains(&craft) {
            return;
        }
        match std::mem::replace(&mut self.load, Load::Lost) {
            Load::Idle(reader) if !reader.gave_up => self.start(reader, target, craft),
            other => self.load = other,
        }
    }

    fn start(&mut self, mut reader: Box<Reader>, target: Target<'_>, craft: Craft) {
        self.started += 1;
        #[cfg(not(target_arch = "wasm32"))]
        let load = {
            let (device, queue, format) =
                (target.device.clone(), target.queue.clone(), target.format);
            Prepared::spawn_gpu("team-hull", move || {
                let target = Target {
                    device: &device,
                    queue: &queue,
                    format,
                };
                let built = reader.build(target, craft);
                Loaded {
                    reader,
                    craft,
                    built,
                }
            })
        };
        #[cfg(target_arch = "wasm32")]
        let load = {
            let built = reader.build(target, craft);
            Prepared::ready(
                "team-hull",
                Loaded {
                    reader,
                    craft,
                    built,
                },
            )
        };
        self.load = Load::Busy(load);
        // A hull built in place is taken in now; a worker's is still running.
        #[cfg(target_arch = "wasm32")]
        self.poll();
    }

    fn land(&mut self, loaded: Loaded) {
        let Loaded {
            reader,
            craft,
            built,
        } = loaded;
        self.load = Load::Idle(reader);
        match built {
            Ok(preview) => self.shown = Some((craft, preview)),
            Err(error) => {
                log::warn!("{error:#} - the Select Team screen draws no hull for it");
                self.failed.push(craft);
            }
        }
    }

    fn poll(&mut self) {
        if matches!(&self.load, Load::Busy(load) if load.is_ready()) {
            self.wait();
        }
    }

    /// Waits for the load in progress, for a headless still that has one frame to be right in.
    /// The window never calls this.
    pub fn wait(&mut self) {
        match std::mem::replace(&mut self.load, Load::Lost) {
            Load::Busy(mut load) => match load.take() {
                Some(loaded) => self.land(loaded),
                None => log::warn!("the Select Team hull worker failed: no more hulls are drawn"),
            },
            other => self.load = other,
        }
    }

    /// Draws `craft` over `view`, loading it on a worker first when the cursor has moved to
    /// another craft; until it lands the hull last shown stays up. A hull that will not read is
    /// logged once and nothing is drawn in its place.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        target: Target<'_>,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        space: Space,
        craft: Craft,
        on_profile: bool,
    ) {
        self.warm(target, craft);
        if self.failed.contains(&craft) {
            return;
        }
        let at = if on_profile {
            self.models.profile
        } else {
            Some(self.models.team)
        };
        let Some(at) = at else {
            return;
        };
        let (view_projection, model) = matrices(at, space);
        if let Some((_, preview)) = &mut self.shown {
            preview.draw_matrices(
                target.device,
                target.queue,
                encoder,
                view,
                viewport,
                target_size,
                space,
                view_projection,
                model,
                0.0,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_authored_origin_lands_the_hull_at_the_frames_centre() {
        let space = Space {
            size: (960.0, 544.0),
            display_aspect: 960.0 / 544.0,
        };
        let (view_projection, model) = matrices(
            ScreenModel {
                origin: (1400.0, 264.0),
                z: -25.0,
            },
            space,
        );
        let clip = view_projection * model * oag_core::math::Vec4::new(0.0, 0.0, 0.0, 1.0);
        let at = (
            (clip.x / clip.w * 0.5 + 0.5) * space.size.0,
            (0.5 - clip.y / clip.w * 0.5) * space.size.1,
        );
        assert!(
            (at.0 - 700.0).abs() < 1.0 && (at.1 - 132.0).abs() < 1.0,
            "{at:?}"
        );
    }

    #[test]
    fn profiles_model_widget_lands_the_hull_right_of_its_panel() {
        let space = Space {
            size: (960.0, 544.0),
            display_aspect: 960.0 / 544.0,
        };
        let models = oag_2048::TITLE
            .front_end
            .and_then(|front_end| front_end.touch)
            .and_then(Models::of)
            .expect("2048 previews craft");
        let at = models
            .profile
            .expect("Profile_Definition.xml's model widget");
        let (view_projection, model) = matrices(at, space);
        let clip = view_projection * model * oag_core::math::Vec4::new(0.0, 0.0, 0.0, 1.0);
        let at = (
            (clip.x / clip.w * 0.5 + 0.5) * space.size.0,
            (0.5 - clip.y / clip.w * 0.5) * space.size.1,
        );
        assert!(
            (at.0 - 692.5).abs() < 1.0 && (at.1 - 270.0).abs() < 1.0,
            "{at:?}"
        );
    }

    #[test]
    fn the_entry_is_the_lod_hull_of_the_craft() {
        assert_eq!(
            entry(oag_2048::race::DEFAULTS, "Feisar2048", "3"),
            r"Data\art\published\Ships\Feisar2048\3\Ship_LOD.vex"
        );
        assert_eq!(
            entry(oag_2048::race::DEFAULTS, "Feisar", "_c1"),
            r"Data\art\published\hdships\Feisar_c1\Ship_LOD.vex"
        );
    }
}
