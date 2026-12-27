//! A Single Race of eight round a Pulse circuit: the desktop's own `oag_raceplay` race,
//! headless, drawn from the console packs. The buttons sit where the PSP's do: B thrusts, A
//! absorbs, Y fires, X looks back, L and R are the airbrakes, the circle pad or d-pad steers
//! and pitches. SELECT changes the view, START pauses.
//!
//! The program holds no game data. It reads the converter's folder (`convert`, in
//! `packer/`) from `sdmc:/oag-n3ds/`, or from its own RomFS in a test build, and opens on a
//! menu of what that folder can race. A test folder may also hold `field.bin`, a race flown
//! on the desktop: it is flown again here first, which compares the two tick by tick and
//! times every part of the tick. With a `serial` file the GPU draws after the CPU, as citro3d
//! does it, instead of beside it. Figures go to `sdmc:/oag-n3ds/race.txt` and the speed plans
//! learned here to `sdmc:/oag-n3ds/learned/`; a finished race adds its figures to
//! `sdmc:/oag-n3ds/races.txt` ([`figures`]). The RACE page's picks are kept in
//! `sdmc:/oag-n3ds/settings.toml` ([`picks`]). Nothing else is written.

use oag_ui_screens::player::Player;
use oag_ui_screens::prompt::hints::ButtonNames;
use oag_ui_screens::tag_entry::Rows;
use n3ds_drive::variants::Variants;
use n3ds_drive::naming::Naming;
use n3ds_drive::pause::{Pause, ViewPick};
use ctru::prelude::*;
use finished::Finished;
use n3ds_drive::field::{self, Choice, Field};
use n3ds_drive::folders;
use oag_raceplay::front::options::Options;
use oag_raceplay::front::tuning::{self, Tuning};
use campaign::Asked;
use n3ds_drive::locks::{Locks, NOTHING_TO_RACE, fitted, nothing_to_race};
use n3ds_drive::luck::Dealer;
use n3ds_drive::menu::{Front, cell_choice, choice, flown, plans_file, plans_parts};
use oag_raceplay::front::{Kept, Offer, Pick};
use n3ds_drive::plans;
use n3ds_drive::replay::Pad;
use n3ds_drive::shell::{self, Shell};
use n3ds_drive::screens::{self, Overlay};
use n3ds_drive::{Button, Input, TICK_SECONDS};
use oag_console_pack as pack;
use oag_core::math::{Mat4, Vec3, Vec4};
use oag_display::display::CameraView;
use oag_gameplay::MAX_SHIPS;
use oag_raceplay::airbrake_flaps;
use oag_raceplay::flow::{self, Command, Flow, Press, Step};
use oag_tables::handling;
use std::path::{Path, PathBuf};

#[allow(dead_code)] // the flight path is the circuit program's
mod camera;
#[path = "camera_math.rs"]
mod math;
mod cards;
mod campaign;
mod racebox;
mod turning;
mod countdown;
mod craft;
mod figures;
mod finished;
mod home;
mod launcher;
mod flame;
#[allow(dead_code)] // reading the picture back is the time trial's sweep
mod gpu;
mod hud;
mod light;
mod link;
#[allow(dead_code)] // the figures `sim` prints and this program does not
mod machine;
mod menu_gpu;
mod meter;
mod moving;
mod music;
mod picks;
mod records;
mod scene;
mod ship;
mod shadow;
mod sound;
mod variant;
mod view;
mod weapons;
// The chase camera the desktop draws with, the file itself.
#[path = "../../../../crates/render/src/camera/backward.rs"]
#[allow(dead_code)]
mod backward;
#[path = "../../../../crates/render/src/camera/chase.rs"]
#[allow(dead_code)]
mod chase;
#[path = "../../../../crates/render/src/camera/internal.rs"]
#[allow(dead_code)]
mod internal;

use scene::Scene;
use variant::{Plan, Variant};

const REPORT: &str = "sdmc:/oag-n3ds/race.txt";
/// A `trace` test file's figures.
const TRACE: &str = "sdmc:/oag-n3ds/trace.tsv";
/// The speed plans learned on this console (`n3ds_drive::plans`).
const LEARNED: &str = "sdmc:/oag-n3ds/learned";
const SKY: u32 = 0x3048_70ff;
/// The most ticks a late frame catches up with.
const MOST_TICKS: u32 = 2;
/// Around a craft, for the view test.
const CRAFT_RADIUS: f32 = 8.0;
/// Another craft's shadow is laid on the road only this close to the camera; farther ones
/// stay flat on their plane. **Ours**: the desktop fits every one.
const FITTED_WITHIN: f32 = 35.0;
/// Seconds a test build waits on the untouched menu before it flies itself.
const IDLE_SECONDS: f64 = 20.0;
/// The build's commit, set by `build.sh`.
const VERSION: &str = match option_env!("OAG_VERSION") {
    Some(version) => version,
    None => "unknown",
};
/// A figures pass ends after one lap of the person's craft, or here.
const PASS_TICKS: u32 = 4000;

struct World {
    circuit: Scene,
    sky: Option<Scene>,
    cards: cards::Cards,
    /// The HUD's own countdown, where the circuit stands no gantry.
    countdown: Option<countdown::Countdown>,
    points: Vec<pack::PathPoint>,
    /// One per team, and each grid slot's among them.
    hulls: Vec<Scene>,
    slots: Vec<usize>,
    shadows: shadow::Shadows,
    hud: hud::Hud,
    /// The disc's menu pages, and whether this picture has one.
    pages: Option<menu_gpu::Pages>,
    page_up: bool,
    /// A test file or a benchmark pass: each eye is recorded by itself, not the second
    /// copied.
    twice: bool,
    /// The benchmark's change to the order of the solid draws.
    variant: Variant,
    flame: flame::Flame,
    weapons: weapons::Weapons,
}

struct Seen {
    circuit: Vec<usize>,
    craft: Vec<usize>,
    weapons: Vec<weapons::Standing>,
}

