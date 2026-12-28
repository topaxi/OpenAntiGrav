//! The card's writes, off the frame thread and one at a time, and the desktop's notice over
//! them (`docs/ui/save-notice.md`, "The consoles"). The queue, the notice and the question are
//! `n3ds_drive::saving`'s; here are the thread, the stick's painter and the program's one of
//! each. Every call is the main thread's.

use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::Instant;

use n3ds_drive::saving::{self, File, GRID, Queue, Rigged, Saving};
use oag_core::buttons::Input;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::Skin;
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};

use crate::gpu;
use crate::menu_gpu::Pages;
use crate::records::Sd;

struct Saver {
    queue: Queue,
    rigged: Rigged,
    /// Where the race's records go, which a test build keeps apart.
    records: Sd,
    writing: Option<(File, JoinHandle<(bool, Vec<String>)>)>,
    notice: Option<Notice>,
    lines: Vec<String>,
    last: Instant,
}

struct Notice {
    saving: Saving,
    pages: Pages,
    shown: bool,
}

thread_local! {
    static SAVER: RefCell<Saver> = RefCell::new(Saver::new());
}

fn with<T>(run: impl FnOnce(&mut Saver) -> T) -> T {
    SAVER.with(|saver| run(&mut saver.borrow_mut()))
}

/// Takes the test words and where this run's records go.
pub fn open(records: Sd) {
    with(|saver| {
        saver.records = records;
        // The `save` test file: the words that make a save slow or fail.
        let text = n3ds_drive::words::ROMFS.read("save").unwrap_or_default();
        for word in text.split_whitespace() {
            saver.rigged.take(word);
        }
    });
}

/// Loads the icon the converter put in the folder being played, the current directory, for
/// `title`. Call again where the title changes.
pub fn begin(title: &'static oag_title::Title) {
    with(|saver| {
        let picture = std::fs::read(saving::STICK_FILE)
            .map_err(|_| format!("no {} in the folder, convert it again", saving::STICK_FILE))
            .and_then(|bytes| saving::unpack_stick(&bytes));
        let sheet = saving::sheet(title, picture, &mut saver.lines);
        let mut saving = Saving::new(title, sheet);
        let pages = Pages::of(
            saving.pictures(),
            [Some(oag_ui::font::builtin()), None, None],
            2,
        );
        saving.release_pixels();
        saver.notice = pages.map(|pages| Notice {
            saving,
            pages,
            shown: false,
        });
        if saver.notice.is_none() {
            saver.lines.push("save icon: no memory".into());
        }
    });
}

/// `text` is to be written; the write starts now or after the one that runs.
pub fn push(file: File, text: String) {
    with(|saver| {
        saver.queue.push(file, text);
        saver.pump();
    });
}

/// A save of `file` that cannot be made at all.
pub fn lost(file: File) {
    with(|saver| saver.queue.lost(file));
}

/// The text of `file` the card has not taken yet.
pub fn latest(file: File) -> Option<String> {
    with(|saver| saver.queue.latest(file).map(str::to_owned))
}

/// Once a picture: ends a finished write, starts the next, and moves the notice's clock. The
/// lines to log.
pub fn frame() -> Vec<String> {
    with(|saver| {
        let now = Instant::now();
        let us = now.duration_since(std::mem::replace(&mut saver.last, now));
        let us = u32::try_from(us.as_micros()).unwrap_or(u32::MAX);
        saver.pump();
        if let Some(notice) = &mut saver.notice {
            notice.saving.advance(us, &saver.queue);
        }
        std::mem::take(&mut saver.lines)
    })
}

/// Waits for every write, as the program or the folder is left. The lines to log.
pub fn flush() -> Vec<String> {
    saving::LEAVING.store(true, Ordering::Relaxed);
    with(|saver| {
        while saver.writing.is_some() || saver.queue.busy() {
            saver.join();
            saver.pump();
        }
        std::mem::take(&mut saver.lines)
    })
}

