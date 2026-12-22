use std::sync::{Arc, Mutex};

use super::*;
use crate::screen_video::{ReadAt, ScreenOpener};

const VINETA_K: &str = r"Data\art\published\DLC1\environments\Vineta_K\track.vex";
const SUBWAY: &str = r"Data\art\published\environments\subway\track.vex";

/// What a fake decoder was asked for.
#[derive(Debug, Default)]
struct Asked {
    opened: Vec<(String, (u32, u32), Pace)>,
    levels: Vec<crate::screen_video::Levels>,
    positions: Vec<u64>,
    restarts: usize,
    /// Decoders dropped, each with the movie's reader it held.
    dropped: usize,
}

struct Fake {
    asked: Arc<Mutex<Asked>>,
    size: (u32, u32),
    _reader: Box<dyn ReadAt>,
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.asked.lock().unwrap().dropped += 1;
    }
}

impl ScreenVideo for Fake {
    fn frame(&mut self, position: u64) -> Option<ScreenFrame> {
        self.asked.lock().unwrap().positions.push(position);
        Some(ScreenFrame {
            width: self.size.0,
            height: self.size.1,
            rgba: vec![0; (self.size.0 * self.size.1 * 4) as usize],
        })
    }

    fn restart(&mut self) {
        self.asked.lock().unwrap().restarts += 1;
    }

    fn take_error(&mut self) -> Option<String> {
        None
    }
}

fn opener(asked: &Arc<Mutex<Asked>>) -> ScreenOpener {
    let asked = Arc::clone(asked);
    ScreenOpener::new(move |name, index, reader, picture, pace| {
        let size = picture.size;
        assert!(!index.samples.is_empty(), "{name}");
        asked.lock().unwrap().levels.push(picture.levels);
        asked
            .lock()
            .unwrap()
            .opened
            .push((name.to_string(), size, pace));
        Ok(Box::new(Fake {
            asked: Arc::clone(&asked),
            size,
            _reader: reader,
        }))
    })
}

fn race(
    source: &str,
    mode: Mode,
    quality: AdvertCards,
    opener: Option<ScreenOpener>,
) -> crate::Loaded {
    crate::load(&crate::Options {
        source: source.to_string(),
        track: Some(SUBWAY.to_string()),
        mode,
        no_effects: true,
        advert_cards: quality,
        screen_video: opener,
        ..crate::Options::default()
    })
    .expect("loading the race")
}

fn line(loaded: &crate::Loaded) -> &str {
    loaded
        .report
        .iter()
        .find(|l| l.contains("video-screen draw(s)"))
        .expect("a video-screen line")
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU"]
fn advert_cards_sets_how_the_screens_play() {
    let Some(path) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let source = path.display().to_string();
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("video screens", &adapter)),
    )
    .expect("a device");
    // Eight movie frames of the scenery clock, at the movie's 30000/1001.
    let seconds = |frame: u32| (frame as f32 + 0.5) * 1001.0 / 30_000.0;

    for quality in AdvertCards::ALL {
        let asked = Arc::new(Mutex::new(Asked::default()));
        let mut loaded = race(&source, Mode::TimeTrial, quality, Some(opener(&asked)));
        assert!(line(&loaded).contains("play cell 1-12 of Data\\Videos\\bb2048.mp4"));
        let screens = loaded.billboards.screens.take().expect("screens");
        assert!(!screens.slots.is_empty());
        // Subway authors `Lighting.Billboard brightness` 0.6: byte 153 of 255.
        assert_eq!(asked.lock().unwrap().levels, [levels(0.6)], "{quality:?}");
        let bound = screens.bind_into(&device, &queue, None);
        for frame in 0..8 {
            bound.upload(&queue, seconds(frame), None, None);
        }
        let (size, pace, positions): (_, _, Vec<u64>) = match quality {
            AdvertCards::On => ((768, 512), Pace::Live, (0..8).collect()),
            AdvertCards::HalfRate => ((768, 512), Pace::Live, vec![0, 2, 4, 6]),
            AdvertCards::HalfRes => ((384, 256), Pace::Live, (0..8).collect()),
            // Held: the frame at 3 s, decoded at load and never asked again.
            AdvertCards::Off => ((768, 512), Pace::Exact, vec![89]),
        };
        assert_eq!(bound.uploads(), positions.len(), "{quality:?}");
        // Off drops the decoder, and so the movie's reader, at load.
        assert_eq!(
            asked.lock().unwrap().dropped,
            usize::from(quality == AdvertCards::Off),
            "{quality:?}"
        );
        {
            let asked = asked.lock().unwrap();
            assert_eq!(
                asked.opened,
                [(r"Data\Videos\bb2048.mp4".to_string(), size, pace)]
            );
            assert_eq!(asked.positions, positions, "{quality:?}");
            assert_eq!(asked.restarts, 0, "{quality:?}");
        }
        // The scenery clock starting again (a race restart) rewinds a playing movie.
        bound.upload(&queue, seconds(0), None, None);
        assert_eq!(
            asked.lock().unwrap().restarts,
            usize::from(quality != AdvertCards::Off),
            "{quality:?}"
        );
    }

    let asked = Arc::new(Mutex::new(Asked::default()));
    let zone = race(&source, Mode::Zone, AdvertCards::On, Some(opener(&asked)));
    assert!(line(&zone).contains("bb2048Zone8.mp4"), "{}", line(&zone));

    let none = race(&source, Mode::TimeTrial, AdvertCards::On, None);
    assert!(none.billboards.screens.is_none());
    assert!(
        line(&none).contains("drawn as nothing: this run has no movie decoder"),
        "{}",
        line(&none)
    );
}

