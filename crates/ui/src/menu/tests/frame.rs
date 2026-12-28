//! What a menu frame is read as, without a disc.
//!
//! The half that needs one - that `line.gtf` and `Title_Arrow_HD.gtf` decode and
//! land in the sheet, and that the served archive's palette is what comes out -
//! is `crates/game/tests/hd_menu_ground_truth.rs`. What is here is the reading
//! itself: which widgets are taken, which are not, and what an absence produces.

use super::*;

use crate::screen::Screens;

/// A frame screen shaped like Wipeout HD's, in plain XML.
///
/// Not HD's file - a fixture, because this is a test about the *reading*. The
/// shape is the one the disc has: a clear naming a global, two stretched rules
/// and a mark, and a `<Text>` that must not be drawn.
const XML: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<Screen>
  <Variable global="BG"><Values String="0xff112233"></Values></Variable>
  <Variable global="Ink"><Values String="0xff445566"></Values></Variable>
  <Screen name="Top">
    <Screen name="Frame">
      <ScreenClear><Values Colour="FEGlobals->BG"></Values></ScreenClear>
      <Image><Values x="160" y="110" width="1600" height="8" color="FEGlobals->Ink" src="rule.gtf"></Values></Image>
      <Image><Values x="160" y="73" width="32" height="32" color="FEGlobals->Ink" src="mark.gtf"></Values></Image>
      <Text><Values idstring="FE_TRIAL_MODE" x="1760" y="62" color="FEGlobals->Ink"></Values></Text>
    </Screen>
  </Screen>
</Screen>"#;

fn screens() -> Screens {
    Screens::from_xml(XML)
}

/// The clear resolves its global, and the frame carries it as one fill.
#[test]
fn the_clear_is_read_and_resolved() {
    let frame = crate::menu::read_frame(
        &screens(),
        &[],
        oag_display::space::Space::HD,
        Some("Frame"),
        None,
        None,
    );
    let Some(Draw::Fill { rect, color }) = frame.clear else {
        panic!("the screen clears: {frame:?}");
    };
    assert_eq!(rect, [0.0, 0.0, 1920.0, 1080.0], "the whole grid");
    // `0xff112233`, as straight-alpha RGBA.
    assert!((color[0] - 17.0 / 255.0).abs() < 0.001, "{color:?}");
    assert!((color[1] - 34.0 / 255.0).abs() < 0.001, "{color:?}");
    assert!((color[2] - 51.0 / 255.0).abs() < 0.001, "{color:?}");
    assert!((color[3] - 1.0).abs() < 0.001, "{color:?}");
}

/// An image with no placement is skipped rather than drawn wrong.
///
/// The empty sheet is the case a real boot hits when a texture will not decode,
/// and a missing rule is the honest outcome: nothing is invented to stand in for
/// it, and the clear still lands.
#[test]
fn an_image_the_sheet_has_no_placement_for_is_skipped() {
    let frame = crate::menu::read_frame(
        &screens(),
        &[],
        oag_display::space::Space::HD,
        Some("Frame"),
        None,
        None,
    );
    assert!(frame.marks.is_empty(), "no placements, so no marks");
    assert!(frame.clear.is_some(), "and the clear is unaffected");
    assert!(frame.ink.is_none(), "with no marks there is no ink either");
}

/// A colour-only `<Image>` on the frame screen is a mark (Pure's footer rule and its ticks, inside
/// `<Animation>` wrappers), and one over the whole screen is the ground and is not (Pulse's
/// opaque black, which its backdrop movie covers).
#[test]
fn the_frames_colour_rules_are_marks_and_its_ground_is_not() {
    let xml = r#"<?xml version="1.0" encoding="utf-8" ?>
<Screen>
  <Screen name="Frame">
    <Image><Values x="0" y="0" width="480" height="272" Color="0xFF000000"></Values></Image>
    <Animation name="MainAnim6" focus="true">
      <Values Incbutton="none" Decbutton="none" Loop="false"></Values>
      <Key Time="0" TextureWidth="-444"></Key>
      <Key Time="0.67" TextureWidth="0"></Key>
      <Image><Values x="21" y="251" width="444" height="1" TxtrWidth="441" TxtrHeight="1" Color="0xFF11ACD0"></Values></Image>
    </Animation>
  </Screen>
</Screen>"#;
    let frame = crate::menu::read_frame(
        &Screens::from_xml(xml),
        &[],
        oag_display::space::Space::PSP,
        Some("Frame"),
        None,
        None,
    );
    let rects: Vec<[f32; 4]> = frame.mark_rects();
    assert_eq!(rects, vec![[21.0, 251.0, 444.0, 1.0]], "{frame:?}");
}

