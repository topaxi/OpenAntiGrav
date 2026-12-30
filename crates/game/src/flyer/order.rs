//! Which of several cards stands in front, column by column.
//!
//! Every card is an upright rectangle turned about the vertical, so where two of them pass
//! through each other they meet in one upright line, and between two such lines their order
//! does not change. Each card is drawn with a depth buffer of its own and its see-through
//! layers write none, so the order has to come from here.

/// A card across the screen: the column of each side edge, `0..=1` from the left, and how near
/// it stands there (one over the distance, which runs straight between the two).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Span {
    left: [f32; 2],
    right: [f32; 2],
}

/// The columns from `from` to `to`, and the cards from the farthest to the nearest there.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Strip {
    pub(super) columns: [f32; 2],
    pub(super) order: Vec<usize>,
}

impl Span {
    /// Two side edges, each its column and its distance in front of the camera.
    pub(super) fn new(a: [f32; 2], b: [f32; 2]) -> Self {
        let near = |[column, distance]: [f32; 2]| [column, 1.0 / distance.max(f32::EPSILON)];
        let (a, b) = (near(a), near(b));
        let (left, right) = if a[0] <= b[0] { (a, b) } else { (b, a) };
        Self { left, right }
    }

    fn near_at(&self, column: f32) -> f32 {
        let width = self.right[0] - self.left[0];
        if width <= f32::EPSILON {
            return self.left[1].max(self.right[1]);
        }
        self.left[1] + (self.right[1] - self.left[1]) * (column - self.left[0]) / width
    }

    /// The columns both cover within `columns`, if any.
    fn shared(&self, other: &Self, columns: [f32; 2]) -> Option<[f32; 2]> {
        let from = self.left[0].max(other.left[0]).max(columns[0]);
        let to = self.right[0].min(other.right[0]).min(columns[1]);
        (from < to).then_some([from, to])
    }

    /// The column where the two pass through each other.
    fn crossing(&self, other: &Self) -> Option<f32> {
        let [from, to] = self.shared(other, [0.0, 1.0])?;
        let gap = |column| self.near_at(column) - other.near_at(column);
        let (at_from, at_to) = (gap(from), gap(to));
        (at_from * at_to < 0.0).then_some(from + (to - from) * at_from / (at_from - at_to))
    }
}

/// The screen cut where two of `spans` pass through each other.
pub(super) fn strips(spans: &[Span]) -> Vec<Strip> {
    let mut cuts = vec![0.0, 1.0];
    for (index, span) in spans.iter().enumerate() {
        cuts.extend(spans[index + 1..].iter().filter_map(|o| span.crossing(o)));
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup();
    cuts.windows(2)
        .map(|cut| Strip {
            columns: [cut[0], cut[1]],
            order: far_to_near(spans, [cut[0], cut[1]]),
        })
        .collect()
}

fn far_to_near(spans: &[Span], columns: [f32; 2]) -> Vec<usize> {
    let behind = |a: usize, b: usize| {
        spans[a]
            .shared(&spans[b], columns)
            .is_some_and(|[from, to]| {
                let middle = (from + to) / 2.0;
                spans[a].near_at(middle) < spans[b].near_at(middle)
            })
    };
    let mut left: Vec<usize> = (0..spans.len()).collect();
    let mut order = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let next = (left.iter())
            .position(|&card| !left.iter().any(|&other| behind(other, card)))
            .unwrap_or(0);
        order.push(left.remove(next));
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearer_card_is_drawn_last_whatever_the_list_says() {
        let near = Span::new([0.2, 90.0], [0.6, 90.0]);
        let far = Span::new([0.4, 140.0], [0.8, 140.0]);
        for (spans, order) in [([near, far], [1, 0]), ([far, near], [0, 1])] {
            let strips = strips(&spans);
            assert_eq!(strips.len(), 1);
            assert_eq!(strips[0].order, order);
        }
    }

    #[test]
    fn two_cards_through_each_other_change_places_where_they_meet() {
        let falling = Span::new([0.2, 80.0], [0.8, 160.0]);
        let rising = Span::new([0.2, 160.0], [0.8, 80.0]);
        let strips = strips(&[falling, rising]);
        assert_eq!(strips.len(), 2);
        assert!((strips[0].columns[1] - 0.5).abs() < 1e-5);
        assert_eq!(strips[0].order, [1, 0], "the first is nearer on the left");
        assert_eq!(strips[1].order, [0, 1]);
    }

    #[test]
    fn a_chain_of_three_is_drawn_from_its_far_end() {
        let a = Span::new([0.0, 60.0], [0.4, 60.0]);
        let b = Span::new([0.3, 90.0], [0.7, 90.0]);
        let c = Span::new([0.6, 120.0], [1.0, 120.0]);
        assert_eq!(strips(&[a, b, c])[0].order, [2, 1, 0]);
    }
}
