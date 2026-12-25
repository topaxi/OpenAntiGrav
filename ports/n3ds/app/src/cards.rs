//! The billboard cards: a model, seen by its own camera into a small picture that the
//! circuit's quads of one slot sample (`n3ds-packer --gantry`, `--advert`). The start
//! gantry (slot 8) is run by the desktop's own clock and hidden sets
//! (`oag_raceplay::gantry`), an advert by the scenery's clock (`oag_raceplay::adverts`).

use std::cell::Cell;

use oag_console_pack as pack;
use oag_core::math::Mat4;
use oag_raceplay::gantry::{BoardTracker, Clock, race_clock};

use crate::gpu;
use crate::moving::Moving;
use crate::scene::{SLOTS, Scene, Textures};

/// The original's target (`oag_title::adverts::Adverts::target` on Pulse).
const SIZE: (u16, u16) = (128, 128);

/// The gantry's slot.
const GANTRY: u16 = 8;

/// A card's model, camera and picture.
struct Card {
    scene: Scene,
    picture: gpu::Card,
    /// The camera, into the GPU's clip space.
    camera: Mat4,
}

impl Card {
    fn load(packed: &[u8], moving: &[u8]) -> Result<Self, String> {
        let packed = pack::read(packed).map_err(|e| e.to_string())?;
        let mut scene = Scene::load(&packed)?;
        let moving = Moving::read(moving, packed.draws.len())?;
        let view = moving
            .card
            .view
            .ok_or("a card's .move file has no camera")?;
        scene.set_moving(moving);
        // Depth 0 to 1 into the GPU's -1 near and 0 far: z less w.
        let mut camera = Mat4::from_cols_array(&view);
        for axis in [
            &mut camera.x_axis,
            &mut camera.y_axis,
            &mut camera.z_axis,
            &mut camera.w_axis,
        ] {
            axis.z -= axis.w;
        }
        Ok(Self {
            scene,
            picture: gpu::Card::new(SIZE.0, SIZE.1).ok_or("out of video memory for a card")?,
            camera,
        })
    }

    /// The draws the card shows as last placed, in the pack's order, which is the
    /// desktop's for a card.
    fn shown(&self) -> Vec<usize> {
        (0..self.scene.draws.len())
            .filter(|&i| !self.scene.is_hidden(i))
            .collect()
    }

    /// Draws the picture as the model was last placed.
    fn paint(&mut self, screen: &mut gpu::Gpu) {
        let which = self.shown();
        let camera = self.camera;
        let rows = |model: Mat4| (camera * model).transpose().to_cols_array_2d();
        screen.card(&self.picture);
        screen.matrix(rows(Mat4::IDENTITY));
        self.scene
            .draw_moving(screen, &which, &rows, &mut Textures::default());
    }
}

struct Gantry {
    card: Card,
    tracker: Cell<BoardTracker>,
    /// The race tick last drawn: an earlier one is a race begun again.
    tick: u64,
}

struct Advert {
    slot: u16,
    card: Card,
    /// A model in which nothing moves is painted once, and the picture kept.
    still: bool,
    painted: bool,
}

/// A circuit's cards.
#[derive(Default)]
pub struct Cards {
    gantry: Option<Gantry>,
    adverts: Vec<Advert>,
    /// The adverts painted in the last frame, by place in `adverts`.
    this_frame: Vec<usize>,
}

impl Cards {
    /// The cards of the circuit whose folder is `at` and whose own draws are `circuit`'s.
    /// Without its files a slot has no card.
    pub fn load(at: &str, circuit: &Scene) -> Result<Self, String> {
        let read = |name: String| {
            let packed = std::fs::read(format!("{at}/{name}.pack")).ok()?;
            Some((packed, std::fs::read(format!("{at}/{name}.move")).ok()?))
        };
        let gantry = match read("gantry".to_string()) {
            Some((packed, moving)) => Some(Gantry {
                card: Card::load(&packed, &moving)?,
                tracker: Cell::default(),
                tick: 0,
            }),
            None => None,
        };
        let mut slots: Vec<u16> = circuit
            .moving()
            .map(|m| m.card.draws.iter().map(|&(_, slot)| slot).collect())
            .unwrap_or_default();
        slots.sort_unstable();
        slots.dedup();
        let mut adverts = Vec::new();
        for slot in slots.into_iter().filter(|&slot| slot != GANTRY) {
            let Some((packed, moving)) = read(format!("advert{slot}")) else {
                continue;
            };
            let card = Card::load(&packed, &moving)?;
            let still = card.scene.moving().is_some_and(Moving::is_still);
            adverts.push(Advert {
                slot,
                card,
                still,
                painted: false,
            });
        }
        Ok(Self {
            gantry,
            adverts,
            this_frame: Vec::new(),
        })
    }

    /// Whether the circuit stands a start gantry.
    pub fn has_gantry(&self) -> bool {
        self.gantry.is_some()
    }

    /// Draws the gantry's card as `race`'s clock has the board, and each advert that one of
    /// the circuit's draws in `seen` shows, at `seconds` on the scenery's clock: once a
    /// frame, before the eyes.
    pub fn draw(
        &mut self,
        screen: &mut gpu::Gpu,
        race: &oag_raceplay::Race,
        circuit: &Scene,
        seen: &[usize],
        seconds: f32,
    ) {
        if let Some(gantry) = &mut self.gantry {
            let tick = race.core.sim.world.tick;
            if tick < gantry.tick {
                gantry.tracker.set(BoardTracker::default());
            }
            gantry.tick = tick;
            // Pulse's clock: a port of another title takes its own here.
            let seconds = race_clock(&Clock::PULSE, &gantry.tracker, race);
            gantry.card.scene.animate(seconds);
            gantry.card.paint(screen);
        }
        self.this_frame.clear();
        let Some(moving) = circuit.moving() else {
            return;
        };
        let mut wanted = [false; SLOTS];
        for slot in seen.iter().filter_map(|&i| moving.card_of(i)) {
            if let Some(wanted) = wanted.get_mut(usize::from(slot)) {
                *wanted = true;
            }
        }
        for (i, advert) in self.adverts.iter_mut().enumerate() {
            let shown = wanted.get(usize::from(advert.slot)) == Some(&true);
            if !shown || (advert.still && advert.painted) {
                continue;
            }
            advert.card.scene.animate(seconds);
            advert.card.paint(screen);
            advert.painted = true;
            self.this_frame.push(i);
        }
    }

    /// The draws of the cards painted in the last frame.
    pub fn draws(&self) -> impl Iterator<Item = &pack::Draw> {
        let gantry = self.gantry.iter().map(|g| &g.card);
        let adverts = self.this_frame.iter().map(|&i| &self.adverts[i].card);
        gantry
            .chain(adverts)
            .flat_map(|card| card.shown().into_iter().map(|i| &card.scene.draws[i]))
    }

    /// Each slot's picture, for the circuit's draws.
    pub fn textures(&mut self) -> Textures<'_> {
        let mut textures = Textures::default();
        if let Some(gantry) = &mut self.gantry {
            textures[usize::from(GANTRY)] = Some(&mut gantry.card.picture.texture);
        }
        for advert in &mut self.adverts {
            if let Some(at) = textures.get_mut(usize::from(advert.slot)) {
                *at = Some(&mut advert.card.picture.texture);
            }
        }
        textures
    }
}