/// The 2048 atlas: screen 5 is the top of the second column, screen 4 the bottom of the first.
#[test]
fn a_cell_starts_at_its_column_and_row_of_the_picture() {
    let atlas = oag_2048::TITLE.video_screens.expect("2048 plays a movie");
    let at = |number| cell_offset(atlas.cell(number).unwrap(), (256, 128), 768 * 4);
    assert_eq!(at(1), 0);
    assert_eq!(at(4), 3 * 128 * 768 * 4);
    assert_eq!(at(5), 256 * 4);
    assert_eq!(at(12), 3 * 128 * 768 * 4 + 2 * 256 * 4);
}

/// `srgb(128/255 * 0.4)` is 0.4845, stored 124; the raw product would store 51. At brightness 1
/// the encode still lifts 128 to 188.
#[test]
fn the_movie_reads_as_the_atlas_holds_it() {
    assert_eq!(levels(0.4)[128], 124);
    assert_eq!(levels(1.0)[128], 188);
    assert_eq!((levels(1.0)[0], levels(1.0)[255]), (0, 255));
    // Cathedral authors 1.4, which clamps.
    assert_eq!(levels(1.4), levels(1.0));
}

/// Vineta K's manifest names an advert for every `billboardN` quad it draws, so the movie is
/// opened for nothing and closed again: no decoder outlives the load.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 with dlc1"]
fn a_circuit_whose_stubs_are_all_adverts_keeps_no_movie() {
    let Some(path) = oag_testdata::exact("data/extracted/vita/PCSF00007/dlc1") else {
        return;
    };
    let path = path.parent().expect("the package").to_path_buf();
    // A ported circuit's Zone opens nothing at all.
    let zone = Arc::new(Mutex::new(Asked::default()));
    crate::load(&crate::Options {
        source: path.display().to_string(),
        track: Some(VINETA_K.to_string()),
        mode: Mode::Zone,
        no_effects: true,
        screen_video: Some(opener(&zone)),
        ..crate::Options::default()
    })
    .expect("loading the Zone race");
    assert!(zone.lock().unwrap().opened.is_empty());
    let asked = Arc::new(Mutex::new(Asked::default()));
    let loaded = crate::load(&crate::Options {
        source: path.display().to_string(),
        track: Some(VINETA_K.to_string()),
        no_effects: true,
        screen_video: Some(opener(&asked)),
        ..crate::Options::default()
    })
    .expect("loading the race");
    assert!(loaded.billboards.screens.is_none());
    let asked = asked.lock().unwrap();
    assert_eq!(asked.dropped, asked.opened.len());
}
