//! How the lower screen looks in each game: Pulse's as its menu, Pure's as the pages that end
//! its race. The pictures, faces and colours are the disc's own; where they stand on this
//! screen, which neither game had, is chosen.

use oag_ui::frontend::Draw;
use oag_ui::screen::argb_to_rgba;
use oag_ui_screens::endrace::pure::Page;
use oag_ui_screens::shell::launcher::theme::{LIGHT, Rgba};

use super::sheet::{Art, Sheet, Type};
use super::{HEIGHT, MAP, ROW, ROWS_LEFT, ROWS_TOP, Row, WIDTH};
use crate::pure_results::Loaded;
use crate::shell::{BODY, ROWS, Shell};

/// Where the laps' part of the screen begins.
pub(super) const LAPS_TOP: usize = 204;
/// The laps' line without a disc's look, and how far every look keeps from the sides.
const STOPS_Y: f32 = 218.0;
const SIDE: usize = 12;
/// How much of the menu's backdrop is left behind the map.
const BACKDROP: f32 = 0.45;
/// More laps than this are told in figures alone.
const MOST_LAPS: u32 = 20;

const WHITE: Rgba = [1.0; 4];

/// What stands around the map.
#[derive(Clone)]
pub(super) enum Dressing {
    /// The launcher's: the look of a build without a disc's menu.
    Stops,
    /// The menu's plate behind the name, and its footer bar for the laps.
    Bar(Box<Bar>),
    /// The thin rules of a race's last pages.
    Rules { rule: Rgba, edge: Rgba },
}

#[derive(Clone)]
pub(super) struct Bar {
    backdrop: Option<Art>,
    plate: Art,
    tag: Art,
    bar: Art,
    ink: Rgba,
}

#[derive(Clone)]
pub struct Style {
    pub(super) ground: Rgba,
    pub(super) paper: Rgba,
    pub(super) track: Rgba,
    pub(super) own: Rgba,
    ahead: Rgba,
    behind: Rgba,
    quiet: Rgba,
    title: Type,
    team: Type,
    note: Type,
    dressing: Dressing,
}

impl Style {
    /// The look of the game `shell` is the front end of; `pages` are its last pages where it
    /// ends a race with some.
    #[must_use]
    pub fn of(shell: Option<&Shell>, pages: Option<&Loaded>) -> Self {
        shell
            .and_then(|shell| match pages {
                Some(pages) => Self::last_pages(shell, pages),
                None => Self::menu(shell),
            })
            .unwrap_or_else(Self::plain)
    }

    fn plain() -> Self {
        let letters = Type::built_in;
        Self {
            ground: LIGHT.text,
            paper: LIGHT.background,
            track: LIGHT.line,
            own: LIGHT.line,
            ahead: LIGHT.tints[0],
            behind: LIGHT.tints[1],
            quiet: LIGHT.disabled,
            title: letters(2.0),
            team: letters(1.0),
            note: letters(1.0),
            dressing: Dressing::Stops,
        }
    }

    fn menu(shell: &Shell) -> Option<Self> {
        let cut = |[x, y, w, h]: [f32; 4]| cut(shell, [x, y, w, h].map(|side| side as usize));
        let sprites = || {
            shell.frame.marks.iter().filter_map(|mark| match mark {
                Draw::Sprite { rect, uv, .. } => Some((*rect, *uv)),
                _ => None,
            })
        };
        let whole = shell.skin.space().size;
        let backdrop = sprites().find(|(rect, _)| rect[2] >= whole.0 && rect[3] >= whole.1);
        let plate = sprites().find(|(rect, _)| rect[1] == 0.0 && rect[2] < whole.0)?;
        // Its reflection stands right below it.
        let footer = sprites().find(|(rect, _)| rect[1] > whole.1 * 0.5)?;
        let (tag, bar) = parted(&cut(footer.1)?)?;
        let ink = colour(shell, "TextColor")?;
        Some(Self {
            ground: [0.0, 0.0, 0.0, 1.0],
            paper: WHITE,
            track: colour(shell, "TrackColor")?,
            own: ink,
            ahead: colour(shell, "TextInfoBoxColor")?,
            behind: colour(shell, "MenuHighLightArrowColor")?,
            quiet: colour(shell, "ShipColor")?,
            title: face(shell, BODY, 1.0)?,
            team: face(shell, BODY, 1.0)?,
            note: face(shell, BODY, 1.0)?,
            dressing: Dressing::Bar(Box::new(Bar {
                backdrop: backdrop.and_then(|(_, uv)| cut(uv)),
                plate: cut(plate.1)?,
                tag,
                bar,
                ink: colour(shell, "TitleColor")?,
            })),
        })
    }

