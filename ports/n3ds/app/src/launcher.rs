//! The shared chooser (`oag_ui_screens::shell::launcher`) over the data folders of the card,
//! with the console's buttons, in stereo where the 3D slider is up. Everything it loads is
//! let go before a race loads.

use ctru::prelude::*;
use n3ds_drive::folders::{self, Folder};
use n3ds_drive::{Button, Input, TICK_SECONDS, art};
use oag_core::repeat::MenuNav;
use oag_display::space::Space;
use oag_hud::sprite::Sheet;
use oag_texture::replacer::Image;
use oag_ui::bands::Reach;
use oag_ui::font::{Atlas, builtin};
use oag_ui::frontend::Draw;
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};
use oag_ui::strings::project_table;
use oag_ui_screens::shell::launcher::{
    Candidate, Chooser, State, art as launcher_art, cards::Words, depth, route,
};

use crate::{gpu, link, machine, menu_gpu, menu_held};

/// A grid unit of the launcher is drawn at one pixel of art, as on the PSP.
const PIXELS: f32 = 1.0;
/// The grid's width, which the eyes' offsets are shares of.
const WIDE: f32 = 480.0;
/// The rows of a title letter's distance field worked out between two pictures.
const ROWS_A_PICTURE: usize = 4;
/// Buffered pictures of each eye: one is written while the GPU may still read the other.
const FRAMES: usize = 2;

/// Which of `folders` to open, `None` where the program was left.
pub fn choose(
    apt: &Apt,
    hid: &mut Hid,
    screen: &mut gpu::Gpu,
    link: &mut link::Link,
    folders: &[Folder],
) -> Result<Option<usize>, String> {
    report(link, "before the launcher");
    let started = std::time::Instant::now();
    let mut shown = Shown::load(folders)?;
    link.line(&format!(
        "launcher loaded in {:.0} ms, sheet {}x{} in {} textures",
        started.elapsed().as_secs_f64() * 1e3,
        shown.sheet.width,
        shown.sheet.height,
        shown.pages.textures(),
    ));
    report(link, "with the launcher");
    let picked = shown.run(apt, hid, screen, link);
    screen.settle();
    drop(shown);
    route::release_fields();
    report(link, "after the launcher");
    link.save();
    Ok(picked.and_then(|path| folders.iter().position(|folder| folder.path == path)))
}

fn report(link: &mut link::Link, when: &str) {
    link.line(when);
    for line in machine::memory() {
        link.line(&line);
    }
}

/// The chooser and the pages it is drawn from.
struct Shown {
    chooser: Chooser,
    sheet: Sheet,
    pages: menu_gpu::Pages,
    atlas: &'static Atlas,
    /// Which of the two buffered pictures is written next.
    next: usize,
}

impl Shown {
    fn load(folders: &[Folder]) -> Result<Self, String> {
        let image = |p: oag_source::art::Picture| Image {
            width: p.width,
            height: p.height,
            rgba: p.rgba,
        };
        let pictures: Vec<_> = folders
            .iter()
            .filter_map(|folder| {
                let bytes = std::fs::read(format!("{}{}", folder.path, art::FILE)).ok()?;
                let art = art::read(&bytes)?;
                Some(launcher_art::Art {
                    source: folder.path.clone(),
                    name: art.name,
                    picture: image(art.picture),
                    logo: art.logo.map(image),
                })
            })
            .collect();
        let loaded = launcher_art::build(pictures, folders.len(), true, PIXELS);
        let mut chooser = Chooser::new(folders.iter().map(row).collect())
            .with_cards(words(), Default::default())
            .with_route(true)
            .with_art_pixels(PIXELS);
        for (source, name) in &loaded.pictures {
            chooser.set_picture(source, name);
        }
        let reach = Reach::unframed(Space::PSP, (0.0, 0.0, 400.0, 240.0));
        chooser.set_stage(reach.extra, reach.side, true);
        let atlas = builtin();
        let mut sheet = loaded.sheet;
        let pages = menu_gpu::Pages::of(&sheet, [Some(atlas), None, None], FRAMES * 2)
            .ok_or("out of memory for the launcher")?;
        // The textures hold the pixels now; the layout only reads where each picture sits.
        sheet.rgba = Vec::new();
        Ok(Self {
            chooser,
            sheet,
            pages,
            atlas,
            next: 0,
        })
    }

