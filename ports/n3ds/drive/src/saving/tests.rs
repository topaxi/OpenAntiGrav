use super::*;
use oag_ui::strings::project_table;

fn sheet_of() -> Sheet {
    sheet(
        oag_pulse::TITLE,
        Ok((vec![255; 16 * 16 * 4], 16, 16)),
        &mut Vec::new(),
    )
}

fn saving() -> Saving {
    Saving::new(oag_pulse::TITLE, sheet_of())
}

const SECOND: u32 = 1_000_000;

#[test]
fn one_write_runs_at_a_time_and_the_newest_text_of_a_file_wins() {
    let mut queue = Queue::default();
    queue.push(File::Settings, "a".into());
    queue.push(File::Records, "r".into());
    assert_eq!(queue.start(), Some((File::Records, "r".into())));
    assert_eq!(queue.start(), None);
    queue.push(File::Settings, "b".into());
    assert_eq!(queue.latest(File::Settings), Some("b"));
    queue.done(File::Records, true);
    assert_eq!(queue.start(), Some((File::Settings, "b".into())));
    assert!(queue.busy());
    queue.done(File::Settings, true);
    assert!(!queue.busy());
    assert_eq!(queue.pending(), Sources::NONE);
}

#[test]
fn a_failed_write_is_said_until_answered_and_trying_again_writes_the_same_text() {
    let mut queue = Queue::default();
    queue.push(File::Settings, "kept".into());
    let (file, _) = queue.start().expect("starts");
    queue.done(file, false);
    let settings = Sources::NONE.with(Source::Settings);
    assert_eq!(queue.failed(), settings);
    queue.answered(Source::Records, true);
    assert_eq!(queue.failed(), settings);
    queue.answered(Source::Settings, true);
    assert_eq!(queue.failed(), Sources::NONE);
    assert_eq!(queue.start(), Some((File::Settings, "kept".into())));
    queue.done(File::Settings, false);
    queue.answered(Source::Settings, false);
    assert_eq!((queue.failed(), queue.start()), (Sources::NONE, None));
}

#[test]
fn a_later_good_write_ends_an_unanswered_failure() {
    let mut queue = Queue::default();
    queue.lost(File::Records);
    queue.push(File::Records, "r".into());
    let (file, _) = queue.start().expect("starts");
    queue.done(file, true);
    assert_eq!(queue.failed(), Sources::NONE);
}

/// The desktop's rules: nothing for a save under half a second, the stick top right over a
/// slower one, the line at the top of a race and in the lower right corner of a menu.
#[test]
fn the_notice_is_the_desktops() {
    let strings = project_table(None);
    let mut queue = Queue::default();
    let mut notice = saving();
    queue.push(File::Records, "r".into());
    queue.start();
    notice.advance(SECOND / 3, &queue);
    assert!(notice.draws(true, &[], &strings).is_empty());
    notice.advance(SECOND / 5, &queue);
    let drawn = notice.draws(true, &[], &strings);
    let [Draw::Sprite { rect, .. }] = drawn.as_slice() else {
        panic!("the icon: {drawn:?}");
    };
    // 32x32 at (432, 60) of 480x272, a square picture.
    for (got, want) in rect.iter().zip([432.0, 60.0, 32.0, 32.0]) {
        assert!((got - want).abs() < 0.5, "{rect:?}");
    }
    queue.done(File::Records, false);
    notice.advance(TICK_US, &queue);
    let at = |racing| {
        let drawn = notice.draws(racing, &[], &strings);
        let [Draw::Fill { rect, .. }, Draw::Text { text, .. }] = drawn.as_slice() else {
            panic!("the line: {drawn:?}");
        };
        assert_eq!(text, "SAVE FAILED");
        *rect
    };
    assert_eq!(at(true)[1], 0.0, "top of a race");
    let corner = at(false);
    assert_eq!(corner[0] + corner[2], 480.0);
    assert_eq!(corner[1] + corner[3], 272.0);
}

#[test]
fn a_menu_asks_about_a_failure_and_a_race_only_shows_it() {
    let strings = project_table(None);
    let mut queue = Queue::default();
    let mut notice = saving();
    queue.push(File::Settings, "s".into());
    queue.start();
    queue.done(File::Settings, false);
    notice.advance(TICK_US, &queue);
    notice.ask(&queue, false, &strings);
    assert!(!notice.asks(), "not while driven");
    notice.ask(&queue, true, &strings);
    assert!(notice.asks());
    assert!(
        notice.draws(false, &[], &strings).is_empty(),
        "the question says it"
    );
    let mut input = Input::default();
    input.begin_frame(oag_core::buttons::Button::Cross.bit());
    notice.press(&mut input, &mut queue);
    assert!(!notice.asks());
    assert_eq!(
        queue.start(),
        Some((File::Settings, "s".into())),
        "written again"
    );
}

