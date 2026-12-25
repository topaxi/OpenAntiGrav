use super::*;

/// A ship in a few of the pictures does not reach the ground they share.
#[test]
fn the_ground_is_what_most_pictures_show() {
    let row = |v| vec![[v, v, v, 255]; 4];
    assert_eq!(ground(&[row(10), row(200), row(10)]), row(10));
}

/// The fade starts on the picture's own row and ends on the ground, so neither end has a seam.
#[test]
fn a_fade_runs_from_the_picture_to_the_ground() {
    let line = [[0, 0, 0, 255], [250, 0, 0, 255], [0, 0, 0, 255]];
    let under = [[9, 9, 9, 255]; 3];
    let steps = dissolve(&line, &under, 4);
    assert_eq!(steps[0], line);
    assert_eq!(steps[3], under);
}
