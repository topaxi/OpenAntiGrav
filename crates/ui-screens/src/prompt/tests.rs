use super::*;

/// One tick with `buttons` newly down, which is what [`Input::take`] reads -
/// the same fixture `menu/tests.rs` uses, kept local so this file does not
/// reach into that module's private helpers.
fn tick(buttons: &[Button]) -> Input {
    let mut input = Input::new();
    let mask = buttons.iter().fold(0u32, |mask, &b| mask | 1 << b.index());
    input.begin_frame(mask);
    input
}

/// Pulse's own menu table against the 22-pixel face its menus name, the same
/// skin `menu/tests.rs` draws with.
pub(super) fn skin() -> Skin {
    Skin::new(
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    )
}

/// `oag_raceplay::pilots::MAX_NAME`'s own value, kept as a literal rather than
/// named: naming it would need a dependency on `oag-game`, which this crate
/// may never take. `crates/raceplay/tests/prompt_pilots.rs` is the file that
/// checks this literal still matches the real constant, and is the one place
/// in this cluster that needs to see both crates at once.
const MAX_NAME: usize = 24;

fn keyboard(initial: &str) -> Keyboard {
    Keyboard::new(
        Labels {
            title: "RENAME PILOT".into(),
            delete: "DEL".into(),
            accept: "OK".into(),
            hint: String::new(),
        },
        initial,
        MAX_NAME,
    )
}

/// Walks the cursor to `key` with the d-pad and presses Cross on it.
///
/// Deliberately by *navigation* rather than by setting the field: a cell the
/// d-pad cannot reach is a key a pad player does not have, which is the whole
/// question this module exists to answer. Panics rather than looping forever.
fn type_key(keyboard: &mut Keyboard, key: Key) -> Outcome {
    for step in 0..CELLS * 2 {
        if keyboard.selected() == key {
            return keyboard.update(&mut tick(&[Button::Cross]));
        }
        // Right wraps within the row, so a Down every full row is what walks
        // the whole grid.
        keyboard.update(&mut tick(&[Button::Right]));
        if step % COLUMNS == COLUMNS - 1 {
            keyboard.update(&mut tick(&[Button::Down]));
        }
    }
    panic!("{key:?} is not reachable with the d-pad");
}

// The two tests that used to live here - typing a name the grid produces
// through `oag_raceplay::pilots::check_name`, and that the grid's own character
// set matches what that function accepts - moved to
// `crates/raceplay/tests/prompt_pilots.rs`: an assertion against `oag-game`'s
// `pilots` module needs a crate that can see both, which this one may not be.

/// Every cell has to be reachable, or the grid has keys in it that are
/// decoration. Walked with the d-pad, so a wrapping bug is what this catches.
#[test]
fn every_cell_is_reachable_with_the_d_pad() {
    let mut seen = [false; CELLS];
    let mut keyboard = keyboard("");
    for _ in 0..GRID_ROWS {
        for _ in 0..COLUMNS {
            seen[keyboard.cell] = true;
            keyboard.update(&mut tick(&[Button::Right]));
        }
        keyboard.update(&mut tick(&[Button::Down]));
    }
    let missed: Vec<usize> = (0..CELLS).filter(|i| !seen[*i]).collect();
    assert!(missed.is_empty(), "unreachable cells: {missed:?}");
}

/// Up wraps to the bottom row and down wraps to the top, so a player at
/// either edge is never stuck against it.
#[test]
fn the_cursor_wraps_at_every_edge() {
    let mut keyboard = keyboard("");
    keyboard.update(&mut tick(&[Button::Up]));
    assert_eq!(keyboard.cell, (GRID_ROWS - 1) * COLUMNS);
    keyboard.update(&mut tick(&[Button::Down]));
    assert_eq!(keyboard.cell, 0);
    keyboard.update(&mut tick(&[Button::Left]));
    assert_eq!(keyboard.cell, COLUMNS - 1);
    keyboard.update(&mut tick(&[Button::Right]));
    assert_eq!(keyboard.cell, 0);
}

/// Square is the pad shortcut for the delete key; both do the same thing.
#[test]
fn square_deletes_without_travelling_to_the_delete_key() {
    let mut keyboard = keyboard("winston");
    keyboard.update(&mut tick(&[Button::Square]));
    assert_eq!(keyboard.text(), "winsto");
    assert_eq!(type_key(&mut keyboard, Key::Delete), Outcome::Pending);
    assert_eq!(keyboard.text(), "winst");
}

