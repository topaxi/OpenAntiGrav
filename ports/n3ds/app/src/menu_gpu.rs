//! The disc's menu pages on the top screen: the frame, sprites and faces `n3ds_drive::shell`
//! loads, laid by `n3ds_drive::painter` and drawn as the HUD is.

use n3ds_drive::menu::Front;
use n3ds_drive::painter::{self, Fit, Page, Run, Vertex};
use n3ds_drive::pause::Pause;
use n3ds_drive::results::Board;
use n3ds_drive::shell::{self, BODY, ROWS, Shell, TITLE};
use n3ds_drive::ui::Screen;
use oag_console_pack as pack;
use oag_hud::sprite::Sheet;
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::menu::Menu;
use oag_ui::quads::{Faces, HudStretch};
use oag_ui_screens::player::Player;

use crate::gpu;
use crate::hud::picture;
use crate::ship::Ship;

/// What a page leaves of the screen.
const BLACK: u32 = 0x0000_00ff;

/// Vertices a page may take.
const MOST: usize = 6 * 2500;

/// A face's texture, folded in two where it is taller than a texture may be.
fn face(atlas: &Atlas) -> Option<gpu::Texture> {
    let (width, height) = (atlas.width as usize, atlas.height as usize);
    let (wide, high) = painter::folded(atlas.width, atlas.height);
    let second = (painter::TALLEST - painter::OVERLAP) as usize;
    let drawn = if height > painter::TALLEST as usize {
        high
    } else {
        atlas.height
    };
    picture(wide, drawn, 2, gpu::Texels::La8, |at| {
        let (x, y) = (at % wide as usize, at / wide as usize);
        let (x, y) = if height > painter::TALLEST as usize && x >= width {
            (x - width, y + second)
        } else {
            (x, y)
        };
        if x < width && y < height {
            let at = y * width + x;
            [atlas.coverage[at], atlas.luma[at], 0, 0]
        } else {
            [0; 4]
        }
    })
}

pub struct Pages {
    /// The sheet whole, or one texture a band of `cuts`.
    sheets: Vec<gpu::Texture>,
    sheet_size: (u32, u32),
    cuts: Vec<(u32, u32)>,
    /// Each band's width, empty where the sheet is one texture and nothing stands below it.
    widths: Vec<u32>,
    /// The sheet's own textures, before a page's [`Self::set_cards`].
    own: usize,
    faces: [Option<gpu::Texture>; 3],
    face_sizes: [(u32, u32); 3],
    /// A page's vertices and runs. One is written while the GPU may still read another.
    slots: Vec<(gpu::Linear, Vec<Run>)>,
    indices: gpu::Linear,
    next: usize,
    screen: Screen,
}

/// Rows `from..` of `sheet`, `rows` of them, as a texture.
fn band(sheet: &Sheet, from: u32, rows: u32) -> Option<gpu::Texture> {
    let first = (from * sheet.width) as usize;
    picture(sheet.width, rows, 4, gpu::Texels::Rgba8, |at| {
        let p = &sheet.rgba[(first + at) * 4..][..4];
        [p[3], p[2], p[1], p[0]]
    })
}

impl Pages {
    /// The textures of `shell`'s sheet and faces.
    pub fn new(shell: &Shell) -> Option<Self> {
        let faces = [ROWS, BODY, TITLE].map(|slot| shell.atlases[slot].as_ref());
        Self::of(&shell.sheet, faces, 2)
    }

    /// The textures of `sheet`, cut into bands where it is too tall for one, and of `atlases`,
    /// with `slots` pages' buffers.
    pub fn of(sheet: &Sheet, atlases: [Option<&Atlas>; 3], slots: usize) -> Option<Self> {
        let cuts = if sheet.height > painter::TALLEST {
            painter::cuts(sheet, painter::TALLEST)
        } else {
            Vec::new()
        };
        let sheets = if cuts.is_empty() {
            vec![band(sheet, 0, sheet.height)?]
        } else {
            cuts.iter()
                .map(|&(from, to)| band(sheet, from, to - from))
                .collect::<Option<_>>()?
        };
        let own = sheets.len();
        let empty = vec![0; MOST * pack::PICA_VERTEX];
        let indices: Vec<u8> = (0..MOST as u16).flat_map(u16::to_le_bytes).collect();
        let slots = (0..slots)
            .map(|_| Some((gpu::Linear::copy_of(&empty)?, Vec::new())))
            .collect::<Option<_>>()?;
        Some(Self {
            sheets,
            sheet_size: (sheet.width, sheet.height),
            cuts,
            widths: Vec::new(),
            own,
            faces: atlases.map(|atlas| atlas.and_then(face)),
            face_sizes: atlases
                .map(|atlas| atlas.map_or((8, 8), |atlas| (atlas.width, atlas.height))),
            slots,
            indices: gpu::Linear::copy_of(&indices)?,
            next: 0,
            screen: Screen::default(),
        })
    }

