//! The start countdown of a race with no gantry: the layout's `Cockpit321Go` digits over the
//! `ReadyGo` ring, each model in a perspective pass of its own, as the desktop draws them
//! (`docs/rendering/start-gantry.md`, "The start countdown on the original").

use alloc::string::String;

use glam::{Mat4, Vec3};
use oag_assets::Archives;
use oag_hud::start_countdown::{self, place};
use oag_raceplay::Race;
use oag_title::hud::{CountdownPass, StartCountdown};

use crate::scene::Weight;
use crate::{disc, gantry, gu};

struct Stood {
    model: disc::Circuit,
    /// The widget's place, as fractions of the screen.
    centre: [f32; 2],
    /// The widget's authored depth.
    depth: f32,
}

pub struct Countdown {
    art: StartCountdown,
    pass: CountdownPass,
    digits: Option<Stood>,
    ring: Option<Stood>,
}

/// The title's countdown out of the ISO at `source` and the layout `hud` composed. A model that
/// does not read is left out and said.
pub fn load(source: &str, hud: &oag_hud::Assets, mut say: impl FnMut(String)) -> Option<Countdown> {
    let mut disc_source = match oag_source::title::open_source(source, alloc::vec![], alloc::vec![])
    {
        Ok(source) => source,
        Err(error) => {
            say(alloc::format!("start countdown not drawn: {error:#}"));
            return None;
        }
    };
    let art = disc_source.title.hud_art.start_countdown?;
    if matches!(art, StartCountdown::Rings(_)) {
        say("start countdown: its words are not drawn".into());
    }
    let mut stood = |name: &str| match stand(&mut disc_source.archives, hud, name) {
        Ok(stood) => Some(stood),
        Err(error) => {
            say(alloc::format!("start countdown without {name}: {error}"));
            None
        }
    };
    Some(Countdown {
        art,
        pass: art.pass(),
        digits: stood("Cockpit321Go"),
        ring: stood("ReadyGo"),
    })
}

fn stand(archives: &mut Archives, hud: &oag_hud::Assets, name: &str) -> Result<Stood, String> {
    let widget = hud
        .layout
        .as_ref()
        .and_then(|layout| layout.models.iter().find(|model| model.name == name))
        .ok_or("the layout names no such model")?;
    let blob = archives
        .read_name(&widget.src)
        .map_err(|e| alloc::format!("{}: {e}", widget.src))?;
    Ok(Stood {
        model: disc::Circuit::from_vex(&blob, false)?,
        centre: place::screen_centre(widget)?,
        depth: widget.position[2],
    })
}

impl Countdown {
    /// Draws what this tick shows, the ring first. Call inside a frame, after the race display;
    /// the camera is not restored.
    pub fn draw(&mut self, screen: &mut gu::Gpu, race: &Race) {
        let tick = race.core.sim.world.tick;
        let seconds = tick as f32 * n3ds_drive::TICK_SECONDS as f32;
        let Some(shown) = start_countdown::shown(Some(self.art), tick, seconds, false) else {
            return;
        };
        let pass = self.pass;
        if let (Some(stood), Some(ring)) = (&mut self.ring, shown.ring) {
            let [r, g, b] = ring.rgb;
            stood.model.tint([r, g, b, (ring.alpha * 255.0) as u8]);
            stood.draw(screen, pass, ring.seconds, ring.advance);
        }
        if let (Some(stood), Some(seconds)) = (&mut self.digits, shown.digits) {
            stood.draw(screen, pass, seconds, 0.0);
        }
    }
}

impl Stood {
    fn draw(&mut self, screen: &mut gu::Gpu, pass: CountdownPass, seconds: f32, advance: f32) {
        self.model.animate(seconds, disc::EVERYWHERE);
        let projection = gantry::ge_depth(place::view_projection(
            self.centre,
            pass,
            None,
            (0.0, 0.0, gu::WIDTH as f32, gu::HEIGHT as f32),
        ));
        let view = Mat4::from_translation(Vec3::new(0.0, 0.0, self.depth + advance));
        let model = &self.model;
        screen.overlay_model(projection, view, |screen| {
            model.draw_pieces(screen, &[], &mut Weight::default());
        });
    }
}
