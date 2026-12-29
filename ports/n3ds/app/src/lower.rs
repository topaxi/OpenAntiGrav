//! The lower screen during a race: the map of the race, or the figures a test build asks for
//! with the file `lowertext`.

use n3ds_drive::minimap::{HEIGHT, Minimap, Style, WIDTH};
use n3ds_drive::pure_results::Loaded;
use n3ds_drive::shell::Shell;
use oag_raceplay::front::Offer;

use crate::session::Session;

/// What the map takes its look from: the front end, and the pages that end Pure's race.
pub(crate) type Look<'a> = (Option<&'a Shell>, Option<&'a Loaded>);

/// What the lower screen shows of the race that is loaded.
pub(crate) struct Lower {
    /// The text lines that stand there; empty before anything was written.
    pub(crate) lines: Vec<String>,
    /// Whether this build shows the figures instead of the map.
    figures: bool,
    /// The race's map, once it was asked for; `Some(None)` where the circuit has no line.
    map: Option<Option<Minimap>>,
}

impl Lower {
    pub(crate) fn new(figures: bool) -> Self {
        Self {
            lines: Vec::new(),
            figures,
            map: None,
        }
    }

    /// Something else was written there, or another race was loaded.
    pub(crate) fn clear(&mut self) {
        self.lines.clear();
        self.map = None;
    }

    /// Shows a race that was just loaded. Drawing the whole map takes several pictures' time,
    /// so it is done before the race's clock starts.
    pub(crate) fn load(&mut self, session: &Session, offer: &Offer, look: Look<'_>) {
        self.clear();
        self.map(session, offer, look);
    }

    /// Brings the map up to the race's tick. False where there is none to show.
    pub(crate) fn map(&mut self, session: &Session, offer: &Offer, look: Look<'_>) -> bool {
        if self.figures {
            return false;
        }
        let map = self.map.get_or_insert_with(|| {
            let circuits = &offer.circuits;
            let named = (circuits.race.iter().chain(&circuits.zone))
                .find(|item| item.id == session.flown.circuit);
            let name = named.map_or("", |item| item.label.as_str());
            Minimap::new(&session.field, name, Style::of(look.0, look.1))
        });
        let Some(map) = map else { return false };
        map.follow(&session.field);
        let (mut height, mut width) = (0, 0);
        // SAFETY: the lower screen is open for the console, single buffered and RGB565, and
        // only this thread writes it.
        let screen = unsafe {
            let screen = ctru_sys::gfxGetFramebuffer(
                ctru_sys::GFX_BOTTOM,
                ctru_sys::GFX_LEFT,
                &mut height,
                &mut width,
            );
            std::slice::from_raw_parts_mut(screen.cast::<u16>(), WIDTH * HEIGHT)
        };
        let mut touched: Option<(usize, usize)> = None;
        map.take(|x, column| {
            screen[x * HEIGHT..][..HEIGHT].copy_from_slice(column);
            touched = Some((touched.map_or(x, |(first, _)| first), x + 1));
        });
        if let Some((first, end)) = touched {
            let written = &screen[first * HEIGHT..end * HEIGHT];
            // SAFETY: the range lies in the framebuffer.
            unsafe {
                ctru_sys::GSPGPU_FlushDataCache(
                    written.as_ptr().cast(),
                    std::mem::size_of_val(written) as u32,
                );
            }
        }
        true
    }
}
