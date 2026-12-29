//! The desktop's chooser over the games of the card's ISO folder
//! (`oag_ui_screens::shell::launcher`, its route look), with the console's own words for its
//! buttons. Everything it loads is let go before a race loads.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use glam::Mat4;
use n3ds_drive::ui::Screen;
use n3ds_drive::{Input, TICK_SECONDS};
use oag_core::buttons::Button;
use oag_core::repeat::MenuNav;
use oag_texture::replacer::Image;
use oag_ui::font::{Atlas, builtin};
use oag_ui::frontend::Draw;
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};
use oag_ui::strings::project_table;
use oag_ui_screens::shell::launcher::{Candidate, Chooser, State, art, cards::Words, route};

use crate::iso::Game;
use crate::pages::{self, Band, glyph_bands, sheet_in_place};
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
    let wanted = script::named(games);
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
    change: Change,
}

/// Pictures timed after the cursor moved: longer than the route takes to settle.
const TIMED: u32 = 45;

/// What the pictures of the last change between two games cost, in microseconds: the shared
/// draw list, its quads, the chip's list, and the wait for the chip and the screen.
#[derive(Default)]
struct Change {
    pictures: u32,
    parts: [(u32, u32); 4],
    whole: u32,
}

impl Change {
    /// One more picture, its parts between the five clock readings.
    fn add(&mut self, at: [u32; 5]) {
        self.pictures += 1;
        for (part, (from, to)) in self.parts.iter_mut().zip(at.iter().zip(&at[1..])) {
            let took = to.wrapping_sub(*from);
            *part = (part.0 + took, part.1.max(took));
        }
        self.whole = self.whole.max(at[4].wrapping_sub(at[0]));
    }

    fn line(&self) -> String {
        let mean = |part: usize| self.parts[part].0 / self.pictures.max(1);
        let whole: u32 = self.parts.iter().map(|part| part.0).sum();
        format!(
            "change between games: {} pictures in {} ms, worst {} us; list {}/{} quads {}/{} \
             send {}/{} wait {}/{} us",
            self.pictures,
            whole / 1000,
            self.whole,
            mean(0),
            self.parts[0].1,
            mean(1),
            self.parts[1].1,
            mean(2),
            self.parts[2].1,
            mean(3),
            self.parts[3].1,
        )
    }
}

/// The screen's blanks since the last picture: the launcher moves by the time that went by,
/// not by the pictures the console managed.
struct Clock(u32);

/// The most of them made up for at once, so that a stop does not become a jump.
const MISSED: u32 = 5;

impl Clock {
    fn new() -> Self {
        Self(gu::blanks())
    }

    /// The blanks that passed without a picture of their own.
    fn missed(&mut self) -> u32 {
        let at = gu::blanks();
        let passed = at.wrapping_sub(core::mem::replace(&mut self.0, at));
        passed.saturating_sub(1).min(MISSED)
    }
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
        let mut loaded = art::build(art, games.len(), true, PIXELS);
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
        let pages = unsafe { sheet_in_place(&mut loaded.sheet) }?;
        Ok(Self {
            chooser,
            loaded,
            pages,
            face,
            atlas,
            screen: Screen::default(),
            change: Change::default(),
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
        // The chip draws one picture while the next is laid out.
        screen.deferred = true;
        screen.flush();
        let mut clock = Clock::new();
        let (mut input, mut nav) = (Input::default(), MenuNav::default());
        let mut held = pad().buttons;
        let mut frames = 0;
        // The titles turn into one another once this is done, a few rows a picture.
        let (began, mut ready) = (now(), false);
        let mut timed = TIMED + 1;
        let back =
            oag_ui::roles::chooser_back(crate::settings::Settings::kept().options.menu_back());
        let picked = loop {
            let data = pad();
            if data.buttons.bits() != held.bits() {
                *idle = u32::MAX;
            }
            held = data.buttons;
            nav.feed(TICK_SECONDS, recorded(&data).held, &mut input);
            for _ in 0..clock.missed() {
                self.chooser.tick_clock();
            }
            let cursor = self.chooser.cursor();
            let mut picked = self.chooser.update(&mut input, back);
            if self.chooser.cursor() != cursor {
                self.change = Change::default();
                timed = 0;
            }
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
            let from = now();
            let list = self.chooser.draw(&self.loaded.sheet);
            self.present(&mut screen, &list, from);
            timed = timed.saturating_add(1);
            if timed == TIMED {
                report.say(self.change.line());
                report.save_aside();
            }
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
            while !(0..=clock.missed()).any(|_| self.chooser.step_leaving()) {
                let from = now();
                let list = self.chooser.cover(&self.loaded.sheet, 1.0);
                self.present(&mut screen, &list, from);
            }
        }
        // The GE is done with the pages before they are let go.
        screen.reset_buffers();
        Ok(picked)
    }

    /// Draws `list`, whose making began at `from`.
    fn present(&mut self, screen: &mut gu::Gpu, list: &[Draw], from: u32) {
        let listed = now();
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
        let set = now();
        screen.begin_frame(0xff00_0000, Mat4::IDENTITY, Mat4::IDENTITY);
        pages::submit(
            &self.screen,
            oag_display::space::SCREEN,
            [&self.pages, &self.face, &[], &[]],
        );
        let sent = now();
        screen.submit_paced(1);
        self.change.add([from, listed, set, sent, now()]);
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
