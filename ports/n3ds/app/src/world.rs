//! Everything of a race that is drawn: the circuit, hulls, HUD and effects in the chip's
//! memory, and the picture of them for one frame.

use n3ds_drive::TICK_SECONDS;
use n3ds_drive::field;
use n3ds_drive::sight::{CRAFT_RADIUS, Sight};
use oag_console_pack as pack;
use oag_core::math::Vec4;
use oag_raceplay::craft_edges::CraftModel;
use oag_raceplay::hull_pose::model_matrix_of;
use oag_raceplay::race_camera::Picture;
use oag_raceplay::weapon_fx::placed::models::Standing;

use crate::session::Session;
use crate::variant::Variant;
use crate::{
    blasts, cards, cockpit_static, countdown, craft, eyes, flame, gpu, hud, menu_gpu, moving,
    panel, scene::Scene, shadow, ship, weapons,
};

const SKY: u32 = 0x3048_70ff;
/// Another craft's shadow is laid on the road only this close to the camera; farther ones
/// stay flat on their plane. **Ours**: the desktop fits every one.
const FITTED_WITHIN: f32 = 35.0;

pub(crate) struct World {
    pub(crate) circuit: Scene,
    /// The circuit's vertices the Quake's wave lifts, where the title's road ripples.
    pub(crate) road: Option<crate::road::Road>,
    pub(crate) sky: Option<Scene>,
    pub(crate) cards: cards::Cards,
    /// The HUD's own countdown, where the circuit stands no gantry.
    pub(crate) countdown: Option<countdown::Countdown>,
    pub(crate) sight: Sight,
    /// One per team, and each grid slot's among them; the wrecks after the hulls.
    pub(crate) hulls: Vec<Scene>,
    pub(crate) slots: Vec<usize>,
    /// The hulls' absorb and LeachBeam overlays, and each grid slot's among them.
    glows: Vec<Scene>,
    glow_slots: Vec<Option<usize>>,
    plumes: Vec<Scene>,
    plume_slots: Vec<Option<usize>>,
    /// Each grid slot's wreck among `hulls`, `None` where the folder holds none.
    pub(crate) wrecks: Vec<Option<usize>>,
    pub(crate) shadows: shadow::Shadows,
    pub(crate) hud: hud::Hud,
    /// Whether this picture has one of the disc's menu pages over it.
    pub(crate) page_up: bool,
    /// A test file or a benchmark pass: each eye is recorded by itself, not the second
    /// copied.
    pub(crate) twice: bool,
    /// The benchmark's change to the order of the solid draws.
    pub(crate) variant: Variant,
    pub(crate) flame: flame::Flame,
    pub(crate) hit_static: cockpit_static::Static,
    /// The track panel over the flight, while the race has one up.
    pub(crate) panel: Option<Box<panel::Panel>>,
    pub(crate) weapons: weapons::Weapons,
    pub(crate) blasts: blasts::Blasts,
    /// What the load has to say, for the console's log.
    pub(crate) notes: Vec<String>,
}

/// What [`World::draw`] puts over the race: the disc's pages, and `Team Selection`'s ship,
/// drawn over its page in place of the race behind it.
pub(crate) struct Over<'a> {
    pub(crate) pages: Option<&'a mut menu_gpu::Pages>,
    pub(crate) ship: Option<&'a mut ship::Ship>,
    /// A model over the pages and the race behind them, in screen space.
    pub(crate) cup: Option<&'a mut ship::Ship>,
}

pub(crate) struct Seen {
    pub(crate) circuit: Vec<usize>,
    pub(crate) craft: Vec<usize>,
    pub(crate) weapons: Vec<weapons::Standing>,
    pub(crate) blasts: Vec<Standing>,
}

/// A packed hull or wreck with its sidecar.
fn load_hull(file: &str) -> Result<Scene, String> {
    let name = format!("{file}.pack");
    let bytes = std::fs::read(&name).map_err(|e| format!("{name}: {e}"))?;
    let ship = pack::read(&bytes).map_err(|e| e.to_string())?;
    let mut hull = Scene::load(&ship)?;
    if let Ok(bytes) = std::fs::read(format!("{file}.craft")) {
        hull.set_craft(&bytes)?;
    }
    Ok(hull)
}