/// Deleting an empty buffer is a no-op, not a panic - a player holding the
/// delete key does exactly this.
#[test]
fn deleting_an_empty_buffer_does_nothing() {
    let mut keyboard = keyboard("");
    keyboard.update(&mut tick(&[Button::Square]));
    assert_eq!(keyboard.text(), "");
}

/// The limit is the writer's, and the keyboard cannot build a name over it.
#[test]
fn the_buffer_stops_at_its_limit_rather_than_growing_past_it() {
    let mut keyboard = Keyboard::new(Labels::default(), "", 3);
    for _ in 0..6 {
        keyboard.edit(Edit::Type('a'));
    }
    assert_eq!(keyboard.text(), "aaa");
    // Seeding over the limit truncates rather than opening on a buffer that
    // could only ever shrink.
    assert_eq!(Keyboard::new(Labels::default(), "abcdef", 3).text(), "abc");
}

/// Circle backs out and Start accepts wherever the cursor is - the two
/// shortcuts a player reaches for without looking.
#[test]
fn circle_cancels_and_start_accepts_from_anywhere() {
    let mut keyboard = keyboard("winston");
    assert_eq!(
        keyboard.update(&mut tick(&[Button::Circle])),
        Outcome::Cancelled
    );
    assert_eq!(
        keyboard.update(&mut tick(&[Button::Start])),
        Outcome::Accepted
    );
    // Neither touches the buffer: the caller decides what to do with it, and
    // there is nothing to reset because the caller drops this.
    assert_eq!(keyboard.text(), "winston");
}

/// The accept key on the grid does what Start does, so a player who never
/// finds the shortcut still finishes.
#[test]
fn the_grids_own_accept_key_accepts() {
    let mut keyboard = keyboard("gerald");
    assert_eq!(type_key(&mut keyboard, Key::Accept), Outcome::Accepted);
}

/// **The bug an edge-consuming update exists to prevent.** A prompt that
/// peeked would see the same Cross that opened it, accept on the tick it
/// appeared, and reopen forever. `Input::take` consumes, so a second reader
/// on the same tick sees nothing.
#[test]
fn cross_is_consumed_so_nothing_downstream_sees_the_same_press() {
    let mut input = tick(&[Button::Cross]);
    let mut keyboard = keyboard("");
    keyboard.update(&mut input);
    assert!(
        !input.take(Button::Cross),
        "the menus would have re-activated the row that opened this"
    );
}

/// A note is what the caller says about the text; the model only draws it.
#[test]
fn a_note_is_carried_and_cleared_by_the_caller() {
    let mut keyboard = keyboard("aggressive");
    assert!(keyboard.note.is_none());
    keyboard.set_note(Some("replaces the built-in".into()));
    assert!(
        keyboard
            .draw(&skin())
            .iter()
            .any(|draw| matches!(draw, Draw::Text { text, .. } if text.contains("built-in"))),
        "a note that is set has to reach the screen"
    );
    keyboard.set_note(None);
    assert!(keyboard.note.is_none());
}

/// The buffer is on screen with a caret, so an empty name is visibly empty
/// rather than indistinguishable from a prompt that is not listening.
#[test]
fn the_buffer_is_drawn_with_a_caret() {
    let list = keyboard("winston").draw(&skin());
    assert!(
        list.iter()
            .any(|draw| matches!(draw, Draw::Text { text, .. } if text == "winston_")),
        "no buffer in the draw list"
    );
    let empty = keyboard("").draw(&skin());
    assert!(
        empty
            .iter()
            .any(|draw| matches!(draw, Draw::Text { text, .. } if text == "_"))
    );
}

fn confirm() -> Confirm {
    Confirm::new(ConfirmLabels {
        title: "DELETE PILOT".into(),
        message: "Delete winston?".into(),
        yes: "DELETE".into(),
        no: "KEEP".into(),
    })
}

/// A destructive dialog that opens on its destructive answer turns a stray
/// Cross into a deleted file.
#[test]
fn a_confirm_opens_on_no_and_a_bare_cross_cancels() {
    let mut confirm = confirm();
    assert!(!confirm.on_yes());
    assert_eq!(
        confirm.update(&mut tick(&[Button::Cross])),
        Outcome::Cancelled
    );
}

