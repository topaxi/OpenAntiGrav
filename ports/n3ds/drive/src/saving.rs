//! The consoles' saves: one write at a time off the frame thread, and the desktop's notice over
//! them (`docs/ui/save-notice.md`, "The consoles"). A port owns the thread and the painter; what
//! is written when, what is said and what is drawn are here.

use core::sync::atomic::{AtomicBool, Ordering};

use oag_hud::sprite::Sheet;
use oag_records::copies::{self, Card, Slot};
use oag_title::save_icon::{SaveArt, SaveIcon};
use oag_title::save_words::SaveWords;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::Skin;
use oag_ui::save_notice::{self, Asking, Notice, Place, SaveNotice, Source, Sources};
use oag_ui::storage_warning;
use oag_ui_screens::prompt::{Confirm, ConfirmLabels, Outcome};
use oag_ui_screens::save_picture;

use oag_core::buttons::Input;

/// The layout's own screen, which the desktop's window is fitted to.
pub const GRID: (f32, f32) = (480.0, 272.0);

/// The files a console keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum File {
    Records,
    Settings,
}

impl File {
    pub const ALL: [Self; 2] = [Self::Records, Self::Settings];

    #[must_use]
    pub const fn source(self) -> Source {
        match self {
            Self::Records => Source::Records,
            Self::Settings => Source::Settings,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Records => 0,
            Self::Settings => 1,
        }
    }
}

/// What is being written and what waits. The text last handed over is kept, so that a read of a
/// file whose write has not ended gives what the card is about to hold, and so that a failed
/// write can be tried again.
#[derive(Default)]
pub struct Queue {
    running: Option<File>,
    waiting: [Option<String>; 2],
    latest: [Option<String>; 2],
    failed: Sources,
}

impl Queue {
    /// `text` is to be written; a text of the same file still waiting is dropped for it.
    pub fn push(&mut self, file: File, text: String) {
        self.latest[file.index()] = Some(text.clone());
        self.waiting[file.index()] = Some(text);
    }

    /// The text last handed over, which the card may not hold yet.
    #[must_use]
    pub fn latest(&self, file: File) -> Option<&str> {
        self.latest[file.index()].as_deref()
    }

    /// The next write to start, records first, where none is running.
    pub fn start(&mut self) -> Option<(File, String)> {
        if self.running.is_some() {
            return None;
        }
        let (file, text) = File::ALL
            .into_iter()
            .find_map(|file| self.waiting[file.index()].take().map(|text| (file, text)))?;
        self.running = Some(file);
        Some((file, text))
    }

    /// The running write ended.
    pub fn done(&mut self, file: File, written: bool) {
        self.running = None;
        self.set(file, written);
    }

    /// A save of `file` that cannot be made at all, as where the card gave no records.
    pub fn lost(&mut self, file: File) {
        self.set(file, false);
    }

    fn set(&mut self, file: File, written: bool) {
        self.failed = File::ALL.into_iter().fold(Sources::NONE, |set, other| {
            let failed = if other == file {
                !written
            } else {
                self.failed.has(other.source())
            };
            if failed {
                set.with(other.source())
            } else {
                set
            }
        });
    }

    /// Whether anything is being written or waits to be.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.running.is_some() || self.waiting.iter().any(Option::is_some)
    }

    #[must_use]
    pub fn pending(&self) -> Sources {
        File::ALL
            .into_iter()
            .filter(|&file| self.running == Some(file) || self.waiting[file.index()].is_some())
            .fold(Sources::NONE, |set, file| set.with(file.source()))
    }

    #[must_use]
    pub fn failed(&self) -> Sources {
        self.failed
    }

    /// The question about `source` was answered; `again` writes the same text once more.
    pub fn answered(&mut self, source: Source, again: bool) {
        for file in File::ALL {
            if file.source() != source {
                continue;
            }
            self.failed = File::ALL
                .into_iter()
                .filter(|other| *other != file && self.failed.has(other.source()))
                .fold(Sources::NONE, |set, other| set.with(other.source()));
            if again && let Some(text) = self.latest[file.index()].clone() {
                self.push(file, text);
            }
        }
    }
}

