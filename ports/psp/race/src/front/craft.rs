//! The model a selection page turns or poses, the team's ship or the circuit's outline, drawn
//! over the page in the frame `play::present` builds. One is held, read when the selection
//! changes.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;

use glam::Mat4;

use super::Front;
use super::racebox::RaceBox;
use super::team::TeamPages;
use crate::{disc, gu, scene};

pub(super) struct CraftPages {
    archives: oag_assets::Archives,
    /// What the model below was read for, whether or not it read.
    shown: String,
    ship: Option<Ship>,
    read_at: u32,
}

struct Ship {
    model: disc::Circuit,
    view_projection: Mat4,
    place: Mat4,
}

impl Front {
    /// The model the page up shows: its key, a team or a circuit's outline.
    fn shown_model(&self) -> Option<String> {
        if let Some(RaceBox::Track(track)) = &self.racebox {
            if track.page.outdated() {
                return None;
            }
            return track.page.cards().outline.as_ref().map(|o| o.pack.clone());
        }
        self.team_page()
            .and_then(|team| team.chooser.page().selected())
            .map(String::from)
    }

    fn team_page(&self) -> Option<&TeamPages> {
        match &self.racebox {
            Some(RaceBox::Team(team)) => Some(team),
            _ => self
                .campaign
                .as_ref()
                .and_then(|pages| pages.team.as_deref()),
        }
    }

    /// Reads the model shown when it changed, and lets go of it when the page is gone.
    /// Between frames: the GE is drained before anything it draws is freed.
    #[inline(never)]
    pub fn load_craft(&mut self, gpu: &mut gu::Gpu) {
        let Some(shown) = self.shown_model() else {
            self.drop_craft(gpu);
            return;
        };
        if self
            .craft
            .as_ref()
            .is_some_and(|craft| craft.shown == shown)
        {
            return;
        }
        gpu.drain();
        let archives = match self.craft.take() {
            Some(craft) => Ok(craft.archives),
            None => oag_assets::Archives::open(&self.source, self.offer.title())
                .map_err(|e| format!("the disc: {e}")),
        };
        let started = crate::now();
        let free = crate::free().1;
        let mut archives = match archives {
            Ok(archives) => archives,
            Err(error) => {
                self.lines.push(error);
                return;
            }
        };
        let ship = match self.read_model(&mut archives) {
            Ok(ship) => ship,
            Err(error) => {
                self.lines.push(error);
                None
            }
        };
        gpu.flush();
        self.lines.push(format!(
            "{shown}'s model read in {} ms; heap grew by {} B",
            crate::now().wrapping_sub(started) / 1000,
            free.saturating_sub(crate::free().1)
        ));
        self.craft = Some(Box::new(CraftPages {
            archives,
            shown,
            ship,
            read_at: crate::now(),
        }));
    }

    /// Frees the model. The page's memory has to be back before a race loads.
    pub fn drop_craft(&mut self, gpu: &mut gu::Gpu) {
        if self.craft.is_some() {
            gpu.drain();
            self.craft = None;
        }
    }

    #[inline(never)]
    fn read_model(&mut self, archives: &mut oag_assets::Archives) -> Result<Option<Ship>, String> {
        if let Some(RaceBox::Track(track)) = &self.racebox {
            let Some(outline) = &track.page.cards().outline else {
                return Ok(None);
            };
            let data = archives
                .read_name(&outline.entry)
                .map_err(|e| e.to_string())?;
            return Ok(Some(Ship {
                model: disc::Circuit::from_vex_seated(&data, false, &[None, None])?,
                view_projection: outline.view_projection,
                place: outline.place,
            }));
        }
        let Some(page) = self.team_page().map(|team| team.chooser.page()) else {
            return Ok(None);
        };
        let Some(craft) = page.craft(archives, &self.strings, self.skin.space())? else {
            return Ok(None);
        };
        let flaps = match &craft.race_entry {
            Some(entry) => {
                let data = archives.read_name(entry).map_err(|e| e.to_string())?;
                oag_mesh::mesh::Flap::sites(&data)
            }
            None => [None, None],
        };
        let data = archives
            .read_name(&craft.entry)
            .map_err(|e| e.to_string())?;
        Ok(Some(Ship {
            model: disc::Circuit::from_vex_seated(&data, false, &flaps)?,
            view_projection: craft.view_projection,
            place: craft.place,
        }))
    }

    /// The model over the page just drawn, by the screen's own camera.
    #[inline(never)]
    pub fn draw_craft(&mut self, gpu: &mut gu::Gpu) {
        let covered = match &self.racebox {
            Some(RaceBox::Track(track)) => track.page.help_open(),
            _ => self
                .team_page()
                .is_some_and(|team| team.chooser.page().help_open()),
        };
        if self.shown_model().is_none() {
            return;
        }
        let Some(craft) = self.craft.as_mut() else {
            return;
        };
        let Some(ship) = craft.ship.as_mut().filter(|_| !covered) else {
            return;
        };
        let seconds = crate::now().wrapping_sub(craft.read_at) as f32 / 1.0e6;
        gpu.camera(ship.view_projection.y_axis.y);
        gpu.matrices(ship.view_projection, Mat4::IDENTITY);
        ship.model.animate(seconds, disc::EVERYWHERE);
        ship.model
            .draw_moving_at(gpu, ship.place, &mut scene::Weight::default());
    }
}
