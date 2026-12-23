use super::*;

#[test]
fn halves_are_equal_and_side_by_side_is_the_default() {
    assert_eq!(Layout::default(), Layout::SideBySide);
    let [a, b] = Layout::SideBySide.slots((1281, 721)).unwrap();
    assert_eq!((a.2, a.3), (b.2, b.3));
    assert_eq!((a.0, b.0), (0.0, 640.0));
    let [a, b] = Layout::TopBottom.slots((1280, 721)).unwrap();
    assert_eq!((a.2, a.3), (b.2, b.3));
    assert_eq!((a.1, b.1), (0.0, 360.0));
}

#[test]
fn a_frame_packed_picture_keeps_its_shape_and_its_gap() {
    let native = (1280, 1470);
    assert_eq!(
        Layout::FramePacked.slots(native),
        Some([(0.0, 0.0, 1280.0, 720.0), (0.0, 750.0, 1280.0, 720.0)])
    );
    // A 16:9 window letterboxes it: pillars, and the second eye still 750 lines down.
    let [a, b] = Layout::FramePacked.slots((2560, 735)).unwrap();
    assert_eq!(a, (960.0, 0.0, 640.0, 360.0));
    assert_eq!(b, (960.0, 375.0, 640.0, 360.0));
    assert_eq!(Layout::FramePacked.canvas((1920, 1080)), FRAME_PACKED_EYE);
}

/// No eye has more pixels than its slot shows, on odd screens too.
#[test]
fn an_eye_is_drawn_at_its_slots_size() {
    for screen in [(3840, 2160), (1366, 767), (1, 1)] {
        for layout in [Layout::SideBySide, Layout::TopBottom] {
            let (width, height) = layout.eye_size(screen);
            for slot in layout.slots(screen).unwrap() {
                assert_eq!((slot.2, slot.3), (width as f32, height as f32));
            }
        }
        assert_eq!(Layout::FramePacked.eye_size(screen), FRAME_PACKED_EYE);
        assert_eq!(Layout::Anaglyph.eye_size(screen), screen);
    }
}

#[test]
fn a_point_in_either_half_reads_as_the_same_canvas_point() {
    let screen = (1280, 720);
    for layout in [Layout::SideBySide, Layout::TopBottom] {
        let [a, b] = layout.slots(screen).unwrap();
        let in_slot = |slot: Rect| (slot.0 + slot.2 * 0.25, slot.1 + slot.3 * 0.75);
        for slot in [a, b] {
            assert_eq!(layout.to_canvas(screen, in_slot(slot)), (320.0, 540.0));
        }
    }
    let gap = (640.0, 735.0);
    assert_eq!(
        Layout::FramePacked.to_canvas((1280, 1470), gap),
        (-1.0, -1.0)
    );
    assert_eq!(Layout::Anaglyph.to_canvas(screen, (7.0, 9.0)), (7.0, 9.0));
}

#[test]
fn every_name_reads_back() {
    for layout in Layout::ALL {
        assert_eq!(layout.name().parse::<Layout>(), Ok(layout));
    }
    assert_eq!("sbs".parse::<Layout>(), Ok(Layout::SideBySide));
    assert_eq!("tb".parse::<Layout>(), Ok(Layout::TopBottom));
    assert!("interlaced".parse::<Layout>().is_err());
}
