//! The song-name line over a console's race, on the disc's own data.

#![cfg(feature = "sound")]

use n3ds_drive::disc_offer;
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::painter::{Fit, Painter, Vertex};
use oag_display::display::DynamicHud;
use oag_gameplay::InputSnapshot;
use oag_raceplay::front::Offer;
use oag_raceplay::front::options::Options;
use oag_sound::SongName;
use oag_ui::frontend::Draw;

/// The 3DS's top screen.
const SCREEN: (f32, f32) = (400.0, 240.0);

/// Longer than the bar, so that it scrolls past the bar's edges.
const TITLE: &str = "A Title Long Enough To Run Past Both Ends Of The Marquee Bar";

fn names() -> Vec<Option<SongName>> {
    vec![Some(SongName {
        artist: Some("Artist".to_owned()),
        title: TITLE.to_owned(),
    })]
}

fn field(image: &str, choice: Choice) -> Option<Field> {
    let image = oag_testdata::image(image)?;
    let mut field = Field::load(image.to_str().expect("a path"), &choice).expect("loads");
    for _ in 0..400 {
        field.tick(InputSnapshot::EMPTY);
    }
    Some(field)
}

/// The song line's text in the frame now, if any.
fn lines(field: &Field) -> Vec<String> {
    let (frame, _) = field.hud_frame_and_sight().expect("a HUD");
    let wanted = TITLE.to_lowercase();
    frame
        .small_text
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } if text.to_lowercase().contains(&wanted) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The vertices the song line's text alone lays, and the span that cuts them.
fn text_vertices(field: &Field) -> Option<(Vec<[f32; 3]>, (f32, f32))> {
    let (mut frame, _) = field.hud_frame_and_sight().expect("a HUD");
    frame.bend = None;
    let start = frame.spans.last()?.start[2];
    let cut = frame.cut_of(2, start)?;
    frame.sprites.clear();
    frame.hud_text.clear();
    frame.default_text.clear();
    frame.skin_text.clear();
    frame.glow.clear();
    frame.small_text.drain(..start);
    frame.spans.last_mut()?.start = [0; 5];
    let mut into = vec![Vertex::default(); 1 << 16];
    let mut indices = vec![0u16; 1 << 16];
    let fit = Fit::of(field.hud.space.size, SCREEN);
    let count = Painter::default().lay(&field.hud, &frame, None, fit, &mut into, &mut indices);
    let cut = (fit.left + cut.0 * fit.scale, fit.left + cut.1 * fit.scale);
    Some((into[..count].iter().map(|vertex| vertex.at).collect(), cut))
}

/// Red if a console's Pulse HUD drops the song line, or draws its text outside the bar, or
/// keeps it when `Dynamic HUD` says off.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_race_names_the_song_inside_the_bar() {
    let Some(mut field) = field("pulse-psp-eu.chd", Choice::default()) else {
        return;
    };
    let names = names();
    assert!(lines(&field).is_empty(), "no song heard yet");
    field.note_song(0, &names);
    let mut clipped = 0;
    for tick in 0..400 {
        field.tick(InputSnapshot::EMPTY);
        let Some((vertices, (from, to))) = text_vertices(&field) else {
            continue;
        };
        for [x, ..] in &vertices {
            assert!(
                *x >= from - 0.01 && *x <= to + 0.01,
                "tick {tick}: text at {x} outside the bar {from}..{to}"
            );
        }
        clipped += usize::from(!vertices.is_empty());
    }
    assert!(clipped > 100, "the text was laid on {clipped} ticks only");

    let mut display = Options::default().display;
    display.dynamic_hud = DynamicHud::Off;
    field.follow_display(&display);
    assert!(
        lines(&field).is_empty(),
        "Dynamic HUD off takes the line down"
    );
}

/// Red if a console's Pure HUD drops the song line.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_consoles_pure_race_names_the_song() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let path = image.to_str().expect("a path");
    let list = disc_offer::choices(path, None).expect("choices");
    let offer = Offer::parse(&list).expect("offer");
    let mut pick = offer.first();
    pick.mode = oag_race::Mode::SingleRace.name().into();
    let choice = n3ds_drive::menu::choice(&pick, &offer);
    let Some(mut field) = field("pure-psp-eu.chd", choice) else {
        return;
    };
    field.note_song(0, &names());
    let mut shown = 0;
    for _ in 0..200 {
        field.tick(InputSnapshot::EMPTY);
        shown += usize::from(!lines(&field).is_empty());
    }
    assert!(shown > 50, "shown on {shown} ticks");
}
