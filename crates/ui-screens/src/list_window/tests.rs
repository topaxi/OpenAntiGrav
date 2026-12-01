use super::*;

#[test]
fn the_window_holds_until_the_cursor_passes_an_edge() {
    let mut window = ListWindow::default();
    let at = |window: &mut ListWindow, selected: usize| {
        window.follow(selected, 9, 16);
        window.first(selected, 9, 16)
    };
    // Down: the first nine rows hold still, then one row a step.
    assert_eq!(at(&mut window, 8), 0);
    assert_eq!(at(&mut window, 9), 1);
    assert_eq!(at(&mut window, 15), 7);
    // Back up: the window holds until the cursor passes its top row.
    assert_eq!(at(&mut window, 7), 7);
    assert_eq!(at(&mut window, 6), 6);
    assert_eq!(at(&mut window, 0), 0);
}

#[test]
fn scrolling_the_view_stops_at_the_ends_and_pushes_the_cursor_inside() {
    let mut window = ListWindow::default();
    assert_eq!(window.scroll_by(3, 0, 9, 16), 3);
    assert_eq!(window.first(3, 9, 16), 3);
    assert_eq!(window.scroll_by(20, 3, 9, 16), 7);
    assert_eq!(window.first(7, 9, 16), 7, "no further than the last row");
    assert_eq!(window.scroll_by(-20, 15, 9, 16), 8);
    assert_eq!(window.first(8, 9, 16), 0);
}

#[test]
fn a_list_that_fits_never_scrolls() {
    let mut window = ListWindow::default();
    assert_eq!(window.scroll_by(4, 2, 9, 4), 2);
    assert_eq!(window.first(3, 9, 4), 0);
}
