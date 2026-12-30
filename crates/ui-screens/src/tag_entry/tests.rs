use super::*;
use oag_gameplay::input::Button;
use oag_ui::screen::TagInput;

/// A hand-built [`Geometry`], the shape `docs/formats/fexml.md`'s `TagInput`
/// section records for `Name` - three cells rather than ten, enough to
/// exercise the cursor's own range without a long fixture. The real numbers
/// are what `crates/ui-screens/tests/tag_entry_ground_truth.rs` checks against the
/// disc; this module checks the *model*, which does not care where a
/// [`Geometry`] came from.
fn geometry(length: u32) -> Geometry {
    Geometry {
        tag_input: TagInput {
            name: "Name".to_string(),
            x: 50.0,
            y: 85.0,
            length,
            color: 0xFF33_A6B9,
            scale: 2.0,
            encrypt: false,
            allow_blank: None,
            focus: Some("true".to_string()),
        },
        cells: (0..length)
            .map(|i| Fill {
                name: Some("BGgradient".to_string()),
                group: None,
                x: 46.0 + 30.0 * i as f32,
                y: 88.0,
                width: Some(28.0),
                height: Some(25.0),
                color: 0x2fff_ffff,
                gradient: None,
                own_offset: (0.0, 0.0),
                real_glow: 0,
                reveal: Vec::new(),
                transition: 0.0,
            })
            .collect(),
        title: None,
        confirm: Some(Text {
            name: Some("confirm".to_string()),
            idstring: Some("FE_CONFIRM".to_string()),
            string: None,
            font: "Title".to_string(),
            x: 400.0,
            y: 90.0,
            scale: 1.0,
            color: 0xFF33_A6B9,
            align: "centre".to_string(),
            middle: false,
            start_enabled: true,
            pulse: false,
            real_glow: 0,
            pulse_multiplier: 1.0,
            display_type: oag_ui::screen::DisplayType::default(),
            delay: 0.0,
            wrap_width: None,
            push_height: false,
            width_limit: None,
            transition: 0.0,
        }),
        bars: Vec::new(),
    }
}

const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz0123456789-";

fn labels() -> Labels {
    Labels {
        title: "RENAME PILOT".to_string(),
        confirm: "OK".to_string(),
        hint: String::new(),
    }
}

fn skin() -> oag_ui::menu::Skin {
    oag_ui::menu::Skin::new(
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    )
}

fn tick(buttons: &[Button]) -> oag_gameplay::input::Input {
    let mut input = oag_gameplay::input::Input::new();
    let mask = buttons.iter().fold(0u32, |mask, &b| mask | 1 << b.index());
    input.begin_frame(mask);
    input
}

#[test]
fn a_fresh_entry_shows_exactly_the_initial_text() {
    let entry = TagEntry::new(labels(), geometry(3), ALPHABET, "ab");
    assert_eq!(entry.text(), "ab");
    assert_eq!(entry.selected_cell(), Some(0));
}

#[test]
fn a_character_outside_the_alphabet_becomes_a_blank_cell_not_a_panic() {
    let entry = TagEntry::new(labels(), geometry(3), ALPHABET, "a_c");
    // `_` is not in `ALPHABET` here (mirroring Pulse's own real alphabet,
    // which also has none) - dropped silently rather than shown wrong.
    assert_eq!(entry.text(), "ac");
}

#[test]
fn cycling_up_from_blank_lands_on_the_alphabets_first_glyph() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "");
    entry.cycle(true);
    assert_eq!(entry.text(), "a");
}

#[test]
fn cycling_down_from_blank_wraps_to_the_alphabets_last_glyph() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "");
    entry.cycle(false);
    assert_eq!(entry.text(), "-");
}

#[test]
fn cycling_past_the_last_glyph_wraps_back_to_blank() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "-");
    entry.cycle(true);
    assert_eq!(entry.text(), "");
}

#[test]
fn right_past_the_last_cell_lands_on_the_confirm_slot() {
    let mut entry = TagEntry::new(labels(), geometry(2), ALPHABET, "ab");
    entry.update(&mut tick(&[Button::Right]));
    entry.update(&mut tick(&[Button::Right]));
    assert_eq!(entry.selected_cell(), None);
    // A third press does not run off the end of the strip.
    entry.update(&mut tick(&[Button::Right]));
    assert_eq!(entry.selected_cell(), None);
}

