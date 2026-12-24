//! The start gantry as Pulse draws it: a card, its model seen by its own camera into a small
//! target that the circuit's slot 8 quad samples (`oag_raceplay::gantry::place_card`, the
//! desktop's).

use anyhow::{Context as _, Result};
use oag_console_pack::moving::Hidden;
use oag_mesh::mesh::{self, Model};
use oag_raceplay::gantry::{self, ClockRule};

pub struct Gantry {
    pub model: Model,
    /// The card's camera, column-major, into a clip space of depth 0 to 1.
    pub view_projection: [f32; 16],
    cull: Option<gantry::PanelCull>,
}

impl Gantry {
    /// The board's hidden sets, its draws named by their place in `keys`.
    pub fn hidden(&self, keys: &[u32]) -> Hidden {
        let Some(cull) = &self.cull else {
            return Hidden::default();
        };
        let placed = |hidden: &[u32]| -> Vec<u16> {
            (0..keys.len())
                .filter(|&i| hidden.contains(&keys[i]))
                .map(|i| i as u16)
                .collect()
        };
        Hidden {
            before: placed(&cull.countdown),
            from: cull.from,
            first_frame: cull.first_frame,
            frames: cull.frames.iter().map(|frame| placed(frame)).collect(),
        }
    }
}

/// `spec` is `<image>:<archive>`, `blob` the track file and `board` the gantry's entry name.
pub fn load(spec: &str, blob: &[u8], track: &str, board: &str) -> Result<Gantry> {
    let image = spec.rsplit_once(':').map_or(spec, |(image, _)| image);
    let title = oag_pulse::TITLE;
    let adverts = title
        .adverts
        .filter(|adverts| adverts.gantry_card)
        .context("this title does not draw its gantry as a card")?;
    let mut archives = oag_assets::Archives::open(image, title)?;
    let road = mesh::build_with_textures(track, blob, None)?;
    let mut report = Vec::new();
    let card = gantry::place_card(
        &mut archives,
        board,
        &road,
        &adverts,
        None,
        ClockRule::Measured,
        &mut report,
    );
    report.iter().for_each(|line| println!("{line}"));
    let card = card.context("no gantry")?;
    Ok(Gantry {
        view_projection: card.view_projection.to_cols_array(),
        cull: card.timeline.as_ref().map(|t| t.cull().clone()),
        model: card.model,
    })
}