/// The pad a menu reads has Back on the circle whatever MENU BACK says, so the question must not
/// exchange the two again.
#[test]
fn the_question_is_left_with_the_button_that_leaves_the_menu() {
    use crate::replay::Pad;
    use oag_core::buttons::Button;
    let strings = project_table(None);
    for (triangle_leaves, leaves, stays) in [
        (false, Button::Circle, Button::Triangle),
        (true, Button::Triangle, Button::Circle),
    ] {
        let mut queue = Queue::default();
        let mut notice = saving();
        queue.push(File::Settings, "s".into());
        queue.start();
        queue.done(File::Settings, false);
        notice.advance(TICK_US, &queue);
        notice.ask(&queue, true, &strings);
        for (button, up) in [(stays, true), (leaves, false)] {
            let pad = Pad {
                held: button.bit(),
                ..Pad::default()
            };
            let mut input = Input::default();
            input.begin_frame(pad.for_menu(triangle_leaves).held);
            notice.press(&mut input, &mut queue);
            assert_eq!(notice.asks(), up, "{button:?} under {triangle_leaves}");
        }
        assert_eq!(queue.start(), None, "left without another try");
    }
}

#[test]
fn the_test_words_slow_fail_once_and_cut() {
    let mut rigged = Rigged::default();
    assert!(!rigged.take("fire"));
    assert!(rigged.take("saveslow=900") && rigged.take("savefail=settings"));
    assert!(!rigged.fails(File::Records));
    assert!(rigged.fails(File::Settings));
    assert!(!rigged.fails(File::Settings), "once");
    assert!(rigged.take("savecut=new:10") && rigged.cut == Some((Slot::Second, 10)));
    assert!(rigged.take("savefail") && rigged.fails(File::Records));
}

/// A cut write ends once the program is left, and the copy stays as it was cut.
#[test]
fn a_cut_write_ends_as_the_program_is_left_and_writes_nothing_more() {
    let mut rigged = Rigged::default();
    assert!(rigged.take("savecut=main:10"));
    let mut card = Kept::default();
    let leave = |_| LEAVING.store(true, Ordering::Relaxed);
    let saved = rigged.save(false, &mut card, "a = 1\n", leave, |_| ());
    assert!(saved.is_err(), "{saved:?}");
    assert_eq!(card.main.as_ref().map(Vec::len), Some(10));
    assert!(card.second.is_some_and(|second| second.len() > 10));
}

/// A card in memory.
#[derive(Default)]
struct Kept {
    main: Option<Vec<u8>>,
    second: Option<Vec<u8>>,
}

impl Kept {
    fn copy(&mut self, which: Slot) -> &mut Option<Vec<u8>> {
        match which {
            Slot::Main => &mut self.main,
            Slot::Second => &mut self.second,
        }
    }
}

impl Card for Kept {
    fn read(&mut self, which: Slot) -> Result<Option<Vec<u8>>, String> {
        Ok(self.copy(which).clone())
    }

    fn write(&mut self, which: Slot, bytes: &[u8]) -> bool {
        *self.copy(which) = Some(bytes.to_vec());
        true
    }

    fn set_aside(&mut self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "settings.toml"
    }

    fn reads(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn a_console_without_the_stick_draws_our_own_and_says_why() {
    let mut report = Vec::new();
    let drawn = sheet(oag_pulse::TITLE, Err("no entry".into()), &mut report);
    assert!(drawn.get(save_picture::PROFILE).is_some());
    assert!(
        report
            .iter()
            .any(|line| line.starts_with("save icon: no entry")),
        "{report:?}"
    );
}

/// A page's low rows keep the line above them; a title or a list does not.
#[test]
fn the_footer_is_the_pages_low_text() {
    let text = |y| Draw::Text {
        x: 240.0,
        y,
        scale: 0.75,
        color: [1.0; 4],
        border: None,
        align: oag_ui::frontend::Align::Centre,
        text: "CONFIRM".into(),
        wrap_width: None,
    };
    assert_eq!(
        footer_of(&[text(20.0), text(250.0)]),
        vec![[0.0, 250.0, GRID.0, GRID.1 - 250.0]]
    );
}

#[test]
fn the_converters_stick_comes_back_and_a_cut_one_is_refused() {
    let picture = (vec![7; 4 * 3 * 4], 4, 3);
    let bytes = pack_stick(&picture);
    assert_eq!(unpack_stick(&bytes), Ok(picture));
    assert!(unpack_stick(&bytes[..bytes.len() - 1]).is_err());
    assert!(unpack_stick(&bytes[..5]).is_err());
}

/// A read while a write has not ended gives what the card is about to hold.
#[test]
fn records_held_for_the_writing_thread_are_read_before_the_cards() {
    use crate::records::Records;

    let mut store = oag_records::Store::default();
    store.set_campaign_difficulty("held", oag_records::Difficulty::Easy);
    let held = store.to_text().expect("text");
    let (records, _) = Records::open_or(Some(held), &mut Empty);
    assert!(records.store().campaign_difficulty("held").is_some());
    let (records, _) = Records::open_or(None, &mut Empty);
    assert!(records.store().campaign_difficulty("held").is_none());
}

struct Empty;

impl Card for Empty {
    fn read(&mut self, _: Slot) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    fn write(&mut self, _: Slot, _: &[u8]) -> bool {
        true
    }

    fn set_aside(&mut self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "records.toml"
    }

    fn reads(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}
