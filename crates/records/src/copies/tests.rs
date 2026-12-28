use super::*;
use crate::{Key, Observation};

/// A card whose power goes after `budget` written bytes; a dead one does nothing.
#[derive(Clone, Default)]
struct Fake {
    main: Option<Vec<u8>>,
    second: Option<Vec<u8>>,
    invalid: Option<Vec<u8>>,
    budget: Option<usize>,
    dead: bool,
    /// Bytes the card still has room for: a write beyond it is short, and the card lives on.
    room: Option<usize>,
    /// The copy that cannot be opened at all, for reading or writing.
    shut: Option<Slot>,
}

impl Fake {
    fn file(&mut self, which: Slot) -> &mut Option<Vec<u8>> {
        match which {
            Slot::Main => &mut self.main,
            Slot::Second => &mut self.second,
        }
    }

    /// The same card with the power back, to go after `budget` written bytes.
    fn rebooted(&self, budget: Option<usize>) -> Self {
        Self {
            budget,
            dead: false,
            ..self.clone()
        }
    }
}

impl Card for Fake {
    fn read(&mut self, which: Slot) -> Result<Option<Vec<u8>>, String> {
        if self.dead {
            return Err("dead".into());
        }
        if self.shut == Some(which) {
            return Err("cannot open".into());
        }
        Ok(self.file(which).clone())
    }

    fn write(&mut self, which: Slot, bytes: &[u8]) -> bool {
        if self.dead || self.shut == Some(which) {
            return false;
        }
        if let Some(room) = &mut self.room {
            let taken = (*room).min(bytes.len());
            *room -= taken;
            *self.file(which) = Some(bytes[..taken].to_vec());
            return taken == bytes.len();
        }
        let taken = self
            .budget
            .map_or(bytes.len(), |left| left.min(bytes.len()));
        *self.file(which) = Some(bytes[..taken].to_vec());
        if let Some(left) = &mut self.budget {
            *left -= taken;
            self.dead = taken < bytes.len();
        }
        !self.dead
    }

    fn set_aside(&mut self) -> bool {
        if self.dead || self.invalid.is_some() {
            return false;
        }
        self.invalid = self.main.take();
        true
    }
}

fn store(laps: u32) -> Store {
    let mut store = Store::default();
    let key = Key::new("pulse", Some("t.vex"), "speed_lap", "venom");
    store.record(
        key,
        Observation {
            finished: false,
            place: Some(1),
            laps_completed: 1,
            tick: 9_000,
            best_lap_ticks: Some(laps),
            campaign_medal: None,
            campaign_difficulty: None,
            zone: None,
        },
    );
    store
}

fn text(laps: u32) -> String {
    store(laps).to_text().expect("writes")
}

/// The text of the store a reboot finds.
fn found(card: &Fake) -> String {
    let (store, notes) = open(&mut card.rebooted(None)).expect("opens");
    assert!(
        notes.iter().all(|note| note.contains("restored")),
        "{notes:?}"
    );
    store.to_text().expect("writes")
}

/// A small records file, so that every byte of it can be cut.
fn small(mark: u32) -> String {
    format!("# records\nmark = {mark}\n")
}

/// The file a reboot leaves standing, without its two lines.
fn standing(card: &Fake) -> Option<String> {
    let mut booted = card.rebooted(None);
    let mut notes = Vec::new();
    let found = settle(&mut booted, &mut notes).expect("settles");
    assert_eq!(found.locked, None);
    let bytes = found.kept?;
    assert_eq!(booted.main.as_ref(), Some(&bytes));
    let text = String::from_utf8(bytes).expect("text");
    Some(text.strip_prefix(HEAD)?.strip_suffix(&TAIL[1..])?.into())
}

