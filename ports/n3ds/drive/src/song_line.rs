//! The song-name line over a console's race: the desktop's marquee
//! (`oag_raceplay::now_playing`), fed by whatever the port's music owner is playing.

use crate::field::Field;
use oag_hud::now_playing::Marquee;
use oag_raceplay::now_playing::View;
use oag_sound::SongName;

/// The marquee, where the title authors one and its layout loaded.
#[derive(Debug, Default)]
pub(crate) struct SongLine {
    view: Option<View>,
}

impl SongLine {
    pub(crate) fn load(
        archives: &mut oag_assets::Archives,
        title: &oag_title::Title,
        hud: &oag_hud::Assets,
        report: &mut Vec<String>,
    ) -> Self {
        Self {
            view: View::read(archives, title, hud, report),
        }
    }

    pub(crate) fn follow(&mut self, choice: oag_display::display::DynamicHud) {
        if let Some(view) = self.view.as_mut() {
            view.set_dynamic_hud(choice);
        }
    }

    #[inline(never)]
    pub(crate) fn advance(&mut self) {
        if let Some(view) = self.view.as_mut() {
            view.advance();
        }
    }

    #[inline(never)]
    pub(crate) fn marquee(&self) -> Option<Marquee> {
        self.view.as_ref()?.marquee()
    }

    fn note(&mut self, track: usize, names: &[Option<SongName>]) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let serial = u32::try_from(track).map_or(u32::MAX, |track| track.saturating_add(1));
        view.note(Some(&oag_sound::NowPlaying {
            serial,
            started: serial,
            name: names.get(track).cloned().flatten(),
            author: None,
            track: None,
        }));
    }
}

impl Field {
    /// The soundtrack's song `track` is heard: the line comes up once for each new one.
    /// `names` are the songs' as the port counts them; a track without one draws no line.
    #[inline(never)]
    pub fn note_song(&mut self, track: usize, names: &[Option<SongName>]) {
        self.song.note(track, names);
    }
}

/// The line over `frame`, where one is up.
#[inline(never)]
pub(crate) fn append(
    frame: &mut oag_hud::Frame,
    line: &SongLine,
    border: [f32; 4],
    sheet: &oag_hud::sprite::Sheet,
) {
    if let Some(marquee) = line.marquee() {
        oag_hud::now_playing::append(frame, &marquee, border, sheet);
    }
}