/// Test words that make a save slow, fail or stop half way (`docs/ui/save-notice.md`, "Testing a
/// slow or failing save"): `saveslow=<ms>`, `savefail` or `savefail=records|settings`, and
/// `savecut=main:<bytes>` or `savecut=new:<bytes>`, which writes that much of that copy and then
/// stops for good, for ending the program inside a save.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rigged {
    pub slow_ms: u32,
    fail: Option<Option<File>>,
    cut: Option<(Slot, usize)>,
}

impl Rigged {
    /// Takes `word` if it is one of these.
    pub fn take(&mut self, word: &str) -> bool {
        if let Some(ms) = word.strip_prefix("saveslow=") {
            self.slow_ms = ms.parse().unwrap_or(0);
        } else if word == "savefail" {
            self.fail = Some(None);
        } else if let Some(name) = word.strip_prefix("savefail=") {
            self.fail = Some(match name {
                "records" => Some(File::Records),
                "settings" => Some(File::Settings),
                _ => None,
            });
        } else if let Some(at) = word.strip_prefix("savecut=") {
            self.cut = at.split_once(':').and_then(|(copy, bytes)| {
                let copy = match copy {
                    "main" => Slot::Main,
                    "new" => Slot::Second,
                    _ => return None,
                };
                Some((copy, bytes.parse().ok()?))
            });
        } else {
            return false;
        }
        true
    }

    /// Whether this write of `file` is to fail; a failure asked for happens once.
    pub fn fails(&mut self, file: File) -> bool {
        let asked = self
            .fail
            .is_some_and(|only| only.is_none_or(|one| one == file));
        if asked {
            self.fail = None;
        }
        asked
    }

    /// `copies::save` of `text`, as asked: after `slow_ms`, refused where `fail`, or stopped
    /// half way. `sleep` waits that many milliseconds.
    ///
    /// # Errors
    ///
    /// Why it was not written.
    pub fn save(
        &self,
        fail: bool,
        card: &mut impl Card,
        text: &str,
        mut sleep: impl FnMut(u32),
        mut said: impl FnMut(&str),
    ) -> Result<Vec<String>, String> {
        if self.slow_ms > 0 {
            sleep(self.slow_ms);
        }
        if fail {
            return Err("a failure asked for by savefail".into());
        }
        match self.cut {
            Some((copy, bytes)) => copies::save(
                &mut Stopping {
                    over: false,
                    card,
                    copy,
                    bytes,
                    sleep: &mut sleep,
                    said: &mut said,
                },
                text,
            ),
            None => copies::save(card, text),
        }
    }
}

/// Set as the program is left: a write stopped by `savecut` then ends, with nothing more written,
/// so the wait for the running write does not last for ever.
pub static LEAVING: AtomicBool = AtomicBool::new(false);

/// A card that writes a start of one copy and then stands still until the program is left. From
/// the cut on it takes nothing more.
struct Stopping<'a, C: Card> {
    over: bool,
    card: &'a mut C,
    copy: Slot,
    bytes: usize,
    sleep: &'a mut dyn FnMut(u32),
    said: &'a mut dyn FnMut(&str),
}

impl<C: Card> Card for Stopping<'_, C> {
    fn read(&mut self, which: Slot) -> Result<Option<Vec<u8>>, String> {
        self.card.read(which)
    }

    fn write(&mut self, which: Slot, bytes: &[u8]) -> bool {
        if self.over {
            return false;
        }
        if which != self.copy {
            return self.card.write(which, bytes);
        }
        self.card
            .write(which, &bytes[..self.bytes.min(bytes.len())]);
        self.over = true;
        (self.said)("savecut: the copy is cut, the program may be ended now");
        while !LEAVING.load(Ordering::Relaxed) {
            (self.sleep)(100);
        }
        false
    }

    fn set_aside(&mut self) -> bool {
        !self.over && self.card.set_aside()
    }

    fn name(&self) -> &'static str {
        self.card.name()
    }

    fn reads(&self, text: &str) -> Result<(), String> {
        self.card.reads(text)
    }
}