/// A packed plume with its texture track.
fn load_plume(file: &str) -> Result<Scene, String> {
    let mut plume = load_hull(file)?;
    let name = format!("{file}.move");
    let bytes = std::fs::read(&name).map_err(|e| format!("{name}: {e}"))?;
    plume.set_moving(moving::Moving::read(&bytes, plume.draws.len())?);
    Ok(plume)
}

/// Where `team`'s boost plume is, among the packs the converter wrote.
enum PlumeFile {
    /// The title has no plume of its own.
    None,
    /// The folder was converted before the plume packs were written.
    Missing,
    Found(String),
}

/// `picked` is the player's hull, which names every craft's plume, as on the desktop.
fn plume_file(session: &Session, team: &str, picked: Option<&str>) -> PlumeFile {
    let mode = session.choice.mode;
    if oag_raceplay::boost_entries(session.title, mode, team, None).is_empty() {
        return PlumeFile::None;
    }
    [picked, None]
        .into_iter()
        .map(|hull| format!("{}.plume", field::hull_file(mode, team, hull)))
        .find(|file| std::fs::metadata(format!("{file}.pack")).is_ok())
        .map_or(PlumeFile::Missing, PlumeFile::Found)
}

/// Everything of the pictures a race takes from the files: dropped whole for another.
pub(crate) fn load_world(session: &Session) -> Result<World, String> {
    let read = |name: &str| std::fs::read(name).map_err(|e| format!("{name}: {e}"));
    let mut at = format!("circuits/{}", session.flown.circuit);
    if session.choice.mode == oag_race::Mode::Zone {
        at = format!("{at}/{}", pack::ZONE_FOLDER);
    }
    let bytes = read(&format!("{at}/circuit.pack"))
        .map_err(|e| format!("{e}\nConvert your disc again."))?;
    let circuit = pack::read(&bytes).map_err(|e| e.to_string())?;
    let mut files: Vec<String> = Vec::new();
    let mut hulls = Vec::new();
    let mut slots = Vec::new();
    let mut wrecks = Vec::new();
    let mut missing = 0;
    let mut unpainted = 0;
    let mut notes = session.notes.clone();
    let mut glow_files: Vec<String> = Vec::new();
    let mut glows = Vec::new();
    let mut glow_slots = Vec::new();
    let mut unlit = 0;
    let mut plume_files: Vec<String> = Vec::new();
    let mut plumes = Vec::new();
    let mut plume_slots = Vec::new();
    let mut bare = 0;
    // The player's hull names every craft's plume, as the desktop's does.
    let picked = session.field.slot_hulls[session.field.race.core.player_slot()]
        .hull
        .clone();
    let glowing = session.weapons && oag_raceplay::craft_glow::overlays_worn(session.title)[0];
    for (team, worn) in session.field.teams.iter().zip(&session.field.slot_hulls) {
        let mut file = field::worn_file(session.choice.mode, team, worn);
        if worn.skin.is_some() && std::fs::metadata(format!("{file}.pack")).is_err() {
            file = field::hull_file(session.choice.mode, team, worn.hull.as_deref());
            unpainted += 1;
        }
        let at = match files.iter().position(|f| *f == file) {
            Some(at) => at,
            None => {
                hulls.push(load_hull(&file)?);
                files.push(file);
                files.len() - 1
            }
        };
        slots.push(at);
        let file = field::hull_file(session.choice.mode, team, worn.hull.as_deref());
        let file = format!("{file}.glow");
        glow_slots.push(match glow_files.iter().position(|f| *f == file) {
            Some(at) => Some(at),
            None if !glowing => None,
            None if std::fs::metadata(format!("{file}.pack")).is_ok() => {
                glows.push(load_hull(&file)?);
                glow_files.push(file);
                Some(glow_files.len() - 1)
            }
            None => {
                unlit += 1;
                None
            }
        });
        plume_slots.push(match plume_file(session, team, picked.as_deref()) {
            PlumeFile::None => None,
            PlumeFile::Missing => {
                bare += 1;
                None
            }
            PlumeFile::Found(file) => Some(match plume_files.iter().position(|f| *f == file) {
                Some(at) => at,
                None => {
                    plumes.push(load_plume(&file)?);
                    plume_files.push(file);
                    plume_files.len() - 1
                }
            }),
        });
        let file = field::wreck_file(session.choice.mode, team);
        wrecks.push(match files.iter().position(|f| *f == file) {
            Some(at) => Some(at),
            None if std::fs::metadata(format!("{file}.pack")).is_ok() => {
                hulls.push(load_hull(&file)?);
                files.push(file);
                Some(files.len() - 1)
            }
            None => {
                missing += 1;
                None
            }
        });
    }
    if unpainted > 0 {
        notes.push(format!(
            "no painted pack for {unpainted} craft, which fly their plain hulls: convert the disc \
             again"
        ));
    }
    if unlit > 0 {
        notes.push(format!(
            "no glow pack for {unlit} craft, whose hulls never glow: convert the disc again"
        ));
    }
    if bare > 0 {
        notes.push(format!(
            "no plume pack for {bare} craft, which boost without one: convert the disc again"
        ));
    }
    if missing > 0 {
        notes.push(format!(
            "no wreck pack for {missing} craft, which keep their hulls: convert the disc again"
        ));
    }
    let glossy = |hull: &Scene| (0..hull.draws.len()).any(|i| hull.is_environment(i));
    if session.field.glossed && !hulls.iter().any(glossy) {
        notes.push(
            "no gloss in the hull packs, which fly without it: convert the disc again".into(),
        );
    }
    let ripple = session
        .field
        .road
        .ripples()
        .then(|| std::fs::read(format!("{at}/circuit.ripple")).ok())
        .flatten()
        .and_then(|bytes| crate::road::Road::read(&bytes));
    if session.field.road.ripples() && ripple.is_none() {
        notes.push(
            "no road map for the Quake, whose wave leaves the road flat: convert the disc again"
                .into(),
        );
    }
    let mut road = Scene::load(&circuit)?;
    // Without one the circuit stands still.
    if let Ok(bytes) = std::fs::read(format!("{at}/circuit.move")) {
        road.set_moving(moving::Moving::read(&bytes, circuit.draws.len())?);
    }

    let cards = cards::Cards::load(&at, &road)?;
    let countdown = match cards.has_gantry() {
        true => None,
        false => countdown::Countdown::load(session.title, &session.field)?,
    };

    let own = session
        .field
        .slot_hulls
        .get(session.field.race.core.player_slot())
        .and_then(|worn| worn.hull.as_deref());
    let blasts = blasts::Blasts::load(
        session.weapons,
        session.title,
        &session.field.teams,
        own,
        &mut notes,
    )?;

    Ok(World {
        sight: Sight::new(&circuit.path),
        circuit: road,
        road: ripple,
        cards,
        countdown,
        // Without one the clear colour stands where the sky would.
        sky: match std::fs::read(format!("{at}/sky.pack")) {
            Ok(bytes) => Some(Scene::load(
                &pack::read(&bytes).map_err(|e| e.to_string())?,
            )?),
            Err(_) => None,
        },
        hulls,
        slots,
        glows,
        glow_slots,
        plumes,
        plume_slots,
        wrecks,
        shadows: shadow::Shadows::new().ok_or("out of memory for shadows")?,
        hud: hud::Hud::new(&session.field).ok_or("out of memory for the HUD")?,
        page_up: false,
        twice: false,
        variant: Variant::Now,
        flame: flame::Flame::new(&session.effects).ok_or("out of memory for effects")?,
        hit_static: cockpit_static::Static::default(),
        panel: None,
        weapons: weapons::Weapons::load()?,
        blasts,
        notes,
    })
}

