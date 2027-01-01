//! The race on the 3DS's lower screen: the circuit from above as a line on a map, every craft
//! on it, the field in order and the laps as stops. Drawn by the processor, so the graphics
//! chip has no part in it: the map once, then only what moved.

use oag_core::math::Vec3;
use oag_race::Course;
use oag_raceplay::craft_edges::wrecked;

use crate::field::Field;

mod sheet;
mod style;

use sheet::{Sheet, packed};
use style::LAPS_TOP;
pub use style::Style;

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 240;

/// The room the circuit has: left, top, width and height.
const MAP: [f32; 4] = [14.0, 32.0, 172.0, 164.0];
/// The width of the line, and of the dark edge a stretch above cuts out of the one below it.
const LINE: f32 = 5.0;
const EDGE: f32 = 9.0;
/// Pixels between two points of it, and how many pieces an edge reaches along its own line.
const STEP: f32 = 2.5;
const BACK: usize = 3;
/// The field's rows.
const ROWS_LEFT: usize = 200;
const ROWS_TOP: usize = 36;
const ROW: usize = 20;
/// Ticks between two looks at the rows, and between two at the craft.
const ROWS_EVERY: u64 = 12;
const CRAFT_EVERY: u64 = 2;

/// How the circuit lies on the map.
#[derive(Clone, Copy)]
struct Fit {
    /// Whether it lies on its side, which gives a tall circuit a larger map.
    turned: bool,
    scale: f32,
    middle: [f32; 2],
}

impl Fit {
    fn of(points: &[Vec3]) -> Self {
        let mut low = [f32::MAX; 2];
        let mut high = [f32::MIN; 2];
        for point in points {
            for (axis, value) in [point.x, point.z].into_iter().enumerate() {
                low[axis] = low[axis].min(value);
                high[axis] = high[axis].max(value);
            }
        }
        let size = [0, 1].map(|axis| (high[axis] - low[axis]).max(1.0));
        let room = [MAP[2] - EDGE, MAP[3] - EDGE];
        let upright = (room[0] / size[0]).min(room[1] / size[1]);
        let lying = (room[0] / size[1]).min(room[1] / size[0]);
        Self {
            turned: lying > upright,
            scale: upright.max(lying),
            middle: [0, 1].map(|axis| (low[axis] + high[axis]) * 0.5),
        }
    }

    fn place(self, point: Vec3) -> [f32; 2] {
        let x = (point.x - self.middle[0]) * self.scale;
        let y = (point.z - self.middle[1]) * self.scale;
        let [x, y] = if self.turned { [-y, x] } else { [x, y] };
        [MAP[0] + MAP[2] * 0.5 + x, MAP[1] + MAP[3] * 0.5 + y]
    }
}

/// What a row of the field says.
#[derive(Clone, PartialEq, Default)]
struct Row {
    place: u8,
    team: String,
    note: String,
    own: bool,
    ahead: bool,
}

/// Where the row `index` stands.
fn row_room(index: usize) -> [usize; 4] {
    let top = ROWS_TOP + index * ROW;
    [ROWS_LEFT, top, WIDTH - 12 - ROWS_LEFT, ROW - 1]
}

/// The lower screen of one race.
pub struct Minimap {
    style: Style,
    fit: Fit,
    /// The map without a craft on it, and the picture with them.
    empty: Sheet,
    /// The empty map with every row lit as the own one is.
    lit: Sheet,
    sheet: Sheet,
    /// The columns that changed since they were last taken.
    changed: [bool; WIDTH],
    /// The craft drawn.
    drawn: Vec<[f32; 2]>,
    /// The rows drawn, and what they should say by now.
    rows: Vec<Row>,
    wanted: Vec<Row>,
    laps: Option<(u32, u32)>,
    looked: Option<u64>,
}

impl Minimap {
    /// The map of the circuit `field` races on, or `None` where it has no closed line.
    #[must_use]
    pub fn new(field: &Field, name: &str, style: Style) -> Option<Self> {
        let course = field.race.core.sim.course()?;
        let mut empty = Sheet(vec![packed(style.ground); WIDTH * HEIGHT]);
        style.furnish(
            &mut empty,
            name,
            usize::from(field.race.core.sim.world.ship_count),
        );
        let fit = drawn_map(course, &style, &mut empty);
        let mut lit = empty.clone();
        for index in 0..usize::from(field.race.core.sim.world.ship_count) {
            style.light(&mut lit, row_room(index));
        }
        Some(Self {
            style,
            lit,
            fit,
            sheet: empty.clone(),
            empty,
            changed: [true; WIDTH],
            drawn: Vec::new(),
            rows: Vec::new(),
            wanted: Vec::new(),
            laps: None,
            looked: None,
        })
    }