    fn last_pages(shell: &Shell, pages: &Loaded) -> Option<Self> {
        let [panel, edge, ..] = pages.box_area().screen.fills.as_slice() else {
            return None;
        };
        let rule = argb_to_rgba(pages.layout(Page::Results).screen.fills.first()?.color);
        let [red, green, blue, _] = argb_to_rgba(panel.color);
        Some(Self {
            ground: [red, green, blue, 1.0],
            paper: WHITE,
            track: colour(shell, "TrackColor")?,
            own: rule,
            ahead: colour(shell, "TextInfoBoxColor")?,
            behind: colour(shell, "MenuHighLightArrowColor")?,
            quiet: rule,
            title: face(shell, ROWS, 1.0)?,
            team: face(shell, ROWS, 0.75)?,
            note: face(shell, ROWS, 0.75)?,
            dressing: Dressing::Rules {
                rule,
                edge: argb_to_rgba(edge.color),
            },
        })
    }

    /// The colour of a craft before or behind the own one.
    pub(super) fn side(&self, ahead: bool) -> Rgba {
        if ahead { self.ahead } else { self.behind }
    }

    /// Everything that never changes but the map: the circuit's `name` and what divides the
    /// `rows` of the field.
    pub(super) fn furnish(&self, sheet: &mut Sheet, name: &str, rows: usize) {
        let name = name.to_uppercase();
        let lines = (0..=rows).map(|row| ROWS_TOP + row * ROW - 1);
        let wide = WIDTH - SIDE - ROWS_LEFT;
        match &self.dressing {
            Dressing::Stops => {
                sheet.text([14.0, 12.0], &self.title, self.paper, &name);
                sheet.fill([14, 30, WIDTH - 28, 1], self.quiet);
            }
            Dressing::Bar(art) => {
                if let Some(backdrop) = &art.backdrop {
                    behind(sheet, backdrop);
                }
                sheet.picture(&art.plate, [4, 0], WHITE);
                let title = self.title.within(art.plate.width as f32 - 52.0, &name);
                sheet.text([24.0, 6.0], &title, art.ink, &name);
                for line in lines {
                    sheet.fading([ROWS_LEFT, line], wide, WHITE);
                }
            }
            Dressing::Rules { rule, edge } => {
                sheet.fill([0, 5, WIDTH, 1], *edge);
                sheet.fill([0, LAPS_TOP + 1, WIDTH, 1], *edge);
                sheet.text([14.0, 14.0], &self.title, self.paper, &name);
                let last = ROWS_TOP + rows * ROW - 1;
                sheet.fill([ROWS_LEFT, ROWS_TOP - 4, wide, 1], *rule);
                sheet.fill([ROWS_LEFT + wide - 1, ROWS_TOP - 4, 1, 8], *rule);
                sheet.fill([ROWS_LEFT, last + 2, wide, 1], *rule);
                brackets(sheet, *rule);
            }
        }
    }

    /// The ground of the own craft's row.
    pub(super) fn light(&self, sheet: &mut Sheet, [x, y, w, h]: [usize; 4]) {
        let share = match self.dressing {
            Dressing::Stops => return sheet.fill([x, y, w, h - 1], self.own),
            Dressing::Bar(_) => 1.0,
            Dressing::Rules { .. } => 0.6,
        };
        let [red, green, blue, _] = self.own;
        for line in y..y + h {
            sheet.fading([x, line], w, [red, green, blue, share]);
        }
        if let Dressing::Rules { rule, .. } = self.dressing {
            sheet.fill([x, y, 2, h], rule);
        }
    }