    /// Lays `cards`, each a texture of its own standing in rows below the sheet, over any
    /// given before; `false` where the GPU's memory has no room for one. The GPU is through
    /// with the last picture.
    pub fn set_cards(&mut self, cards: &[(u32, &oag_texture::texture::Texture)]) -> bool {
        self.sheets.truncate(self.own);
        if self.cuts.is_empty() {
            self.cuts.push((0, self.sheet_size.1));
        }
        self.cuts.truncate(self.own);
        self.widths = vec![self.sheet_size.0; self.own];
        for &(top, card) in cards {
            let (width, height) = (u32::from(card.width), u32::from(card.height));
            let rgba = card.to_rgba();
            let Some(texture) = picture(width, height, 4, gpu::Texels::Rgba8, |at| {
                let p = &rgba[at * 4..][..4];
                [p[3], p[2], p[1], p[0]]
            }) else {
                return false;
            };
            self.sheets.push(texture);
            self.cuts.push((top, top + height));
            self.widths.push(width);
        }
        true
    }

    /// How many textures the sheet takes.
    pub fn textures(&self) -> usize {
        self.sheets.len()
    }

    /// Lays `list` out. Call once a frame, before drawing either eye.
    pub fn lay(&mut self, shell: &Shell, list: &[Draw], screen_scale: f32, rules: HudStretch) {
        let Some(rows) = shell.atlases[ROWS].as_ref() else {
            return;
        };
        let buttons = n3ds_drive::buttons::substitution(shell.prompts, shell.glyph_swap);
        let faces = Faces {
            atlas: rows,
            face_atlas: shell.atlases[BODY].as_ref(),
            face_role: shell.body_role,
            buttons_atlas: shell.atlases[TITLE].as_ref(),
            buttons_role: shell.title_role,
            substitution: &buttons,
            hud: shell::rules_at(
                rules,
                Fit::of(shell.skin.space().size, (400.0, 240.0)).scale,
            ),
        };
        self.next = 1 - self.next;
        let space = shell.skin.space();
        let list = oag_hud::safe_area::inset_list(list, screen_scale, space);
        self.lay_slot(self.next, space.size, &list, &faces);
    }

    /// [`Self::lay_slot`] into the buffers the last picture is not reading.
    pub fn lay_next(&mut self, grid: (f32, f32), list: &[Draw], faces: &Faces<'_>) {
        self.next = 1 - self.next;
        self.lay_slot(self.next, grid, list, faces);
    }

    /// Lays `list`, on `grid`, set in `faces`, into the buffers of `slot`.
    pub fn lay_slot(&mut self, slot: usize, grid: (f32, f32), list: &[Draw], faces: &Faces<'_>) {
        let mut screen = std::mem::take(&mut self.screen);
        screen.clear();
        screen.set(list, faces, 0);
        self.lay_screen(slot, grid, &screen, 1.0);
        self.screen = screen;
    }

    /// Lays a `screen` laid out before, `alpha` over its colours, into the buffers of `slot`.
    pub fn lay_screen(&mut self, slot: usize, grid: (f32, f32), screen: &Screen, alpha: f32) {
        let fit = Fit::of(grid, (400.0, 240.0));
        let pictures = painter::Pictures {
            sheet: self.sheet_size,
            cuts: &self.cuts,
            widths: &self.widths,
            faces: self.face_sizes,
        };
        let (buffer, runs) = &mut self.slots[slot];
        buffer.fill(|into: &mut [Vertex]| {
            painter::lay_screen(screen, alpha, &pictures, fit, into, runs)
        });
    }

    /// How many draw calls the picture laid out last takes.
    pub fn draws(&self) -> usize {
        self.slots[self.next]
            .1
            .iter()
            .filter(|run| run.count > 0)
            .count()
    }

    /// Over everything an eye has drawn.
    pub fn draw(&mut self, screen: &mut gpu::Gpu) {
        self.draw_slot(self.next, screen);
    }

