//! The picture on the right-hand side of Wipeout Pure's SINGLE PLAYER screens,
//! played: the art is `oag_raceplay::campaign::pure_art`'s, read on a worker,
//! faded in and drawn from a sheet of its own.

use anyhow::Result;
use oag_thread::prepared::Prepared;
use oag_ui::language::StringTable;
use oag_ui_screens::picker::slideshow::Slideshow;

use oag_raceplay::campaign::pure_art::{Art, Fills, Key, load};

/// Seconds a picture takes to arrive when its widgets author no
/// `transition`. **Chosen, not measured**: 0.5 s, the picker's own panel transition
/// (`docs/ui/selection-screens.md`).
pub const FADE_SECONDS: f32 = 0.5;

/// The longest the frame that moves the cursor waits for the row's art, half a 60 Hz frame.
/// Chosen.
const OPENING_WAIT: std::time::Duration = std::time::Duration::from_millis(8);

/// A worker's read of one row's art, with the archives it borrowed.
struct Landed {
    archives: oag_assets::Archives,
    key: Key,
    art: Result<Art>,
    report: Vec<String>,
}

/// The art on screen for the focused row, loaded on demand and drawn from a
/// sheet of its own: the front end's, extended with every texture shown so far.
#[expect(missing_debug_implementations, reason = "holds an open archive")]
pub struct Player {
    /// `None` while a worker holds them, reading [`Self::reading`].
    archives: Option<oag_assets::Archives>,
    reading: Option<Prepared<Landed>>,
    base: oag_hud::sprite::Sheet,
    globals: Vec<(String, String)>,
    strings: StringTable,
    selection: (String, String),
    fills: Fills,
    /// The key last asked for, whether or not its art read: a key that failed
    /// is not read again every tick.
    asked: Option<Key>,
    shown: Option<Slideshow>,
    sheet: Option<oag_hud::sprite::Sheet>,
    uploaded: bool,
    since: f32,
}

impl Player {
    /// A player reading `archives`, drawing on `base`'s textures.
    #[must_use]
    pub fn new(
        archives: oag_assets::Archives,
        base: oag_hud::sprite::Sheet,
        globals: Vec<(String, String)>,
        strings: StringTable,
        selection: (String, String),
        fills: Fills,
    ) -> Self {
        Self {
            archives: Some(archives),
            reading: None,
            base,
            globals,
            strings,
            selection,
            fills,
            asked: None,
            shown: None,
            sheet: None,
            uploaded: false,
            since: 0.0,
        }
    }

    /// Shows the art `key` names, or nothing. Does nothing when it is the art already shown;
    /// otherwise reads it on a worker and restarts its arrival when it lands (at once when it
    /// is in within [`OPENING_WAIT`]). A key whose art will not read draws nothing and says why.
    pub fn show(&mut self, key: Option<Key>) {
        if self.asked == key {
            return;
        }
        self.since = 0.0;
        self.shown = None;
        self.asked.clone_from(&key);
        self.start();
        if self
            .reading
            .as_ref()
            .is_some_and(|read| read.wait_within(OPENING_WAIT))
        {
            self.poll();
        }
    }

    /// Starts reading the art asked for, unless a read is already under way: it starts the next
    /// one when it lands.
    fn start(&mut self) {
        if self.reading.is_some() {
            return;
        }
        let Some(key) = self.asked.clone() else {
            return;
        };
        let Some(mut archives) = self.archives.take() else {
            return;
        };
        let (globals, strings, selection) = (
            self.globals.clone(),
            self.strings.clone(),
            self.selection.clone(),
        );
        self.reading = Some(Prepared::spawn("pure-art", move || {
            let globals: Vec<(&str, &str)> = globals
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect();
            let mut report = Vec::new();
            let art = load(
                &mut archives,
                &key,
                (selection.0.as_str(), selection.1.as_str()),
                &globals,
                &strings,
                &mut report,
            );
            Landed {
                archives,
                key,
                art,
                report,
            }
        }));
    }

    /// Takes in a read that has landed.
    fn poll(&mut self) {
        if !self.reading.as_ref().is_some_and(Prepared::is_ready) {
            return;
        }
        let Some(landed) = self.reading.take().and_then(|mut read| read.take()) else {
            return;
        };
        self.apply(landed);
    }

    /// Waits for the art asked for and shows it: for a still, drawn once.
    pub fn settle(&mut self) {
        while let Some(mut read) = self.reading.take() {
            let Some(landed) = read.take() else {
                return;
            };
            self.apply(landed);
        }
    }

    fn apply(&mut self, landed: Landed) {
        let Landed {
            archives,
            key,
            art,
            report,
        } = landed;
        self.archives = Some(archives);
        for line in report {
            log::warn!("SINGLE PLAYER art: {line}");
        }
        // The cursor moved on while this was read.
        if self.asked.as_ref() != Some(&key) {
            self.start();
            return;
        }
        match art {
            Ok(mut art) => {
                self.since = 0.0;
                if let Key::Entry {
                    track: Some(track), ..
                } = &key
                {
                    self.fills.apply(track, &mut art.show);
                }
                let current = self.sheet.as_ref().unwrap_or(&self.base);
                if art.stills.iter().any(|(src, _)| current.get(src).is_none()) {
                    let mut report = Vec::new();
                    self.sheet = Some(current.extended_replaced(&art.stills, &mut report));
                    self.uploaded = false;
                    for line in report {
                        log::debug!("SINGLE PLAYER art: {line}");
                    }
                }
                self.shown = Some(art.show);
            }
            Err(error) => {
                log::warn!("SINGLE PLAYER art for {key:?}: {error:#} - nothing is drawn there")
            }
        }
    }

    /// Whether the art asked for is still being read.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Takes in a landed read and moves the arrival clock on.
    pub fn advance(&mut self, seconds: f32) {
        self.poll();
        self.since += seconds.max(0.0);
    }

    /// The sheet the renderer has to draw from, the first time it changes.
    pub fn take_sheet(&mut self) -> Option<&oag_hud::sprite::Sheet> {
        if self.uploaded {
            return None;
        }
        self.uploaded = true;
        self.sheet.as_ref()
    }

    fn placed(&self, src: &str) -> Option<oag_ui::frontend::Placed> {
        self.sheet.as_ref().unwrap_or(&self.base).get(src)
    }

    /// The picture on screen now, faded in over its own authored `transition`
    /// (the longest one its images carry), else [`FADE_SECONDS`]. `back` is the part of a
    /// 60 Hz step a draw between steps is short of the next one, taken off its clock; `0.0` is
    /// the step itself.
    #[must_use]
    pub fn draws(&self, back: f32) -> Vec<oag_ui::frontend::Draw> {
        let Some(show) = &self.shown else {
            return Vec::new();
        };
        let authored = show
            .states()
            .iter()
            .flat_map(|state| &state.images)
            .map(|image| image.transition)
            .fold(0.0_f32, f32::max);
        let over = if authored > 0.0 {
            authored
        } else {
            FADE_SECONDS
        };
        let since = (self.since - back.max(0.0)).max(0.0);
        let alpha = (since / over).clamp(0.0, 1.0);
        show.draws(since, &|src| self.placed(src))
            .into_iter()
            .map(|draw| oag_ui_screens::picker::slideshow::fade_draw(draw, alpha))
            .collect()
    }
}