/// The icon's pictures for a title on a console: its stick as the disc or program holds it,
/// else our own drawing with a line saying why. `picture` is the untinted stick where it read.
#[must_use]
pub fn sheet(
    title: &oag_title::Title,
    picture: Result<(Vec<u8>, u32, u32), String>,
    report: &mut Vec<String>,
) -> Sheet {
    let images = match title.save_icon.on(oag_title::Platform::Psp).art {
        SaveArt::Stick {
            menu_tint,
            race_tint,
            ..
        } => match picture {
            Ok(picture) => save_picture::tinted(&picture, menu_tint, race_tint),
            Err(why) => {
                report.push(format!("save icon: {why}, so the engine's own is drawn"));
                vec![save_picture::own()]
            }
        },
        _ => vec![save_picture::own()],
    };
    Sheet::build_with(&[], images, report)
}

/// The stick `title` draws its icon from, out of the disc.
///
/// # Errors
///
/// Why it does not read, or that the title's icon is not a stick.
pub fn stick(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> Result<(Vec<u8>, u32, u32), String> {
    match title.save_icon.on(oag_title::Platform::Psp).art {
        SaveArt::Stick { from, .. } => save_picture::stick(archives, from, report),
        _ => Err("this title's icon is not the stick".into()),
    }
}

/// The file in the player's folder that holds the stick as the converter read it.
pub const STICK_FILE: &str = "save-icon.bin";

/// The stick as [`STICK_FILE`] holds it: width, height, then the pixels.
#[must_use]
pub fn pack_stick((rgba, width, height): &(Vec<u8>, u32, u32)) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + rgba.len());
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(rgba);
    bytes
}

/// The stick out of [`STICK_FILE`]'s bytes.
///
/// # Errors
///
/// The bytes are not a picture of the size they name.
pub fn unpack_stick(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let number = |at: usize| {
        bytes
            .get(at..at + 4)
            .and_then(|four| four.try_into().ok())
            .map(u32::from_le_bytes)
    };
    let (Some(width), Some(height)) = (number(0), number(4)) else {
        return Err(format!("{STICK_FILE} is cut short"));
    };
    let rgba = &bytes[8..];
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels * 4 != rgba.len() as u64 {
        return Err(format!("{STICK_FILE} is not a {width}x{height} picture"));
    }
    Ok((rgba.to_vec(), width, height))
}

/// The boxes of a page's footer text, which the failure line keeps off: every row of `list`
/// low enough to be one, as wide as the screen.
#[must_use]
pub fn footer_of(list: &[Draw]) -> Vec<[f32; 4]> {
    list.iter()
        .filter_map(|draw| match draw {
            Draw::Text { y, .. } if *y >= GRID.1 * 0.85 => Some([0.0, *y, GRID.0, GRID.1 - *y]),
            _ => None,
        })
        .collect()
}

/// The notice and the question over a console's screen.
pub struct Saving {
    model: SaveNotice,
    asking: Asking,
    prompt: Option<(Source, Confirm)>,
    icon: Option<SaveIcon>,
    words: SaveWords,
    sheet: Sheet,
    /// Microseconds not yet ticked.
    owed: u32,
}

/// A tick of the notice's clock, in microseconds.
const TICK_US: u32 = 16_667;
/// The most time one frame hands the clock: past this it was a load, not a slow frame.
const MOST_US: u32 = 60 * TICK_US;

impl Saving {
    /// The notice of a race or a menu of `title`, drawing from `sheet`.
    #[must_use]
    pub fn new(title: &oag_title::Title, sheet: Sheet) -> Self {
        Self {
            model: SaveNotice::default(),
            asking: Asking::default(),
            prompt: None,
            icon: Some(title.save_icon.on(oag_title::Platform::Psp)),
            words: *title.save_words,
            sheet,
            owed: 0,
        }
    }

    /// The pictures the icon's draw names.
    #[must_use]
    pub fn pictures(&self) -> &Sheet {
        &self.sheet
    }

