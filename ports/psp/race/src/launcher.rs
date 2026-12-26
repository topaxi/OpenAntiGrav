//! The desktop's chooser over the games of the card's ISO folder
//! (`oag_ui_screens::shell::launcher`, its route look), with the console's own words for its
//! buttons. Everything it loads is let go before a race loads.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use glam::Mat4;
use n3ds_drive::Input;
use n3ds_drive::ui::Screen;
use oag_core::buttons::Button;
use oag_texture::replacer::Image;
use oag_ui::font::{Atlas, builtin};
use oag_ui::frontend::Draw;
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};
use oag_ui::strings::project_table;
use oag_ui_screens::shell::launcher::{Candidate, Chooser, State, art, cards::Words, route};

use crate::iso::Game;
use crate::pages::{self, Band, glyph_bands, sheet_views};
use crate::{Report, free, gu, lowest_free, mark_free, now, pad, recorded, script};

/// A grid unit of the launcher is a pixel of the console's screen.
const PIXELS: f32 = 1.0;

/// Pictures a run that opens the chooser and picks by itself leaves it up (`quick.txt`,
/// `launcher`).
const SHOWN: u32 = 90;

/// Which game to race, or `None` to go on to the recorded races.
///
/// `failed` are images that would not start, marked so on their cards; `idle` as
/// [`crate::play`]'s menu counts it.
pub(crate) fn choose(
    report: &mut Report,
    games: &[Game],
    failed: &[String],
    idle: &mut u32,
) -> Result<Option<Game>, String> {
    // The card's file system may give the name in capitals.
    let wanted = script::image().and_then(|part| {
        let part = part.to_ascii_lowercase();
        games
            .iter()
            .find(|g| g.name().to_ascii_lowercase().contains(&part))
    });
    let auto = script::launcher();
    if let Some(game) = wanted.filter(|_| !auto) {
        return Ok(Some(game.clone()));
    }
    // A test run that names no image races the first one: nobody is there to choose.
    if !auto && !script::races().is_empty() {
        return Ok(games.first().cloned());
    }
    let before = free();
    mark_free();
    let began = now();
    let mut shown = Shown::load(report, games, failed)?;
    if let Some(game) = wanted {
        shown.focus(&game.path);
    }
    let built = free();
    report.say(format!(
        "launcher loaded in {} ms; sheet {} B; free: largest {} total {} before, \
         {} total {} after, lowest {} B",
        now().wrapping_sub(began) / 1000,
        shown.loaded.sheet.rgba.len(),
        before.0,
        before.1,
        built.0,
        built.1,
        lowest_free(),
    ));
    report.save();
    let picked = shown.run(report, idle, auto.then_some(SHOWN))?;
    drop(shown);
    route::release_fields();
    let released = free();
    report.say(format!(
        "launcher let go; free: largest {} total {} B",
        released.0, released.1
    ));
    report.save();
    Ok(picked.and_then(|path| games.iter().find(|g| g.path == path).cloned()))
}

/// The rows of a title letter's distance field worked out between two pictures, about 2 ms
/// each on a PSP.
const ROWS_A_PICTURE: usize = 4;

/// The chooser and the pages it is drawn from.
struct Shown {
    chooser: Chooser,
    /// The art's sheet, which [`Self::pages`] read where it lies: it goes after them.
    loaded: art::Loaded,
    pages: Vec<Band>,
    face: Vec<Band>,
    atlas: &'static Atlas,
    screen: Screen,
}

