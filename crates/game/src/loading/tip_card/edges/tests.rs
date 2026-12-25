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

#[test]
fn a_replaced_picture_is_read_at_its_own_size() {
    let placed = oag_hud::sprite::Placed {
        x: 0,
        y: 0,
        width: 8,
        height: 8,
        quad_extent: None,
        quad_centre: None,
        blend: None,
        scale: [2.0, 2.0],
    };
    let texels = Texels::cut(&placed, &[7; 16 * 16 * 4], 16).expect("cut");
    assert_eq!((texels.width, texels.height), (16, 16));
}