/// Puts up the question about a failed save, where the menu is `free`; whether it is up, taking
/// the presses of `held` into `input`.
pub fn ask(
    free: bool,
    roles: oag_ui::roles::Roles,
    strings: &StringTable,
    input: &mut Input,
    held: u32,
) -> bool {
    with(|saver| {
        let Some(notice) = &mut saver.notice else {
            return false;
        };
        let was = notice.saving.asks();
        notice.saving.ask(&saver.queue, free, strings);
        if !was {
            return notice.saving.asks();
        }
        input.begin_frame(held);
        notice.saving.press(input, roles, &mut saver.queue);
        saver.pump();
        true
    })
}

/// The question over the page, in the menu's own skin.
pub fn question(skin: &Skin) -> Vec<Draw> {
    with(|saver| {
        saver
            .notice
            .as_ref()
            .map_or_else(Vec::new, |notice| notice.saving.question(skin))
    })
}

/// Lays the icon or the failure's line out for this frame. Call once a frame, before either
/// eye is drawn.
pub fn lay(racing: bool, footer: &[[f32; 4]], strings: &StringTable) {
    with(|saver| {
        if let Some(notice) = &mut saver.notice {
            let list = notice.saving.draws(racing, footer, strings);
            notice.lay(&list);
        }
    });
}

/// Lays the boot notice's icon `ticks` after it came up, in [`lay`]'s place.
pub fn lay_boot_icon(rect: [f32; 4], ticks: u32) {
    with(|saver| {
        if let Some(notice) = &mut saver.notice {
            let list: Vec<Draw> = notice.saving.boot_icon(rect, ticks).into_iter().collect();
            notice.lay(&list);
        }
    });
}

impl Notice {
    fn lay(&mut self, list: &[Draw]) {
        self.shown = !list.is_empty();
        if list.is_empty() {
            return;
        }
        let buttons = Substitution::default();
        let faces = Faces {
            atlas: oag_ui::font::builtin(),
            face_atlas: None,
            face_role: None,
            buttons_atlas: None,
            buttons_role: "",
            substitution: &buttons,
            hud: HudStretch::default(),
        };
        self.pages.lay_next(GRID, list, &faces);
    }
}

/// Over everything an eye has drawn.
pub fn draw(screen: &mut gpu::Gpu) {
    with(|saver| {
        if let Some(notice) = &mut saver.notice
            && notice.shown
        {
            notice.pages.draw(screen);
        }
    });
}

impl Saver {
    fn new() -> Self {
        Self {
            queue: Queue::default(),
            rigged: Rigged::default(),
            records: crate::records::RECORDS,
            writing: None,
            notice: None,
            lines: Vec::new(),
            last: Instant::now(),
        }
    }

    /// Waits for the running write, if any.
    fn join(&mut self) {
        let Some((file, thread)) = self.writing.take() else {
            return;
        };
        let (written, lines) = thread
            .join()
            .unwrap_or_else(|_| (false, vec!["not written".into()]));
        self.lines.extend(lines);
        self.queue.done(file, written);
    }

    /// Takes the finished write and starts the next.
    fn pump(&mut self) {
        if self
            .writing
            .as_ref()
            .is_some_and(|(_, thread)| thread.is_finished())
        {
            self.join();
        }
        let Some((file, text)) = self.queue.start() else {
            return;
        };
        let mut card = match file {
            File::Records => self.records,
            File::Settings => crate::records::SETTINGS,
        };
        let rigged = self.rigged;
        let fail = self.rigged.fails(file);
        let thread = std::thread::spawn(move || {
            let started = Instant::now();
            let name = oag_records::copies::Card::name(&card);
            let said = rigged.save(
                fail,
                &mut card,
                &text,
                |ms| std::thread::sleep(std::time::Duration::from_millis(u64::from(ms))),
                |line| println!("{line}"),
            );
            match said {
                Ok(mut lines) => {
                    let took = started.elapsed().as_millis();
                    lines.push(format!("{name} written in {took} ms, off the frame thread"));
                    (true, lines)
                }
                Err(why) => (false, vec![format!("{name} not written: {why}")]),
            }
        });
        self.writing = Some((file, thread));
    }
}