impl Shown {
    #[inline(never)]
    fn load(report: &mut Report, games: &[Game], failed: &[String]) -> Result<Self, String> {
        let image = |p: oag_source::art::Picture| Image {
            width: p.width,
            height: p.height,
            rgba: p.rgba,
        };
        let t0 = now();
        let art: Vec<_> = games
            .iter()
            .filter_map(|game| {
                let art = oag_source::art::read(&game.path, |_| None)?;
                Some(art::Art {
                    source: game.path.clone(),
                    name: art.name,
                    picture: image(art.picture),
                    logo: art.logo.map(image),
                })
            })
            .collect();
        let t1 = now();
        let loaded = art::build(art, games.len(), true, PIXELS);
        let t2 = now();
        report.say(format!(
            "art {} ms, sheet {} ms",
            t1.wrapping_sub(t0) / 1000,
            t2.wrapping_sub(t1) / 1000
        ));
        let rows = games
            .iter()
            .map(|game| Candidate {
                source: game.path.clone(),
                name: game.name().into(),
                platform: oag_disc::Platform::Psp,
                serial: game.serial.clone(),
                state: State::Playable(game.title),
            })
            .collect();
        let mut chooser = Chooser::new(rows)
            .with_cards(words(), Default::default())
            .with_route(true)
            .with_art_pixels(PIXELS);
        for (source, name) in &loaded.pictures {
            chooser.set_picture(source, name);
        }
        for source in failed {
            chooser.mark_failed(source);
        }
        chooser.set_stage(0.0, 0.0, true);
        let atlas = builtin();
        let face = glyph_bands(atlas)?;
        // SAFETY: the sheet is this struct's, unchanged for as long as the pages are.
        let pages = unsafe { sheet_views(&loaded.sheet) }?;
        Ok(Self {
            chooser,
            loaded,
            pages,
            face,
            atlas,
            screen: Screen::default(),
        })
    }

    /// Puts the cursor on the card of `source`.
    fn focus(&mut self, source: &str) {
        if let Some(at) = self.chooser.rows().iter().position(|r| r.source == source) {
            self.chooser.set_cursor(at);
        }
    }

    /// The chooser until a game is picked, or nothing was pressed for `idle` frames. `after`
    /// frames picks the cursor's by itself.
    fn run(
        &mut self,
        report: &mut Report,
        idle: &mut u32,
        after: Option<u32>,
    ) -> Result<Option<String>, String> {
        let mut screen = gu::Gpu::new();
        screen.vsync = true;
        screen.flush();
        let mut input = Input::default();
        let mut held = pad().buttons;
        let mut frames = 0;
        // The titles turn into one another once this is done, a few rows a picture.
        let (began, mut ready) = (now(), false);
        let picked = loop {
            let data = pad();
            if data.buttons.bits() != held.bits() {
                *idle = u32::MAX;
            }
            held = data.buttons;
            recorded(&data).snapshot(&mut input);
            let mut picked = self.chooser.update(&mut input, Button::Circle);
            if after == Some(frames) {
                picked = self.chooser.pick();
            }
            frames += 1;
            if let Some(source) = picked {
                break Some(source);
            }
            if *idle == 0 {
                break None;
            }
            *idle = idle.saturating_sub(1);
            let list = self.chooser.draw(&self.loaded.sheet);
            self.present(&mut screen, &list);
            if !ready && self.chooser.warm_title_fields(ROWS_A_PICTURE) {
                ready = true;
                report.say(format!(
                    "title letters ready {} ms after the first picture",
                    now().wrapping_sub(began) / 1000
                ));
                report.save_aside();
            }
        };
        // The picked game's picture grows to the screen and stays there while it loads.
        if picked.is_some() && self.chooser.leave() {
            while !self.chooser.step_leaving() {
                let list = self.chooser.cover(&self.loaded.sheet, 1.0);
                self.present(&mut screen, &list);
            }
        }
        // The GE is done with the pages before they are let go.
        screen.reset_buffers();
        Ok(picked)
    }

    fn present(&mut self, screen: &mut gu::Gpu, list: &[Draw]) {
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
        self.screen.clear();
        self.screen.set(list, &faces, 0);
        screen.begin_frame(0xff00_0000, Mat4::IDENTITY, Mat4::IDENTITY);
        pages::submit(
            &self.screen,
            oag_display::space::SCREEN,
            [&self.pages, &self.face, &[], &[]],
        );
        screen.end_frame();
        screen.show(true);
    }
}

/// The footer's words, with the console's buttons; there is no quit hint, HOME quits.
fn words() -> Words {
    let mut table = project_table(None);
    table.merge(
        [
            ("OAG_LAUNCHER_START", "X START"),
            ("OAG_LAUNCHER_PICTURE", "SQUARE NEXT IMAGE"),
            ("OAG_LAUNCHER_UP_DOWN", "UP/DOWN CHOOSE"),
            ("OAG_LAUNCHER_QUIT", ""),
        ]
        .into_iter()
        .map(|(id, text)| (id.into(), text.into()))
        .collect(),
    );
    Words::from_table(&table)
}