/// A question whose no is the loss (a rejoin) opens on yes, and Circle still backs out.
#[test]
fn a_confirm_opened_on_yes_accepts_a_bare_cross_and_circle_cancels() {
    let labels = || ConfirmLabels {
        title: "REJOIN RACE".into(),
        message: "Take your seat back?".into(),
        yes: "REJOIN RACE".into(),
        no: "DECLINE".into(),
    };
    let mut confirm = Confirm::opened_on_yes(labels());
    assert!(confirm.on_yes());
    assert_eq!(
        confirm.update(&mut tick(&[Button::Cross])),
        Outcome::Accepted
    );
    let mut confirm = Confirm::opened_on_yes(labels());
    assert_eq!(
        confirm.update(&mut tick(&[Button::Circle])),
        Outcome::Cancelled
    );
}

/// Moving to yes and confirming is the only way through.
#[test]
fn a_confirm_accepts_only_after_the_answer_is_moved_to_yes() {
    let mut confirm = confirm();
    assert_eq!(
        confirm.update(&mut tick(&[Button::Right])),
        Outcome::Pending
    );
    assert!(confirm.on_yes());
    assert_eq!(
        confirm.update(&mut tick(&[Button::Cross])),
        Outcome::Accepted
    );
}

/// Down works as well as right: two answers side by side still answer to a
/// thumb that went the other way.
#[test]
fn both_axes_move_a_confirms_answer() {
    for button in [Button::Left, Button::Right, Button::Up, Button::Down] {
        let mut confirm = confirm();
        confirm.update(&mut tick(&[button]));
        assert!(confirm.on_yes(), "{button:?} did not move the answer");
    }
}

/// Circle backs out of a confirm whichever answer is under the cursor.
#[test]
fn circle_cancels_a_confirm_even_on_yes() {
    let mut confirm = confirm();
    confirm.update(&mut tick(&[Button::Right]));
    assert!(confirm.on_yes());
    assert_eq!(
        confirm.update(&mut tick(&[Button::Circle])),
        Outcome::Cancelled
    );
}

/// A confirm's message reaches the screen: the built-in-restore sentence is
/// the whole reason delete asks at all, and a dialog that dropped it would be
/// worse than no dialog.
#[test]
fn a_confirms_message_and_both_answers_are_drawn() {
    let list = confirm().draw(&skin());
    for wanted in ["DELETE PILOT", "Delete winston?", "DELETE", "KEEP"] {
        assert!(
            list.iter()
                .any(|draw| matches!(draw, Draw::Text { text, .. } if text == wanted)),
            "{wanted:?} is not in the draw list"
        );
    }
}

/// Both prompts cover what is behind them: an overlay a player can still read
/// the live menu through is one they will try to use the live menu from.
#[test]
fn both_prompts_scrim_everything_behind_them() {
    for list in [keyboard("winston").draw(&skin()), confirm().draw(&skin())] {
        let Some(Draw::Fill { rect, color }) = list.first() else {
            panic!("the first draw should be the scrim");
        };
        assert!(color[3] > 0.5, "the scrim is too faint to hide a menu");
        assert!(
            rect[0] <= 0.0 && rect[1] <= 0.0 && rect[2] >= 480.0 && rect[3] >= 272.0,
            "the scrim {rect:?} does not cover the screen"
        );
    }
}

/// The middle of a rect, which is always inside it.
fn centre(rect: [f32; 4]) -> (f32, f32) {
    (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)
}

fn click_at(at: (f32, f32)) -> oag_ui::pointer::Pointer {
    oag_ui::pointer::Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Default::default()
    }
}

/// Where the grid draws each cell's label: the `Draw::Text` whose text is
/// the cell's, centred in the cell.
fn drawn_cell_labels(keyboard: &Keyboard) -> Vec<(String, (f32, f32))> {
    keyboard
        .draw(&skin())
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text {
                x,
                y,
                text,
                align: Align::Centre,
                ..
            } => Some((text, (x, y))),
            _ => None,
        })
        .collect()
}