/// A sub-rect wider than its texture repeats it, as the PSP's GE wraps: Pure's dotted rule
/// samples `U 0..432, V 32` of the 8x1 `dotline.mip` across 438 pixels, 54 dashes.
#[test]
fn a_sub_rect_past_its_texture_repeats_it() {
    let xml = r#"<?xml version="1.0" encoding="utf-8" ?>
<Screen>
  <Screen name="Frame">
    <Image><Values x="28.5" y="218" width="438" height="1" U="0" V="32" TxtrWidth="432" TxtrHeight="1" Color="0xFF11ACD0" src="dotline.mip"></Values></Image>
  </Screen>
</Screen>"#;
    let placed = crate::frontend::Placed {
        x: 0,
        y: 0,
        width: 8,
        height: 1,
        quad_extent: None,
        quad_centre: None,
        blend: None,
        scale: [1.0, 1.0],
    };
    let frame = crate::menu::read_frame(
        &Screens::from_xml(xml),
        &[("dotline.mip".to_string(), placed)],
        oag_display::space::Space::PSP,
        Some("Frame"),
        None,
        None,
    );
    let rects = frame.mark_rects();
    assert_eq!(rects.len(), 54, "{rects:?}");
    let step = 438.0 * 8.0 / 432.0;
    for (i, rect) in rects.iter().enumerate() {
        assert!(
            (rect[0] - (28.5 + i as f32 * step)).abs() < 0.01,
            "{i}: {rect:?}"
        );
        assert!((rect[2] - step).abs() < 0.01, "{i}: {rect:?}");
    }
}

/// `ArrowSelect` and the two scroll arrows are the list's to place, not fixed marks: the cursor
/// lands beside a row at the row's scale, and each scroll arrow shows only while rows sit past
/// its end of the window.
#[test]
fn the_list_placed_arrows_are_not_marks_and_the_cursor_follows_a_row() {
    let xml = r#"<?xml version="1.0" encoding="utf-8" ?>
<Screen>
  <Screen name="Frame">
    <Image name="ArrowSelect"><Values x="0" y="0" width="6" height="11" U="53" V="0" TxtrWidth="6" TxtrHeight="11" Color="0xFFFF3399" src="fe.mip"></Values></Image>
    <Image name="ArrowScrollUp"><Values x="9" y="39" width="10" height="9" U="69" V="0" TxtrWidth="10" TxtrHeight="9" Color="0xFF11ACD0" src="fe.mip"></Values></Image>
    <Image name="ArrowScrollDown"><Values x="9" y="209" width="10" height="9" U="59" V="0" TxtrWidth="10" TxtrHeight="9" Color="0xFF11ACD0" src="fe.mip"></Values></Image>
  </Screen>
</Screen>"#;
    let placed = crate::frontend::Placed {
        x: 0,
        y: 0,
        width: 256,
        height: 128,
        quad_extent: None,
        quad_centre: None,
        blend: None,
        scale: [1.0, 1.0],
    };
    let frame = crate::menu::read_frame(
        &Screens::from_xml(xml),
        &[("fe.mip".to_string(), placed)],
        oag_display::space::Space::PSP,
        Some("Frame"),
        None,
        None,
    );
    assert!(frame.marks.is_empty(), "{:?}", frame.marks);
    let ys = |draws: Vec<Draw>| -> Vec<f32> {
        draws
            .iter()
            .map(|draw| match draw {
                Draw::Sprite { rect, .. } => rect[1],
                _ => f32::NAN,
            })
            .collect()
    };
    assert!(
        frame.scroll_arrows_for(0, 7, 7).is_empty(),
        "a list that fits"
    );
    assert_eq!(
        ys(frame.scroll_arrows_for(0, 7, 9)),
        vec![209.0],
        "rows below"
    );
    assert_eq!(
        ys(frame.scroll_arrows_for(2, 7, 9)),
        vec![39.0],
        "rows above"
    );
    assert_eq!(
        ys(frame.scroll_arrows_for(1, 7, 9)),
        vec![39.0, 209.0],
        "both"
    );
    let Some(Draw::Sprite { rect, .. }) = frame.select_arrow_at(21.0, 45.0 + 18.0, 1.15) else {
        panic!("the frame keeps its cursor: {frame:?}");
    };
    assert_eq!(rect[0], 10.0);
    assert_eq!(rect[1], 67.0);
    assert!(
        (rect[2] - 6.9).abs() < 0.001 && (rect[3] - 12.65).abs() < 0.001,
        "{rect:?}"
    );
}

