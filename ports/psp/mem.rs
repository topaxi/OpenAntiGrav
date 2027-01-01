//! The C library's memory functions, a word at a time where the addresses allow it. Alone in
//! a file so that the host can test them: `rustc --edition 2021 --test mem.rs`.
//!
//! Every store is volatile: the compiler may turn a plain loop of stores into a call of
//! `memcpy` or `memset`, which here would call itself.

const WORD: usize = 4;
const BLOCK: usize = 8 * WORD;
/// Shorter than this, lining the addresses up costs more than it saves.
const SHORT: usize = 12;

/// Copies from the first byte on. The ranges may overlap if `to` is the lower one.
#[inline(always)]
pub unsafe fn forward(mut to: *mut u8, mut from: *const u8, mut left: usize) {
    if left >= SHORT {
        while to as usize % WORD != 0 {
            to.write_volatile(*from);
            to = to.add(1);
            from = from.add(1);
            left -= 1;
        }
        if from as usize % WORD == 0 {
            while left >= BLOCK {
                let (f, t) = (from.cast::<u32>(), to.cast::<u32>());
                let (a, b, c, d) = (*f, *f.add(1), *f.add(2), *f.add(3));
                let (e, g, h, i) = (*f.add(4), *f.add(5), *f.add(6), *f.add(7));
                t.write_volatile(a);
                t.add(1).write_volatile(b);
                t.add(2).write_volatile(c);
                t.add(3).write_volatile(d);
                t.add(4).write_volatile(e);
                t.add(5).write_volatile(g);
                t.add(6).write_volatile(h);
                t.add(7).write_volatile(i);
                to = to.add(BLOCK);
                from = from.add(BLOCK);
                left -= BLOCK;
            }
            while left >= WORD {
                to.cast::<u32>().write_volatile(*from.cast::<u32>());
                to = to.add(WORD);
                from = from.add(WORD);
                left -= WORD;
            }
        } else {
            while left >= 4 * WORD {
                let (f, t) = (from.cast::<u32>(), to.cast::<u32>());
                let (a, b) = (f.read_unaligned(), f.add(1).read_unaligned());
                let (c, d) = (f.add(2).read_unaligned(), f.add(3).read_unaligned());
                t.write_volatile(a);
                t.add(1).write_volatile(b);
                t.add(2).write_volatile(c);
                t.add(3).write_volatile(d);
                to = to.add(4 * WORD);
                from = from.add(4 * WORD);
                left -= 4 * WORD;
            }
        }
    }
    while left > 0 {
        to.write_volatile(*from);
        to = to.add(1);
        from = from.add(1);
        left -= 1;
    }
}

/// Copies from the last byte on. The ranges may overlap if `to` is the higher one.
#[inline(always)]
pub unsafe fn backward(to: *mut u8, from: *const u8, mut left: usize) {
    if left >= SHORT && to as usize % WORD == from as usize % WORD {
        while (to as usize + left) % WORD != 0 {
            left -= 1;
            to.add(left).write_volatile(*from.add(left));
        }
        while left >= WORD {
            left -= WORD;
            let word = *from.add(left).cast::<u32>();
            to.add(left).cast::<u32>().write_volatile(word);
        }
    }
    while left > 0 {
        left -= 1;
        to.add(left).write_volatile(*from.add(left));
    }
}

#[inline(always)]
pub unsafe fn fill(mut to: *mut u8, value: u8, mut left: usize) {
    if left >= SHORT {
        while to as usize % WORD != 0 {
            to.write_volatile(value);
            to = to.add(1);
            left -= 1;
        }
        let word = u32::from(value) * 0x0101_0101;
        while left >= BLOCK {
            let t = to.cast::<u32>();
            t.write_volatile(word);
            t.add(1).write_volatile(word);
            t.add(2).write_volatile(word);
            t.add(3).write_volatile(word);
            t.add(4).write_volatile(word);
            t.add(5).write_volatile(word);
            t.add(6).write_volatile(word);
            t.add(7).write_volatile(word);
            to = to.add(BLOCK);
            left -= BLOCK;
        }
        while left >= WORD {
            to.cast::<u32>().write_volatile(word);
            to = to.add(WORD);
            left -= WORD;
        }
    }
    while left > 0 {
        to.write_volatile(value);
        to = to.add(1);
        left -= 1;
    }
}

