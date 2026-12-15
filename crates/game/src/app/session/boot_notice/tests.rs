use super::*;

fn names(count: usize) -> Vec<String> {
    (1..=count).map(|n| format!("Pack {n}.zip")).collect()
}

#[test]
fn names_that_fit_are_all_listed() {
    assert_eq!(detail_lines(&names(3), 3, "AND %d MORE"), names(3));
}

#[test]
fn names_past_the_room_end_in_a_count_of_the_rest() {
    let lines = detail_lines(&names(7), 4, "AND %d MORE");
    assert_eq!(lines.len(), 4);
    assert_eq!(&lines[..3], &names(7)[..3]);
    assert_eq!(lines[3], "AND 4 MORE");
}

#[test]
fn no_room_for_a_name_and_a_count_draws_neither() {
    assert!(detail_lines(&names(2), 1, "AND %d MORE").is_empty());
}