#[test]
fn cross_on_the_confirm_slot_accepts_but_not_on_a_cell() {
    let mut entry = TagEntry::new(labels(), geometry(2), ALPHABET, "ab");
    assert_eq!(
        entry.update(&mut tick(&[Button::Cross])),
        Outcome::Pending,
        "Cross on a cell types nothing here - there is no key to press"
    );
    entry.update(&mut tick(&[Button::Right]));
    entry.update(&mut tick(&[Button::Right]));
    assert_eq!(entry.update(&mut tick(&[Button::Cross])), Outcome::Accepted);
}

#[test]
fn start_accepts_from_anywhere() {
    let mut entry = TagEntry::new(labels(), geometry(2), ALPHABET, "ab");
    assert_eq!(entry.update(&mut tick(&[Button::Start])), Outcome::Accepted);
}

#[test]
fn circle_cancels() {
    let mut entry = TagEntry::new(labels(), geometry(2), ALPHABET, "ab");
    assert_eq!(
        entry.update(&mut tick(&[Button::Circle])),
        Outcome::Cancelled
    );
}

#[test]
fn a_desk_keyboard_type_sets_the_cell_and_advances() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "");
    entry.edit(crate::prompt::Edit::Type('z'));
    assert_eq!(entry.text(), "z");
    assert_eq!(entry.selected_cell(), Some(1));
}

#[test]
fn a_desk_keyboard_character_outside_the_alphabet_is_ignored() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "");
    entry.edit(crate::prompt::Edit::Type('_'));
    assert_eq!(entry.text(), "");
    assert_eq!(entry.selected_cell(), Some(0), "the cursor did not advance");
}

#[test]
fn a_desk_keyboard_delete_steps_back_from_the_confirm_slot_and_clears() {
    let mut entry = TagEntry::new(labels(), geometry(2), ALPHABET, "ab");
    entry.update(&mut tick(&[Button::Right]));
    entry.update(&mut tick(&[Button::Right]));
    assert_eq!(entry.selected_cell(), None);
    entry.edit(crate::prompt::Edit::Delete);
    assert_eq!(entry.selected_cell(), Some(1));
    assert_eq!(entry.text(), "a");
}

#[test]
fn draw_puts_a_glyph_over_every_filled_cell() {
    let entry = TagEntry::new(labels(), geometry(3), ALPHABET, "ab");
    let draws = entry.draw(&skin());
    let glyphs = draws
        .iter()
        .filter(|d| matches!(d, Draw::Text { text, .. } if text == "a" || text == "b"))
        .count();
    assert_eq!(glyphs, 2, "exactly the two filled cells drew a glyph");
}

#[test]
fn pointer_click_on_a_cell_selects_it_without_changing_its_glyph() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "ab");
    let pointer = oag_ui::pointer::Pointer {
        at: Some((60.0, 90.0)), // inside cell 1's rect: x=76..104, y=88..113
        clicked: true,
        ..Default::default()
    };
    entry.pointer(&pointer, &skin());
    assert_eq!(entry.selected_cell(), Some(0));
    assert_eq!(entry.text(), "ab", "a click only selects, never cycles");
}

#[test]
fn pointer_scroll_on_a_cell_cycles_its_glyph() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "ab");
    let pointer = oag_ui::pointer::Pointer {
        at: Some((60.0, 90.0)),
        scroll: 1,
        ..Default::default()
    };
    entry.pointer(&pointer, &skin());
    assert_eq!(entry.text(), "bb", "cell 0's glyph cycled from a to b");
}

#[test]
fn pointer_click_on_confirm_accepts() {
    let mut entry = TagEntry::new(labels(), geometry(2), ALPHABET, "ab");
    let pointer = oag_ui::pointer::Pointer {
        at: Some((400.0, 90.0)),
        clicked: true,
        ..Default::default()
    };
    assert_eq!(entry.pointer(&pointer, &skin()), Outcome::Accepted);
}

#[test]
fn a_name_longer_than_the_row_is_still_built_without_panicking() {
    // Not this module's gate - `session::pilot_editor` refuses to construct
    // one of these at all past `length`, see `docs/formats/fexml.md`. This
    // only proves the constructor itself does not index out of bounds if
    // that gate is ever bypassed.
    let entry = TagEntry::new(labels(), geometry(2), ALPHABET, "abcdef");
    assert_eq!(entry.text(), "ab");
}

mod navs {
    use super::*;
    use oag_ui::menu::nav::{Dir, Nav};
    use oag_ui::pointer::Pointer;