    /// The chooser until a folder is picked, `None` where START left it.
    fn run(
        &mut self,
        apt: &Apt,
        hid: &mut Hid,
        screen: &mut gpu::Gpu,
        link: &mut link::Link,
    ) -> Option<String> {
        let (mut input, mut nav) = (Input::default(), MenuNav::default());
        hid.scan_input();
        input.begin_frame(held(hid.keys_held()));
        let mut ready = false;
        // The chooser stands before any title, so MENU BACK holds as the player wrote it.
        let back = oag_ui::roles::chooser_back(crate::picks::options().menu_back());
        let picked = loop {
            if !apt.main_loop() {
                return None;
            }
            hid.scan_input();
            if hid.keys_down().contains(KeyPad::START) {
                return None;
            }
            nav.feed(TICK_SECONDS, held(hid.keys_held()), &mut input);
            if let Some(source) = self.chooser.update(&mut input, back) {
                break source;
            }
            let (list, layers) = self.chooser.draw_layered(&self.sheet);
            // SAFETY: reads the slider's position, 0 to 1.
            let slider = unsafe { ctru_sys::osGet3DSliderState() };
            self.present(screen, &list, &layers, slider);
            if hid.keys_down().contains(KeyPad::ZR) {
                screen.settle();
                link.shot();
            }
            if !ready {
                ready = self.chooser.warm_title_fields(ROWS_A_PICTURE);
            }
        };
        // The picked game's picture grows to the screen and stays there while it loads.
        if self.chooser.leave() {
            while apt.main_loop() && !self.chooser.step_leaving() {
                let list = self.chooser.cover(&self.sheet, 1.0);
                self.present(screen, &list, &[], 0.0);
            }
        }
        Some(picked)
    }

    /// One picture, each eye's with its own parts moved where the slider is up.
    fn present(
        &mut self,
        screen: &mut gpu::Gpu,
        list: &[Draw],
        layers: &[depth::Layer],
        slider: f32,
    ) {
        let eyes = if slider > 0.0 { 2 } else { 1 };
        let none = Substitution::none();
        let faces = Faces {
            atlas: self.atlas,
            face_atlas: None,
            face_role: None,
            buttons_atlas: None,
            buttons_role: "",
            substitution: &none,
            hud: HudStretch::default(),
        };
        self.next = (self.next + 1) % FRAMES;
        for eye in 0..eyes {
            let mut moved = list.to_vec();
            if slider > 0.0 {
                depth::shift(&mut moved, layers, slider, WIDE, eye == 0);
            }
            self.pages.lay_slot(
                self.next * 2 + eye,
                oag_display::space::SCREEN,
                &moved,
                &faces,
            );
        }
        screen.begin_frame(true);
        for eye in 0..eyes {
            screen.eye(eye, 0x0000_00ff, IDENTITY);
            self.pages.draw_slot(self.next * 2 + eye, screen);
        }
        screen.end_frame(true);
    }
}

/// Replaced by the pages' own matrix before anything is drawn.
const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The presses as the menu reads them, and Y for the next picture.
fn held(keys: KeyPad) -> u32 {
    menu_held(keys, false)
        | if keys.contains(KeyPad::Y) {
            Button::Square.bit()
        } else {
            0
        }
}

/// A folder's row: the disc it was made from, or why it will not open.
fn row(folder: &Folder) -> Candidate {
    let name = folder
        .path
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .find(|part| !part.is_empty())
        .unwrap_or("oag-n3ds")
        .to_string();
    let serial = std::fs::read_to_string(format!("{}disc/UMD_DATA.BIN", folder.path))
        .ok()
        .and_then(|text| text.split('|').next().map(str::to_string));
    let state = match (&folder.refusal, folder.title) {
        // The footer is one line and cuts the rest of the message off.
        (Some(_), _) => State::Unavailable(folders::CONVERT_AGAIN.to_string()),
        (None, Some(title)) => State::Playable(title),
        (None, None) => State::Unavailable("choices.txt offers no race".to_string()),
    };
    Candidate {
        source: folder.path.clone(),
        name,
        platform: oag_disc::Platform::Psp,
        serial,
        state,
    }
}

/// The footer's words with the console's buttons; there is no quit hint.
fn words() -> Words {
    let mut table = project_table(None);
    table.merge(
        [
            ("OAG_LAUNCHER_START", "A START"),
            ("OAG_LAUNCHER_PICTURE", "Y NEXT IMAGE"),
            ("OAG_LAUNCHER_UP_DOWN", "UP/DOWN CHOOSE"),
            ("OAG_LAUNCHER_QUIT", ""),
        ]
        .into_iter()
        .map(|(id, text)| (id.into(), text.into()))
        .collect(),
    );
    Words::from_table(&table)
}