/// A title that names no frame screen gets an empty one, and so does a name
/// that is not on this source.
#[test]
fn no_name_and_a_wrong_name_both_read_as_no_frame() {
    let space = oag_display::space::Space::HD;
    let unnamed = crate::menu::read_frame(&screens(), &[], space, None, None, None);
    assert!(unnamed.is_empty());
    let missing = crate::menu::read_frame(
        &screens(),
        &[],
        space,
        Some("A Screen This Disc Has Not Got"),
        None,
        None,
    );
    assert!(missing.is_empty());
}

/// The selected fill is read straight off the globals table, by name - not
/// off any widget's own marks, unlike the clear or `ink` above.
///
/// Two cases in one: the name resolves when the disc's globals carry it, and
/// `None` (no strip, or a title-package name this disc's globals do not
/// carry) reads as no highlight rather than a wrong colour.
#[test]
fn the_selected_fill_is_read_from_the_globals_table_by_name() {
    let frame = crate::menu::read_frame(
        &screens(),
        &[],
        oag_display::space::Space::HD,
        Some("Frame"),
        Some("Ink"),
        None,
    );
    let Some(color) = frame.tab_selected else {
        panic!("Ink is one of the fixture's own globals: {frame:?}");
    };
    // `0xff445566`, as straight-alpha RGBA - the fixture's `Ink` global.
    assert!((color[0] - 68.0 / 255.0).abs() < 0.001, "{color:?}");
    assert!((color[1] - 85.0 / 255.0).abs() < 0.001, "{color:?}");
    assert!((color[2] - 102.0 / 255.0).abs() < 0.001, "{color:?}");

    let no_name = crate::menu::read_frame(
        &screens(),
        &[],
        oag_display::space::Space::HD,
        Some("Frame"),
        None,
        None,
    );
    assert!(no_name.tab_selected.is_none(), "no name, nothing to read");

    let unknown_name = crate::menu::read_frame(
        &screens(),
        &[],
        oag_display::space::Space::HD,
        Some("Frame"),
        Some("HD_Blue"),
        None,
    );
    assert!(
        unknown_name.tab_selected.is_none(),
        "the fixture carries no HD_Blue"
    );
}

/// The screen's `<Text>` widgets are not part of the frame.
///
/// The fixture's is `FE_TRIAL_MODE`, which is the real one: HD authors the trial
/// build's text on the same screen as its rules, and a frame that drew every
/// widget would put "trial mode" across a retail menu. See `menu::frame`.
#[test]
fn the_frames_text_widgets_are_left_alone() {
    let screens = screens();
    let screen = screens.by_name("Frame").expect("the fixture has it");
    assert_eq!(screen.texts.len(), 1, "the fixture authors one");

    let frame = crate::menu::read_frame(
        &screens,
        &[],
        oag_display::space::Space::HD,
        Some("Frame"),
        None,
        None,
    );
    let drawn = frame.clear.iter().chain(frame.marks.iter()).count();
    assert!(
        !frame
            .clear
            .iter()
            .chain(frame.marks.iter())
            .any(|draw| matches!(draw, Draw::Text { .. })),
        "no text reaches the frame: {frame:?}"
    );
    assert_eq!(drawn, 1, "the clear alone, on an empty sheet");
}

