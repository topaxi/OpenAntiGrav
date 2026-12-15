use super::*;

#[test]
fn the_activitys_report_is_a_name_and_a_size() {
    let doc = parse_info("content://x/1", "Pulse (EU).chd\n1234567890").expect("a report");
    assert_eq!(doc.name, "Pulse (EU).chd");
    assert_eq!(doc.len, 1_234_567_890);
    let odd = parse_info("content://x/2", "a\nb\n77").expect("a name with a newline");
    assert_eq!(odd.name, "a\nb");
    assert_eq!(parse_info("content://x/3", "name\n-1"), Err(Trouble::Size));
    assert_eq!(
        parse_info("content://x/4", "name only"),
        Err(Trouble::Describe)
    );
    assert_eq!(parse_info("content://x/5", "name\nbig"), Err(Trouble::Size));
}

#[test]
fn off_android_there_is_no_picker_and_no_document() {
    if !available() {
        assert!(begin_pick().is_err());
        assert!(take_picked().is_err());
        assert!(describe("content://x/1").is_err());
        assert!(open_reader("content://x/1").is_err());
    }
}