/// The drift guard: every cell's drawn label sits inside the cell the
/// pointer path would resolve for that point - so a click on a glyph types
/// that glyph, on every cell, `DEL` and `OK` included.
#[test]
fn a_click_on_every_drawn_cell_label_presses_that_cell() {
    let labels = drawn_cell_labels(&keyboard(""));
    assert_eq!(labels.len(), CELLS);
    for (index, (label, pen)) in labels.iter().enumerate() {
        let mut keyboard = keyboard("");
        // A hair under the pen, which is centred at the cell's top edge
        // plus a tenth: the label's own top-left is inside the cell.
        let outcome = keyboard.pointer(&click_at((pen.0, pen.1 + 1.0)), &skin());
        match key_at(index) {
            Key::Char(c) => {
                assert_eq!(outcome, Outcome::Pending);
                assert_eq!(keyboard.text(), c.to_string(), "cell {index} ({label})");
            }
            Key::Delete => assert_eq!(outcome, Outcome::Pending, "{label}"),
            Key::Accept => assert_eq!(outcome, Outcome::Accepted, "{label}"),
        }
        assert_eq!(keyboard.selected(), key_at(index));
    }
}

#[test]
fn hovering_a_cell_moves_the_cursor_without_typing() {
    let mut keyboard = keyboard("");
    let grid = keyboard.grid(&skin());
    let hover = oag_ui::pointer::Pointer {
        at: Some(centre(grid.cell(12))),
        moved: true,
        ..Default::default()
    };
    assert_eq!(keyboard.pointer(&hover, &skin()), Outcome::Pending);
    assert_eq!(keyboard.selected(), key_at(12));
    assert_eq!(keyboard.text(), "");
}

#[test]
fn a_click_off_the_grid_does_nothing_and_the_secondary_button_cancels() {
    let mut keyboard = keyboard("ab");
    assert_eq!(
        keyboard.pointer(&click_at((-10.0, -10.0)), &skin()),
        Outcome::Pending
    );
    assert_eq!(keyboard.text(), "ab");
    let back = oag_ui::pointer::Pointer {
        back: true,
        ..Default::default()
    };
    assert_eq!(keyboard.pointer(&back, &skin()), Outcome::Cancelled);
}

#[test]
fn a_click_on_the_delete_cell_deletes() {
    let mut keyboard = keyboard("ab");
    let grid = keyboard.grid(&skin());
    assert_eq!(
        keyboard.pointer(&click_at(centre(grid.cell(KEYS.len()))), &skin()),
        Outcome::Pending
    );
    assert_eq!(keyboard.text(), "a");
}

