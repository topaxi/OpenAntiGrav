//! The selected team's ship turning on `Team Selection`, drawn over the page in the frame
//! `play::present` builds. One hull is held, read when the selection changes.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;

use glam::Mat4;

use super::Front;
use crate::{disc, gu, scene};

pub(super) struct CraftPages {
    archives: oag_assets::Archives,
    /// The team the hull below was read for, whether or not it read.
    team: String,
    ship: Option<Ship>,
    read_at: u32,
}

struct Ship {
    model: disc::Circuit,
    view_projection: Mat4,
    place: Mat4,
}

impl Front {
    /// Reads the selected team's hull when it changed, and lets go of it when the page is
    /// gone. Between frames: the GE is drained before anything it draws is freed.
    #[inline(never)]
    pub fn load_craft(&mut self, gpu: &mut gu::Gpu) {
        let team = self
            .campaign
            .as_ref()
            .and_then(|pages| pages.team.as_ref())
            .and_then(|team| team.for_cell.page().selected())
            .map(String::from);
        let Some(team) = team else {
            self.drop_craft(gpu);
            return;
        };
        if self.craft.as_ref().is_some_and(|craft| craft.team == team) {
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
        let ship = match self.read_ship(&mut archives) {
            Ok(ship) => ship,
            Err(error) => {
                self.lines.push(error);
                None
            }
        };
        gpu.flush();
        self.lines.push(format!(
            "Team Selection's {team} ship read in {} ms; heap grew by {} B",
            crate::now().wrapping_sub(started) / 1000,
            free.saturating_sub(crate::free().1)
        ));
        self.craft = Some(Box::new(CraftPages {
            archives,
            team,
            ship,
            read_at: crate::now(),
        }));
    }

    /// Frees the hull. The page's memory has to be back before a race loads.
    pub fn drop_craft(&mut self, gpu: &mut gu::Gpu) {
        if self.craft.is_some() {
            gpu.drain();
            self.craft = None;
        }
    }

    #[inline(never)]
    fn read_ship(&mut self, archives: &mut oag_assets::Archives) -> Result<Option<Ship>, String> {
        let Some(page) = self
            .campaign
            .as_ref()
            .and_then(|pages| pages.team.as_ref())
            .map(|team| team.for_cell.page())
        else {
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

    /// The ship over the page just drawn, by the screen's own camera.
    #[inline(never)]
    pub fn draw_craft(&mut self, gpu: &mut gu::Gpu) {
        let covered = self
            .campaign
            .as_ref()
            .and_then(|pages| pages.team.as_ref())
            .is_none_or(|team| team.for_cell.page().help_open());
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