/// Takes the race's plans from the converter's file or from the one saved earlier. Where there
/// is neither, gives where to save what is learned.
fn saved_plans(field: &mut Field, pick: &Pick, choice: &Choice) -> Option<(PathBuf, u64)> {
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

struct Session {
    /// What the race was loaded with; a campaign cell's differs from the RACE page's picks.
    choice: Choice,
    /// Whose disc the data folder was made from.
    title: &'static oag_title::Title,
    pick: Pick,
    /// The picks as the race flies them: what its pictures are read by, with [`Self::choice`]'s
    /// mode.
    flown: Pick,
    field: Field,
    views: view::Views,
    camera: chase::Chase,
    buttons: Input,
    look_back: bool,
    /// Each craft's airbrake flaps, `0..=100`, and the player's team's authored angle and
    /// rates, which the desktop gives the whole field.
    flaps: [[f32; 2]; MAX_SHIPS],
    airbrakes: oag_gameplay::AirbrakeGraphics,
    /// Where each craft stood before the first tick (`light::located`).
    before: [Option<usize>; MAX_SHIPS],
    effects: n3ds_drive::fx::Effects,
    /// Whether the race hands weapons out, which is when its pads are drawn.
    weapons: bool,
    /// Milliseconds the load and the speed plans took.
    took: (f64, f64),
    /// Where the plans still to be learned are saved, and under which key.
    unsaved: Option<(std::path::PathBuf, u64)>,
    /// The LANGUAGE the race's strings were read in.
    language: Option<String>,
}

impl Session {
    fn new(offer: &Offer, pick: &Pick) -> Result<Self, String> {
        Self::of(offer, pick, choice(pick, offer))
    }

    /// The race `choice` asks for, the RACE page left on `pick`.
    fn of(offer: &Offer, pick: &Pick, choice: Choice) -> Result<Self, String> {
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
    fn ready(&self) -> bool {
        self.field.race.core.speed_plans_built()
    }

    /// Learns the plans and saves them; says why where they were not saved.
    fn learn(&mut self) -> Option<String> {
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

    fn tick(&mut self, pad: Pad) {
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
            self.camera.advance(target, self.views.chase(), TICK_SECONDS);
        }
    }

    fn view(&self) -> (Mat4, f32, Vec3) {
        let slot = self.field.race.core.player_slot();
        self.views.of(
            &self.field.race.core.sim.world.ships[slot].physics,
            &self.camera,
            self.look_back,
        )
    }

    /// Takes a view and snaps the chase eye to it, as the desktop's `set_camera_view`.
    fn look_from(&mut self, view: CameraView) {
        if view == self.views.picked() {
            return;
        }
        self.views.pick(view);
        let slot = self.field.race.core.player_slot();
        let ship = &self.field.race.core.sim.world.ships[slot].physics;
        self.camera = chase::Chase::snapped(view::target_of(ship), self.views.chase());
    }
}

impl World {
    fn visible(&self, session: &Session) -> Seen {
        let (view, fov, eye_at) = session.view();
        let world = &session.field.race.core.sim.world;
        let slot = session.field.race.core.player_slot();
        let visible_from = |p: Vec3| {
            self.points
                .iter()
                .min_by(|a, b| {
                    let d = |q: &pack::PathPoint| Vec3::from_array(q.position).distance_squared(p);
                    d(a).total_cmp(&d(b))
                })
                .map_or(u64::MAX, |point| point.visible)
        };
        let in_sight = visible_from(eye_at) | visible_from(world.ships[slot].physics.body.position);
        let circuit = (0..self.circuit.draws.len())
            .filter(|&i| {
                let draw = &self.circuit.draws[i];
                draw.sections & in_sight != 0
                    && camera::sees_at(&view, draw.centre, draw.radius, fov)
            })
            .collect();
        let craft = (0..usize::from(world.ship_count))
            .filter(|&i| i != slot || session.views.draws_own_ship(session.look_back))
            .filter(|&i| {
                let at = world.ships[i].physics.body.position.to_array();
                camera::sees_at(&view, at, CRAFT_RADIUS, fov)
            })
            .collect();
        let weapons = self.weapons.seen(&session.field.race, &view, fov);
        Seen {
            circuit,
            craft,
            weapons,
        }
    }

    /// Draw calls and triangles of one eye's picture.
    fn weigh(&self, seen: &Seen) -> (usize, usize) {
        let circuit = seen.circuit.iter().map(|&i| &self.circuit.draws[i]);
        let craft = seen
            .craft
            .iter()
            .flat_map(|&slot| &self.hulls[self.slots[slot]].draws);
        let sky = self.sky.iter().flat_map(|sky| &sky.draws);
        // The cards', drawn once a frame.
        let cards = self.cards.draws();
        let weapons = seen.weapons.iter().flat_map(|w| self.weapons.draws(w));
        circuit
            .chain(cards)
            .chain(craft)
            .chain(weapons)
            .chain(sky)
            .fold((0, 0), |(calls, triangles), draw| {
                (calls + 1, triangles + draw.indices as usize / 3)
            })
    }

    /// Casts the shadows of the craft in sight; once a frame, before [`Self::draw`].
    fn cast_shadows(&mut self, session: &Session, seen: &Seen) {
        let world = &session.field.race.core.sim.world;
        let me = session.field.race.core.player_slot();
        // The desktop casts the person's own where the hull is hidden too (rear view,
        // cockpit).
        let mut craft = seen.craft.clone();
        if !session.views.draws_own_ship(session.look_back) {
            craft.push(me);
        }
        let (.., eye_at) = session.view();
        self.shadows.cast(
            &session.field,
            &craft,
            |slot| {
                let at = world.ships[slot].physics.body.position;
                slot == me || at.distance_squared(eye_at) < FITTED_WITHIN * FITTED_WITHIN
            },
            |slot| view::model(&world.ships[slot].physics),
        );
    }

    /// `ship` is `Team Selection`'s, drawn over its page in place of the race behind it.
    fn draw(
        &mut self,
        screen: &mut gpu::Gpu,
        session: &Session,
        seen: &Seen,
        slider: f32,
        ship: Option<&mut ship::Ship>,
    ) {
        let (view, fov, eye_at) = session.view();
        let world = &session.field.race.core.sim.world;
        let eyes: &[(usize, f32)] = if slider > 0.0 {
            &[(0, 1.0), (1, -1.0)]
        } else {
            &[(0, 0.0)]
        };
        if let (Some(ship), true) = (ship, self.page_up) {
            let rows = camera::eye_rows_at(view, 0.0, slider, fov);
            for &(eye, _) in eyes {
                screen.eye(eye, SKY, rows);
                if let Some(pages) = &mut self.pages {
                    pages.draw(screen);
                }
                ship.draw(screen);
            }
            return;
        }
        let (mut solid, mut blended): (Vec<usize>, Vec<usize>) = seen
            .circuit
            .iter()
            .partition(|&&i| self.circuit.draws[i].list != pack::List::Transparent);
        self.circuit.order_blended(&mut blended, &view);
        self.variant.order(&mut solid, &self.circuit.draws, eye_at);
        let rows = |m| camera::eye_rows_at(m, 0.0, slider, fov);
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
            let (per_w, plain) = camera::eye_shift(side, slider, fov);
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
                let rig = self.circuit.moving().and_then(|m| m.rig);
                for &slot in &seen.craft {
                    let craft = craft::Craft {
                        rig: rig.as_ref(),
                        race: &session.field.race,
                        slot,
                        before: session.before[slot],
                        model: view::model(&world.ships[slot].physics),
                        levels: session.flaps[slot],
                        amount: session.airbrakes.amount,
                    };
                    let hull = &mut self.hulls[self.slots[slot]];
                    craft::draw(screen, hull, &craft, &|model| rows(view * model));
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
                screen.unlit();
                screen.matrix(rows(view));
                self.flame.draw(screen, rows(view));
                let mut count = self.countdown.as_mut().filter(|_| counting);
                if let Some(countdown) = count.take_if(|countdown| countdown.under_hud()) {
                    countdown.draw(screen);
                }
                self.hud.draw(screen);
                if let Some(countdown) = count {
                    countdown.draw(screen);
                }
                if self.page_up
                    && let Some(pages) = &mut self.pages
                {
                    pages.draw(screen);
                }
            });
            recorded = (!self.twice).then_some(span);
        }
    }
}

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}

fn short_now() -> u32 {
    now() as u32
}

fn ms(counts: f64) -> f64 {
    counts * 1e3 / f64::from(ctru_sys::SYSCLOCK_ARM11)
}

/// Mean, 95th percentile and worst of `counts`, in ms.
fn spread(counts: &mut [u32]) -> [f64; 3] {
    counts.sort_unstable();
    let total: f64 = counts.iter().map(|&c| f64::from(c)).sum();
    let at = |i: usize| counts.get(i).map_or(0.0, |&c| ms(f64::from(c)));
    [
        ms(total / counts.len().max(1) as f64),
        at(counts.len() * 95 / 100),
        at(counts.len().saturating_sub(1)),
    ]
}

/// Flies the desktop's race: whether this machine got the same, and what a tick costs.
fn check(apt: &Apt, offer: &Offer, recording: &[u8]) -> Result<Vec<String>, String> {
    let body = recording
        .strip_prefix(b"OAGFIELD")
        .ok_or("field.bin does not read")?;
    // The recording is of a Single Race (`check/src/bin/field.rs`).
    let mut pick = offer.first();
    pick.mode = oag_race::Mode::SingleRace.name().to_owned();
    let mut session = Session::new(offer, &pick)?;
    println!("flying the desktop's race...");
    let mut parts: [Vec<u32>; 4] = Default::default();
    let mut totals = Vec::new();
    let mut differs = None;
    machine::clear_fp_flags();
    let _ = oag_physics::tick_span::take();
    for (tick, record) in body.chunks_exact(16).enumerate() {
        let word =
            |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().unwrap_or_default());
        let pad = Pad {
            held: word(0),
            x: i16::from_le_bytes([record[4], record[5]]),
            y: i16::from_le_bytes([record[6], record[7]]),
        };
        let want = u64::from_le_bytes(record[8..16].try_into().unwrap_or_default());
        let before = now();
        session.tick(pad);
        let took = (now() - before) as u32;
        let split = oag_physics::tick_span::take();
        totals.push(took);
        let [_, physics, ai, collision] = split;
        let rest = took.saturating_sub(physics + ai + collision);
        for (part, value) in parts.iter_mut().zip([physics, ai, collision, rest]) {
            part.push(value);
        }
        if differs.is_none() && session.field.hash() != want {
            differs = Some(tick);
        }
        if tick % 300 == 299 {
            println!("  tick {}", tick + 1);
            if !apt.main_loop() {
                return Err("closed".to_owned());
            }
        }
    }
    let ticks = body.len() / 16;
    let mut lines = vec![match differs {
        None => format!("SAME AS DESKTOP: 8 craft, {ticks} ticks"),
        Some(tick) => format!("DIFFERS from the desktop at tick {tick}"),
    }];
    lines.push(format!(
        "load {:.0} ms, speed plans {:.0} ms",
        session.took.0, session.took.1
    ));
    lines.push("a tick, ms   mean    95%  worst".to_owned());
    let row = |name: &str, counts: &mut [u32]| {
        let [mean, p95, worst] = spread(counts);
        format!("{name:<11}{mean:6.2} {p95:6.2} {worst:6.2}")
    };
    for (name, part) in ["physics", "AI", "collision", "rest"]
        .iter()
        .zip(&mut parts)
    {
        lines.push(row(name, part));
    }
    lines.push(row("whole", &mut totals));
    lines.push(format!("FPSCR {:08x}", machine::fpscr()));
    Ok(lines)
}

