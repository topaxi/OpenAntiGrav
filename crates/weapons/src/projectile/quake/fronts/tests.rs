use super::*;

/// A ring `0, 1, 2` whose path 0 forks into `1` and the side path `3`, which rejoins at `2`.
/// Control points are one unit apart.
struct Fork {
    side: usize,
}

impl Paths for Fork {
    fn nodes(&self, path: u16) -> usize {
        match path {
            3 => self.side,
            _ => 11,
        }
    }
    fn gap(&self, _: u16, _: usize, _: usize) -> f32 {
        1.0
    }
    fn next(&self, path: u16) -> [Option<u16>; 2] {
        match path {
            0 => [Some(1), Some(3)],
            1 | 3 => [Some(2), None],
            _ => [Some(0), None],
        }
    }
    fn prev(&self, path: u16) -> [Option<u16>; 2] {
        match path {
            1 | 3 => [Some(0), None],
            2 => [Some(1), Some(3)],
            _ => [Some(2), None],
        }
    }
}

fn from(path: u16, node: u16) -> Fronts {
    Fronts {
        lead: Cursor {
            path,
            node,
            past: 0.0,
        },
        second: None,
    }
}

#[test]
fn a_fork_gives_the_second_front_what_the_first_has_left() {
    let mut fronts = from(0, 8);
    fronts.walk(&Fork { side: 11 }, 4.5, false);
    let at = |path| Cursor {
        path,
        node: 2,
        past: 0.5,
    };
    assert_eq!(fronts.lead, at(1));
    assert_eq!(fronts.second, Some(at(3)));
}

#[test]
fn the_fronts_are_one_again_on_the_same_path_whichever_is_shorter() {
    for side in [5, 15] {
        let track = Fork { side };
        let mut fronts = from(0, 9);
        let mut split = 0;
        for _ in 0..60 {
            fronts.walk(&track, 1.0, false);
            split += u32::from(fronts.second.is_some());
        }
        assert!(split > 5, "side {side}: it never ran both routes");
        assert_eq!(fronts.second, None, "side {side}: the fronts never joined");
    }
}

#[test]
fn only_the_first_front_splits() {
    let mut fronts = from(1, 0);
    fronts.walk(&Fork { side: 11 }, 40.0, false);
    assert_eq!(fronts.second, None);
}

#[test]
fn a_backward_wave_splits_where_the_routes_meet_again() {
    let mut fronts = from(2, 1);
    fronts.walk(&Fork { side: 11 }, 3.0, true);
    assert_eq!(fronts.lead.path, 1);
    assert_eq!(fronts.second.map(|second| second.path), Some(3));
}