    /// Draws what moved since the last call.
    pub fn follow(&mut self, field: &Field) {
        let sim = &field.race.core.sim;
        let tick = sim.world.tick;
        let due = |every: u64| self.looked.is_none_or(|last| tick / every != last / every);
        let (craft, rows) = (due(CRAFT_EVERY), due(ROWS_EVERY));
        self.looked = Some(tick);
        if rows {
            self.wanted = rows_of(field);
            self.follow_laps(field);
        }
        self.follow_row();
        if craft {
            self.follow_craft(field);
        }
    }

    /// Every column that changed, in the screen's own order, once.
    pub fn take(&mut self, mut column: impl FnMut(usize, &[u16])) {
        for (x, changed) in self.changed.iter_mut().enumerate() {
            if std::mem::take(changed) {
                column(x, &self.sheet.0[x * HEIGHT..][..HEIGHT]);
            }
        }
    }

    /// Where the craft stand on the picture.
    #[must_use]
    pub fn spots(&self) -> &[[f32; 2]] {
        &self.drawn
    }

    /// What stands beside each craft of the order, and whether that craft is before the own one.
    pub fn notes(&self) -> impl Iterator<Item = (&str, bool)> {
        self.wanted.iter().map(|row| (row.note.as_str(), row.ahead))
    }

    /// Has the whole picture taken again, after something else stood on the screen.
    pub fn renew(&mut self) {
        self.changed = [true; WIDTH];
    }

    fn follow_craft(&mut self, field: &Field) {
        const REACH: f32 = 9.0;
        let core = &field.race.core;
        let own = core.player_slot();
        let places = core.places();
        let world = &core.sim.world;
        for spot in std::mem::take(&mut self.drawn) {
            let [x, y] = spot.map(|value| (value - REACH).max(0.0) as usize);
            let size = REACH as usize * 2 + 2;
            self.sheet.restore(&self.empty, [x, y, size, size]);
            self.changed[x..(x + size).min(WIDTH)].fill(true);
        }
        // The own craft last, over the others.
        let others = (0..usize::from(world.ship_count)).filter(|&slot| slot != own);
        for slot in others.chain([own]) {
            if !world.ships[slot].in_world() || wrecked(true, &core.sim, slot) {
                continue;
            }
            let spot = self.fit.place(world.ships[slot].physics.body.position);
            if slot == own {
                self.sheet.dot(spot, 7.5, self.style.ground);
                self.sheet.dot(spot, 6.0, self.style.paper);
                self.sheet.dot(spot, 2.5, self.style.own);
            } else {
                let ahead = places[slot] < places[own];
                self.sheet.dot(spot, 5.0, self.style.ground);
                self.sheet.dot(spot, 3.5, self.style.side(ahead));
            }
            let first = (spot[0] - REACH).max(0.0) as usize;
            let last = ((spot[0] + REACH).max(0.0) as usize + 1).min(WIDTH);
            if first < last {
                self.changed[first..last].fill(true);
            }
            self.drawn.push(spot);
        }
    }

    /// Draws the first row that says something else than it should. One a call: a row's letters
    /// are the dearest part of the screen, and all eight tend to change together.
    fn follow_row(&mut self) {
        self.rows.resize(self.wanted.len(), Row::default());
        let mut rows = self.wanted.iter().zip(&self.rows);
        let Some(index) = rows.position(|(wanted, drawn)| wanted != drawn) else {
            return;
        };
        let row = &self.wanted[index];
        let room = row_room(index);
        let ground = if row.own { &self.lit } else { &self.empty };
        self.sheet.restore(ground, room);
        self.style.row(&mut self.sheet, room, row);
        self.changed[room[0]..room[0] + room[2]].fill(true);
        self.rows[index].clone_from(row);
    }

    fn follow_laps(&mut self, field: &Field) {
        let readout = field.readout();
        let finished = field.race.core.sim.world.race[field.race.core.player_slot()].finished;
        let lap = match readout.laps {
            laps if finished && laps > 0 => laps + 1,
            _ => readout.lap.max(1),
        };
        let laps = (lap, readout.laps);
        if self.laps == Some(laps) {
            return;
        }
        self.laps = Some(laps);
        self.changed = [true; WIDTH];
        let room = [0, LAPS_TOP, WIDTH, HEIGHT - LAPS_TOP];
        self.sheet.restore(&self.empty, room);
        self.style.laps(&mut self.sheet, laps);
    }
}

