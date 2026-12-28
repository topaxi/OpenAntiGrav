//! The start gantry, drawn as the original does it: the disc's own model through its own
//! camera into a 128 x 128 target that the circuit's slot 8 quad shows
//! (`docs/rendering/start-gantry.md`). The engine's own code says what stands on the panel
//! and on which frame of its timeline.

use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

use glam::{Mat4, Vec4};
use n3ds_drive::gantry::card_model;
use oag_assets::Archives;
use oag_mesh::gantry;
use oag_raceplay::Race;
use oag_raceplay::craft_light::HullRig;
use oag_raceplay::gantry::{
    BoardTracker, Clock, PULSE_LAP_WINDOWS, PanelCull, panel_cull, race_clock,
};
use oag_vex::vex;

use crate::scene::Weight;
use crate::{disc, gu};

pub struct Gantry {
    art: disc::Circuit,
    cull: PanelCull,
    view_projection: Mat4,
    tracker: Cell<BoardTracker>,
    tick: u64,
    /// Where in video memory the target lies.
    target: usize,
    /// The hidden set and the placing of everything that moves, as last painted.
    painted: Vec<u32>,
    /// Pictures of the target painted so far.
    pub paints: u32,
}

/// The circuit of `track` with its gantry, both out of the ISO at `source`. A circuit with
/// no gantry, or one whose piece does not read, has none and says why.
pub fn circuit(
    source: &str,
    track: &str,
    mut say: impl FnMut(String),
) -> Result<(disc::Circuit, Option<Gantry>), String> {
    let mut disc_source = oag_source::title::open_source(source, Vec::new(), Vec::new())
        .map_err(|e| alloc::format!("{e:#}"))?;
    let data = disc_source
        .archives
        .read_name(track)
        .map_err(|e| e.to_string())?;
    let mut circuit = disc::Circuit::from_vex(&data, false)?;
    circuit.rig = oag_vex::vex::nodes(&data)
        .ok()
        .and_then(|nodes| HullRig::from_track(&data, &nodes));
    say(match &circuit.rig {
        Some(rig) => alloc::format!(
            "craft lights: {} directional(s), {} point and spot lights",
            rig.directionals(),
            rig.points.len()
        ),
        None => "craft lights: none authored, craft stay the bare grey".into(),
    });
    say(match &circuit.sets {
        Some(sets) => alloc::format!(
            "visibility sets: {} sections, {} swap pairs, {} ms",
            sets.pvs().len(),
            sets.swaps().pair_count(),
            circuit.sets_ms
        ),
        None => "no visibility sets: everything drawn".into(),
    });
    let gantry = match load(&mut disc_source.archives, disc_source.title, track, &data) {
        Ok(Some((gantry, textures))) => {
            circuit.set_card(textures, gantry.target);
            say("start gantry: the circuit's card".into());
            say(alloc::format!(
                "start gantry: video memory {} B, card at {:#010x}",
                gu::video_bytes(),
                gu::video_address(gantry.target)
            ));
            Some(gantry)
        }
        Ok(None) => {
            say("start gantry: this circuit has none".into());
            None
        }
        Err(error) => {
            say(alloc::format!("start gantry not drawn: {error}"));
            None
        }
    };
    Ok((circuit, gantry))
}