    fn entry(initial: &str) -> TagEntry {
        TagEntry::new(labels(), geometry(3), ALPHABET, initial)
    }

    fn press(entry: &mut TagEntry, button: Button) -> Outcome {
        entry.update(&mut tick(&[button]))
    }

    /// `TagInput_Update` (`0x088cae88`): up and down scroll a glyph with
    /// `UPDOWN`, left and right step along the row with `LEFTRIGHT`.
    #[test]
    fn scrolling_a_glyph_and_stepping_along_the_row_play_the_originals_cues() {
        let mut entry = entry("");
        press(&mut entry, Button::Up);
        press(&mut entry, Button::Down);
        press(&mut entry, Button::Right);
        press(&mut entry, Button::Left);
        assert_eq!(
            entry.take_nav(),
            [
                Nav::Moved(Some(Dir::Up)),
                Nav::Moved(Some(Dir::Down)),
                Nav::Stepped(Some(Dir::Right)),
                Nav::Stepped(Some(Dir::Left)),
            ]
        );
    }

    /// The original plays `DECLINE` when a step cannot be taken: left of the
    /// first cell, right of the confirm slot.
    #[test]
    fn a_step_the_row_cannot_take_declines() {
        let mut entry = entry("");
        press(&mut entry, Button::Left);
        assert_eq!(entry.take_nav(), [Nav::Decline]);
        for _ in 0..4 {
            press(&mut entry, Button::Right);
        }
        assert_eq!(
            entry.take_nav(),
            [
                Nav::Stepped(Some(Dir::Right)),
                Nav::Stepped(Some(Dir::Right)),
                Nav::Stepped(Some(Dir::Right)),
                Nav::Decline,
            ],
            "three cells, then the confirm slot, then no further"
        );
    }

    /// On the confirm slot a scroll changes no glyph, and the original's
    /// handler does not run for it, so it is silent.
    #[test]
    fn scrolling_on_the_confirm_slot_is_silent() {
        let mut entry = entry("");
        for _ in 0..3 {
            press(&mut entry, Button::Right);
        }
        let _ = entry.take_nav();
        press(&mut entry, Button::Up);
        assert!(entry.take_nav().is_empty());
        assert_eq!(press(&mut entry, Button::Cross), Outcome::Accepted);
        assert_eq!(
            entry.take_nav(),
            [Nav::Decline, Nav::Accept],
            "measured: the advance that cannot advance, then the confirm"
        );
        let mut entry = self::entry("");
        press(&mut entry, Button::Start);
        assert_eq!(entry.take_nav(), [Nav::Accept]);
    }

    #[test]
    fn cancel_declines_and_a_typed_character_advances() {
        let mut entry = entry("");
        entry.edit(crate::prompt::Edit::Type('a'));
        entry.edit(crate::prompt::Edit::Type('?'));
        assert_eq!(
            entry.take_nav(),
            [Nav::Stepped(Some(Dir::Right)), Nav::Decline],
            "a character outside the alphabet is refused"
        );
        assert_eq!(press(&mut entry, Button::Circle), Outcome::Cancelled);
        assert_eq!(entry.take_nav(), [Nav::Decline]);
    }

    #[test]
    fn the_pointer_plays_the_pads_cues() {
        let mut entry = entry("");
        let cell = |index: usize| {
            let fill = &entry.geometry.cells[index];
            (fill.x + 1.0, fill.y + 1.0)
        };
        let (second, third) = (cell(1), cell(2));
        let over = |at| Pointer {
            at: Some(at),
            moved: true,
            ..Pointer::default()
        };
        entry.pointer(&over(second), &skin());
        entry.pointer(&over(second), &skin());
        assert_eq!(
            entry.take_nav(),
            [Nav::Stepped(Some(Dir::Right))],
            "one step onto the cell, none while resting on it"
        );
        entry.pointer(
            &Pointer {
                scroll: 1,
                ..over(third)
            },
            &skin(),
        );
        assert_eq!(
            entry.take_nav(),
            [Nav::Stepped(Some(Dir::Right)), Nav::Moved(Some(Dir::Up))]
        );
        let confirm = entry.confirm_rect().expect("the confirm slot has a rect");
        let accept = Pointer {
            at: Some((confirm[0] + 1.0, confirm[1] + 1.0)),
            moved: true,
            clicked: true,
            ..Pointer::default()
        };
        assert_eq!(entry.pointer(&accept, &skin()), Outcome::Accepted);
        assert_eq!(
            entry.take_nav(),
            [Nav::Stepped(Some(Dir::Right)), Nav::Decline, Nav::Accept]
        );
        let back = Pointer {
            back: true,
            ..Pointer::default()
        };
        assert_eq!(entry.pointer(&back, &skin()), Outcome::Cancelled);
        assert_eq!(entry.take_nav(), [Nav::Decline]);
    }
}