/// Two saves in a row, each cut after any number of bytes (or not at all), the second from
/// what the reboot after the first found: every reboot finds the old file or the new one.
#[test]
fn two_cuts_in_a_row_never_lose_the_kept_records() {
    let mut card = Fake::default();
    save(&mut card, &small(3)).expect("saves");
    let whole = 2 * seal(&small(2)).len();
    for first in 0..=whole {
        let mut one = card.rebooted(Some(first));
        let _ = save(&mut one, &small(2));
        let after_one = standing(&one).expect("kept");
        assert!(
            after_one == small(3) || after_one == small(2),
            "cut at {first}: {after_one}"
        );
        // A cut repair on the reboot is a cut too, so the second budget runs through it.
        // With the load of a new start before the second save, and without it: a write that
        // failed on a full card is followed by another in the same run.
        let cuts = 0..=whole + seal(&small(2)).len();
        for (second, loads) in cuts.flat_map(|at| [(at, true), (at, false)]) {
            let mut two = one.rebooted(Some(second));
            if loads {
                let _ = settle(&mut two, &mut Vec::new());
            }
            let _ = save(&mut two, &small(1));
            let after_two = standing(&two).expect("kept");
            assert!(
                after_two == after_one || after_two == small(1),
                "cuts at {first} and {second}: {after_two}"
            );
        }
    }
}

/// The first save of all, cut anywhere and then again: nothing, or a whole file.
#[test]
fn a_cut_first_save_leaves_nothing_or_a_whole_file() {
    let whole = 2 * seal(&small(2)).len();
    for first in 0..=whole {
        let mut one = Fake::default().rebooted(Some(first));
        let _ = save(&mut one, &small(2));
        let after_one = standing(&one);
        assert!(
            after_one.is_none() || after_one == Some(small(2)),
            "cut at {first}: {after_one:?}"
        );
        for second in 0..=whole {
            let mut two = one.rebooted(Some(second));
            let _ = save(&mut two, &small(1));
            let after_two = standing(&two);
            assert!(
                after_two == after_one || after_two == Some(small(1)),
                "cuts at {first} and {second}: {after_two:?}"
            );
        }
    }
}

#[test]
fn a_file_copied_in_over_an_older_second_copy_is_taken() {
    let mut card = Fake::default();
    save(&mut card, &text(3_000)).expect("saves");
    // Both a faster and a slower file: neither order of the two decides it.
    for laps in [2_000, 4_000] {
        card.main = Some(text(laps).into_bytes());
        assert_eq!(found(&card), text(laps));
    }
    save(&mut card, &text(1_000)).expect("saves");
    assert_eq!(card.main, Some(seal(&text(1_000)).into_bytes()));
}

#[test]
fn a_missing_or_emptied_main_file_is_restored() {
    let mut card = Fake::default();
    save(&mut card, &text(3_000)).expect("saves");
    for main in [None, Some(Vec::new()), Some(b"# ".to_vec())] {
        card.main = main;
        assert_eq!(found(&card), text(3_000));
    }
    card.main = None;
    card.second = None;
    assert_eq!(found(&card), Store::default().to_text().expect("writes"));
}

#[test]
fn a_file_that_does_not_parse_is_moved_aside_and_never_written_over() {
    let broken = b"[[records]\nnot toml".to_vec();
    let mut card = Fake {
        main: Some(broken.clone()),
        ..Fake::default()
    };
    let (kept, notes) = open(&mut card).expect("opens");
    assert_eq!(kept.rows().len(), 0);
    assert!(notes[0].contains("records.toml.invalid"), "{notes:?}");
    assert_eq!(card.invalid, Some(broken.clone()));

    // A second broken one has nowhere to go: left alone, and nothing is written.
    card.main = Some(broken.clone());
    assert!(open(&mut card).is_err());
    assert!(save(&mut card, &text(1_000)).is_err());
    assert_eq!(card.main, Some(broken));
    assert_eq!(card.second, None);
}

/// A port's file on the desktop: taken as it is, with no note.
#[test]
fn the_desktop_reads_a_ports_file_without_a_note() {
    let mut card = Fake::default();
    save(&mut card, &text(3_000)).expect("saves");
    let file = String::from_utf8(card.main.expect("written")).expect("text");
    let (read, notes) = parse(&file).expect("parses");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(read.to_text().expect("writes"), text(3_000));
}

#[test]
fn a_hand_edit_that_breaks_a_sealed_file_moves_it_aside() {
    let whole = seal(&small(1)).into_bytes();
    let edited = seal("[[records]\nnot toml\n").into_bytes();
    let mut card = Fake {
        main: Some(edited.clone()),
        second: Some(whole.clone()),
        ..Fake::default()
    };
    let (_, notes) = open(&mut card).expect("opens");
    assert!(notes[0].contains("records.toml.invalid"), "{notes:?}");
    assert_eq!((card.invalid, card.main), (Some(edited), Some(whole)));
}