impl World {
    pub(crate) fn visible(&self, session: &Session) -> Seen {
        let Picture {
            view,
            fov,
            eye: eye_at,
        } = session.picture();
        let world = &session.field.race.core.sim.world;
        let slot = session.field.race.core.player_slot();
        // A camera away from the craft draws by where it is, not by the craft.
        let in_sight = if session.field.race.off_craft_camera() {
            self.sight.from(eye_at)
        } else {
            self.sight.from(eye_at) | self.sight.from(world.ships[slot].physics.body.position)
        };
        let circuit = (0..self.circuit.draws.len())
            .filter(|&i| {
                let draw = &self.circuit.draws[i];
                draw.sections & in_sight != 0 && eyes::sees_at(&view, draw.centre, draw.radius, fov)
            })
            .collect();
        let craft = (0..usize::from(world.ship_count))
            .filter(|&i| i != slot || session.field.race.draws_own_ship())
            .filter(|&i| {
                let at = world.ships[i].physics.body.position.to_array();
                eyes::sees_at(&view, at, CRAFT_RADIUS, fov)
            })
            .collect();
        let weapons = self.weapons.seen(&session.field.race, &view, fov);
        let blasts = self.blasts.seen(&session.field.race, &view, fov);
        Seen {
            circuit,
            craft,
            weapons,
            blasts,
        }
    }

