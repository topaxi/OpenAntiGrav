//! [`List::within`]: what a GPU's room takes of a list.

use super::*;

/// A list of quads of `parts`, each vertex its own number.
fn taken(parts: &[u8], mut room: usize) -> (usize, usize) {
    let quads: usize = parts.iter().map(|&part| usize::from(part)).sum();
    let vertices: Vec<usize> = (0..quads * 6).collect();
    let list = List {
        vertices: &vertices,
        parts,
        added: true,
    };
    (list.within(&mut room).len() / 6, room)
}

#[test]
fn a_list_is_taken_as_far_as_the_room_lasts_and_a_bar_whole_or_not() {
    assert_eq!(taken(&[1, 3, 1], 5), (5, 0));
    assert_eq!(taken(&[1, 3, 1], 9), (5, 4));
    assert_eq!(taken(&[1, 3, 1], 4), (4, 0));
    assert_eq!(taken(&[1, 3, 1], 3), (1, 2));
    assert_eq!(taken(&[1, 3, 1], 0), (0, 0));
    assert_eq!(taken(&[], 7), (0, 7));
}
