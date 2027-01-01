//! The sine and cosine of an `f32` without a double: the PSP has none, and the routines that
//! stand in for them make `libm`'s `sincosf` cost some 2,500 cycles. This works out `libm`'s
//! own polynomials in 32-bit fixed point, with a bound on how far it can be from what the
//! doubles give. Where a rounding boundary of the result lies inside that bound it gives up,
//! and the doubles decide; elsewhere both round to the same `f32`. A test on the host goes
//! through every `f32` (`README.md`, "Sine and cosine").

/// A quarter turn as `libm` rounds it, with 60 bits after the point.
const QUARTER: i64 = 0x1921_fb54_442d_1800;

/// `libm`'s coefficients (`k_sinf.rs`, `k_cosf.rs`) without their alternating signs, with
/// 34, 38, 44 and 44 bits after the point, and 33, 36, 41 and 41.
const S: [u32; 4] = [2_863_311_526, 2_290_648_139, 3_490_172_694, 47_821_042];
const C: [u32; 4] = [4_294_967_272, 2_863_308_552, 3_053_731_648, 53_635_164];

#[inline(always)]
fn high(a: u32, b: u32) -> u32 {
    ((u64::from(a) * u64::from(b)) >> 32) as u32
}

/// `value` with `point` bits after the point as the nearest `f32`, unless it is within `off`
/// of the middle between two.
#[inline(always)]
fn rounded(value: u64, off: u64, point: u32) -> Option<u32> {
    let up = value.leading_zeros();
    let value = value << up;
    let rest = value & ((1 << 40) - 1);
    if rest.abs_diff(1 << 39) <= off << up {
        return None;
    }
    let exponent = 127 + 63 - up - point;
    let mantissa = (value >> 40) as u32 + u32::from(rest > 1 << 39);
    Some((exponent << 23) + mantissa - 0x80_0000)
}

/// (sin(x), cos(x)) as `libm::sincosf` gives them, or `None` where it has to be asked.
#[inline(always)]
pub fn sincosf(x: f32) -> Option<(f32, f32)> {
    let bits = x.to_bits();
    let sign = bits & 0x8000_0000;
    let size = bits & 0x7fff_ffff;
    // From 2^-12 to nine eighths of a turn, cut into eighths where `libm` cuts them.
    if !(0x3980_0000..=0x40e2_31d5).contains(&size) {
        return None;
    }
    let quarter = i64::from(size > 0x3f49_0fda)
        + i64::from(size > 0x4016_cbe3)
        + i64::from(size > 0x407b_53d1)
        + i64::from(size > 0x40af_eddf);
    let mantissa = u64::from(size & 0x7f_ffff | 0x80_0000);
    let left = (mantissa << ((size >> 23) - 90)) as i64 - quarter * QUARTER;
    let (below, left) = (left < 0, left.unsigned_abs());

    let y = ((left + (1 << 27)) >> 28) as u32;
    let z = high(y, y);
    let s = S[2] - high(z, S[3]);
    let s = S[1] - (high(z, s) >> 6);
    let s = S[0] - (high(z, s) >> 4);
    let sine = left - ((u64::from(y) * u64::from(high(z, s))) >> 6);
    let sine = rounded(sine, (left >> 32) + 256, 60)?;

    let c = C[2] - high(z, C[3]);
    let c = C[1] - (high(z, c) >> 5);
    let c = C[0] - (high(z, c) >> 3);
    let cosine = (1 << 62) - ((u64::from(z) * u64::from(c)) >> 3);
    let cosine = rounded(cosine, 1 << 30, 62)?;

    let sine = sine | u32::from(below) << 31;
    const MINUS: u32 = 0x8000_0000;
    let (sine, cosine) = match quarter & 3 {
        0 => (sine, cosine),
        1 => (cosine, sine ^ MINUS),
        2 => (sine ^ MINUS, cosine | MINUS),
        _ => (cosine | MINUS, sine),
    };
    Some((f32::from_bits(sine ^ sign), f32::from_bits(cosine)))
}

#[cfg(test)]
mod tests {
    extern crate std;

    /// Every `f32` on every core: a minute or two in release, so it is asked for by name.
    #[test]
    #[ignore = "goes through all 2^32 floats"]
    fn every_float_is_what_the_doubles_give() {
        let cores = std::thread::available_parallelism().map_or(1, usize::from) as u64;
        std::thread::scope(|scope| {
            for core in 0..cores {
                scope.spawn(move || {
                    for bits in (core..1 << 32).step_by(cores as usize) {
                        let x = f32::from_bits(bits as u32);
                        let (s, c) = crate::sincosf(x);
                        if let Some((fast_s, fast_c)) = super::sincosf(x) {
                            let same =
                                [fast_s, fast_c].map(f32::to_bits) == [s, c].map(f32::to_bits);
                            assert!(same, "{x:e}");
                            assert!(crate::sinf(x) == s && crate::cosf(x) == c, "{x:e}");
                        }
                    }
                });
            }
        });
    }
}
