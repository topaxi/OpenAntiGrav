//! The disc's menu pages on the top screen: the frame, sprites and faces `n3ds_drive::shell`
//! loads, laid by `n3ds_drive::painter` and drawn as the HUD is.

use n3ds_drive::menu::Front;
use n3ds_drive::painter::{self, Fit, Page, Run, Vertex};
use n3ds_drive::results::Board;
use n3ds_drive::shell::{self, BODY, ROWS, Shell, TITLE};
use n3ds_drive::ui::Screen;
use oag_console_pack as pack;
use oag_title::prompts::{Prompt, PromptFamily, Prompts};
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::menu::Menu;
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};

use crate::gpu;
use crate::hud::picture;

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
    sheet: gpu::Texture,
    faces: [Option<gpu::Texture>; 3],
    /// One is written while the GPU may still read the other.
    buffers: [gpu::Linear; 2],
    indices: gpu::Linear,
    next: usize,
    screen: Screen,
    runs: Vec<Run>,
}

impl Pages {
    /// The textures of `shell`'s sheet and faces.
    pub fn new(shell: &Shell) -> Option<Self> {
        let sheet = &shell.sheet;
        let sheet = picture(sheet.width, sheet.height, 4, gpu::Texels::Rgba8, |at| {
            let p = &sheet.rgba[at * 4..][..4];
            [p[3], p[2], p[1], p[0]]
        })?;
        let faces = [ROWS, BODY, TITLE].map(|slot| shell.atlases[slot].as_ref().and_then(face));
        let empty = vec![0; MOST * pack::PICA_VERTEX];
        let indices: Vec<u8> = (0..MOST as u16).flat_map(u16::to_le_bytes).collect();
        Some(Self {
            sheet,
            faces,
            buffers: [gpu::Linear::copy_of(&empty)?, gpu::Linear::copy_of(&empty)?],
            indices: gpu::Linear::copy_of(&indices)?,
            next: 0,
            screen: Screen::default(),
            runs: Vec::new(),
        })
    }

    /// Lays `list` out. Call once a frame, before drawing either eye.
    pub fn lay(&mut self, shell: &Shell, list: &[Draw]) {
        let Some(rows) = shell.atlases[ROWS].as_ref() else {
            return;
        };
        let buttons = nintendo(shell.prompts);
        let faces = Faces {
            atlas: rows,
            face_atlas: shell.atlases[BODY].as_ref(),
            face_role: shell.body_role,
            buttons_atlas: shell.atlases[TITLE].as_ref(),
            buttons_role: shell.title_role,
            substitution: &buttons,
            hud: HudStretch::default(),
        };
        let size = |slot: usize| {
            shell.atlases[slot]
                .as_ref()
                .map_or((8, 8), |atlas| (atlas.width, atlas.height))
        };
        let sizes = [
            (shell.sheet.width, shell.sheet.height),
            size(ROWS),
            size(BODY),
            size(TITLE),
        ];
        let fit = Fit::of(shell.skin.space().size, (400.0, 240.0));
        self.next = 1 - self.next;
        let (screen, runs) = (&mut self.screen, &mut self.runs);
        self.buffers[self.next].fill(|into: &mut [Vertex]| {
            painter::lay_menu(screen, list, &faces, sizes, fit, into, runs)
        });
    }

    /// Over everything an eye has drawn.
    pub fn draw(&mut self, screen: &mut gpu::Gpu) {
        screen.shift(0.0, 0.0);
        screen.matrix([
            [0.0, -1.0 / 120.0, 0.0, 1.0],
            [-1.0 / 200.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0, -0.5],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        for run in &self.runs {
            if run.count == 0 {
                continue;
            }
            screen.over(run.additive);
            match run.page {
                Page::Glow => continue,
                Page::Sheet => screen.texture(Some(&mut self.sheet)),
                Page::Glyphs(face, border) => match &mut self.faces[face] {
                    Some(texture) => screen.glyphs(texture, u32::from_le_bytes(border)),
                    None => continue,
                },
            }
            let buffer = &self.buffers[self.next];
            let first = run.first * pack::PICA_VERTEX;
            screen.draw(buffer, first, &self.indices, 0, run.count as u32, None);
        }
    }
}

/// The hints' buttons as a Nintendo pad names them. `A` confirms here, so the disc's cross is
/// drawn as the glyph of the east button and its circle as the south one's; the desktop, which
/// confirms on the south button, draws them the other way round.
fn nintendo(prompts: &Prompts) -> Substitution {
    let shown = |prompt| match prompt {
        Prompt::Cross => Prompt::Circle,
        Prompt::Circle => Prompt::Cross,
        other => other,
    };
    Substitution::of_family(prompts, PromptFamily::Nintendo, &shown, &|_| Vec::new())
}

/// The disc's front end off `disc/`, the extraction the converter writes; `None` where the
/// folder has none or it does not load, and the menu is then drawn over the race alone.
pub fn disc_front(report: &mut Vec<String>) -> Option<Shell> {
    if std::fs::metadata("disc").is_err() {
        return None;
    }
    let mut lines = Vec::new();
    match shell::load(
        "disc",
        n3ds_drive::menu::SUPPORT,
        oag_pulse::TITLE,
        &mut lines,
    ) {
        Ok(shell) => Some(shell),
        Err(error) => {
            report.push(format!("no disc menu: {error}"));
            None
        }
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
    list.extend(shell::list(
        front.menu_mut(),
        &shell.skin,
        &shell.frame,
        shell.legend.as_ref(),
        rows,
        shell.pens,
        false,
    ));
    Some(list)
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
pub fn pause_page(menu: &mut Menu, shell: &mut Shell) -> Option<Vec<Draw>> {
    let rows = shell.atlases[shell::ROWS].as_ref()?;
    shell.skin.tick_pulse(1.0 / 60.0);
    Some(shell::pause_list(
        shell.title,
        menu,
        &shell.skin,
        &shell.frame,
        shell.legend.as_ref(),
        rows,
        shell.pens,
    ))
}

/// The line over the grid while this project's driver learns the circuit.
pub fn learning_page(shell: &Shell) -> Option<Vec<Draw>> {
    shell.atlases[shell::ROWS].as_ref()?;
    shell::learning_list(&shell.skin, &shell.strings)
}
