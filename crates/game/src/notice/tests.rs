use super::*;

fn strings() -> StringTable {
    oag_ui::strings::project_table(None)
}

fn packs(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn a_pure_start_with_an_encrypted_pack_has_the_approved_notice() {
    let queue = Queue::for_boot(
        oag_pure::TITLE,
        &packs(&["Pack One.zip"]),
        &Notices::default(),
        &strings(),
    );
    let notice = queue.head().expect("a notice");
    assert_eq!(notice.title, "NOTICE");
    assert_eq!(
        notice.message,
        "This Pure DLC pack is encrypted. OpenAntiGrav needs a decrypted pack from your own copy."
    );
    assert_eq!(notice.details, ["Pack One.zip"]);
}

#[test]
fn nothing_encrypted_is_nothing_to_show() {
    let queue = Queue::for_boot(oag_pure::TITLE, &[], &Notices::default(), &strings());
    assert!(queue.is_empty());
}

#[test]
fn a_title_that_mounts_no_pure_pack_is_told_nothing() {
    for title in [oag_pulse::TITLE, oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        let queue = Queue::for_boot(
            title,
            &packs(&["Pack One.zip"]),
            &Notices::default(),
            &strings(),
        );
        assert!(queue.is_empty(), "{}", title.name);
    }
}

#[test]
fn several_packs_are_one_notice_with_the_names_under_it() {
    let queue = Queue::for_boot(
        oag_pure::TITLE,
        &packs(&["A.zip", "B.zip", "A.zip"]),
        &Notices::default(),
        &strings(),
    );
    assert_eq!(queue.head().unwrap().details, ["A.zip", "B.zip"]);
}

#[test]
fn ok_alone_shows_it_again_next_start() {
    let mut dismissed = Notices::default();
    let mut queue = Queue::for_boot(
        oag_pure::TITLE,
        &packs(&["A.zip"]),
        &dismissed,
        &strings(),
    );
    assert!(!queue.answer(false, &mut dismissed));
    assert!(queue.is_empty());
    assert!(dismissed.is_empty());
    let again = Queue::for_boot(oag_pure::TITLE, &packs(&["A.zip"]), &dismissed, &strings());
    assert!(again.head().is_some());
}

#[test]
fn dont_show_again_keeps_that_message_about_that_pack_away() {
    let mut dismissed = Notices::default();
    let mut queue = Queue::for_boot(
        oag_pure::TITLE,
        &packs(&["A.zip"]),
        &dismissed,
        &strings(),
    );
    assert!(queue.answer(true, &mut dismissed));
    let again = Queue::for_boot(oag_pure::TITLE, &packs(&["A.zip"]), &dismissed, &strings());
    assert!(again.is_empty());
}

#[test]
fn a_pack_not_seen_before_is_shown_and_the_answered_one_is_not_named() {
    let mut dismissed = Notices::default();
    let mut queue = Queue::for_boot(
        oag_pure::TITLE,
        &packs(&["A.zip"]),
        &dismissed,
        &strings(),
    );
    queue.answer(true, &mut dismissed);
    let next = Queue::for_boot(
        oag_pure::TITLE,
        &packs(&["A.zip", "B.zip"]),
        &dismissed,
        &strings(),
    );
    assert_eq!(next.head().unwrap().details, ["B.zip"]);
}

#[test]
fn a_dismissal_is_per_message_not_for_every_notice() {
    let mut dismissed = Notices::default();
    dismissed
        .dismissed
        .insert(key("some-other-message", "A.zip"));
    let queue = Queue::for_boot(
        oag_pure::TITLE,
        &packs(&["A.zip"]),
        &dismissed,
        &strings(),
    );
    assert!(queue.head().is_some());
}