fn clock(ticks: u64) -> String {
    let hundredths = ticks * 100 / 60;
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

/// The lower screen, redrawn in place.
///
/// Only the lines that changed since `shown` are printed: a whole screen of text costs
/// enough to make a frame late.
fn hud(
    session: &Session,
    frame: &str,
    state: &str,
    weight: (usize, usize),
    shown: &mut Vec<String>,
) {
    let slot = session.field.race.core.player_slot();
    let world = &session.field.race.core.sim.world;
    let readout = session.field.readout();
    let speed = readout.speed_kmh;
    let shield = readout.shield / readout.shield_max.max(1.0) * 100.0;
    let status = if world.race[slot].finished {
        let strings = &session.field.hud.strings;
        strings.get("OAG_SPLIT_FINISHED").unwrap_or("FINISHED")
    } else {
        ""
    }
    .to_owned();
    let laps = match readout.laps {
        0 => String::new(),
        n => format!("/{n}"),
    };
    let best = readout
        .best_lap_ticks
        .map_or_else(|| "-".to_owned(), |t| clock(u64::from(t)));
    let places = session.field.race.core.places();
    let mut lines = vec![
        status,
        // A field of one has no place, as on the race's own HUD.
        if world.ship_count > 1 {
            format!("  POSITION {}/{}", places[slot], world.ship_count)
        } else {
            String::new()
        },
        format!("  SPEED    {speed:4.0} km/h"),
        format!("  LAP      {}{laps}", readout.lap.max(1)),
        format!("  TIME     {}", clock(readout.lap_ticks)),
        format!("  BEST     {best}"),
        format!("  SHIELD   {shield:3.0} %"),
        String::new(),
    ];
    // The field in order, by team.
    for place in 1..=world.ship_count {
        let craft = (0..usize::from(world.ship_count)).find(|&i| places[i] == place);
        if let Some(craft) = craft {
            let team = session.field.teams.get(craft).map_or("?", String::as_str);
            let you = if craft == slot { "  < you" } else { "" };
            lines.push(format!("  {place} {team}{you}"));
        }
    }
    lines.push(String::new());
    for part in frame.lines() {
        let part: Vec<char> = part.chars().collect();
        lines.extend(part.chunks(39).map(|row| row.iter().collect()));
    }
    lines.push(state.to_owned());
    lines.push(format!("draws {} triangles {}", weight.0, weight.1));
    lines.resize(28, String::new());
    lines.push("B go  A absorb  Y fire  X look  ZR pic".to_owned());
    lines.push("L/R brake  SELECT view  START pause".to_owned());
    shown.resize(lines.len(), "\0".to_owned());
    for (at, (line, old)) in lines.into_iter().zip(shown).enumerate() {
        if line != *old {
            print!("\x1b[{};1H{line:<39.39}", at + 1);
            *old = line;
        }
    }
}

/// The 3DS's keys as the original's buttons, each where the PSP has it.
fn held(keys: KeyPad) -> u32 {
    [
        (KeyPad::B, Button::Cross),
        (KeyPad::A, Button::Circle),
        (KeyPad::Y, Button::Square),
        (KeyPad::X, Button::Triangle),
        (KeyPad::L, Button::L),
        (KeyPad::R, Button::R),
        (KeyPad::DPAD_UP, Button::Up),
        (KeyPad::DPAD_DOWN, Button::Down),
        (KeyPad::DPAD_LEFT, Button::Left),
        (KeyPad::DPAD_RIGHT, Button::Right),
    ]
    .iter()
    .filter(|(key, _)| keys.contains(*key))
    .fold(0, |mask, (_, button)| mask | button.bit())
}

fn flush_and_wait() {
    // SAFETY: the screens are open. The console's text is in cached memory.
    unsafe {
        ctru_sys::gfxFlushBuffers();
        ctru_sys::gspWaitForEvent(ctru_sys::GSPGPU_EVENT_VBlank0, true);
    }
}

/// A figures pass: the desktop's autopilot flies the person's craft, from the grid.
struct Pass {
    plans: Vec<Plan>,
    at: usize,
    ticks: u32,
    meter: meter::Meter,
    results: Vec<String>,
}

/// Hands the person's craft to the autopilot and runs one tick with it: its first tick
/// learns a speed plan, seconds on this console, which belongs to no frame.
fn fly_itself(session: &mut Session) {
    session.field.leave_no_record();
    session.field.race.core.sim.set_autopilot(true);
    session.tick(Pad {
        held: 0,
        x: 0,
        y: 0,
    });
}

/// A test file's `<ticks> [hold] [back] [fire] [fire@<tick>] [absorb@<tick>] [give=<weapon>]`, run as `oag-game --race`
/// runs the same: the autopilot flies the person's craft (`--autopilot`), or with `hold`
/// thrust is held (`--hold cross`); `back` also holds the rear view, `fire` presses square
/// on the even ticks (`--press square`), `fire@` on that tick alone (as an `--input-script`
/// does), `absorb@` circle likewise, and `give` keeps the pickup slot full (`--give`).
fn fly_test(session: &mut Session, asked: &str) {
    session.field.leave_no_record();
    let mut words = asked.split_whitespace();
    let ticks = words.next().and_then(|n| n.parse().ok()).unwrap_or(0_u32);
    let (mut hold, mut held, mut pressed, mut once, mut absorb) = (false, 0, 0, None, None);
    for word in words {
        match word {
            "hold" => (hold, held) = (true, held | Button::Cross.bit()),
            "back" => held |= Button::Triangle.bit(),
            "fire" => pressed |= Button::Square.bit(),
            _ if word.starts_with("fire@") => once = word[5..].parse().ok(),
            _ if word.starts_with("absorb@") => absorb = word[7..].parse().ok(),
            _ => {
                session.field.give = word
                    .strip_prefix("give=")
                    .and_then(oag_tables::weapons::Weapon::from_type);
            }
        }
    }
    if !hold {
        session.field.race.core.sim.set_autopilot(true);
    }
    for tick in 0..ticks {
        let mut down = if tick.is_multiple_of(2) { pressed } else { 0 };
        if once == Some(tick) {
            down |= Button::Square.bit();
        }
        if absorb == Some(tick) {
            down |= Button::Circle.bit();
        }
        session.tick(Pad {
            held: held | down,
            x: 0,
            y: 0,
        });
    }
}

/// Everything of the pictures a race takes from the files: dropped whole for another.
fn load_world(session: &Session) -> Result<World, String> {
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
    for (team, own) in session.field.teams.iter().zip(&session.field.slot_hulls) {
        let file = field::hull_file(session.choice.mode, team, own.as_deref());
        let at = match files.iter().position(|f| *f == file) {
            Some(at) => at,
            None => {
                let bytes = read(&format!("{file}.pack"))?;
                let ship = pack::read(&bytes).map_err(|e| e.to_string())?;
                let mut hull = Scene::load(&ship)?;
                let sidecar = format!("{file}.craft");
                if let Ok(bytes) = std::fs::read(sidecar) {
                    hull.set_craft(&bytes)?;
                }
                hulls.push(hull);
                files.push(file);
                files.len() - 1
            }
        };
        slots.push(at);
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

    Ok(World {
        points: circuit.path.clone(),
        circuit: road,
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
        shadows: shadow::Shadows::new().ok_or("out of memory for shadows")?,
        hud: hud::Hud::new(&session.field).ok_or("out of memory for the HUD")?,
        pages: None,
        page_up: false,
        twice: false,
        variant: Variant::Now,
        flame: flame::Flame::new(&session.effects).ok_or("out of memory for effects")?,
        weapons: weapons::Weapons::load()?,
    })
}

/// The data folder's choices, when it is one this program reads, worded in `language` where
/// the folder holds that file.
fn offer(root: &str, language: Option<&str>) -> Result<Offer, String> {
    match std::fs::read_to_string("version") {
        Ok(version) => {
            if let Some(why) = folders::refusal(root, &version) {
                return Err(why);
            }
        }
        Err(_) => {
            return Err(
                "No game data. Put the folder the\nconverter makes from your disc \
                        into\nsdmc:/oag-n3ds/"
                    .to_owned(),
            );
        }
    }
    let worded = language.and_then(|name| {
        std::fs::read_to_string(n3ds_drive::disc_offer::choices_file(name)).ok()
    });
    let text = match worded {
        Some(text) => text,
        None => {
            std::fs::read_to_string("choices.txt").map_err(|e| format!("choices.txt: {e}"))?
        }
    };
    let mut offer = Offer::parse(&text)?;
    offer.language = language.map(str::to_string);
    // A folder converted before lists no Zone circuits: offer the ones it holds Zone's files of.
    if offer.circuits.zone.is_empty() {
        offer.circuits.zone = offer
            .circuits
            .race
            .iter()
            .filter(|item| {
                let at = format!("circuits/{}/{}/circuit.pack", item.id, pack::ZONE_FOLDER);
                std::path::Path::new(&at).exists()
            })
            .cloned()
            .collect();
    }
    // A folder without the file races the disc's own numbers, and the log says so.
    if let Ok(mods) = std::fs::read_to_string(tuning::FILE) {
        offer.tuning = Tuning::parse(&mods)?;
    }
    Ok(offer)
}

fn front(
    offer: &Offer,
    (locks, records): (&Locks, &oag_records::Store),
    session: &Session,
    disc: Option<&Shell>,
    options: &Options,
    (player, ask): (&Player, bool),
) -> Result<Front, String> {
    let shown = locks.offer(offer, records, &session.pick.class);
    let pick = fitted(&session.pick, &shown);
    if let Some(shell) = disc
        && let Some(rows) = &shell.atlases[shell::ROWS]
    {
        let pages = racebox::converted();
        return Front::paged(&shown, &pick, &shell.strings, rows.line_height, pages).map(|front| {
            front
                .with_locks(locks.clone(), offer.clone(), records.clone())
                .with_languages(&held_languages(shell), &shell.language)
                .with_options(options.clone())
                .with_records(records.clone())
                .with_variants(variants(offer))
                .with_naming(naming(player, shell.names.clone()), ask)
        });
    }
    let mut strings = session.field.hud.strings.clone();
    oag_ui::strings::overlay(&mut strings, "English", &mut Vec::new());
    Front::new(
        &shown,
        &pick,
        &strings,
        session.field.hud.default_font.line_height,
    )
    .map(|front| {
        front
            .with_locks(locks.clone(), offer.clone(), records.clone())
            .with_options(options.clone())
            .with_records(records.clone())
            .with_variants(variants(offer))
            .with_naming(naming(player, None), ask)
    })
}

/// The VARIANT row of the data folder, whose hulls are the packs the converter wrote.
fn variants(offer: &Offer) -> Option<Variants> {
    let held = Box::new(|team: &str, stem: &str| {
        let file = field::hull_file(oag_race::Mode::SingleRace, team, Some(stem));
        std::path::Path::new(&format!("{file}.pack")).exists()
    });
    Variants::read("disc", offer.title(), held).ok()
}

/// The languages of `shell` the data folder words its choices in; a folder converted before
/// words one, and the row holds the language it is drawn in alone.
fn held_languages(shell: &Shell) -> Vec<oag_ui::menu::Choice> {
    shell
        .languages
        .iter()
        .filter(|language| {
            language.value == shell.language
                || std::path::Path::new(&n3ds_drive::disc_offer::choices_file(&language.value))
                    .exists()
        })
        .cloned()
        .collect()
}

/// The OPTIONS rows on the race about to start, and on the sound that plays it.
fn apply_options(options: &Options, session: &mut Session, audio: &mut sound::Audio) {
    options.apply(&mut session.field.race.core.sim);
    session.look_from(options.graphics.camera_view);
    audio.set_mix(&options.audio);
}

/// The lower screen's words under the menu.
fn menu_help(testing: bool) -> &'static str {
    if testing {
        "D-pad picks, A takes, START leaves.\nY, or nothing pressed for 20 s: it\n\
         flies a lap by itself for figures."
    } else {
        "D-pad picks, A takes, START leaves."
    }
}

/// The prompt for the name and tag, worded with this pad's buttons: A takes, Y deletes, B backs out.
fn naming(player: &Player, rows: Option<Rows>) -> Naming {
    Naming::new(player.clone(), rows).with_button_names(ButtonNames {
        accept: "A",
        delete: "Y",
        back: "B",
    })
}

/// The menu's presses: A takes and B goes back, where in a race B thrusts. X and Y are the
/// top and left buttons, the original's Triangle and Square.
fn menu_held(keys: KeyPad) -> u32 {
    [
        (KeyPad::A, Button::Cross),
        (KeyPad::B, Button::Circle),
        (KeyPad::X, Button::Triangle),
        (KeyPad::Y, Button::Square),
        (KeyPad::L, Button::L),
        (KeyPad::R, Button::R),
        (KeyPad::DPAD_UP, Button::Up),
        (KeyPad::CPAD_UP, Button::Up),
        (KeyPad::DPAD_DOWN, Button::Down),
        (KeyPad::CPAD_DOWN, Button::Down),
        (KeyPad::DPAD_LEFT, Button::Left),
        (KeyPad::CPAD_LEFT, Button::Left),
        (KeyPad::DPAD_RIGHT, Button::Right),
        (KeyPad::CPAD_RIGHT, Button::Right),
    ]
    .iter()
    .filter(|(key, _)| keys.contains(*key))
    .fold(0, |mask, (_, button)| mask | button.bit())
}

fn run(
    apt: &Apt,
    hid: &mut Hid,
    link: &mut link::Link,
    mut screen: gpu::Gpu,
    root: &str,
) -> Result<(), String> {
    // A test build: one that carries its data, unless a `play` file says it is for playing.
    // It opens on the data's first entries, whatever the card kept.
    let testing = root.starts_with("romfs:") && std::fs::metadata("romfs:/play").is_err();
    let mut options = if testing {
        Options::default()
    } else {
        picks::options()
    };
    let mut offer = offer(root, options.language.as_deref())?;
    println!("loading...");
    // The desktop's race is flown again only when asked: it costs a second load.
    let compare = std::fs::metadata("romfs:/compare").is_ok();
    let mut report = match compare {
        true => {
            let recording =
                std::fs::read("romfs:/field.bin").map_err(|e| format!("field.bin: {e}"))?;
            check(apt, &offer, &recording)?
        }
        false => Vec::new(),
    };
    let opening = if testing {
        let mut pick = offer.first();
        // A test file: the MODE row's word for the race a test build opens on.
        if let Ok(mode) = std::fs::read_to_string("romfs:/mode") {
            pick.mode = mode.trim().to_owned();
        }
        pick
    } else {
        picks::opening(&offer)
    };
    // A test file: the autopilot's races are filed, in a file of their own.
    let test_records = std::fs::metadata("romfs:/testrecords").is_ok();
    let (mut keeper, kept_lines) = records::Keeper::open(testing, test_records);
    report.extend(kept_lines);
    // A test build made with an `unlockall` file locks nothing, as `--unlock-all` does.
    oag_raceplay::campaign::unlock::set_unlock_all(std::fs::metadata("romfs:/unlockall").is_ok());
    let (locks, unread) = Locks::read("disc", offer.title());
    report.extend(unread);
    let shown = locks.offer(&offer, &keeper.store(), &opening.class);
    if nothing_to_race(&shown) {
        report.push(NOTHING_TO_RACE.to_owned());
    }
    // A test build's race is named by its files and flies any circuit.
    let opening = if testing {
        opening
    } else {
        fitted(&opening, &shown)
    };
    // A marker file's run, and the desktop's race flown again, keep the test seed.
    let dealer = Dealer {
        fixed: testing
            || ["autopilot", "fly", "still", "figures", "mix", "compare"]
                .iter()
                .any(|file| std::fs::metadata(format!("romfs:/{file}")).is_ok()),
    };
    let mut first = choice(&opening, &offer);
    dealer.start(&mut first, now());
    let mut session = Session::of(&offer, &opening, first)?;
    keeper.chase(&mut session.field);
    let mut disc =
        menu_gpu::disc_front(offer.title(), options.language.as_deref(), &mut report);
    let mut player = if testing {
        Player::default()
    } else {
        picks::player()
    };
    if let Some(shell) = &mut disc {
        menu_gpu::tag(shell, &player, offer.title());
    }
    let mut world = load_world(&session)?;
    if let Some(shell) = &disc {
        world.pages = Some(menu_gpu::Pages::new(shell).ok_or("out of memory for the menu")?);
    }
    report.push(format!(
        "loaded in {:.0} ms, speed plans {:.0} ms",
        session.took.0, session.took.1
    ));
    // A test file: a number of ticks whose sound is written to a file instead of played.
    let mix: Option<u32> = std::fs::read_to_string("romfs:/mix")
        .ok()
        .and_then(|ticks| ticks.trim().parse().ok());
    let mut audio = sound::Audio::open(root, mix.is_some());
    report.push(audio.line().to_owned());
    report.extend(audio.music_line());
    report.extend(audio.load(&mut session));
    apply_options(&options, &mut session, &mut audio);
    if let Some(ticks) = mix {
        report.push(audio.mix_test(&mut session, ticks)?);
    }
    report.extend(machine::memory());
    if offer.tuning.0.is_empty() {
        report.push("no weapon-mods.txt values: the disc's own weapon numbers".to_owned());
    }
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    println!("\x1b[2J\x1b[H{}", report.join("\n"));
    let sound = audio.line().to_owned();
    println!("{sound}");
    println!("\n{}", menu_help(testing));
    println!(
        "version {VERSION}, PC {}",
        if link.connected() {
            "listening"
        } else {
            "not listening"
        }
    );
    link.line(&format!("== race {VERSION} =="));
    link.line(&sound);
    for line in &report {
        link.line(line);
    }
    link.save();
    let mut reloads: u32 = std::fs::read_to_string("romfs:/reload")
        .ok()
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0);
    // A test file starts the figures by itself; a number in it shortens the passes.
    let asked = std::fs::read_to_string("romfs:/figures").ok();
    let figures = asked.is_some();
    let pass_ticks = asked
        .and_then(|ticks| ticks.trim().parse().ok())
        .unwrap_or(PASS_TICKS);
    if std::fs::metadata("romfs:/serial").is_err() && !screen.overlapped() {
        return Err("no memory for a second command buffer".to_owned());
    }
    let mut last = now();
    let mut owed = 0.0_f64;
    let tick_seconds = f64::from(TICK_SECONDS);
    let mut frames = 0_u32;
    let mut line = String::new();
    let mut meter = meter::Meter::default();
    let mut races = figures::Races::default();
    let mut pass = figures.then(|| {
        fly_itself(&mut session);
        Pass {
            plans: variant::plans(),
            at: 0,
            ticks: 0,
            meter: meter::Meter::default(),
            results: Vec::new(),
        }
    });
    last = now();
    let mut frame = meter::Frame::default();
    let mut shown = Vec::new();
    // Pictures of the learning message given to the screen so far.
    let mut said = 0_u32;
    // A test file: every race started flies itself, to reach its result.
    let autopilot = std::fs::metadata("romfs:/autopilot").is_ok();
    // The menu, over the grid of what is loaded. A test file that runs the race skips it.
    let mut menu = if figures
        || ["romfs:/fly", "romfs:/still"]
            .iter()
            .any(|file| std::fs::metadata(file).is_ok())
    {
        None
    } else {
        // Asked only of someone at the console: never of a run a marker file drives.
        let ask = !testing && !autopilot && mix.is_none() && !compare;
        Some(front(
            &offer,
            (&locks, &keeper.store()),
            &session,
            disc.as_ref(),
            &options,
            (&player, ask),
        )?)
    };
    // Where the player is: the steps are shared with the other port.
    let mut flow = match menu {
        Some(_) => Flow::default(),
        None => Flow::at(Step::Race),
    };
    let mut menu_input = Input::default();
    // `RACE CAMPAIGN`'s screens while they are up, and the cell a campaign race was taken from.
    let mut campaign: Option<campaign::Screens> = None;
    // `Track Creation` and `Team Selection` between START and the race.
    let mut racebox: Option<racebox::RaceBox> = None;
    if n3ds_drive::menu::pages_pick_circuit_and_team(offer.title())
        && disc.is_some()
        && !racebox::converted()
    {
        link.line(
            "the data holds no Track Select: convert it again; the RACE page picks circuit and team",
        );
    }
    let mut grid_cell: Option<String> = None;
    // The disc's results screens over a finished race.
    let mut board: Option<Finished> = None;
    let mut pages = finished::read_pages(&offer, disc.as_ref(), &mut |line| link.line(line));
    // The disc's pause page, where the data folder has the menu's extract.
    let mut disc_pause: Option<(Pause, Naming)> = None;
    let mut view_pick = ViewPick::new(options.graphics.camera_view);
    let mut touched = now();
    // A test file runs ticks before the first frame: `fly_test`.
    if let Ok(asked) = std::fs::read_to_string("romfs:/fly") {
        fly_test(&mut session, &asked);
        last = now();
    }
    // Test files: the race stands still after `fly`, and the 3D slider is forced.
    let still = std::fs::metadata("romfs:/still").is_ok();
    let depth: Option<f32> = std::fs::read_to_string("romfs:/depth")
        .ok()
        .and_then(|depth| depth.trim().parse().ok());
    // Test files: every picture is this many ticks after the last, whatever it took, and a
    // figures pass writes what each picture took to `trace.tsv`.
    let step: Option<u32> = std::fs::read_to_string("romfs:/step")
        .ok()
        .and_then(|step| step.trim().parse().ok());
    let mut trace = std::fs::metadata("romfs:/trace")
        .is_ok()
        .then(|| meter::TRACE_HEAD.to_owned());
    // A test file: one of the benchmark's changes, held.
    let fixed = std::fs::read_to_string("romfs:/variant")
        .ok()
        .and_then(|name| Variant::named(&name))
        .filter(|&v| v != Variant::Low16 || screen.make_low())
        .unwrap_or(Variant::Now);
    let twice = std::fs::metadata("romfs:/twice").is_ok();
    let ticks_a_second = f64::from(ctru_sys::SYSCLOCK_ARM11);
    while apt.main_loop() {
        // SAFETY: reads the slider's position, 0 to 1.
        let slider = unsafe { ctru_sys::osGet3DSliderState() };
        // A figures pass chooses the eyes itself, unless the test file does.
        let slider = depth.unwrap_or(
            pass.as_ref()
                .map_or(slider, |pass| pass.plans[pass.at].slider),
        );
        let plan = pass.as_ref().map(|pass| pass.plans[pass.at]);
        world.variant = plan.map_or(fixed, |plan| plan.variant);
        world.twice = plan.map_or(twice, |plan| plan.twice);
        screen.bench = gpu::Bench {
            tiny: world.variant == Variant::Vertex,
            low: world.variant == Variant::Low16,
            early: world.variant == Variant::Early,
        };

        // Fixed ticks: a late frame runs two, never a longer one.
        let at = now();
        hid.scan_input();
        let down = hid.keys_down();
        let finished = session.field.race.core.results().is_some();
        if finished {
            flow.finished();
        }
        if menu.is_none() && pass.is_none() && session.field.race.core.sim.finished() {
            for line in keeper.file(&mut session.field) {
                link.line(&line);
            }
        }
        let disc_screens = finished::has(disc.as_ref(), pages.as_ref());
        let mut command = None;
        if menu.is_none() && !finished && down.contains(KeyPad::SELECT) {
            session.look_from(session.views.picked().next());
        }
        let mut start = None;
        let mut begun = false;
        let mut relanguaged = None;
        let mut cell_race = None;
        if let Some(screens) = &mut campaign {
            if down.contains(KeyPad::START) {
                if let Some(screens) = campaign.take() {
                    for line in screens.close(&mut keeper, &mut world.pages) {
                        link.line(&line);
                    }
                }
                break;
            }
            menu_input.begin_frame(menu_held(hid.keys_held()));
            if !hid.keys_held().is_empty() {
                touched = at;
            }
            let outcome = match (&menu, &disc) {
                (Some(shown_menu), Some(shell)) => {
                    let hull_of = |team: &str| shown_menu.hull_shown(team);
                    let host = campaign::Host {
                        shell,
                        offer: &offer,
                        pick: shown_menu.pick(),
                        keeper: &keeper,
                        hull_of: &hull_of,
                    };
                    let (asked, mut lines) =
                        screens.update(&mut menu_input, &host, &mut world.pages);
                    if matches!(asked, Asked::Stay) {
                        lines.extend(screens.turn_ship(&host, &mut screen));
                    }
                    for line in lines {
                        link.line(&line);
                    }
                    asked
                }
                _ => Asked::Closed,
            };
            if let Asked::Browsed(team) = &outcome
                && let Some(shown_menu) = &mut menu
            {
                shown_menu.pick_team(team);
            }
            if !matches!(outcome, Asked::Stay | Asked::Browsed(_))
                && let Some(screens) = campaign.take()
            {
                // The screens go with their ship, which the last picture may still read.
                screen.settle();
                for line in screens.close(&mut keeper, &mut world.pages) {
                    link.line(&line);
                }
            }
            if let Asked::Race {
                cell,
                difficulty,
                team,
            } = outcome
            {
                if let (Some(team), Some(shown_menu)) = (team, &mut menu) {
                    shown_menu.pick_team(&team);
                }
                let pick = menu.as_ref().map_or(&session.pick, Front::pick);
                match cell_choice(pick, &offer, &cell, difficulty) {
                    Ok(race) => {
                        grid_cell = Some(cell.name.clone());
                        start = Some(pick.clone());
                        cell_race = Some(race);
                        flow.press(Press::Start);
                    }
                    Err(error) => link.line(&error),
                }
            }
        } else if let Some(pages_up) = &mut racebox {
            if down.contains(KeyPad::START) {
                break;
            }
            menu_input.begin_frame(menu_held(hid.keys_held()));
            if !hid.keys_held().is_empty() {
                touched = at;
            }
            let asked = match (&mut menu, &disc) {
                (Some(shown_menu), Some(shell)) => {
                    let host = racebox::Host {
                        shell,
                        offer: &offer,
                        locks: &locks,
                        keeper: &keeper,
                    };
                    let (asked, mut lines) = pages_up.update(
                        &mut menu_input,
                        &host,
                        shown_menu,
                        &mut screen,
                        &mut world.pages,
                    );
                    if matches!(asked, racebox::Asked::Stay) {
                        lines.extend(pages_up.show(&host, &mut screen, &mut world.pages));
                    }
                    for line in lines {
                        link.line(&line);
                    }
                    asked
                }
                _ => racebox::Asked::Closed,
            };
            if !matches!(asked, racebox::Asked::Stay)
                && let Some(pages_up) = racebox.take()
            {
                // The pages go with their pictures, which the last one may still read.
                screen.settle();
                pages_up.close(&mut world.pages);
                if let Some(shown_menu) = &menu {
                    if !testing {
                        picks::keep(shown_menu.pick(), &options);
                    }
                    if matches!(asked, racebox::Asked::Race) {
                        start = Some(shown_menu.pick().clone());
                        grid_cell = None;
                        flow.press(Press::Start);
                    }
                }
            }
        } else if let Some(shown_menu) = &mut menu {
            let naming = shown_menu.naming().is_open();
            if down.contains(KeyPad::START) && !naming {
                break;
            }
            let mut held = menu_held(hid.keys_held());
            // A prompt takes START as the desktop's does; on the menu it leaves the program.
            if naming && hid.keys_held().contains(KeyPad::START) {
                held |= Button::Start.bit();
            }
            menu_input.begin_frame(held);
            let face = disc
                .as_ref()
                .and_then(|shell| n3ds_drive::licences::face(&shell.atlases, shell.body_role));
            start = shown_menu.update(
                &mut menu_input,
                face.unwrap_or(&session.field.hud.default_font),
            );
            if let Some(changed) = shown_menu.take_language() {
                relanguaged = Some((changed, shown_menu.menu_mut().trail()));
            }
            if let Some(changed) = shown_menu.take_player() {
                player = changed;
                if let Some(shell) = &mut disc {
                    menu_gpu::tag(shell, &player, offer.title());
                }
                if !testing {
                    picks::keep_player(&player);
                }
            }
            if let Some(changed) = shown_menu.take_options() {
                options = changed;
                // A volume changed in the menu is heard in the menu.
                audio.set_mix(&options.audio);
                if !testing {
                    picks::keep(&session.pick, &options);
                }
            }
            // START leads through the disc's pages to the race, where the data holds them.
            if start.is_some()
                && n3ds_drive::menu::pages_pick_circuit_and_team(offer.title())
                && racebox::converted()
                && let Some(shell) = &disc
            {
                let host = racebox::Host {
                    shell,
                    offer: &offer,
                    locks: &locks,
                    keeper: &keeper,
                };
                match racebox::RaceBox::open(&host, shown_menu, &mut world.pages) {
                    Ok((mut opened, lines)) => {
                        start = None;
                        for line in lines {
                            link.line(&line);
                        }
                        for line in opened.show(&host, &mut screen, &mut world.pages) {
                            link.line(&line);
                        }
                        racebox = Some(opened);
                        for line in machine::memory() {
                            link.line(&line);
                        }
                    }
                    Err(error) => link.line(&error),
                }
                link.save();
            }
            if start.is_some() {
                flow.press(Press::Start);
                grid_cell = None;
            }
            if shown_menu.take_campaign()
                && let Some(shell) = &disc
            {
                match campaign::Screens::open(
                    shell,
                    &keeper,
                    &offer,
                    shown_menu.pick(),
                    None,
                    &mut world.pages,
                ) {
                    Ok((screens, lines)) => {
                        campaign = Some(screens);
                        for line in lines {
                            link.line(&line);
                        }
                        for line in machine::memory() {
                            link.line(&line);
                        }
                    }
                    Err(error) => {
                        println!("{error}");
                        link.line(&error);
                    }
                }
                link.save();
                menu_input.begin_frame(menu_held(hid.keys_held()));
                touched = at;
            }
            if !hid.keys_held().is_empty() {
                touched = at;
            }
            let idle = ms((at - touched) as f64) >= IDLE_SECONDS * 1e3;
            if testing && ((down.contains(KeyPad::Y) && !naming) || idle) {
                menu = None;
                flow.press(Press::Start);
                flow.loaded();
                fly_itself(&mut session);
                begun = true;
                pass = Some(Pass {
                    plans: variant::plans(),
                    at: 0,
                    ticks: 0,
                    meter: meter::Meter::default(),
                    results: Vec::new(),
                });
            }
        } else if !session.ready() && pass.is_none() {
            // The race has not started: nothing to pause or restart.
        } else if down.contains(KeyPad::START) && pass.is_some() {
            break;
        } else if flow.step() == Step::Results {
            // The disc's results pages take their presses below.
            if !disc_screens {
                if down.contains(KeyPad::START) {
                    command = flow.press(Press::Start);
                } else if down.contains(KeyPad::A) {
                    command = flow.press(Press::Confirm);
                }
            }
        } else if down.contains(KeyPad::START) && disc_pause.is_none() {
            command = flow.press(Press::Start);
            if command == Some(Command::Pause)
                && let Some(shell) = &disc
            {
                let mode = session.field.race.core.sim.world.mode().name();
                disc_pause = shell::pause_menu(
                    n3ds_drive::menu::SUPPORT,
                    &shell.strings,
                    shell.title,
                    mode,
                )
                .ok()
                .map(|menu| {
                    let naming = naming(&player, shell.names.clone());
                    let screens = shell
                        .title
                        .pause_menu
                        .and_then(|table| shell.pause_screens.for_mode(table, mode));
                    let (pause, taken) = Pause::open(
                        menu,
                        &mut options,
                        &mut view_pick,
                        session.views.picked(),
                    );
                    if taken && !testing {
                        picks::keep(&session.pick, &options);
                    }
                    (pause.with_screens(screens), naming)
                });
                // What is held as START is pressed is not a press on the page.
                menu_input.begin_frame(menu_held(hid.keys_held()));
            }
        } else if let (true, Some((page, naming)), Some(shell)) =
            (flow.paused(), &mut disc_pause, &mut disc)
        {
            let keys = hid.keys_held();
            let mut held = menu_held(keys);
            // The delete the name prompt names.
            if naming.is_open() && keys.contains(KeyPad::Y) {
                held |= Button::Square.bit();
            }
            menu_input.begin_frame(held);
            let asked = page.update(
                &mut menu_input,
                down.contains(KeyPad::START),
                naming,
                &mut options,
                shell.title,
                &shell.strings,
            );
            if asked.changed {
                audio.set_mix(&options.audio);
                let mix = &options.audio;
                link.line(&format!(
                    "mix: music {} sfx {} speech {} order {}",
                    mix.music_volume, mix.sfx_volume, mix.speech_volume, mix.music_order
                ));
            }
            if let Some(changed) = naming.take_changed() {
                player = changed;
                menu_gpu::tag(shell, &player, offer.title());
                if !testing {
                    picks::keep_player(&player);
                }
            }
            if asked.write && !testing {
                picks::keep(&session.pick, &options);
            }
            if asked.restart {
                command = flow.choose(flow::Pause::Restart);
            } else if asked.quit {
                command = flow.choose(flow::Pause::Quit);
            } else if asked.resume {
                command = flow.press(Press::Back);
            }
        } else if flow.paused() {
            let press = [
                (KeyPad::DPAD_UP | KeyPad::CPAD_UP, Press::Up),
                (KeyPad::DPAD_DOWN | KeyPad::CPAD_DOWN, Press::Down),
                (KeyPad::B, Press::Back),
                (KeyPad::A, Press::Confirm),
            ]
            .into_iter()
            .find(|&(keys, _)| down.intersects(keys));
            if let Some((_, press)) = press {
                command = flow.press(press);
            }
        }
        if !flow.paused()
            && let Some((mut page, _)) = disc_pause.take()
            && page.take_unwritten()
            && !testing
        {
            picks::keep(&session.pick, &options);
        }
        // A write can take 200 ms: only where the race stands still.
        if menu.is_none()
            && (flow.paused() || finished || command == Some(Command::Leave))
            && let Some(view) = view_pick.taken(session.views.picked())
        {
            options.graphics.camera_view = view;
            if !testing {
                picks::keep(&session.pick, &options);
            }
        }
        if let Some(shell) = &disc
            && flow.step() == Step::Results
            && menu.is_none()
            && pass.is_none()
            && disc_screens
        {
            menu_input.begin_frame(menu_held(hid.keys_held()));
            match &mut board {
                // What is held as the line is crossed is not a press on the table.
                None => board = Some(Finished::of(&session.field, shell, pages.as_ref())),
                Some(shown) => {
                    shown.advance((ms((at - last) as f64) / 1e3) as f32);
                    let pressed = down.contains(KeyPad::START);
                    let chosen = shown.press(&session.field, shell, &mut menu_input, pressed);
                    if chosen.again {
                        command = Some(flow.again());
                    } else if chosen.leave {
                        command = Some(flow.leave());
                    } else if chosen.next {
                        // The race starts as one picked in the menu does.
                        flow.again();
                        if let Some(leg) = session.field.next_leg() {
                            cell_race = Some(leg);
                            start = Some(session.pick.clone());
                        } else {
                            let shown = locks.offer(&offer, &keeper.store(), &session.pick.class);
                            start = Some(finished::next(&shown, &session.pick));
                        }
                    }
                }
            }
        } else {
            board = None;
        }
        if let Some((changed, trail)) = relanguaged {
            // The disc's pages, faces and words again in the new language, the player left
            // standing on the row.
            options = changed;
            if !testing {
                picks::keep(&session.pick, &options);
            }
            offer = self::offer(root, options.language.as_deref())?;
            let mut lines = Vec::new();
            world.pages = None;
            disc = menu_gpu::disc_front(offer.title(), options.language.as_deref(), &mut lines);
            if let Some(shell) = &mut disc {
                menu_gpu::tag(shell, &player, offer.title());
                world.pages =
                    Some(menu_gpu::Pages::new(shell).ok_or("out of memory for the menu")?);
            }
            for line in &lines {
                link.line(line);
            }
            pages = finished::read_pages(&offer, disc.as_ref(), &mut |line| link.line(line));
            let mut shown_menu = front(
                &offer,
                (&locks, &keeper.store()),
                &session,
                disc.as_ref(),
                &options,
                (&player, false),
            )?;
            shown_menu.menu_mut().restore_trail(&trail);
            menu = Some(shown_menu);
            (last, owed) = (now(), 0.0);
        }
        let restart = command == Some(Command::Restart);
        let open_menu = command == Some(Command::Leave);
        let mut passed = (at - last) as f64 / ticks_a_second;
        last = at;
        if begun {
            (last, owed, passed) = (now(), 0.0, tick_seconds);
        }
        if open_menu {
            for line in keeper.file(&mut session.field) {
                link.line(&line);
            }
            // What A opens the menu with is not the menu's press.
            menu_input.begin_frame(menu_held(hid.keys_held()));
            menu = Some(front(
                &offer,
                (&locks, &keeper.store()),
                &session,
                disc.as_ref(),
                &options,
                (&player, false),
            )?);
            touched = at;
            println!("\x1b[2J\x1b[H{sound}\n{}", menu_help(testing));
            shown.clear();
            // RETURN TO GRID: the screens again, on the cell that was flown.
            if let (Some(cell), Some(shell)) = (grid_cell.take(), &disc) {
                let pick = menu.as_ref().map_or(&session.pick, Front::pick);
                match campaign::Screens::open(
                    shell,
                    &keeper,
                    &offer,
                    pick,
                    Some(&cell),
                    &mut world.pages,
                ) {
                    Ok((screens, _)) => campaign = Some(screens),
                    Err(error) => link.line(&error),
                }
            }
        }
        let started = start.is_some();
        let fresh = started || restart;
        let mut restart = restart;
        if let Some(pick) = start {
            if let Some(changed) = menu.as_mut().and_then(|menu| menu.flush_options()) {
                options = changed;
            }
            menu = None;
            if !testing {
                picks::keep(&pick, &options);
            }
            let other = cell_race.is_some()
                || session.choice.cell.is_some()
                || pick != session.pick
                || offer.language != session.language;
            // A race that has run starts again; an untouched grid is the race itself.
            restart = other || session.field.race.core.sim.world.tick > 0;
            if other {
                println!("\x1b[2J\x1b[Hloading...");
                audio.stop();
                let mut race = cell_race.take().unwrap_or_else(|| choice(&pick, &offer));
                if race.later_leg() {
                    dealer.again(&mut race, now());
                } else {
                    dealer.start(&mut race, now());
                }
                session = Session::of(&offer, &pick, race)?;
                keeper.chase(&mut session.field);
                let pages = world.pages.take();
                world = screen.loading(|| {
                    drop(world);
                    load_world(&session)
                })?;
                world.pages = pages;
                restart = false;
                for line in audio.load(&mut session) {
                    link.line(&line);
                }
                link.line(&format!(
                    "{pick:?}: loaded in {:.0} ms, speed plans {:.0} ms",
                    session.took.0, session.took.1
                ));
                for line in machine::memory() {
                    link.line(&line);
                }
                link.save();
                println!("\x1b[2J");
                shown.clear();
                (last, owed, passed) = (now(), 0.0, tick_seconds);
            }
        }
        if restart {
            link.save();
            println!("\x1b[2J\x1b[Hloading...");
            audio.stop();
            let mut race = session.choice.clone();
            // A race started from the menu is a new one; RESTART RACE and RACE AGAIN keep
            // the field.
            if started {
                dealer.start(&mut race, now());
            } else {
                dealer.again(&mut race, now());
            }
            session = Session::of(&offer, &session.pick.clone(), race)?;
            keeper.chase(&mut session.field);
            for line in audio.load(&mut session) {
                link.line(&line);
            }
            println!("\x1b[2J");
            shown.clear();
            (last, owed, passed) = (now(), 0.0, tick_seconds);
        }
        if fresh {
            link.line(&format!(
                "race {} seed {} roster {}",
                session.choice.track,
                session.choice.seed,
                session.choice.roster()
            ));
            link.save();
            // The finished race's screen is not over the new one's first picture.
            board = None;
            apply_options(&options, &mut session, &mut audio);
            view_pick = ViewPick::new(options.graphics.camera_view);
            flow.loaded();
            // In a build that carries its data, ZL held as a race begins runs it silent.
            let off = root.starts_with("romfs:") && hid.keys_held().contains(KeyPad::ZL);
            audio.begin(off, &mut session);
        }
        if fresh && autopilot {
            if !test_records {
                session.field.leave_no_record();
            }
            session.field.race.core.sim.set_autopilot(true);
        }
        let (x, y) = hid.circlepad_position();
        let pad = Pad {
            held: held(hid.keys_held()),
            x,
            y,
        };
        frame.whole = (passed * 1e3) as f32;
        if (passed - tick_seconds).abs() < 0.002 {
            passed = tick_seconds;
        }
        owed = step.map_or(owed + passed, |step| f64::from(step) * tick_seconds);
        // This project's driver has the circuit to learn before the first tick: a picture
        // saying so goes up first.
        let learning = menu.is_none() && pass.is_none() && !session.ready();
        // A paused race is owed nothing when it goes on.
        if learning || flow.paused() || menu.is_some() || still {
            owed = 0.0;
        }
        audio.follow(flow.paused(), menu.is_some(), &session);
        let steps = flow.take_log();
        for step in &steps {
            link.line(&format!("flow {step:?}"));
        }
        if !steps.is_empty() {
            link.save();
        }
        let before = now();
        let mut ran = 0;
        while owed >= tick_seconds - 1e-9 && ran < MOST_TICKS {
            session.tick(pad);
            audio.tick(&mut session);
            owed -= tick_seconds;
            ran += 1;
            // What `check`'s `hash` prints for the same race, for comparing the two.
            if autopilot && session.field.race.core.sim.world.tick == 1800 {
                link.line(&format!("tick 1800 state hash {:016x}", session.field.hash()));
                if let Some(figures) = audio.figures() {
                    link.line(&figures);
                    report.push(figures);
                }
                link.save();
            }
        }
        if owed > tick_seconds {
            owed = 0.0;
        }
        frame.late = ran > 1;
        frame.sim = ms((now() - before) as f64) as f32;

        let before = now();
        // The scenery's clock is the race's own tick.
        let clock = session.field.race.core.sim.world.tick as f32 * TICK_SECONDS;
        world.circuit.animate(clock);
        world.weapons.animate(clock);
        world.circuit.pad_colours.clear();
        if session.weapons {
            let ready = oag_mesh::weapon_pad::ready_colour(clock);
            let left = session.field.race.core.sim.weapon_pad_refresh_left();
            world.circuit.pad_colours.extend(left.iter().map(|&left| {
                if left <= 0.0 {
                    ready
                } else {
                    oag_mesh::weapon_pad::COOLDOWN_COLOUR
                }
            }));
        }
        let seen = world.visible(&session);
        let casting = now();
        world.cast_shadows(&session, &seen);
        let shadowed = ms((now() - casting) as f64);
        let flaming = now();
        world
            .flame
            .lay(&session.field.race, &session.view().0, &seen.craft);
        let flamed = ms((now() - flaming) as f64);
        frame.fx = flamed as f32;
        let strings = &session.field.hud.strings;
        let mut listed = None;
        if learning {
            listed = disc.as_ref().and_then(menu_gpu::learning_page);
        } else if let (Some(screens), Some(shell)) = (&campaign, &mut disc) {
            listed = screens.list(shell);
        } else if let (Some(pages_up), Some(shell)) = (&racebox, &mut disc) {
            listed = pages_up.list(shell);
        } else if let (Some(shown_menu), Some(shell)) = (&mut menu, &mut disc) {
            listed = menu_gpu::page(shown_menu, shell);
        } else if let (true, Some((page, naming)), Some(shell)) =
            (flow.paused(), &mut disc_pause, &mut disc)
        {
            listed = menu_gpu::pause_page(page, shell);
            if let Some(list) = &mut listed {
                list.extend(naming.draw(&shell.skin));
            }
        } else if let (Some(shown), Some(shell)) = (&board, &mut disc) {
            listed = shown.list(shell);
        }
        let overlay: Option<Overlay> = if listed.is_some() {
            None
        } else if learning {
            Some(screens::learning(strings))
        } else if let Some(shown_menu) = &menu {
            let face = &session.field.hud.default_font;
            Some(shown_menu.overlay(&|text| oag_ui::font::measure(face, text)))
        } else if flow.paused() {
            Some(screens::pause(strings, flow.row()))
        } else {
            session
                .field
                .race
                .core
                .results()
                .map(|board| screens::result(strings, board, &session.field.teams))
        };
        frame.shadow = shadowed as f32;
        let laying = now();
        world
            .hud
            .lay(
                &session.field,
                overlay.as_ref(),
                menu.is_some() || learning || board.is_some(),
            );
        world.page_up = listed.is_some();
        if let (Some(list), Some(shell), Some(pages)) = (&listed, &disc, &mut world.pages) {
            pages.lay(shell, list);
        }
        frame.hud = ms((now() - laying) as f64) as f32;
        frame.cull = ms((now() - before) as f64) as f32;
        screen.begin_frame(true);
        let ship = match &mut campaign {
            Some(screens) => screens.ship(),
            None => racebox.as_mut().and_then(racebox::RaceBox::ship),
        };
        world.draw(&mut screen, &session, &seen, slider, ship);
        let (processing, drawing, _) = screen.end_frame(true);
        (frame.cpu, frame.gpu) = (processing, drawing);
        (frame.gpu_wait, frame.vblank_wait) = screen.waited();
        frames += 1;
        // The second picture: the first has then been shown.
        said = if learning { said + 1 } else { 0 };
        if said == 2 {
            screen.settle();
            flush_and_wait();
            if let Some(why) = session.learn() {
                link.line(&format!("the speed plans were not saved: {why}"));
            }
            link.line(&format!(
                "{:?}: speed plans {:.0} ms",
                session.pick, session.took.1
            ));
            link.save();
            said = 0;
            (last, owed) = (now(), 0.0);
        }
        // A test file: every second the pictures are dropped and loaded again, as many
        // times as it says, to see that all is given back.
        if frames % 60 == 30 && reloads > 0 {
            reloads -= 1;
            let pages = world.pages.take();
            world = screen.loading(|| {
                drop(world);
                load_world(&session)
            })?;
            world.pages = pages;
            report.extend(machine::memory());
            for line in machine::memory() {
                link.line(&line);
            }
        }

        // The lower screen, the PC and the card; timed into the next frame's line.
        let before = now();
        meter.add(frame);
        let racing = menu.is_none() && !flow.paused() && pass.is_none();
        if let Some(block) = races.frame(&session, &frame, racing, &audio) {
            for line in &block {
                link.line(line);
            }
            link.save();
        }
        let me = session.field.race.core.player_slot();
        let what = || {
            let world_ = &session.field.race.core.sim.world;
            let (calls, triangles) = world.weigh(&seen);
            let (fx_calls, fx_triangles) = world.flame.weight();
            format!(
                "tick {} eyes {} slider {slider:.2} pos {}/{} craft {} draws {calls} triangles {triangles} fx {fx_calls} {fx_triangles} v {VERSION}",
                world_.tick,
                if slider > 0.0 { 2 } else { 1 },
                session.field.race.core.places()[me],
                world_.ship_count,
                seen.craft.len(),
            )
        };
        if meter.frames() >= 60 {
            let figures = meter.take();
            link.line(&format!("{} {figures}", what()));
            line.clone_from(&figures);
            report.push(format!("frame {frames} {}: {figures}", what()));
            if let Some(figures) = audio.figures() {
                link.line(&figures);
                report.push(figures);
            }
        }
        if frames % 12 == 3 && menu.is_none() {
            let state = format!(
                "slider {slider:.2} eyes {} v {VERSION}",
                if slider > 0.0 { 2 } else { 1 }
            );
            hud(&session, &line, &state, world.weigh(&seen), &mut shown);
            // SAFETY: the screens are open. The console's text is in cached memory.
            unsafe { ctru_sys::gfxFlushBuffers() };
        }
        if down.contains(KeyPad::ZR) {
            screen.settle();
            link.shot();
            if still {
                // Both eyes as the GPU left them, for comparing two builds.
                for eye in 0..2 {
                    let name = format!("sdmc:/oag-n3ds/eye-{eye}.raw");
                    std::fs::write(name, screen.pixels(eye)).ok();
                }
                link.save();
            }
        }
        frame.text = ms((now() - before) as f64) as f32;

        if let Some(trace) = &mut trace {
            frame.trace(session.field.race.core.sim.world.tick, trace);
        }

        let Some(passing) = &mut pass else { continue };
        passing.meter.add(frame);
        passing.ticks += ran;
        let done = session.field.race.core.sim.world.race[me].lap > 1;
        if !done && passing.ticks < pass_ticks {
            continue;
        }
        let plan = passing.plans[passing.at];
        let eyes = if slider > 0.0 { 2 } else { 1 };
        let result = format!(
            "PASS {} {eyes} eye(s){}, {} ticks, {} frames, lap done {done}: {}",
            plan.variant.name(),
            if plan.twice { " recorded twice" } else { "" },
            passing.ticks,
            passing.meter.frames(),
            passing.meter.take()
        );
        link.line(&result);
        link.save();
        if let Some(trace) = trace.take() {
            std::fs::write(TRACE, trace).ok();
        }
        passing.results.push(result);
        passing.at += 1;
        passing.ticks = 0;
        // A variant there is no video memory for is left out, and said.
        while passing.at < passing.plans.len()
            && passing.plans[passing.at].variant == Variant::Low16
            && !screen.make_low()
        {
            let result = "PASS low16: no video memory for its targets".to_owned();
            link.line(&result);
            passing.results.push(result);
            passing.at += 1;
        }
        if passing.at == passing.plans.len() {
            break;
        }
        println!("\x1b[2J\x1b[Hloading the next pass...");
        audio.stop();
        session = Session::new(&offer, &session.pick.clone())?;
        for line in audio.load(&mut session) {
            link.line(&line);
        }
        fly_itself(&mut session);
        println!("\x1b[2J");
        shown.clear();
        (last, owed) = (now(), 0.0);
    }
    let in_pass = pass.is_some();
    if let Some(passing) = pass {
        for _ in 0..3 {
            link.line(&records::save_test());
        }
        link.line("figures DONE");
        link.save();
        println!(
            "\x1b[2J\x1b[H{}\n\nDONE - START quits",
            passing.results.join("\n\n")
        );
        while apt.main_loop() {
            hid.scan_input();
            if hid.keys_down().contains(KeyPad::START) {
                break;
            }
            flush_and_wait();
        }
    }
    // Closed from the HOME menu or by the power button in a race: a leave, as the desktop's
    // window closing is.
    if menu.is_none() && !in_pass {
        report.extend(keeper.file(&mut session.field));
    }
    // The same for a row changed on a page the program was closed from.
    if let Some(changed) = menu.as_mut().and_then(|menu| menu.flush_options())
        && !testing
    {
        picks::keep(&session.pick, &changed);
    }
    for line in keeper.settle() {
        link.line(&line);
        report.push(line);
    }
    report.extend(audio.figures());
    link.close();
    std::fs::write(REPORT, report.join("\n") + "\n").ok();
    Ok(())
}