/// The gantry and the circuit's textures its quads bind.
fn load(
    archives: &mut Archives,
    title: &oag_title::Title,
    track: &str,
    data: &[u8],
) -> Result<Option<(Gantry, Vec<usize>)>, String> {
    let Some(spec) = title.adverts.filter(|spec| spec.gantry_card) else {
        return Ok(None);
    };
    let Some(blob) = card_model(archives, track)? else {
        return Ok(None);
    };
    let Some(mount) = gantry::mount_from_vex(data) else {
        return Err("the circuit authors no surface to show the card on".into());
    };
    let placeholders = slot_textures(data, 8)?;
    if placeholders.is_empty() {
        return Err("no quad binds the slot 8 placeholder".into());
    }
    let cameras = oag_vex::camera::cameras(&blob);
    let [camera] = cameras.as_slice() else {
        return Err(alloc::format!("{} cameras, expected one", cameras.len()));
    };
    let view_projection = oag_mesh::card::view_projection(camera, spec.near, spec.far)
        .ok_or("its camera is orthographic or has a multi-key curve")?;
    let view_projection = ge_depth(view_projection);
    let mut art = disc::Circuit::from_vex(&blob, false)?;
    art.prelit_white();
    let fx350 = fx350_pieces(&blob, &art)?;
    let total = art.batches();
    let extent = (mount.width / 2.0, mount.height / 2.0);
    let (cull, _) = panel_cull(
        fx350,
        &PULSE_LAP_WINDOWS,
        |seconds| {
            art.animate(seconds, disc::EVERYWHERE);
            art.midpoints()
        },
        total,
        extent,
    );
    let size = gu::video_bytes();
    let target = size
        .checked_sub(gu::CARD_BYTES)
        .filter(|at| *at >= gu::TEXTURES_AT)
        .ok_or("no video memory for the target")?;
    let gantry = Gantry {
        art,
        cull,
        view_projection,
        tracker: Cell::default(),
        tick: 0,
        target,
        painted: Vec::new(),
        paints: 0,
    };
    Ok(Some((gantry, placeholders)))
}

/// The engine's depth runs 0 to 1, the GE's -1 to 1.
pub fn ge_depth(projection: Mat4) -> Mat4 {
    Mat4::from_cols(
        Vec4::X,
        Vec4::Y,
        Vec4::new(0.0, 0.0, 2.0, 0.0),
        Vec4::new(0.0, 0.0, -1.0, 1.0),
    ) * projection
}

/// Which of the `.vex`'s textures are billboard slot `number`'s placeholder, by ordinal.
fn slot_textures(data: &[u8], number: u32) -> Result<Vec<usize>, String> {
    Ok(texture_files(data)?
        .iter()
        .enumerate()
        .filter(|(_, file)| file.as_deref().and_then(gantry::slot_number) == Some(number))
        .map(|(at, _)| at)
        .collect())
}

/// Each texture's file name, in the order materials name them.
fn texture_files(data: &[u8]) -> Result<Vec<Option<String>>, String> {
    let nodes = vex::nodes(data).map_err(|e| e.to_string())?;
    let classes = vex::classes_of(data).map_err(|e| e.to_string())?;
    Ok(nodes
        .iter()
        .filter(|node| Some(node.class_id) == classes.texture)
        .map(|node| {
            vex::texture_asset_path(&data[node.payload()])
                .map(|path| path.rsplit(['/', '\\']).next().unwrap_or(&path).into())
        })
        .collect())
}

/// The pieces bound to slot 7's own art, which the card never shows.
fn fx350_pieces(data: &[u8], art: &disc::Circuit) -> Result<Vec<u32>, String> {
    let files = texture_files(data)?;
    Ok((0..art.batches())
        .filter(|&piece| {
            art.texture_of(piece)
                .and_then(|t| files.get(t)?.as_deref())
                .is_some_and(gantry::is_fx350_texture)
        })
        .map(|piece| piece as u32)
        .collect())
}

impl Gantry {
    /// Paints the card where `seen` says a quad shows it and this tick's picture differs
    /// from the last one painted. Call every frame in [`gu::Gpu::begin_frame_with`]: the
    /// board's clock runs whether or not the card is seen.
    pub fn paint(&mut self, screen: &mut gu::Gpu, race: &Race, seen: bool) {
        let tick = race.core.sim.world.tick;
        if tick < self.tick {
            self.tracker.set(BoardTracker::default());
        }
        self.tick = tick;
        let seconds = race_clock(&Clock::PULSE, &self.tracker, race);
        if !seen {
            return;
        }
        self.art.animate(seconds, disc::EVERYWHERE);
        let hidden = self.cull.hidden(seconds);
        let mut picture = Vec::from(hidden);
        picture.push(u32::MAX);
        self.art.placing(&mut picture);
        if picture == self.painted {
            return;
        }
        self.painted = picture;
        self.paints += 1;
        let (art, view_projection) = (&self.art, self.view_projection);
        screen.card(self.target, view_projection, |screen| {
            art.draw_pieces(screen, hidden, &mut Weight::default());
        });
    }
}