    /// The entry of `hulls` `slot` draws; `None` for a wreck that is gone.
    fn model_of(&self, session: &Session, slot: usize) -> Option<usize> {
        let wreck = self.wrecks.get(slot).copied().flatten();
        match (session.field.race.craft_model(slot, wreck.is_some()), wreck) {
            (CraftModel::Gone, _) => None,
            (CraftModel::Wreck, Some(at)) => Some(at),
            _ => Some(self.slots[slot]),
        }
    }

    /// Draw calls and triangles of one eye's picture.
    pub(crate) fn weigh(&self, session: &Session, seen: &Seen) -> (usize, usize) {
        let circuit = seen.circuit.iter().map(|&i| &self.circuit.draws[i]);
        let craft = seen
            .craft
            .iter()
            .filter_map(|&slot| self.model_of(session, slot))
            .flat_map(|at| &self.hulls[at].draws);
        let sky = self.sky.iter().flat_map(|sky| &sky.draws);
        // The cards', drawn once a frame.
        let cards = self.cards.draws();
        let weapons = seen.weapons.iter().flat_map(|w| self.weapons.draws(w));
        let blasts = seen.blasts.iter().flat_map(|b| self.blasts.draws(b));
        circuit
            .chain(cards)
            .chain(craft)
            .chain(weapons)
            .chain(blasts)
            .chain(sky)
            .fold((0, 0), |(calls, triangles), draw| {
                (calls + 1, triangles + draw.indices as usize / 3)
            })
    }

    /// Casts the shadows of the craft in sight; once a frame, before [`Self::draw`].
    pub(crate) fn cast_shadows(&mut self, session: &Session, seen: &Seen) {
        let world = &session.field.race.core.sim.world;
        let me = session.field.race.core.player_slot();
        // The desktop casts the person's own where the hull is hidden too (rear view,
        // cockpit).
        let mut craft = seen.craft.clone();
        if !session.field.race.draws_own_ship() {
            craft.push(me);
        }
        let eye_at = session.picture().eye;
        self.shadows.cast(
            &session.field,
            &craft,
            |slot| {
                let at = world.ships[slot].physics.body.position;
                slot == me || at.distance_squared(eye_at) < FITTED_WITHIN * FITTED_WITHIN
            },
            |slot| model_matrix_of(&world.ships[slot]),
        );
    }