    /// What `row` says, on its ground.
    pub(super) fn row(&self, sheet: &mut Sheet, [x, y, w, h]: [usize; 4], row: &Row) {
        let (figure, name) = match (&self.dressing, row.own) {
            (_, true) => (self.paper, self.paper),
            (Dressing::Bar(_), false) => (self.side(row.ahead), self.quiet),
            (_, false) => (self.side(row.ahead), self.paper),
        };
        let place = row.place.to_string();
        let room = w as f32 - 20.0;
        let [x, y] = [x as f32, y as f32];
        if let Dressing::Stops = self.dressing {
            sheet.text([x + 4.0, y + 2.0], &self.title, figure, &place);
            sheet.text([x + 20.0, y + 1.0], &self.team, name, &row.team);
            sheet.text([x + 20.0, y + 10.0], &self.note, figure, &row.note);
        } else {
            let down = (h as f32 - self.title.height()) * 0.5;
            sheet.text([x + 5.0, y + down], &self.title, figure, &place);
            let team = self.team.within(room, &row.team);
            sheet.text([x + 20.0, y + 2.0], &team, name, &row.team);
            let note = self.note.within(room, &row.note);
            sheet.text([x + 20.0, y + 11.0], &note, figure, &row.note);
        }
    }

    /// The lap being driven of `laps`, or past them once the race is over; `laps` 0 where they
    /// are not counted.
    pub(super) fn laps(&self, sheet: &mut Sheet, (lap, laps): (u32, u32)) {
        let counted = laps > 0 && laps <= MOST_LAPS;
        let said = match laps {
            0 => format!("LAP {lap}"),
            _ => format!("{}/{laps}", lap.min(laps)),
        };
        // Where a number of whole laps ends on a line of `wide` pixels.
        let end = |number: u32, wide: usize| number as usize * wide / laps.max(1) as usize;
        match &self.dressing {
            Dressing::Stops if counted => self.stops(sheet, lap, laps),
            Dressing::Bar(art) => {
                let y = LAPS_TOP + 12;
                sheet.picture(&art.tag, [SIDE, y], WHITE);
                let middle = SIDE as f32 + art.tag.width as f32 * 0.5;
                let left = middle - self.title.width(&said) * 0.5;
                let down = (art.tag.height as f32 - self.title.height()) * 0.5;
                sheet.text([left, y as f32 + down], &self.title, self.paper, &said);
                let x = SIDE + art.tag.width + 4;
                let wide = WIDTH - SIDE - x;
                let driven = if counted {
                    end((lap - 1).min(laps), wide)
                } else {
                    0
                };
                sheet.stretched(&art.bar, [x, y], wide, |step| {
                    if step < driven { self.own } else { WHITE }
                });
                for number in (1..laps).filter(|_| counted) {
                    sheet.fill(
                        [x + end(number, wide) - 1, y, 2, art.bar.height],
                        self.ground,
                    );
                }
            }
            Dressing::Rules { rule, edge } => {
                let said = if laps > 0 {
                    format!("LAP {said}")
                } else {
                    said
                };
                let y = LAPS_TOP + 14;
                let from = sheet.text([14.0, y as f32], &self.title, self.paper, &said);
                if !counted {
                    return;
                }
                let x = from as usize + 12;
                let wide = WIDTH - SIDE - x;
                for number in 1..=laps {
                    let left = x + end(number - 1, wide);
                    let room = x + end(number, wide) - left - 4;
                    match number {
                        _ if number < lap => sheet.fill([left, y + 1, room, 8], *rule),
                        _ if number == lap => {
                            sheet.fill([left, y + 1, room, 8], *rule);
                            sheet.fill([left + 1, y + 2, room - 2, 6], self.ground);
                        }
                        _ => sheet.fill([left, y + 8, room, 1], *edge),
                    }
                }
            }
            Dressing::Stops => {
                let said = format!("LAP {lap}");
                sheet.text([14.0, STOPS_Y - 6.0], &self.title, self.paper, &said);
            }
        }
    }

