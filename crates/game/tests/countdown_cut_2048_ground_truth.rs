//! 2048's `go` is posted at a priority that stops the line playing, so the Zone
//! `ready` (which runs past it) is cut
//! (`docs/ghidra/functions/vita-2048-eu-v104/speech-queue.md`).
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::{Cue, CueEvent};
use oag_raceplay as race;
use oag_sound::Volume;

const SOURCE: &str = "data/extracted/vita/PCSF00007";
/// The tick `go` is raised on, and the last tick rendered. `ready`'s last voice
/// ends near tick 321.
const GO_TICK: usize = 271;
const TICKS: usize = 330;

/// The speech bus alone, at a master low enough that the limiter does nothing.
fn render(tag: &str, keep: impl Fn(&CueEvent) -> bool + Copy) -> Option<Vec<u8>> {
    let source = oag_testdata::exact(SOURCE)?;
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Zone,
        seed: Some(1),
        ..race::Options::default()
    })
    .expect("loading the zone race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let wav = oag_testdata::scratch::cache("countdown-cut").join(format!("{tag}.wav"));
    let mut audio = oag_sound::Audio::open(
        &oag_sound::settings::Settings {
            music_volume: Volume::OFFERED[0],
            sfx_volume: Volume::OFFERED[0],
            master_volume: Volume::OFFERED[1],
            ..Default::default()
        },
        Some(wav.clone()),
        None,
        oag_audio::MIN_BUFFER,
        false,
    );
    for _ in 0..TICKS {
        race.tick(&PlayerInputs::none());
        oag_game::sound::race_tick_keeping(&mut audio, &mut race, keep);
        audio.tick();
    }
    audio.finish().expect("writing the dump");
    Some(std::fs::read(&wav).expect("the dump")[44..].to_vec())
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn go_cuts_the_zone_ready_line() {
    let Some(both) = render("both", |_| true) else {
        return;
    };
    let without = render("without-ready", |event| event.cue != Cue::Ready).expect("renders");
    let per_tick = oag_sound::DUMP_SAMPLE_RATE as usize / 60 * 4;
    // A few ticks for the stopped voice to leave the mixer.
    let from = (GO_TICK + 8) * per_tick;
    assert!(both.len() >= from + per_tick && both.len() == without.len());
    let sounding = |pcm: &[u8]| pcm.iter().any(|&b| b != 0);
    assert!(
        sounding(&both[from..]),
        "nothing after go: the check proves nothing"
    );
    assert!(
        both[from..] == without[from..],
        "ready is still sounding after go"
    );
}