    /// Draws what [`Self::lay_slot`] last laid into `slot`.
    pub fn draw_slot(&mut self, slot: usize, screen: &mut gpu::Gpu) {
        screen.shift(0.0, 0.0);
        screen.matrix([
            [0.0, -1.0 / 120.0, 0.0, 1.0],
            [-1.0 / 200.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0, -0.5],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        let (buffer, runs) = &self.slots[slot];
        for run in runs {
            if run.count == 0 {
                continue;
            }
            screen.over(run.additive);
            match run.page {
                Page::Glow => continue,
                Page::Sheet => screen.texture(Some(&mut self.sheets[0])),
                Page::Band(band) => screen.texture(Some(&mut self.sheets[band])),
                Page::Glyphs(face, border) => match &mut self.faces[face] {
                    Some(texture) => screen.glyphs(texture, u32::from_le_bytes(border)),
                    None => continue,
                },
            }
            let first = run.first * pack::PICA_VERTEX;
            screen.draw(buffer, first, &self.indices, 0, run.count as u32, None);
        }
    }
}

/// The disc's front end off `disc/`, the extraction the converter writes; `None` where the
/// folder has none or it does not load, and the menu is then drawn over the race alone.
pub fn disc_front(
    title: &'static oag_title::Title,
    language: Option<&str>,
    report: &mut Vec<String>,
) -> Option<Shell> {
    if std::fs::metadata("disc").is_err() {
        return None;
    }
    let mut lines = Vec::new();
    match shell::load(
        "disc",
        &crate::machine::menu_support(),
        title,
        language,
        &mut lines,
    ) {
        Ok(shell) => Some(shell),
        Err(error) => {
            report.push(format!("no disc menu: {error}"));
            None
        }
    }
}

/// Whether the menu is drawn over a loaded race: without the disc's pages it is that race's
/// HUD.
pub fn needs_race(shell: Option<&Shell>) -> bool {
    shell.is_none_or(|shell| shell.atlases[shell::ROWS].is_none())
}

/// A picture of the menu with no race loaded: its page, and `Team Selection`'s ship.
pub fn draw_alone(
    screen: &mut gpu::Gpu,
    mut pages: Option<&mut Pages>,
    mut ship: Option<&mut Ship>,
    slider: f32,
) {
    let eyes: &[usize] = if slider > 0.0 { &[0, 1] } else { &[0] };
    for &eye in eyes {
        // The page and the ship set their own matrices.
        screen.eye(eye, BLACK, [[0.0; 4]; 4]);
        if let Some(pages) = &mut pages {
            pages.draw(screen);
        }
        if let Some(ship) = &mut ship {
            ship.draw(screen);
        }
        crate::saver::draw(screen);
    }
}

/// `front`'s page as the desktop lists it, over a black screen.
pub fn page(front: &mut Front, shell: &mut Shell) -> Option<Vec<Draw>> {
    if let Some(reader) = front.reading() {
        return Some(reader);
    }
    let rows = shell.atlases[shell::ROWS].as_ref()?;
    shell.skin.tick_pulse(1.0 / 60.0);
    // The grid is not the screen's shape: what it leaves is black.
    let (wide, high) = shell.skin.space().size;
    let mut list = vec![Draw::Fill {
        rect: [-wide / 4.0, -high / 4.0, wide * 1.5, high * 1.5],
        color: [0.0, 0.0, 0.0, 1.0],
    }];
    let records = front.record_rows();
    list.extend(shell::list(
        front.menu_mut(),
        &shell.skin,
        &shell.frame,
        shell.legend.as_ref(),
        rows,
        shell.pens,
        false,
    ));
    list.extend(oag_ui_screens::records::lines(
        front.menu_mut(),
        &shell.skin,
        shell.frame.ink,
        &records,
    ));
    list.extend(front.prompt(&shell.skin));
    Some(list)
}

/// The footer's tag on `shell`'s pages, where `title` uses one.
pub fn tag(shell: &mut Shell, player: &Player, title: &oag_title::Title) {
    if let Some(legend) = &mut shell.legend {
        legend.set_tag(player.footer_tag(&title.profile));
    }
}

/// A finished race's screen, as `board` stands.
pub fn board_page(board: &Board, shell: &mut Shell) -> Option<Vec<Draw>> {
    shell.skin.tick_pulse(1.0 / 60.0);
    let screens = shell.end_race.as_ref()?;
    let placed = |src: &str| {
        shell
            .placed
            .iter()
            .find(|(name, _)| name == src)
            .map(|(_, placed)| *placed)
    };
    Some(board.list(screens, &shell.skin, &shell.frame, &shell.strings, &placed))
}

/// The pause page over the race.
pub fn pause_page(page: &mut Pause, shell: &mut Shell) -> Option<Vec<Draw>> {
    let rows = shell.atlases[shell::ROWS].as_ref()?;
    shell.skin.tick_pulse(1.0 / 60.0);
    let (menu, screens) = page.drawn();
    Some(shell::pause_list(
        menu,
        shell::PauseArt {
            title: shell.title,
            skin: &shell.skin,
            frame: &shell.frame,
            legend: shell.legend.as_ref(),
            rows,
            pens: shell.pens,
            placed: &shell.placed,
            screens,
            target: (400, 240),
        },
    ))
}

/// The line over the grid while this project's driver learns the circuit.
pub fn learning_page(shell: &Shell) -> Option<Vec<Draw>> {
    shell.atlases[shell::ROWS].as_ref()?;
    shell::learning_list(&shell.skin, &shell.strings)
}
