//! The running sum behind the gain's moving average: `f64`, or on a PSP, which has no
//! double-precision unit, 10.22 fixed point. Gains are in `0..=1`, so the fixed sum holds a
//! thousand frames.

#[cfg(not(any(target_os = "psp", feature = "integer-playhead")))]
#[derive(Debug, Clone, Copy)]
pub(super) struct Sum(f64);

#[cfg(not(any(target_os = "psp", feature = "integer-playhead")))]
impl Sum {
    /// `len` gains of one.
    pub(super) fn unity(len: usize) -> Self {
        Self(len as f64)
    }

    /// Takes `old` out of the sum and puts `new` in.
    pub(super) fn replace(&mut self, old: f32, new: f32) {
        self.0 += f64::from(new) - f64::from(old);
    }

    pub(super) fn mean(self, len: usize) -> f32 {
        (self.0 / len as f64) as f32
    }
}

#[cfg(any(target_os = "psp", feature = "integer-playhead"))]
#[derive(Debug, Clone, Copy)]
pub(super) struct Sum(u32);

#[cfg(any(target_os = "psp", feature = "integer-playhead"))]
const ONE: f32 = 4_194_304.0;

#[cfg(any(target_os = "psp", feature = "integer-playhead"))]
impl Sum {
    /// `len` gains of one.
    pub(super) fn unity(len: usize) -> Self {
        Self(len as u32 * ONE as u32)
    }

    /// Takes `old` out of the sum and puts `new` in.
    pub(super) fn replace(&mut self, old: f32, new: f32) {
        // Exact: the same value is taken out as was put in.
        self.0 = self
            .0
            .wrapping_add((new * ONE) as u32)
            .wrapping_sub((old * ONE) as u32);
    }

    pub(super) fn mean(self, len: usize) -> f32 {
        self.0 as f32 / (len as f32 * ONE)
    }
}