    /// Lets the pictures' pixels go once a port has copied them to its own memory.
    pub fn release_pixels(&mut self) {
        self.sheet.rgba = Vec::new();
    }

    /// The notice's clock, moved on by `us` of real time.
    pub fn advance(&mut self, us: u32, queue: &Queue) {
        self.owed = self.owed.saturating_add(us).min(MOST_US);
        while self.owed >= TICK_US {
            self.owed -= TICK_US;
            self.model.tick(queue.pending(), queue.failed());
        }
    }

    /// Asks about a failed save where the menu is `free`. `strings` words it.
    pub fn ask(&mut self, queue: &Queue, free: bool, strings: &StringTable) {
        let showing = self.prompt.as_ref().map(|(source, _)| *source);
        let Some(source) = self.asking.ask(queue.failed(), showing, free) else {
            return;
        };
        let (yes, no) = save_notice::answers(strings);
        let labels = ConfirmLabels {
            title: String::new(),
            message: save_notice::question(source, &self.words, strings),
            yes,
            no,
        };
        self.prompt = Some((source, Confirm::opened_on_yes(labels)));
    }

    /// Whether the question is up, which takes every press.
    #[must_use]
    pub fn asks(&self) -> bool {
        self.prompt.is_some()
    }

    /// One frame's presses on the question; `roles` are the title's back and help buttons.
    pub fn press(&mut self, input: &mut Input, roles: oag_ui::roles::Roles, queue: &mut Queue) {
        let Some((source, confirm)) = &mut self.prompt else {
            return;
        };
        let source = *source;
        confirm.set_roles(roles);
        let again = match confirm.update(input) {
            Outcome::Pending => return,
            Outcome::Accepted => true,
            Outcome::Cancelled => false,
        };
        self.prompt = None;
        self.asking.answered();
        queue.answered(source, again);
    }

    /// The question on `skin`, over the page; empty with none up.
    #[must_use]
    pub fn question(&self, skin: &Skin) -> Vec<Draw> {
        self.prompt
            .as_ref()
            .map_or_else(Vec::new, |(_, confirm)| confirm.draw(skin))
    }

    /// The notice over a screen, in [`GRID`] units: the icon's sprite from [`Saving::pictures`],
    /// or the failure's box and line in the built-in face. `footer` are the boxes of the menu's
    /// footer text, which the line keeps off. Empty while the question says it.
    #[must_use]
    pub fn draws(&self, racing: bool, footer: &[[f32; 4]], strings: &StringTable) -> Vec<Draw> {
        let (Some(notice), None) = (self.model.notice(), self.asking.asked()) else {
            return Vec::new();
        };
        match notice {
            Notice::Saving { source, ticks } => {
                let (spot, alpha) = save_notice::icon_look(self.icon, racing, ticks);
                save_picture::draw(&self.sheet, source, racing, GRID, spot, alpha)
                    .into_iter()
                    .collect()
            }
            Notice::Failed(_) => {
                let text = save_notice::failed_text(strings);
                let place: Place = save_notice::failed_place(racing, &text, GRID, footer);
                save_notice::draw(&text, GRID, place)
            }
        }
    }

    /// The boot notice's icon in `rect` `ticks` after it came up, from [`Saving::pictures`].
    #[must_use]
    pub fn boot_icon(&self, rect: [f32; 4], ticks: u32) -> Option<Draw> {
        let placed = self.sheet.get(save_picture::PROFILE)?;
        let (width, height) = (placed.width as f32, placed.height as f32);
        Some(save_notice::draw_icon(
            rect,
            placed.sheet_rect([0.0, 0.0, width, height]),
            storage_warning::icon_alpha(ticks),
        ))
    }

    /// The notice on screen in words, for a port's report: the failure's line, or `icon`.
    #[must_use]
    pub fn said(&self, strings: &StringTable) -> Option<String> {
        match self.model.notice()? {
            Notice::Saving { .. } => Some("icon".into()),
            Notice::Failed(_) => Some(save_notice::failed_text(strings)),
        }
    }
}

#[cfg(test)]
mod tests;
