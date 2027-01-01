//! The DYNAMIC HUD row as a console's HUD follows it, on the disc's own data.

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::painter::{Fit, Painter, Vertex};
use oag_display::display::{CameraView, DynamicHud};
use oag_gameplay::InputSnapshot;
use oag_raceplay::front::options::Options;

/// The 3DS's top screen.
const SCREEN: (f32, f32) = (400.0, 240.0);

/// The vertices the HUD lays at this tick, `flat` with the frame's warp dropped.
fn laid(field: &Field, flat: bool) -> Vec<[f32; 3]> {
    let (mut frame, _) = field.hud_frame_and_sight().expect("a HUD");
    if flat {
        frame.bend = None;
    }
    let mut into = vec![Vertex::default(); 1 << 16];
    let mut indices = vec![0u16; 1 << 16];
    let fit = Fit::of(field.hud.space.size, SCREEN);
    let count = Painter::default().lay(&field.hud, &frame, None, fit, &mut into, &mut indices);
    into[..count].iter().map(|vertex| vertex.at).collect()
}

/// How far down the warp moves the vertex it moves furthest.
fn furthest(field: &Field) -> f32 {
    let (bent, flat) = (laid(field, false), laid(field, true));
    assert_eq!(bent.len(), flat.len(), "the warp adds no vertex to these");
    bent.iter()
        .zip(&flat)
        .map(|(a, b)| (a[1] - b[1]).abs())
        .fold(0.0, f32::max)
}

/// Red if a console's HUD ignores the row: Pulse's `default` bends in the cockpit view
/// alone, `concave` everywhere, `flat` nowhere, and `off` draws none.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_hud_bends_as_the_dynamic_hud_row_says() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Choice::default()).expect("loads");
    for _ in 0..400 {
        field.tick(InputSnapshot::EMPTY);
    }
    let cases = [
        (DynamicHud::Default, CameraView::Internal, true),
        (DynamicHud::Default, CameraView::Close, false),
        (DynamicHud::Concave, CameraView::Close, true),
        (DynamicHud::Flat, CameraView::Internal, false),
    ];
    for (row, view, bends) in cases {
        let mut display = Options::default().display;
        display.dynamic_hud = row;
        field.follow_display(&display);
        field.race.set_camera_view(view);
        let moved = furthest(&field);
        if bends {
            assert!(moved > 2.0, "{row:?} in {view:?} moves {moved} px");
        } else {
            assert!(moved < 0.001, "{row:?} in {view:?} moves {moved} px");
        }
    }
    let mut display = Options::default().display;
    display.dynamic_hud = DynamicHud::Off;
    field.follow_display(&display);
    let (frame, _) = field.hud_frame_and_sight().expect("a HUD");
    assert!(frame.sprites.is_empty(), "`off` draws no HUD");
}
