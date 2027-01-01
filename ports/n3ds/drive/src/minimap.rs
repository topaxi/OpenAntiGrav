//! Adapter over `oag_hud::minimap` carrying the disc-derived Pulse and Pure themes and sampling
//! `crate::field::Field`.

pub use oag_hud::minimap::{HEIGHT, WIDTH};
use oag_hud::minimap::{Art, Bar, Dressing, Rgba, Ship, Snapshot, Type};
use oag_raceplay::craft_edges::wrecked;
use oag_ui::frontend::Draw;
use oag_ui::screen::argb_to_rgba;
use oag_ui_screens::endrace::pure::Page;

use crate::field::Field;
use crate::pure_results::Loaded;
use crate::shell::{BODY, ROWS, Shell};

const WHITE: Rgba = [1.0; 4];

/// Look of the lower screen: Pulse's menu, Pure's end-of-race pages, or the plain built-in style.
#[derive(Clone)]
pub struct Style(oag_hud::minimap::Style);

impl Style {
    /// The look of the game `shell` is the front end of; `pages` are its last pages where it
    /// ends a race with some.
    #[must_use]
    pub fn of(shell: Option<&Shell>, pages: Option<&Loaded>) -> Self {
        let inner = shell
            .and_then(|shell| match pages {
                Some(pages) => last_pages(shell, pages),
                None => menu(shell),
            })
            .unwrap_or_else(oag_hud::minimap::Style::plain);
        Self(inner)
    }
}

/// The lower screen of one race.
pub struct Minimap(oag_hud::minimap::Minimap);

impl Minimap {
    /// The map of the circuit `field` races on, or `None` where it has no closed line.
    #[must_use]
    pub fn new(field: &Field, name: &str, style: Style) -> Option<Self> {
        let course = field.race.core.sim.course()?;
        let count = usize::from(field.race.core.sim.world.ship_count);
        oag_hud::minimap::Minimap::new(course, count, name, style.0).map(Self)
    }

    /// Draws what moved since the last call.
    pub fn follow(&mut self, field: &Field) {
        let core = &field.race.core;
        let world = &core.sim.world;
        let own = core.player_slot();
        let places = core.places();
        let course = core.sim.course();
        let readout = field.readout();
        let ships: Vec<Ship<'_>> = (0..usize::from(world.ship_count))
            .map(|slot| {
                let ship = &world.ships[slot];
                let standing = &ship.standing;
                let distance = standing
                    .progress
                    .and_then(|_| course.map(|course| standing.distance(course)));
                Ship {
                    position: ship.physics.body.position,
                    place: places[slot],
                    in_world: ship.in_world(),
                    wrecked: wrecked(true, &core.sim, slot),
                    finished: standing.finished(),
                    distance,
                    team: field.teams.get(slot).map_or("", String::as_str),
                }
            })
            .collect();
        let snapshot = Snapshot {
            tick: world.tick,
            own,
            own_speed_kmh: readout.speed_kmh,
            own_pace: world.ships[own].physics.body.linear_velocity.length(),
            lap: readout.lap,
            laps: readout.laps,
            own_finished: world.race[own].finished,
            ships: &ships,
        };
        self.0.follow(&snapshot);
    }

    /// Every column that changed, in the screen's own order, once.
    pub fn take(&mut self, column: impl FnMut(usize, &[u16])) {
        self.0.take(column);
    }

    /// Where the craft stand on the picture.
    #[must_use]
    pub fn spots(&self) -> &[[f32; 2]] {
        self.0.spots()
    }

    /// What stands beside each craft of the order, and whether that craft is before the own one.
    pub fn notes(&self) -> impl Iterator<Item = (&str, bool)> {
        self.0.notes()
    }

    /// Has the whole picture taken again, after something else stood on the screen.
    pub fn renew(&mut self) {
        self.0.renew();
    }
}

fn menu(shell: &Shell) -> Option<oag_hud::minimap::Style> {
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
    Some(oag_hud::minimap::Style {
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

fn last_pages(shell: &Shell, pages: &Loaded) -> Option<oag_hud::minimap::Style> {
    let [panel, edge, ..] = pages.box_area().screen.fills.as_slice() else {
        return None;
    };
    let rule = argb_to_rgba(pages.layout(Page::Results).screen.fills.first()?.color);
    let [red, green, blue, _] = argb_to_rgba(panel.color);
    Some(oag_hud::minimap::Style {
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
