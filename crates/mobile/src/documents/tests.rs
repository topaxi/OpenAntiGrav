use super::*;
use std::io::Read;

#[test]
fn a_link_name_cannot_leave_its_folder() {
    assert_eq!(link_name("../../etc/passwd"), "-..-etc-passwd");
    assert_eq!(link_name("a\\b/c.chd"), "a-b-c.chd");
    assert_eq!(link_name("..."), "document");
    assert_eq!(link_name(".hidden.iso"), "hidden.iso");
    assert_eq!(link_name("  "), "document");
    assert_eq!(link_name("oag-test-pulse.chd"), "oag-test-pulse.chd");
}

#[test]
fn the_activitys_report_is_a_name_and_a_size() {
    let doc = parse_info("content://x/1", "Pulse (EU).chd\n1234567890").expect("a report");
    assert_eq!(doc.name, "Pulse (EU).chd");
    assert_eq!(doc.len, 1_234_567_890);
    let odd = parse_info("content://x/2", "a\nb\n77").expect("a name with a newline");
    assert_eq!(odd.name, "a\nb");
    assert!(
        parse_info("content://x/3", "name\n-1").is_err(),
        "no size is no document"
    );
    assert!(parse_info("content://x/4", "name only").is_err());
    assert!(parse_info("content://x/5", "name\nbig").is_err());
}

#[cfg(unix)]
#[test]
fn a_link_reads_the_file_it_names_and_two_picks_never_share_one() {
    let dir = oag_testdata::scratch::dir("documents-link");
    let real = dir.path().join("real.bin");
    std::fs::write(&real, b"disc").expect("write");
    let links = dir.path().join("picked");
    let a = make_link(&links, "game.chd", &real).expect("link");
    let b = make_link(&links, "game.chd", &real).expect("second link");
    assert_eq!(a.file_name().and_then(|n| n.to_str()), Some("game.chd"));
    assert_eq!(b.file_name().and_then(|n| n.to_str()), Some("game (2).chd"));
    let mut text = String::new();
    std::fs::File::open(&a)
        .expect("open")
        .read_to_string(&mut text)
        .expect("read");
    assert_eq!(text, "disc");
    clear_links(&links);
    assert!(!links.exists());
    assert!(real.exists(), "clearing the links never touches the file");
}

#[test]
fn off_android_there_is_no_picker() {
    if !available() {
        assert!(begin_pick().is_err());
        assert!(take_picked().is_err());
    }
}
