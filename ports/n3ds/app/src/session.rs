//! A race as the simulation holds it: the field, the pad's state and the speed plans still to
//! be learned. The pictures drawn of it are [`crate::world`]'s.

use std::path::{Path, PathBuf};

use n3ds_drive::Input;
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::menu::{choice, flown, plans_file, plans_parts};
use n3ds_drive::plans;
use n3ds_drive::replay::Pad;
use oag_display::display::CameraView;
use oag_gameplay::MAX_SHIPS;
use oag_raceplay::craft_light;
use oag_raceplay::front::{Offer, Pick};
use oag_raceplay::race_camera::Picture;
use oag_raceplay::weapon_fx::placed::Camera;

use crate::{LEARNED, ms, now};

/// The top screen's shape.
const TOP_HEIGHT: f32 = 240.0;
const TOP_ASPECT: f32 = 400.0 / TOP_HEIGHT;

/// Takes the race's plans from the converter's file or from the one saved earlier. Where there
/// is neither, gives where to save what is learned.
pub(crate) fn saved_plans(
    field: &mut Field,
    pick: &Pick,
    choice: &Choice,
) -> Option<(PathBuf, u64)> {
    if field.race.core.speed_plans_built() {
        return None;
    }
    // The converter's: missing or stale ones are learned.
    if let Some(baked) = plans::read_capped(Path::new(&plans_file(pick, choice.mode)))
        && field.take_plans(&baked).is_ok()
    {
        return None;
    }
    let path = plans::path(Path::new(LEARNED), plans_parts(pick, choice.mode));
    // Without a key nothing is saved, and the race goes on.
    let key = field.plans_key("disc", choice).ok()?;
    (!field.take_saved(&path, key)).then_some((path, key))
}

pub(crate) struct Session {
    /// What the race was loaded with; a campaign cell's differs from the RACE page's picks.
    pub(crate) choice: Choice,
    /// Whose disc the data folder was made from.
    pub(crate) title: &'static oag_title::Title,
    pub(crate) pick: Pick,
    /// The picks as the race flies them: what its pictures are read by, with [`Self::choice`]'s
    /// mode.
    pub(crate) flown: Pick,
    pub(crate) field: Field,
    pub(crate) buttons: Input,
    /// Where each craft stood before the first tick (`craft_light::located`).
    pub(crate) before: [Option<usize>; MAX_SHIPS],
    pub(crate) effects: n3ds_drive::fx::Effects,
    /// What the effects' loader said.
    pub(crate) notes: Vec<String>,
    /// Whether the race hands weapons out, which is when its pads are drawn.
    pub(crate) weapons: bool,
    /// Milliseconds the load and the speed plans took.
    pub(crate) took: (f64, f64),
    /// Where the plans still to be learned are saved, and under which key.
    pub(crate) unsaved: Option<(std::path::PathBuf, u64)>,
    /// The LANGUAGE the race's strings were read in.
    pub(crate) language: Option<String>,
}

impl Session {
    pub(crate) fn new(offer: &Offer, pick: &Pick) -> Result<Self, String> {
        Self::of(offer, pick, choice(pick, offer))
    }

    /// The race `choice` asks for, the RACE page left on `pick`.
    pub(crate) fn of(offer: &Offer, pick: &Pick, choice: Choice) -> Result<Self, String> {
        let title = offer.title();
        // Relative (`main` stands in the data folder): a colon reads as `image:entry` to the
        // loader.
        let loading = now();
        let mut field = Field::load("disc", &choice)?;
        field.set_window([400.0, TOP_HEIGHT]);
        let said = field.report.len();
        let effects = field.load_effects("disc", &choice)?;
        // What did not load; the loader's counts of what did stay out of the report.
        let notes = field.report[said..]
            .iter()
            .filter(|line| !line.contains(" emitter(s)") && !line.ends_with(" bpp"))
            .cloned()
            .collect();
        let loaded = ms((now() - loading) as f64);
        println!("loaded in {loaded:.0} ms");
        let learning = now();
        let flown = flown(pick, offer, &choice);
        let unsaved = saved_plans(&mut field, &flown, &choice);
        let learned = ms((now() - learning) as f64);
        Ok(Self {
            title,
            before: craft_light::located(&field.race.core),
            effects,
            notes,
            weapons: choice.weapons,
            pick: pick.clone(),
            flown,
            language: choice.language.clone(),
            choice,
            took: (loaded, learned),
            unsaved,
            field,
            buttons: Input::default(),
        })
    }

    /// Whether the race can start: its plans are learned, or it reads none.
    pub(crate) fn ready(&self) -> bool {
        self.field.race.core.speed_plans_built()
    }

    /// Learns the plans and saves them; says why where they were not saved.
    pub(crate) fn learn(&mut self) -> Option<String> {
        let began = now();
        let unsaved = match self.unsaved.take() {
            Some((path, key)) => self.field.learn_and_save(&path, key).err(),
            None => {
                self.field.learn();
                None
            }
        };
        self.took.1 += ms((now() - began) as f64);
        unsaved
    }

    pub(crate) fn tick(&mut self, pad: Pad) {
        let snapshot = pad.snapshot(&mut self.buttons);
        self.field.tick(snapshot);
        let picture = self.picture();
        self.field.tell_effects(&picture);
    }

    /// The camera this tick leaves on the top screen.
    pub(crate) fn picture(&self) -> Picture {
        self.field.race.camera_picture(self.field.fov, TOP_ASPECT)
    }

    /// The camera the effects' quads are built for.
    pub(crate) fn camera(&self) -> Camera {
        let picture = self.picture();
        let tan = (picture.fov * 0.5).tan();
        Camera {
            view: picture.view,
            eye: picture.eye,
            tan: [tan * TOP_ASPECT, tan],
        }
    }

    /// Takes a view, as the desktop's `set_camera_view`.
    pub(crate) fn look_from(&mut self, view: CameraView) {
        self.field.race.set_camera_view(view);
    }
}