/// A save of a better medal cut after any number of bytes leaves the older medal or the new
/// one, never none.
#[test]
fn a_cut_save_never_loses_an_earned_medal() {
    use crate::Medal;
    let filed = |medal| {
        let mut store = Store::default();
        store.record_campaign("pulse", "grid0_0_0", Some(medal), None);
        store.to_text().expect("writes")
    };
    let mut card = Fake::default();
    save(&mut card, &filed(Medal::Bronze)).expect("saves");
    let whole = 2 * seal(&filed(Medal::Gold)).len();
    for cut in 0..=whole {
        let mut one = card.rebooted(Some(cut));
        let _ = save(&mut one, &filed(Medal::Gold));
        let (store, _) = open(&mut one.rebooted(None)).expect("opens");
        let kept = store
            .campaign_medal("pulse", "grid0_0_0")
            .and_then(|row| row.best_medal);
        assert!(
            matches!(kept, Some(Medal::Bronze | Medal::Gold)),
            "cut at {cut}: {kept:?}"
        );
    }
}

/// `open` of `card` as it is, its room and shut copy kept, as a text.
fn loaded(card: &mut Fake) -> String {
    let (store, _) = open(card).expect("loads");
    store.to_text().expect("writes")
}

/// A save of `newer` over `older` on a card with room for `room` more bytes.
fn filled(older: &str, newer: &str, room: usize) -> Fake {
    let mut card = Fake::default();
    save(&mut card, older).expect("saves");
    card.room = Some(room);
    let _ = save(&mut card, newer);
    card
}

/// A card that fills up at any byte of the two writes: the next load is the old or the new
/// records whole, with the card still full or with room again, and the save after that works.
#[test]
fn a_full_card_never_loses_the_kept_records() {
    let (older, newer, last) = (text(3_000), text(2_000), text(1_000));
    let whole = 2 * seal(&newer).len();
    for room in 0..=whole {
        let mut card = filled(&older, &newer, room);
        // Still full: nothing more can be written.
        card.room = Some(0);
        let found = loaded(&mut card);
        assert!(found == older || found == newer, "room {room}: {found}");
        assert!(save(&mut card, &last).is_err(), "room {room}: said");
        assert_eq!(loaded(&mut card), found, "room {room}: kept");
        card.room = None;
        save(&mut card, &last).expect("saves with room again");
        assert_eq!(loaded(&mut card), last, "room {room}");
    }
}

/// Power lost at any byte, and the card full or one copy unopenable at the next start: what is
/// loaded is still the old or the new records whole.
#[test]
fn a_cut_then_a_card_that_takes_nothing_still_loads() {
    let (older, newer) = (text(3_000), text(2_000));
    let whole = 2 * seal(&newer).len();
    let mut first = Fake::default();
    save(&mut first, &older).expect("saves");
    for cut in 0..=whole {
        let mut one = first.rebooted(Some(cut));
        let _ = save(&mut one, &newer);
        let full = Fake {
            room: Some(0),
            ..one.rebooted(None)
        };
        let found = loaded(&mut full.clone());
        assert!(found == older || found == newer, "cut at {cut}: {found}");
        let mut refused = one.rebooted(None);
        for shut in [Slot::Main, Slot::Second] {
            refused.shut = Some(shut);
            if let Ok((store, _)) = open(&mut refused.clone()) {
                let found = store.to_text().expect("writes");
                assert!(
                    found == older || found == newer,
                    "cut at {cut}, {shut:?} shut: {found}"
                );
            }
        }
    }
}

/// A card that refuses to open a copy loses nothing that was readable before.
#[test]
fn a_copy_that_cannot_be_opened_leaves_the_other_to_be_read() {
    for shut in [Slot::Main, Slot::Second] {
        let mut card = Fake::default();
        save(&mut card, &text(3_000)).expect("saves");
        card.shut = Some(shut);
        assert_eq!(loaded(&mut card), text(3_000), "{shut:?}");
        assert!(save(&mut card, &text(2_000)).is_err(), "{shut:?}: said");
        card.shut = None;
        assert_eq!(loaded(&mut card), text(3_000), "{shut:?}: nothing lost");
        save(&mut card, &text(2_000)).expect("saves again");
        assert_eq!(loaded(&mut card), text(2_000));
    }
}
