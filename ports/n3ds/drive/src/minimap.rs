//! The race on the 3DS's lower screen: the circuit from above as a line on a map, every craft
//! on it, the field in order and the laps as stops. Drawn by the processor, so the graphics
//! chip has no part in it: the map once, then only what moved.

use std::fmt::Write as _;

use oag_core::math::Vec3;
use oag_race::Course;
use oag_raceplay::craft_edges::wrecked;
use oag_ui_screens::shell::launcher::theme::{LIGHT, Rgba};

use crate::field::Field;

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 240;

/// The room the circuit has: left, top, width and height.
const MAP: [f32; 4] = [14.0, 32.0, 186.0, 164.0];
/// The width of the line, and of the dark edge a stretch above cuts out of the one below it.
const LINE: f32 = 5.0;
const EDGE: f32 = 9.0;
/// Pixels between two points of it, and how many pieces an edge reaches along its own line.
const STEP: f32 = 2.5;
const BACK: usize = 3;
/// The field's rows.
const ROWS_LEFT: usize = 216;
const ROWS_TOP: usize = 36;
const ROW: usize = 20;
/// The laps' line.
const LAPS_Y: f32 = 218.0;
const LAPS: [f32; 2] = [20.0, 300.0];
/// Ticks between two looks at the rows, and between two at the craft.
const ROWS_EVERY: u64 = 12;
const CRAFT_EVERY: u64 = 2;

const GROUND: Rgba = LIGHT.text;
const PAPER: Rgba = LIGHT.background;
const TRACK: Rgba = LIGHT.line;
const AHEAD: Rgba = LIGHT.tints[0];
const BEHIND: Rgba = LIGHT.tints[1];
const QUIET: Rgba = LIGHT.disabled;

/// A picture in the order the screen's own memory has it: columns, each from the bottom up.
#[derive(Clone)]
struct Sheet(Vec<u16>);

fn at(x: usize, y: usize) -> usize {
    x * HEIGHT + (HEIGHT - 1 - y)
}

fn packed(colour: Rgba) -> u16 {
    let part = |value: f32, most: f32| (value * most + 0.5) as u16;
    part(colour[0], 31.0) << 11 | part(colour[1], 63.0) << 5 | part(colour[2], 31.0)
}

/// `over` on `under`, `share` of 32.
fn mixed(under: u16, over: u16, share: u32) -> u16 {
    // Green apart from red and blue, so that one product takes both.
    let spread = |pixel: u16| (u32::from(pixel) | u32::from(pixel) << 16) & 0x07e0_f81f;
    let (under, over) = (spread(under), spread(over));
    let sum = (under * (32 - share) + over * share) >> 5 & 0x07e0_f81f;
    (sum | sum >> 16) as u16
}

impl Sheet {
    fn dot(&mut self, [x, y]: [f32; 2], radius: f32, colour: Rgba) {
        self.stroke([x, y], [x, y], radius * 2.0, colour);
    }