    /// The laps as stops on a line: those driven filled, the one being driven ringed.
    fn stops(&self, sheet: &mut Sheet, lap: u32, laps: u32) {
        let line = |number: u32| [20.0 + 280.0 * number as f32 / laps as f32, STOPS_Y];
        sheet.stroke(line(0), line(laps), 4.0, self.quiet);
        sheet.stroke(line(0), line((lap - 1).min(laps)), 4.0, self.own);
        for number in 0..=laps {
            let colour = if number < lap { self.own } else { self.quiet };
            sheet.dot(line(number), 6.0, colour);
            let ringed = number + 1 == lap;
            let middle = if ringed { self.paper } else { self.ground };
            sheet.dot(line(number), 3.5, middle);
        }
    }
}

fn face(shell: &Shell, slot: usize, scale: f32) -> Option<Type> {
    Type::of(shell.atlases[slot].clone()?, scale)
}

/// The front end's own colour `name`.
fn colour(shell: &Shell, name: &str) -> Option<Rgba> {
    let globals = &shell.layout.globals;
    let (_, value) = globals.iter().find(|(key, _)| key == name)?;
    let argb = u32::from_str_radix(value.strip_prefix("0x")?, 16).ok()?;
    Some(argb_to_rgba(argb))
}

/// The part of the front end's sheet at `x`, `y`.
fn cut(shell: &Shell, [x, y, width, height]: [usize; 4]) -> Option<Art> {
    let sheet = &shell.sheet;
    let wide = sheet.width as usize;
    if width == 0 || height == 0 || x + width > wide || y + height > sheet.height as usize {
        return None;
    }
    let rgba = (y..y + height)
        .flat_map(|row| &sheet.rgba[(row * wide + x) * 4..][..width * 4])
        .copied()
        .collect();
    Some(Art {
        width,
        height,
        rgba,
    })
}

/// The footer's tag and its bar, which one picture holds with a gap between them.
fn parted(footer: &Art) -> Option<(Art, Art)> {
    let middle = footer.height / 2 * footer.width;
    let clear = |x: &usize| footer.rgba[(middle + x) * 4 + 3] < 128;
    let ink = |x: &usize| !clear(x);
    let start = (0..footer.width).find(ink)?;
    let gap = (start..footer.width).find(clear)?;
    let next = (gap..footer.width).find(ink)?;
    let part = |from: usize, to: usize| Art {
        width: to - from,
        height: footer.height,
        rgba: (0..footer.height)
            .flat_map(|row| &footer.rgba[(row * footer.width + from) * 4..][..(to - from) * 4])
            .copied()
            .collect(),
    };
    Some((part(start, gap), part(next, footer.width)))
}

/// `backdrop` over the whole screen, darkened, its shape kept and its left side cut off.
fn behind(sheet: &mut Sheet, backdrop: &Art) {
    let scale = backdrop.height as f32 / HEIGHT as f32;
    let left = backdrop.width as f32 - WIDTH as f32 * scale;
    let near = |pixel: usize, from: f32, most: usize| {
        ((from.max(0.0) + (pixel as f32 + 0.5) * scale) as usize).min(most - 1)
    };
    let scaled = Art {
        width: WIDTH,
        height: HEIGHT,
        rgba: (0..HEIGHT)
            .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let row = near(y, 0.0, backdrop.height);
                let at = (row * backdrop.width + near(x, left, backdrop.width)) * 4;
                [0, 1, 2, 3].map(|channel| backdrop.rgba[at + channel])
            })
            .collect(),
    };
    sheet.picture(&scaled, [0, 0], [BACKDROP, BACKDROP, BACKDROP, 1.0]);
}

/// Four corners around the map, as the last page has them around the medal.
fn brackets(sheet: &mut Sheet, colour: Rgba) {
    const ARM: usize = 14;
    let [x, y, w, h] = MAP.map(|side| side as usize);
    let (left, right) = (x - 6, x + w + 2);
    for (row, top) in [(y, y), (y + h - 1, y + h - ARM)] {
        sheet.fill([left, row, ARM, 1], colour);
        sheet.fill([right + 1 - ARM, row, ARM, 1], colour);
        for column in [left, right] {
            sheet.fill([column, top, 1, ARM], colour);
        }
    }
}