/// [`Frame::content_bottom`] takes the lowest mark in the screen's lower
/// half - Pulse's own two footer strips, at `y=236` and `y=249` of a
/// 272-tall screen (`docs/ui/menus-original.md`'s "The top bar and the
/// footer's two strips") - and ignores the top bar sitting at `y=0`, upper
/// half or not.
#[test]
fn content_bottom_is_the_lowest_mark_below_the_midline() {
    let sprite = |y: f32| Draw::Sprite {
        rect: [12.0, y, 454.0, 14.0],
        uv: [0.0, 0.0, 0.0, 0.0],
        color: [1.0, 1.0, 1.0, 1.0],
    };
    let frame = Frame {
        marks: vec![sprite(0.0), sprite(236.0), sprite(249.0)],
        ..Frame::default()
    };
    assert_eq!(
        frame.content_bottom(oag_display::space::Space::PSP),
        Some(236.0),
        "the higher of the two footer strips, not the top bar"
    );
}

/// A frame with nothing in the lower half - no frame at all, or one whose
/// marks sit entirely above the midline - answers `None` rather than the
/// screen's own edge, so a caller falls back to whatever it used before
/// this existed.
#[test]
fn content_bottom_is_none_with_nothing_below_the_midline() {
    assert_eq!(
        Frame::default().content_bottom(oag_display::space::Space::PSP),
        None,
        "no marks at all"
    );
    let top_bar_only = Frame {
        marks: vec![Draw::Sprite {
            rect: [20.0, 0.0, 224.0, 24.0],
            uv: [0.0, 0.0, 0.0, 0.0],
            color: [1.0, 1.0, 1.0, 1.0],
        }],
        ..Frame::default()
    };
    assert_eq!(
        top_bar_only.content_bottom(oag_display::space::Space::PSP),
        None,
        "the one mark is above the midline"
    );
}

/// [`Frame::backdrops`] with a race behind the menus: the full-screen mark
/// (Pulse's own `FE_SCREEN` authors exactly this shape ahead of its top bar
/// and its two footer strips) is dropped so the parked race's picture, or
/// the pause overlay over it, shows through - but the small top-bar mark
/// stays, because it is structural chrome rather than a background.
///
/// Live-reproduced, not only asserted here - a real `Escape` from a running
/// race, before and after this fix, screenshotted either side of it.
#[test]
fn backdrops_drops_a_full_screen_mark_but_keeps_a_small_one_behind_a_race() {
    let space = oag_display::space::Space::PSP;
    let full_screen = Draw::Sprite {
        rect: [0.0, 0.0, space.size.0, space.size.1],
        uv: [0.0, 0.0, 480.0, 256.0],
        color: [1.0, 1.0, 1.0, 1.0],
    };
    let top_bar = Draw::Sprite {
        rect: [20.0, 0.0, 224.0, 24.0],
        uv: [0.0, 257.0, 224.0, 24.0],
        color: [1.0, 1.0, 1.0, 1.0],
    };
    let frame = Frame {
        marks: vec![full_screen.clone(), top_bar.clone()],
        ..Frame::default()
    };

    let behind = frame.backdrops(space, None, None, true);
    assert_eq!(behind, vec![top_bar.clone()], "only the small mark stays");

    let ordinary = frame.backdrops(space, None, None, false);
    assert_eq!(
        ordinary,
        vec![full_screen, top_bar],
        "both marks draw exactly as `draw_list` always has, race or not"
    );
}

/// The same drop applies to the frame's own `<ScreenClear>` (or, absent one,
/// [`oag_title::MenuSkin::background`], passed in the same way) - it is
/// always full-screen by construction, so `backdrops` need not compare its
/// rect the way it does for a mark.
#[test]
fn backdrops_drops_the_clear_behind_a_race_too() {
    let space = oag_display::space::Space::PSP;
    let clear = Draw::Fill {
        rect: [0.0, 0.0, space.size.0, space.size.1],
        color: [0.1, 0.1, 0.1, 1.0],
    };
    let frame = Frame {
        clear: Some(clear.clone()),
        ..Frame::default()
    };

    assert!(
        frame.backdrops(space, None, None, true).is_empty(),
        "the clear alone would hide the race just as the mark did"
    );
    assert_eq!(frame.backdrops(space, None, None, false), vec![clear]);
}