    /// A line with round ends, its rim smoothed.
    fn stroke(&mut self, from: [f32; 2], to: [f32; 2], width: f32, colour: Rgba) {
        let colour = packed(colour);
        let reach = width * 0.5 + 0.5;
        let along = [to[0] - from[0], to[1] - from[1]];
        let length = (along[0] * along[0] + along[1] * along[1]).max(1e-6);
        let span = |axis: usize, end: usize| {
            let low = (from[axis].min(to[axis]) - reach).floor().max(0.0) as usize;
            let high = (from[axis].max(to[axis]) + reach).ceil().max(0.0) as usize;
            low..high.min(end)
        };
        for x in span(0, WIDTH) {
            for y in span(1, HEIGHT) {
                let off = [x as f32 + 0.5 - from[0], y as f32 + 0.5 - from[1]];
                let t = ((off[0] * along[0] + off[1] * along[1]) / length).clamp(0.0, 1.0);
                let [dx, dy] = [off[0] - along[0] * t, off[1] - along[1] * t];
                let inside = (reach - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                let pixel = &mut self.0[at(x, y)];
                *pixel = mixed(*pixel, colour, (inside * 32.0) as u32);
            }
        }
    }

    fn fill(&mut self, [x, y, w, h]: [usize; 4], colour: Rgba) {
        for x in x..(x + w).min(WIDTH) {
            let end = (y + h).min(HEIGHT);
            self.0[at(x, end - 1)..=at(x, y)].fill(packed(colour));
        }
    }

    /// `text` in the engine's own small letters, `scale` pixels a dot. Gives back where it ends.
    fn text(&mut self, [x, y]: [usize; 2], scale: usize, colour: Rgba, text: &str) -> usize {
        let mut pen = x;
        for letter in text.chars() {
            let rows = oag_ui::font::built_in_rows(letter);
            for (row, bits) in rows.into_iter().enumerate() {
                for column in (0..5).filter(|column| bits >> (4 - column) & 1 == 1) {
                    let place = [pen + column * scale, y + row * scale, scale, scale];
                    self.fill(place, colour);
                }
            }
            pen += 6 * scale;
        }
        pen
    }
}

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

/// The lower screen of one race.
pub struct Minimap {
    fit: Fit,
    /// The map without a craft on it, and the picture with them.
    empty: Sheet,
    sheet: Sheet,
    /// The columns that changed since they were last taken.
    changed: [bool; WIDTH],
    /// The craft drawn.
    drawn: Vec<[f32; 2]>,
    rows: Vec<Row>,
    laps: Option<(u32, u32)>,
    looked: Option<u64>,
}

impl Minimap {
    /// The map of the circuit `field` races on, or `None` where it has no closed line.
    #[must_use]
    pub fn new(field: &Field, name: &str) -> Option<Self> {
        let course = field.race.core.sim.course()?;
        let (fit, mut empty) = drawn_map(course);
        let mut end = 14;
        for word in name.split_whitespace() {
            end = empty.text([end, 12], 2, PAPER, &word.to_uppercase()) + 8;
        }
        empty.fill([14, 30, WIDTH - 28, 1], QUIET);
        Some(Self {
            fit,
            sheet: empty.clone(),
            empty,
            changed: [true; WIDTH],
            drawn: Vec::new(),
            rows: Vec::new(),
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
            self.follow_rows(field);
            self.follow_laps(field);
        }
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
            let clear = |value: f32| (value - REACH).max(0.0) as usize;
            let y = clear(spot[1])..((spot[1] + REACH) as usize + 1).min(HEIGHT);
            for x in clear(spot[0])..((spot[0] + REACH) as usize + 1).min(WIDTH) {
                let column = at(x, y.end - 1)..=at(x, y.start);
                self.sheet.0[column.clone()].copy_from_slice(&self.empty.0[column]);
                self.changed[x] = true;
            }
        }
        // The own craft last, over the others.
        let others = (0..usize::from(world.ship_count)).filter(|&slot| slot != own);
        for slot in others.chain([own]) {
            if !world.ships[slot].in_world() || wrecked(true, &core.sim, slot) {
                continue;
            }
            let spot = self.fit.place(world.ships[slot].physics.body.position);
            if slot == own {
                self.sheet.dot(spot, 7.5, GROUND);
                self.sheet.dot(spot, 6.0, PAPER);
                self.sheet.dot(spot, 2.5, TRACK);
            } else {
                let ahead = places[slot] < places[own];
                self.sheet.dot(spot, 5.0, GROUND);
                self.sheet
                    .dot(spot, 3.5, if ahead { AHEAD } else { BEHIND });
            }
            let first = (spot[0] - REACH).max(0.0) as usize;
            let last = ((spot[0] + REACH).max(0.0) as usize + 1).min(WIDTH);
            if first < last {
                self.changed[first..last].fill(true);
            }
            self.drawn.push(spot);
        }
    }