/// The difference of the first two bytes that differ, or zero.
#[inline(always)]
pub unsafe fn compare(mut a: *const u8, mut b: *const u8, mut left: usize) -> i32 {
    if a as usize % WORD == b as usize % WORD {
        while left > 0 && a as usize % WORD != 0 && *a == *b {
            a = a.add(1);
            b = b.add(1);
            left -= 1;
        }
        if a as usize % WORD == 0 {
            while left >= WORD && *a.cast::<u32>() == *b.cast::<u32>() {
                a = a.add(WORD);
                b = b.add(WORD);
                left -= WORD;
            }
        }
    }
    while left > 0 {
        let by = i32::from(*a) - i32::from(*b);
        if by != 0 {
            return by;
        }
        a = a.add(1);
        b = b.add(1);
        left -= 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Room around the range, so that a byte written outside it is seen.
    const EDGE: usize = 48;
    const LONGEST: usize = 100;

    #[repr(align(16))]
    struct Bytes([u8; LONGEST + 2 * EDGE]);

    fn noise(seed: u8) -> Bytes {
        let mut state = u32::from(seed) + 1;
        Bytes(core::array::from_fn(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        }))
    }

    #[test]
    fn copies_between_two_buffers_are_the_byte_loops() {
        let from = noise(1);
        for length in 0..=LONGEST {
            for (a, b) in (0..64).map(|both| (both / 8, both % 8)) {
                for copy in [forward, backward] {
                    let (mut to, mut plain) = (noise(2), noise(2));
                    for at in 0..length {
                        plain.0[EDGE + a + at] = from.0[EDGE + b + at];
                    }
                    let into = unsafe { to.0.as_mut_ptr().add(EDGE + a) };
                    unsafe { copy(into, from.0.as_ptr().add(EDGE + b), length) };
                    assert!(to.0 == plain.0, "{length} bytes, {b} to {a}");
                }
            }
        }
    }

    #[test]
    fn copies_inside_one_buffer_move_the_old_bytes() {
        for length in 0..=LONGEST {
            for a in 0..8 {
                for by in -40_isize..=40 {
                    let (mut bytes, old) = (noise(3), noise(3));
                    let from = EDGE + 4 - a % 4;
                    let to = from.checked_add_signed(by).unwrap();
                    let mut plain = noise(3);
                    if from.max(to) + length > plain.0.len() {
                        continue;
                    }
                    plain.0[to..to + length].copy_from_slice(&old.0[from..from + length]);
                    let start = bytes.0.as_mut_ptr();
                    let copy = if by <= 0 { forward } else { backward };
                    unsafe { copy(start.add(to), start.add(from), length) };
                    assert!(bytes.0 == plain.0, "{length} bytes from {from} by {by}");
                }
            }
        }
    }

    #[test]
    fn a_fill_stays_inside_its_range() {
        for length in 0..=LONGEST {
            for a in 0..8 {
                for value in [0, 0x5a, 0xff] {
                    let (mut to, mut plain) = (noise(4), noise(4));
                    plain.0[EDGE + a..EDGE + a + length].fill(value);
                    unsafe { fill(to.0.as_mut_ptr().add(EDGE + a), value, length) };
                    assert!(to.0 == plain.0, "{length} bytes at {a}");
                }
            }
        }
    }

    #[test]
    fn a_comparison_finds_the_first_difference() {
        for length in 0..=40 {
            for (a, b) in (0..64).map(|both| (both / 8, both % 8)) {
                let left = noise(5);
                let mut right = noise(6);
                right.0[EDGE + b..EDGE + b + length]
                    .copy_from_slice(&left.0[EDGE + a..EDGE + a + length]);
                let of = |right: &Bytes| unsafe {
                    compare(
                        left.0.as_ptr().add(EDGE + a),
                        right.0.as_ptr().add(EDGE + b),
                        length,
                    )
                };
                assert_eq!(of(&right), 0, "{length} bytes, {a} and {b}");
                for at in 0..length {
                    let mut other = Bytes(right.0);
                    // One later difference, which must not be the one reported.
                    other.0[EDGE + b + length - 1] ^= 0x80;
                    other.0[EDGE + b + at] ^= 0x11;
                    let by = i32::from(left.0[EDGE + a + at]) - i32::from(other.0[EDGE + b + at]);
                    assert_eq!(of(&other), by, "{length} bytes, {a} and {b}, at {at}");
                }
            }
        }
    }
}
