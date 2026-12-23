//! What two pictures that should be equal differ by, and the one difference that earns a repeat:
//! RADV's wrong block in 3D (`docs/rendering/stereo.md`, "Known fault: a wrong block of 2 x 2
//! pixels on AMD").

use std::fmt;

/// The block's largest side, in pixels as drawn.
const SIDE: usize = 2;

/// The most shown pixels in a row that a block of [`SIDE`] drawn pixels can reach where `drawn`
/// columns are shown as `shown`.
///
/// A picture drawn larger than shown is read with one bilinear tap a pixel, so the block and the
/// texel on either side of it mix: an open span of `SIDE + 1` texels, stepped `drawn / shown` at
/// a time. At one size the taps fall on texel centres and mix nothing. A picture drawn smaller
/// has shown no wrong block and gets no allowance.
pub(super) fn reach(drawn: usize, shown: usize) -> usize {
    if drawn <= shown {
        return SIDE;
    }
    ((SIDE + 1) * shown).div_ceil(drawn)
}

/// Where two pictures of one size differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Apart {
    pixels: usize,
    /// The largest step of a channel.
    step: u8,
    /// The differing pixels' box, inclusive.
    from: (usize, usize),
    to: (usize, usize),
    /// The largest side the known block can have in this picture.
    block: usize,
}

impl Apart {
    /// `None` when every pixel is equal. `rows` pairs one picture's rows of RGBA with the other's.
    pub(super) fn of<'a>(rows: impl Iterator<Item = (&'a [u8], &'a [u8])>) -> Option<Self> {
        let mut found: Option<Self> = None;
        for (y, (a, b)) in rows.enumerate() {
            assert_eq!(a.len(), b.len(), "rows of one width");
            if a == b {
                continue;
            }
            let texels = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
            for (x, (a, b)) in texels.enumerate().filter(|(_, (a, b))| a != b) {
                let apart = found.get_or_insert(Self {
                    pixels: 0,
                    step: 0,
                    from: (x, y),
                    to: (x, y),
                    block: SIDE,
                });
                apart.pixels += 1;
                apart.from.0 = apart.from.0.min(x);
                apart.to = (apart.to.0.max(x), y);
                for (a, b) in a.iter().zip(b) {
                    apart.step = apart.step.max(a.abs_diff(*b));
                }
            }
        }
        found
    }

    /// The same difference in a picture whose known block can be `block` pixels a side.
    pub(super) fn with_block(self, block: usize) -> Self {
        Self { block, ..self }
    }

    fn size(&self) -> (usize, usize) {
        (self.to.0 - self.from.0 + 1, self.to.1 - self.from.1 + 1)
    }
}

impl fmt::Display for Apart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (width, height) = self.size();
        let Self {
            pixels, step, from, ..
        } = self;
        write!(
            f,
            "{pixels} pixels, by {step} at most, in {width}x{height} at {from:?}"
        )
    }
}

/// The differences of one run, each with the frame and the picture it is in.
pub(super) type Found = Vec<(String, Apart)>;

/// Whether `found` is the known fault and nothing else: one block in one picture, on RADV.
fn is_the_known_block(log: &str, found: &Found) -> bool {
    // Mesa puts the driver in the adapter's name: "AMD Radeon RX 7800 XT (RADV NAVI32)".
    let [(_, apart)] = found.as_slice() else {
        return false;
    };
    let (width, height) = apart.size();
    log.contains("(RADV ") && width <= apart.block && height <= apart.block
}

/// What `run` finds, run a second time when the first shows the known fault alone. The second
/// answer stands whatever it is, and the first is printed for the end of the test run
/// (`.config/nextest.toml`, `success-output`).
///
/// `run` gives the game's log, its differences and whatever has to outlive the assertion.
pub(super) fn repeated_once<T>(
    what: &str,
    mut run: impl FnMut() -> (String, Found, T),
) -> (String, Found, T) {
    let first = run();
    if !is_the_known_block(&first.0, &first.1) {
        return first;
    }
    println!(
        "REPEATED {what}: RADV's known wrong block, {}",
        told(&first.1)
    );
    run()
}

/// One line for a set of differences.
pub(super) fn told(found: &Found) -> String {
    let lines: Vec<_> = found
        .iter()
        .map(|(place, apart)| format!("{place}: {apart}"))
        .collect();
    lines.join("\n")
}

const RADV: &str = "renderer: vulkan: AMD Radeon RX 7800 XT (RADV NAVI32) (setting: default, driver: radv Mesa 26.3.2)";

/// The difference of two 8x4 pictures where `at` are off by `step`.
fn off_at(at: &[(usize, usize)], step: u8) -> Found {
    let clean = [0u8; 8 * 4 * 4];
    let mut off = clean;
    for (x, y) in at {
        off[(y * 8 + x) * 4 + 1] = step;
    }
    Apart::of(clean.chunks(32).zip(off.chunks(32)))
        .map(|apart| ("frame 3".to_string(), apart))
        .into_iter()
        .collect()
}

/// How often a run is started when each finds the next of `rounds`, and what stands at the end.
fn rounds(log: &str, rounds: &[Found]) -> (usize, Found) {
    let mut started = 0;
    let (_, found, ()) = repeated_once("test", || {
        started += 1;
        (log.to_string(), rounds[started - 1].clone(), ())
    });
    (started, found)
}

#[test]
fn a_differences_box_and_step_are_read_off_the_pixels() {
    assert!(off_at(&[], 0).is_empty());
    let [(_, apart)] = off_at(&[(5, 1), (4, 2)], 20)[..] else {
        panic!("one difference");
    };
    assert_eq!(
        apart.to_string(),
        "2 pixels, by 20 at most, in 2x2 at (4, 1)"
    );
}

#[test]
fn the_known_block_is_run_again_once_and_the_second_answer_stands() {
    let block = off_at(&[(4, 1), (5, 2)], 20);
    assert_eq!(rounds(RADV, &[block.clone(), vec![]]), (2, vec![]));
    assert_eq!(
        rounds(RADV, &[block.clone(), block.clone()]),
        (2, block),
        "red twice is red"
    );
}

#[test]
fn any_other_difference_is_not_run_again() {
    let block = off_at(&[(4, 1)], 20);
    let two = [block.clone(), block.clone()].concat();
    let wide = off_at(&[(1, 1), (3, 1)], 1);
    let tall = off_at(&[(1, 0), (1, 2)], 1);
    let nvidia =
        "renderer: vulkan: NVIDIA GeForce RTX 4070 (setting: default, driver: NVIDIA 595.10)";
    for (log, found) in [(nvidia, block), (RADV, two), (RADV, wide), (RADV, tall)] {
        assert_eq!(rounds(log, std::slice::from_ref(&found)), (1, found));
    }
    assert_eq!(rounds(RADV, &[vec![]]), (1, vec![]));
}

#[test]
fn a_block_reaches_three_shown_pixels_only_where_the_scale_lets_it() {
    // One eye of 720 columns, drawn at extents the controller picks.
    assert_eq!(
        [720, 1008, 1080, 1440, 504].map(|drawn| reach(drawn, 720)),
        [2, 3, 2, 2, 2]
    );
    let wide = off_at(&[(1, 1), (3, 1)], 6);
    let scaled: Found = wide
        .iter()
        .map(|(place, apart)| (place.clone(), apart.with_block(reach(1008, 720))))
        .collect();
    assert_eq!(rounds(RADV, &[scaled, vec![]]), (2, vec![]));
    assert_eq!(rounds(RADV, std::slice::from_ref(&wide)), (1, wide));
}