/// The movie goes **over** a full-screen mark and **under** the structural
/// ones, which is the whole of what makes Pulse's menu backdrop move.
///
/// `FE_SCREEN`'s first image is `gameshare_backdrop.mip` at the full grid - a
/// still of the same ship reel the movie plays - so drawn with the rest of the
/// marks it covered the movie with a picture that looks exactly like a frozen
/// frame of it. The playhead, the feed's ring and the uploaded frame index
/// were all instrumented live and all advancing while the screen sat still;
/// what was wrong was only this order. The top bar and the footers still paint
/// over the movie, as they always did.
#[test]
fn backdrops_puts_the_movie_between_a_full_screen_mark_and_the_chrome() {
    let space = oag_display::space::Space::PSP;
    let full_screen = Draw::Sprite {
        rect: [0.0, 0.0, space.size.0, space.size.1],
        uv: [0.0, 0.0, 480.0, 256.0],
        color: [1.0, 1.0, 1.0, 1.0],
    };
    let footer = Draw::Sprite {
        rect: [12.0, 236.0, 454.0, 14.0],
        uv: [0.0, 257.0, 454.0, 14.0],
        color: [1.0, 1.0, 1.0, 1.0],
    };
    let video = Draw::Video {
        rect: [0.0, 0.0, space.size.0, space.size.1],
        frame: 7,
        position: 7,
        source: crate::frontend::Video::Backdrop,
    };
    let frame = Frame {
        marks: vec![full_screen.clone(), footer.clone()],
        ..Frame::default()
    };

    assert_eq!(
        frame.backdrops(space, None, Some(video.clone()), false),
        vec![video.clone(), footer.clone()],
        "the still is hidden under a film that covers the screen; the footer is chrome over it"
    );
    let pillarboxed = Draw::Video {
        rect: [40.0, 0.0, 400.0, space.size.1],
        frame: 7,
        position: 7,
        source: crate::frontend::Video::Backdrop,
    };
    assert_eq!(
        frame.backdrops(space, None, Some(pillarboxed.clone()), false),
        vec![full_screen.clone(), pillarboxed, footer.clone()],
        "the still shows beside a film that leaves bars"
    );
    assert_eq!(
        frame.backdrops(space, None, None, false),
        vec![full_screen.clone(), footer.clone()],
        "the still stands where there is no picture"
    );

    // A parked race takes the whole under-the-movie group with it, the movie
    // included: `MenuStage::render` passes `None` for the video there, so this
    // is only the mark's half of that rule.
    assert_eq!(
        frame.backdrops(space, None, None, true),
        vec![footer.clone()],
        "nothing full-screen survives a race behind the menus"
    );

    // A port sets the picture on the frame instead of handing it to each page.
    let with_film = Frame {
        film: Some(crate::menu::Backdrop {
            rect: [0.0, 0.0, space.size.0, space.size.1],
            frame: 7,
            position: 7,
        }),
        ..frame.clone()
    };
    assert_eq!(
        with_film.backdrops(space, None, None, false),
        vec![video, footer.clone()]
    );
    assert_eq!(with_film.backdrops(space, None, None, true), vec![footer]);
}

/// `Layers::behind` is the frame's backdrop and nothing else, and
/// `push_title` is the skin's title in the chrome layer: the pair every
/// screen's draw list starts from.
#[test]
fn layers_behind_holds_the_frame_backdrop_and_push_title_the_chrome() {
    let skin = Skin::new(
        oag_hd::frontend::MENU_SKIN,
        oag_display::space::Space::HD,
        22.0,
    );
    let mark = Draw::Sprite {
        rect: [20.0, 0.0, 224.0, 24.0],
        uv: [0.0, 257.0, 224.0, 24.0],
        color: [1.0; 4],
    };
    let frame = Frame {
        marks: vec![mark.clone()],
        ..Frame::default()
    };

    let mut layers = Layers::behind(&skin, &frame, None, false);
    assert_eq!(
        layers.backdrop,
        frame.backdrops(skin.space(), skin.background(), None, false)
    );
    assert!(layers.backdrop.contains(&mark));
    assert!(layers.chrome.is_empty() && layers.body.is_empty());

    layers.push_title(&skin, &frame, "TITLE".to_string());
    let (x, y, scale) = skin.title_at();
    assert_eq!(
        layers.chrome,
        vec![Draw::title(
            skin.title_font(),
            x,
            y,
            scale,
            skin.title_color(frame.ink),
            "TITLE".to_string()
        )]
    );
}