/// A confirm's two answers are each drawn inside their own half of the
/// answer line, so a click on either word is that answer.
#[test]
fn a_click_on_either_drawn_answer_is_that_answer() {
    let [no, yes] = Confirm::answer_rects(&skin());
    let words: Vec<(String, (f32, f32))> = confirm()
        .draw(&skin())
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text { x, y, text, .. } if text == "KEEP" || text == "DELETE" => {
                Some((text, (x, y)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(words.len(), 2, "{words:?}");
    for (word, pen) in words {
        let mut prompt = confirm();
        let at = (pen.0 + 1.0, pen.1 + 1.0);
        let outcome = prompt.pointer(&click_at(at), &skin());
        if word == "DELETE" {
            assert!(oag_ui::pointer::contains(yes, at), "{at:?} in {yes:?}");
            assert_eq!(outcome, Outcome::Accepted);
            assert!(prompt.on_yes());
        } else {
            assert!(oag_ui::pointer::contains(no, at), "{at:?} in {no:?}");
            assert_eq!(outcome, Outcome::Cancelled);
            assert!(!prompt.on_yes());
        }
    }
}

#[test]
fn hovering_an_answer_moves_it_and_a_click_elsewhere_is_ignored() {
    let mut prompt = confirm();
    let [_, yes] = Confirm::answer_rects(&skin());
    let hover = oag_ui::pointer::Pointer {
        at: Some(centre(yes)),
        moved: true,
        ..Default::default()
    };
    assert_eq!(prompt.pointer(&hover, &skin()), Outcome::Pending);
    assert!(prompt.on_yes());
    assert_eq!(
        prompt.pointer(&click_at((1.0, 1.0)), &skin()),
        Outcome::Pending
    );
    assert!(prompt.on_yes(), "a stray click changes nothing");
}

/// LAN play's address entry is this grid over another alphabet: the separator an address
/// needs are cells (and are what a desk key may type), a pilot's grid still offers none of them,
/// and the cursor reaches the special keys after the last character whatever the grid's size.
#[test]
fn an_address_keyboard_offers_the_dot_and_a_pilot_one_does_not() {
    let labels = Labels::default();
    let address = Keyboard::with_keys(labels.clone(), "", 40, ADDRESS_KEYS);
    for c in ['0', '9', '.', 'a', 'z', '-', ':', '[', ']'] {
        assert!(address.accepts(c), "{c:?}");
    }
    assert!(!address.accepts('_') && !address.accepts('/') && !address.accepts(' '));
    let pilot = Keyboard::new(labels, "", 24);
    assert!(!pilot.accepts('.') && pilot.accepts('-'));
    assert_eq!(address.cells(), ADDRESS_KEYS.len() + 2);
    assert_eq!(address.key(address.cells() - 1), Key::Accept);
    assert_eq!(address.key(address.cells() - 2), Key::Delete);
    assert_eq!(address.key(11), Key::Char('-'));
    assert_eq!(
        address.cells(),
        43,
        "five rows: the colon and the brackets of an IPv6 literal"
    );
    // The cursor walks to the `.` (cell 10, the start of the second row) and presses it.
    let mut address = address;
    address.update(&mut tick(&[Button::Down]));
    address.update(&mut tick(&[Button::Cross]));
    assert_eq!(address.text(), ".");
}

/// Every text the keyboard draws that is part of the buffer (the lines ending in or holding it).
fn buffer_texts(keyboard: &Keyboard) -> Vec<String> {
    keyboard
        .draw(&skin())
        .iter()
        .filter_map(|d| match d {
            Draw::Text { text, scale, y, .. }
                if !text.is_empty()
                    && *scale > 0.7 * Panel::new(&skin()).scale
                    && *y < Panel::new(&skin()).body_y + Panel::new(&skin()).line * 2.0 =>
            {
                Some(text.clone())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_sixty_four_digit_certificate_is_drawn_on_two_lines_so_it_fits_the_panel() {
    let hash = "0123456789abcdef".repeat(4);
    let long = Keyboard::with_keys(Labels::default(), &hash, 64, ADDRESS_KEYS);
    let lines = buffer_texts(&long);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        lines.concat(),
        format!("{hash}_"),
        "nothing lost, the caret last"
    );
    assert!(lines.iter().all(|l| l.chars().count() <= 33), "{lines:?}");
    // A name and an address stay on one line at full size.
    let name = Keyboard::new(Labels::default(), "ADA", 24);
    assert_eq!(buffer_texts(&name), ["ADA_"]);
    let address = Keyboard::with_keys(Labels::default(), "race.example.org", 40, ADDRESS_KEYS);
    assert_eq!(buffer_texts(&address), ["race.example.org_"]);
}

/// The hint line is drawn where `hint_place` says, wrapped to its width: the hints laid over it
/// (`oag_ui::hints::legend_wrapped`) sit on the words that are drawn.
#[test]
fn the_hint_line_is_drawn_where_hint_place_says() {
    let mut keyboard = keyboard("");
    keyboard.labels.hint = "CROSS TYPE   START ACCEPT".into();
    let skin = skin();
    let at = Keyboard::hint_place(&skin);
    let drawn = keyboard
        .draw(&skin)
        .into_iter()
        .find_map(|draw| match draw {
            Draw::Text {
                x,
                y,
                scale,
                text,
                wrap_width: Some(width),
                ..
            } if text == "CROSS TYPE   START ACCEPT" => Some((x, y, scale, width)),
            _ => None,
        });
    assert_eq!(drawn, Some((at.x, at.y, at.scale, at.width)));
}

/// Every title's menu skin in the space it is drawn in, over the face heights around the
/// 22 units in 272 the PSP's menus name.
fn every_skin() -> Vec<(&'static str, Skin)> {
    use oag_display::space::Space;
    let table = |title: &'static oag_title::Title| title.front_end.and_then(|fe| fe.menu);
    let tables = [
        ("pulse", table(oag_pulse::TITLE), Space::PSP),
        (
            "pulse-ps2",
            Some(oag_pulse::frontend::PS2_MENU_SKIN),
            Space::PS2,
        ),
        ("pure", table(oag_pure::TITLE), Space::PSP),
        ("hd", table(oag_hd::TITLE), Space::HD),
        ("2048", table(oag_2048::TITLE), Space::VITA),
        ("omega", table(oag_hd::TITLE), Space::OMEGA),
    ];
    let mut out = Vec::new();
    for (name, table, space) in tables {
        let Some(table) = table else { continue };
        for face in [18.0, 22.0, 24.0] {
            let line = face * space.size.1 / 272.0;
            out.push((name, Skin::new(table, space, line)));
        }
    }
    out
}

/// No alphabet's grid reaches the hint line under it, whatever the face: the address's
/// forty-one characters make five rows where a pilot's make four.
#[test]
fn no_keyboard_grid_reaches_its_hint_line() {
    let alphabets = [
        KEYS,
        ADDRESS_KEYS,
        "abcdefghijklmnopqrstuvwxyz0123456789-",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
        "0123456789abcdef",
    ];
    for (title, skin) in every_skin() {
        for keys in alphabets {
            let keyboard = Keyboard::with_keys(Labels::default(), "", 8, keys);
            let grid = keyboard.grid(&skin);
            let [_, top, _, height] = grid.cell(keyboard.cells() - 1);
            let hint = Keyboard::hint_place(&skin).y;
            assert!(
                top + height <= hint + 0.01,
                "{title} {keys}: the grid ends at {} and the hint starts at {hint}",
                top + height
            );
            assert!(
                height > 0.0,
                "{title} {keys}: no room for a row, pitch {} on {:?}",
                skin.row_pitch(),
                skin.space().size
            );
        }
    }
}

/// To a finger the keys grow into the room above the hint line, so HD's small face does not
/// make 2.4 mm keys on a phone; a pad keeps the authored pitch.
#[test]
fn a_finger_gets_taller_keys() {
    let mut skin = every_skin()
        .into_iter()
        .find_map(|(name, skin)| (name == "hd").then_some(skin))
        .expect("HD's skin");
    let keyboard = Keyboard::with_keys(Labels::default(), "", 8, KEYS);
    let height = |skin: &Skin| keyboard.grid(skin).cell(0)[3];
    let authored = height(&skin);
    skin.set_touch_rows(true);
    let tall = height(&skin);
    assert!(tall >= skin.space().size.1 * 0.09, "{tall} of {authored}");
    let [_, top, _, last] = keyboard.grid(&skin).cell(keyboard.cells() - 1);
    assert!(top + last <= Keyboard::hint_place(&skin).y + 0.01);
}

/// A question's two answers are one line tall, about 3 mm in HD's face on a phone, so a finger
/// gets a taller target on the same line.
#[test]
fn a_finger_gets_taller_answers() {
    let mut skin = every_skin()
        .into_iter()
        .find_map(|(name, skin)| (name == "hd").then_some(skin))
        .expect("HD's skin");
    let authored = Confirm::answer_rects(&skin);
    skin.set_touch_rows(true);
    for (tall, one) in Confirm::answer_rects(&skin).into_iter().zip(authored) {
        assert!(tall[3] >= skin.space().size.1 * 0.09, "{}", tall[3]);
        assert!(
            (tall[1] + tall[3] * 0.5 - (one[1] + one[3] * 0.5)).abs() < 0.01,
            "the same line"
        );
    }
}

/// A tap in the panel's top right, a finger tall, leaves a keyboard that was given a word for
/// it, above where a phone's own keyboard comes up; without the word the same tap does nothing.
#[test]
fn a_fingers_way_out_is_at_the_top_and_a_finger_tall() {
    let skin = skin();
    let (width, height) = skin.space().size;
    let tap = oag_ui::pointer::Pointer {
        at: Some((width * 0.82, height * 0.1)),
        clicked: true,
        ..Default::default()
    };
    let mut silent = keyboard("");
    assert_eq!(silent.pointer(&tap, &skin), Outcome::Pending);
    let mut keyboard = keyboard("");
    keyboard.set_back_word("BACK");
    let tallest = keyboard
        .draw(&skin)
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Fill { rect, .. }
                if oag_ui::pointer::contains(rect, (width * 0.82, height * 0.1)) =>
            {
                Some(rect)
            }
            _ => None,
        })
        .next_back()
        .expect("the way out is drawn where it is tapped");
    assert!(tallest[3] >= height * 0.106);
    assert!(
        tallest[1] + tallest[3] < height * 0.3,
        "clear of a phone's keyboard"
    );
    assert_eq!(keyboard.pointer(&tap, &skin), Outcome::Cancelled);
}
