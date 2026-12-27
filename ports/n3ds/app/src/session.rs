//! A race as the simulation holds it: the field, the chase eye, the pad's state and the
//! speed plans still to be learned. The pictures drawn of it are [`crate::world`]'s.

use std::path::{Path, PathBuf};

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::menu::{choice, flown, plans_file, plans_parts};
use n3ds_drive::plans;
use n3ds_drive::replay::Pad;
use n3ds_drive::{Button, Input, TICK_SECONDS};
use oag_core::math::{Mat4, Vec3};
use oag_display::display::CameraView;
use oag_gameplay::MAX_SHIPS;
use oag_raceplay::airbrake_flaps;
use oag_raceplay::front::{Offer, Pick};
use oag_tables::handling;

use crate::{LEARNED, chase, light, ms, now, view};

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
    pub(crate) views: view::Views,
    pub(crate) camera: chase::Chase,
    pub(crate) buttons: Input,
    pub(crate) look_back: bool,
    /// Each craft's airbrake flaps, `0..=100`, and the player's team's authored angle and
    /// rates, which the desktop gives the whole field.
    pub(crate) flaps: [[f32; 2]; MAX_SHIPS],
    pub(crate) airbrakes: oag_gameplay::AirbrakeGraphics,
    /// Where each craft stood before the first tick (`light::located`).
    pub(crate) before: [Option<usize>; MAX_SHIPS],
    pub(crate) effects: n3ds_drive::fx::Effects,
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
        let file = format!("handling/{}.xml", pick.team);
        let camera = std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?;
        let stats = handling::from_blob(&camera).map_err(|e| format!("{file}: {e}"))?;
        let title = offer.title();
        // Relative (`main` stands in the data folder): a colon reads as `image:entry` to the
        // loader.
        let loading = now();
        let mut field = Field::load("disc", &choice)?;
        let (effects, points) = field.load_effects("disc", &choice)?;
        for (slot, nozzle) in points.nozzles.into_iter().enumerate() {
            field.race.set_nozzle(slot, nozzle);
        }
        if let Some(spark) = &effects.spark {
            field
                .race
                .set_collision_sparks(Some(spark.effect.clone()), points.spark);
        }
        let loaded = ms((now() - loading) as f64);
        println!("loaded in {loaded:.0} ms");
        let learning = now();
        let flown = flown(pick, offer, &choice);
        let unsaved = saved_plans(&mut field, &flown, &choice);
        let learned = ms((now() - learning) as f64);
        let views = view::Views::new(&stats, title.race.look_back_rig);
        let slot = field.race.core.player_slot();
        let ship = &field.race.core.sim.world.ships[slot].physics;
        let camera = chase::Chase::snapped(view::target_of(ship), views.chase());
        Ok(Self {
            title,
            before: light::located(&field.race),
            effects,
            weapons: choice.weapons,
            pick: pick.clone(),
            flown,
            language: choice.language.clone(),
            choice,
            flaps: [[oag_raceplay::GRID_FLAP_LEVEL; 2]; MAX_SHIPS],
            airbrakes: oag_gameplay::airbrake_graphics_for(&stats),
            took: (loaded, learned),
            unsaved,
            field,
            views,
            camera,
            buttons: Input::default(),
            look_back: false,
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
        let slot = self.field.race.core.player_slot();
        self.look_back = snapshot.buttons.is_held(Button::Triangle)
            && !self.field.race.core.sim.world.race[slot].finished;
        let before = self.field.race.core.sim.world.ships[slot]
            .physics
            .body
            .position;
        self.field.tick(snapshot);
        let core = &self.field.race.core;
        let phase = airbrake_flaps::phase(core, &self.airbrakes, core.sim.world.tick);
        airbrake_flaps::advance(core, &self.airbrakes, phase, &mut self.flaps);
        let ship = &self.field.race.core.sim.world.ships[slot].physics;
        let target = view::target_of(ship);
        // Farther than a craft flies in a tick: it was put back on the track.
        if ship.body.position.distance_squared(before) > 100.0 {
            self.camera = chase::Chase::snapped(target, self.views.chase());
        } else {
            self.camera
                .advance(target, self.views.chase(), TICK_SECONDS);
        }
    }

    pub(crate) fn view(&self) -> (Mat4, f32, Vec3) {
        let slot = self.field.race.core.player_slot();
        self.views.of(
            &self.field.race.core.sim.world.ships[slot].physics,
            &self.camera,
            self.look_back,
            &self.field.lens,
        )
    }

    /// Takes a view and snaps the chase eye to it, as the desktop's `set_camera_view`.
    pub(crate) fn look_from(&mut self, view: CameraView) {
        if view == self.views.picked() {
            return;
        }
        self.views.pick(view);
        let slot = self.field.race.core.player_slot();
        let ship = &self.field.race.core.sim.world.ships[slot].physics;
        self.camera = chase::Chase::snapped(view::target_of(ship), self.views.chase());
    }
}