/// WCAG contrast ratio of two sRGB colours (alpha ignored: the panel is near opaque).
fn contrast(a: [f32; 4], b: [f32; 4]) -> f32 {
    let luminance = |c: [f32; 4]| {
        let lin = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    };
    let (hi, lo) = (
        luminance(a).max(luminance(b)),
        luminance(a).min(luminance(b)),
    );
    (hi + 0.05) / (lo + 0.05)
}

/// The title's colour and the panel's, off a drawn list.
fn title_over_panel(title_colour: u32) -> ([f32; 4], [f32; 4]) {
    let mut geometry = geometry(3);
    let mut title = geometry
        .confirm
        .clone()
        .expect("the fixture has a confirm label");
    title.idstring = Some("PRO_ENTER_NAME".to_string());
    title.color = title_colour;
    geometry.title = Some(title);
    let draws = TagEntry::new(labels(), geometry, ALPHABET, "").draw(&skin());
    let panel = match &draws[1] {
        Draw::Fill { color, .. } => *color,
        other => panic!("the second draw is the panel, not {other:?}"),
    };
    let ink = draws
        .iter()
        .find_map(|draw| match draw {
            Draw::Text { text, color, .. } if text == "RENAME PILOT" => Some(*color),
            _ => None,
        })
        .expect("the title is drawn");
    (ink, panel)
}

/// Pulse authors the title in `FEGlobals->TitleColor`, black. The panel this draws over is
/// dark, so black reads as nothing.
#[test]
fn a_black_authored_title_is_drawn_so_it_reads_on_the_dark_panel() {
    let (ink, panel) = title_over_panel(0xFF00_0000);
    assert!(
        contrast(ink, panel) >= 4.5,
        "the title {ink:?} over the panel {panel:?} is {:.2}:1",
        contrast(ink, panel)
    );
}

/// A title the page authors in a light colour keeps it: the swap is for unreadable ink only.
#[test]
fn a_light_authored_title_keeps_its_own_colour() {
    let (ink, _) = title_over_panel(0xFF33_A6B9);
    assert_eq!(ink, argb_to_rgba(0xFF33_A6B9));
}

#[test]
fn the_tag_entry_cancels_on_the_button_it_is_handed() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "ab");
    entry.set_roles(oag_ui::roles::Roles {
        back: Button::Triangle,
        help: Button::Circle,
    });
    assert_eq!(entry.update(&mut tick(&[Button::Circle])), Outcome::Pending);
    assert_eq!(
        entry.update(&mut tick(&[Button::Triangle])),
        Outcome::Cancelled
    );
}

#[test]
fn a_fingers_tap_on_the_way_out_cancels() {
    let skin = skin();
    let (width, height) = skin.space().size;
    let tap = oag_ui::pointer::Pointer {
        at: Some((width * 0.82, height * 0.1)),
        clicked: true,
        ..Default::default()
    };
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "");
    assert_eq!(entry.pointer(&tap, &skin), Outcome::Pending);
    entry.set_back_word("BACK");
    assert_eq!(entry.pointer(&tap, &skin), Outcome::Cancelled);
}

/// The original's pace, and a menu's own repeat adds no step of its own.
#[test]
fn a_held_direction_scrolls_the_glyphs() {
    let mut entry = TagEntry::new(labels(), geometry(3), ALPHABET, "a");
    let mut input = Input::default();
    let mut nav = oag_core::repeat::MenuNav::default();
    let mut stepped = Vec::new();
    for tick in 0..60 {
        nav.feed(1.0 / 60.0, Button::Up.bit(), &mut input);
        let _ = entry.update(&mut input);
        if !entry.take_nav().is_empty() {
            stepped.push(tick);
        }
    }
    let expected: Vec<i32> = [0].into_iter().chain((20..60).step_by(4)).collect();
    assert_eq!(stepped, expected);
    nav.feed(1.0 / 60.0, 0, &mut input);
    let _ = entry.update(&mut input);
    nav.feed(1.0 / 60.0, Button::Up.bit(), &mut input);
    let _ = entry.update(&mut input);
    assert_eq!(entry.take_nav().len(), 1, "a new press steps at once");
}