/// The folder of the card to play, through the launcher where it holds several, then the
/// program on it.
fn start(apt: &Apt, hid: &mut Hid, link: &mut link::Link, base: &str) -> Result<(), String> {
    let Some(mut screen) = gpu::Gpu::new(0x20_0000) else {
        return Err("citro3d did not start".to_owned());
    };
    let found = folders::scan(base);
    let root = match found.as_slice() {
        [] => base.to_string(),
        [only] => only.path.clone(),
        _ => match launcher::choose(apt, hid, &mut screen, link, &found)? {
            Some(at) => found[at].path.clone(),
            None => return Ok(()),
        },
    };
    std::env::set_current_dir(&root).ok();
    run(apt, hid, link, screen, &root)
}

fn main() {
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.bottom_screen.borrow_mut());
    machine::set_fast(true);
    oag_physics::tick_span::install(short_now);
    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    // SAFETY: mounts the `.3dsx`'s own file system; the name is static.
    unsafe {
        let _ = ctru_sys::romfsMountSelf(c"romfs".as_ptr());
    };
    let base = if !folders::scan("romfs:/").is_empty() {
        "romfs:/"
    } else {
        "sdmc:/oag-n3ds/"
    };
    let mut link = link::Link::open();
    if let Err(why) = start(&apt, &mut hid, &mut link, base) {
        link.line(&why);
        link.close();
        println!("{why}\nPress START to quit.");
        std::fs::write(REPORT, format!("{why}\n")).ok();
        while apt.main_loop() {
            hid.scan_input();
            if hid.keys_down().contains(KeyPad::START) {
                break;
            }
            gfx.wait_for_vblank();
        }
    }
}