    fn follow_rows(&mut self, field: &Field) {
        let rows = rows(field);
        self.rows
            .resize(rows.len().max(self.rows.len()), Row::default());
        for (index, row) in rows.into_iter().enumerate() {
            if self.rows[index] == row {
                continue;
            }
            let top = ROWS_TOP + index * ROW;
            let right = WIDTH - 12;
            let ground = if row.own { TRACK } else { GROUND };
            self.sheet
                .fill([ROWS_LEFT, top, right - ROWS_LEFT, ROW - 2], ground);
            let figure = match (row.own, row.ahead) {
                (true, _) => PAPER,
                (_, true) => AHEAD,
                _ => BEHIND,
            };
            let left = ROWS_LEFT + 4;
            let place = row.place.to_string();
            self.sheet.text([left, top + 2], 2, figure, &place);
            self.sheet.text([left + 16, top + 1], 1, PAPER, &row.team);
            self.sheet.text([left + 16, top + 10], 1, figure, &row.note);
            self.changed[ROWS_LEFT..right].fill(true);
            self.rows[index] = row;
        }
    }

    /// The laps as stops on a line: those driven filled, the one being driven ringed.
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
        let (lap, laps) = laps;
        self.changed = [true; WIDTH];
        let top = LAPS_Y as usize - 12;
        self.sheet.fill([0, top, WIDTH, HEIGHT - top], GROUND);
        if laps == 0 || laps > 20 {
            let mut text = String::new();
            let _ = write!(text, "LAP {lap}");
            self.sheet.text([14, LAPS_Y as usize - 6], 2, PAPER, &text);
            return;
        }
        let stop = |number: u32| LAPS[0] + (LAPS[1] - LAPS[0]) * number as f32 / laps as f32;
        let line = |number: u32| [stop(number), LAPS_Y];
        self.sheet.stroke(line(0), line(laps), 4.0, QUIET);
        self.sheet
            .stroke(line(0), line((lap - 1).min(laps)), 4.0, TRACK);
        for number in 0..=laps {
            let driven = number < lap;
            let colour = if driven { TRACK } else { QUIET };
            self.sheet.dot(line(number), 6.0, colour);
            let middle = if number + 1 == lap { PAPER } else { GROUND };
            self.sheet.dot(line(number), 3.5, middle);
        }
    }
}

/// The circuit's line, seen from above. What lies higher is drawn later and cuts a dark edge
/// out of what it crosses.
fn drawn_map(course: &Course) -> (Fit, Sheet) {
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
    let mut sheet = Sheet(vec![packed(GROUND); WIDTH * HEIGHT]);
    let spot = |way: usize, point: usize| fit.place(ways[way][point]);
    for (way, piece) in pieces {
        sheet.stroke(spot(way, piece - 1), spot(way, piece), EDGE, GROUND);
        // The edge runs over the ends of its own neighbours, which come back. The first way
        // is a ring, so its last piece and its first are neighbours too.
        let last = ways[way].len() - 1;
        for near in (piece + last).saturating_sub(BACK).max(1)..=piece + last + BACK {
            let near = match way {
                0 => (near - 1) % last + 1,
                _ => near.saturating_sub(last).clamp(1, last),
            };
            sheet.stroke(spot(way, near - 1), spot(way, near), LINE, TRACK);
        }
    }
    // The ways' ends lie on each other, where an edge had no neighbour to bring back.
    for way in 0..ways.len() {
        for end in [0, ways[way].len() - 1] {
            sheet.dot(spot(way, end), LINE * 0.5, TRACK);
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
        PAPER,
    );
    (fit, sheet)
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
fn rows(field: &Field) -> Vec<Row> {
    let core = &field.race.core;
    let world = &core.sim.world;
    let own = core.player_slot();
    let places = core.places();
    let length = core.sim.course().map_or(0.0, Course::length);
    let along = |slot: usize| {
        let standing = &world.ships[slot].standing;
        Some(standing.lap as f32 * length + standing.progress?)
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
        .map(|slot| {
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
                place: places[slot],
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