/// The circuit's line, seen from above. What lies higher is drawn later and cuts a dark edge
/// out of what it crosses.
fn drawn_map(course: &Course, style: &Style, sheet: &mut Sheet) -> Fit {
    let mut ring: Vec<Vec3> = (0..course.len()).filter_map(|i| course.centre(i)).collect();
    let start = [0, 4].map(|on| ring[(course.start_index() + on) % ring.len()]);
    ring.push(ring[0]);
    let mut ways = vec![ring];
    for branch in course.branches() {
        let ends = [branch.split, branch.merge].map(|index| course.centre(index));
        ways.push(
            (ends[0].into_iter())
                .chain(branch.centres.iter().copied())
                .chain(ends[1])
                .collect(),
        );
    }
    let fit = Fit::of(&ways.concat());
    for way in &mut ways {
        *way = thinned(way, fit);
    }
    let mut pieces: Vec<(usize, usize)> = (ways.iter().enumerate())
        .flat_map(|(way, points)| (1..points.len()).map(move |piece| (way, piece)))
        .collect();
    let height = |&(way, piece): &(usize, usize)| ways[way][piece - 1].y + ways[way][piece].y;
    pieces.sort_by(|a, b| height(a).total_cmp(&height(b)));
    let spot = |way: usize, point: usize| fit.place(ways[way][point]);
    for (way, piece) in pieces {
        sheet.stroke(spot(way, piece - 1), spot(way, piece), EDGE, style.ground);
        // The edge runs over the ends of its own neighbours, which come back. The first way
        // is a ring, so its last piece and its first are neighbours too.
        let last = ways[way].len() - 1;
        for near in (piece + last).saturating_sub(BACK).max(1)..=piece + last + BACK {
            let near = match way {
                0 => (near - 1) % last + 1,
                _ => near.saturating_sub(last).clamp(1, last),
            };
            sheet.stroke(spot(way, near - 1), spot(way, near), LINE, style.track);
        }
    }
    // The ways' ends lie on each other, where an edge had no neighbour to bring back.
    for way in 0..ways.len() {
        for end in [0, ways[way].len() - 1] {
            sheet.dot(spot(way, end), LINE * 0.5, style.track);
        }
    }
    let [here, there] = start.map(|point| fit.place(point));
    let (dx, dy) = (there[0] - here[0], there[1] - here[1]);
    let length = (dx * dx + dy * dy).sqrt().max(1e-3);
    let across = [-dy / length * 6.0, dx / length * 6.0];
    sheet.stroke(
        [here[0] - across[0], here[1] - across[1]],
        [here[0] + across[0], here[1] + across[1]],
        2.5,
        style.paper,
    );
    fit
}

/// The points of `way` that lie [`STEP`] pixels from each other, with both its ends.
fn thinned(way: &[Vec3], fit: Fit) -> Vec<Vec3> {
    let mut kept: Vec<Vec3> = Vec::new();
    for (index, &point) in way.iter().enumerate() {
        let far = kept.last().is_none_or(|&last| {
            let ([ax, ay], [bx, by]) = (fit.place(last), fit.place(point));
            (ax - bx).powi(2) + (ay - by).powi(2) >= STEP * STEP
        });
        if far || index + 1 == way.len() {
            kept.push(point);
        }
    }
    kept
}

/// The field in order: how far each is from the own craft, in seconds at the own speed.
fn rows_of(field: &Field) -> Vec<Row> {
    let core = &field.race.core;
    let world = &core.sim.world;
    let own = core.player_slot();
    let places = core.places();
    // The distance the places go by: on the grid a craft is behind the line, not a lap on.
    let along = |slot: usize| {
        let standing = &world.ships[slot].standing;
        standing.progress?;
        Some(standing.distance(core.sim.course()?))
    };
    let pace = world.ships[own]
        .physics
        .body
        .linear_velocity
        .length()
        .max(20.0);
    let mut slots: Vec<usize> = (0..usize::from(world.ship_count)).collect();
    slots.sort_by_key(|&slot| places[slot]);
    slots
        .into_iter()
        // By rank: on the grid of a short field a place is the grid's own (7th and 8th of two).
        .zip(1..)
        .map(|(slot, place)| {
            let standing = &world.ships[slot].standing;
            let note = if wrecked(true, &core.sim, slot) {
                "OUT".to_owned()
            } else if standing.finished() {
                "FINISHED".to_owned()
            } else if slot == own {
                format!("{:.0} KM/H", field.readout().speed_kmh)
            } else {
                match (along(slot), along(own)) {
                    (Some(other), Some(here)) => format!("{:+.1}", (here - other) / pace),
                    _ => String::new(),
                }
            };
            let team = field.teams.get(slot).map_or("", String::as_str);
            Row {
                place,
                team: team
                    .replace('_', " ")
                    .to_uppercase()
                    .chars()
                    .take(12)
                    .collect(),
                note,
                own: slot == own,
                ahead: places[slot] < places[own],
            }
        })
        .collect()
}