    pub(crate) fn draw(
        &mut self,
        screen: &mut gpu::Gpu,
        session: &Session,
        seen: &Seen,
        slider: f32,
        over: Over<'_>,
    ) {
        let Over {
            mut pages,
            ship,
            mut cup,
        } = over;
        let Picture {
            view,
            fov,
            eye: eye_at,
        } = session.picture();
        let world = &session.field.race.core.sim.world;
        let eyes: &[(usize, f32)] = if slider > 0.0 {
            &[(0, 1.0), (1, -1.0)]
        } else {
            &[(0, 0.0)]
        };
        if let (Some(ship), true) = (ship, self.page_up) {
            let rows = eyes::eye_rows_at(view, 0.0, slider, fov);
            for &(eye, _) in eyes {
                screen.eye(eye, SKY, rows);
                if let Some(pages) = &mut pages {
                    pages.draw(screen);
                }
                ship.draw(screen, slider > 0.0);
                crate::saver::draw(screen);
            }
            return;
        }
        let (mut solid, mut blended): (Vec<usize>, Vec<usize>) = seen
            .circuit
            .iter()
            .partition(|&&i| self.circuit.draws[i].list != pack::List::Transparent);
        self.circuit.order_blended(&mut blended, &view);
        self.variant.order(&mut solid, &self.circuit.draws, eye_at);
        let rows = |m| eyes::eye_rows_at(m, 0.0, slider, fov);
        let clock = session.field.race.core.sim.world.tick as f32 * TICK_SECONDS;
        self.cards.draw(
            screen,
            &session.field.race,
            &self.circuit,
            &seen.circuit,
            clock,
        );
        // Not under the results or a pause page.
        let counting = !self.page_up && session.field.race.core.results().is_none();
        if let Some(countdown) = &mut self.countdown {
            countdown.prepare(session.field.race.core.sim.world.tick);
        }
        // The second eye is the first's words again: recording them is most of a frame.
        let mut recorded = None;
        for &(eye, side) in eyes {
            screen.eye(eye, SKY, rows(view));
            let (per_w, plain) = eyes::eye_shift(side, slider, fov);
            screen.shift(per_w, plain);
            if let Some(span) = recorded {
                screen.again(span);
                continue;
            }
            let span = screen.record(|screen| {
                screen.matrix(rows(view));
                let mut cards = self.cards.textures();
                self.circuit
                    .draw_moving(screen, &solid, &|model| rows(view * model), &mut cards);
                // Before the sky and the blended circuit: the hulls are solid, and glass
                // in front of one is drawn over it.
                for &slot in &seen.craft {
                    let has_wreck = self.wrecks.get(slot).is_some_and(Option::is_some);
                    let Some(at) = self.model_of(session, slot) else {
                        continue;
                    };
                    let craft = craft::Craft {
                        rig: session.field.lights.as_ref(),
                        race: &session.field.race,
                        slot,
                        before: session.before[slot],
                        model: model_matrix_of(&world.ships[slot]),
                        levels: match session.field.race.craft_dressing(slot, has_wreck).flaps {
                            true => session.field.race.flap_levels(slot),
                            false => [0.0; 2],
                        },
                        amount: session.field.race.flap_amount(),
                    };
                    let hull = &mut self.hulls[at];
                    craft::draw(screen, hull, &craft, &|model| rows(view * model));
                    // Over the hull, never over its wreck.
                    if self.slots.get(slot) == Some(&at) {
                        craft::shine(screen, hull, &craft, &|model| rows(view * model));
                    }
                    let glow = self.glow_slots.get(slot).copied().flatten();
                    if let Some(glow) = glow.filter(|_| self.slots.get(slot) == Some(&at)) {
                        craft::glow(screen, &mut self.glows[glow], &craft, &|model| {
                            rows(view * model)
                        });
                    }
                }
                self.weapons
                    .draw(screen, &seen.weapons, false, &|model| rows(view * model));
                screen.unlit();
                screen.matrix(rows(view));
                if let Some(sky) = &mut self.sky {
                    // About the eye: the view's turning, none of its place.
                    let mut turned = view;
                    turned.w_axis = Vec4::W;
                    screen.matrix(rows(turned));
                    sky.draw_sky(screen);
                    screen.matrix(rows(view));
                }
                self.shadows.draw(screen);
                let mut cards = self.cards.textures();
                self.circuit
                    .draw_moving(screen, &blended, &|model| rows(view * model), &mut cards);
                self.weapons
                    .draw(screen, &seen.weapons, true, &|model| rows(view * model));
                self.blasts
                    .draw(screen, &seen.blasts, &|model| rows(view * model));
                // As on the desktop, the person's plume burns where their hull is not drawn too.
                let me = session.field.race.core.player_slot();
                let unseen = (!session.field.race.draws_own_ship()).then_some(me);
                for &slot in seen.craft.iter().chain(unseen.as_ref()) {
                    let Some(at) = self.plume_slots.get(slot).copied().flatten() else {
                        continue;
                    };
                    let craft = craft::Craft {
                        rig: None,
                        race: &session.field.race,
                        slot,
                        before: session.before[slot],
                        model: model_matrix_of(&world.ships[slot]),
                        levels: [0.0; 2],
                        amount: 0.0,
                    };
                    craft::plume(screen, &mut self.plumes[at], &craft, &|model| {
                        rows(view * model)
                    });
                }
                screen.unlit();
                screen.matrix(rows(view));
                self.flame.draw(screen, rows(view));
                // Before anything sets the eye's shift anew.
                let marked = session.field.sight_depth();
                self.hud
                    .draw_sight(screen, marked.unwrap_or_else(|| eyes::screen_depth(fov)));
                self.hit_static.draw(screen);
                let mut count = self.countdown.as_mut().filter(|_| counting);
                if let Some(countdown) = count.take_if(|countdown| countdown.under_hud()) {
                    countdown.draw(screen);
                }
                self.hud.draw(screen);
                if let Some(panel) = &mut self.panel {
                    panel.draw(screen);
                }
                if let Some(countdown) = count {
                    countdown.draw(screen);
                }
                if self.page_up
                    && let Some(pages) = &mut pages
                {
                    pages.draw(screen);
                }
                if let Some(cup) = &mut cup {
                    cup.draw(screen, slider > 0.0);
                }
                crate::saver::draw(screen);
            });
            recorded = (!self.twice).then_some(span);
        }
    }
}
