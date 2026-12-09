//! A pack-relative rubber band an embedder may switch on: a craft ahead of the field's
//! middle along the lap eases its throttle, so the field bunches up.
//!
//! **No race of this game turns it on.** It is [`Tuning::pack_band`](super::Tuning::pack_band),
//! `None` by default, and exists for an embedder's no-human race (the project website's
//! background race), where nobody watches a lap time and a spread field leaves the weapons
//! nothing to hit (`docs/gameplay/ai.md`, "A pack band for an embedder").
//!
//! **Chosen, not measured (maintainer decision).** It acts only through the driver's own
//! throttle command. A craft ahead eases it ([`PackBand::ease`]); a craft behind may push it
//! past full ([`PackBand::catch_up`]), as the original driver's own rubber band does when its
//! thrust law asks for more than `100` (`docs/gameplay/ai.md`, "A pack band for an
//! embedder"). With `catch_up` at zero a craft behind is driven exactly as with the band off.
//! Velocity is never scaled. The reference is the field's middle, never a player, so it works
//! with nobody flying.

/// How strongly the craft round the pack's middle are pulled toward it:
/// [`Tuning::pack_band`](super::Tuning::pack_band).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PackBand {
    /// The distance from the pack's middle, along the lap in units, at which either side of
    /// the band is at full strength. A craft further away is pulled no harder.
    pub range: f32,
    /// The share of its throttle a craft at [`Self::range`] or more ahead gives up, in
    /// `0..1`. Scaled linearly by the lead below the range.
    pub ease: f32,
    /// The share of throttle a craft at [`Self::range`] or more behind adds on top of what
    /// its driver asks for, so full throttle becomes `1 + catch_up`. Scaled linearly by the
    /// gap below the range; zero for a band that only slows the front.
    pub catch_up: f32,
}

impl PackBand {
    /// The tuning the website's six-craft background race was swept to, both sides on: a
    /// craft 600 units ahead gives up a tenth of its throttle, one 600 behind runs up to
    /// twice full throttle (`docs/gameplay/ai.md`, "A pack band for an embedder").
    pub const SITE: Self = Self {
        range: 600.0,
        ease: 0.1,
        catch_up: 1.0,
    };

    /// The factor on a craft's throttle `lead` units ahead of the pack's middle (negative
    /// behind): `1 - ease` at the range ahead, one at the middle, `1 + catch_up` at the range
    /// behind.
    #[must_use]
    pub fn share(&self, lead: f32) -> f32 {
        if self.range <= 0.0 {
            return 1.0;
        }
        let reach = (lead.abs() / self.range).min(1.0);
        if lead > 0.0 {
            1.0 - self.ease.clamp(0.0, 1.0) * reach
        } else if lead < 0.0 {
            1.0 + self.catch_up.max(0.0) * reach
        } else {
            1.0
        }
    }
}

/// `thrust` scaled by `band` for a craft `lead` from the pack's middle at `index` on `line`.
/// Untouched (not multiplied by one) without a band or a lead, at the middle, behind it with
/// no `catch_up`, and on a run-up to a gap or into a dive: the speed a gap needs is the
/// plan's, neither less nor more (`super::planned::RUN_UP_SHARE`'s note). The caller leaves
/// an airborne craft alone too. A throttle the driver has closed stays closed.
///
/// The throttle, not the speed target: on a straight the target is unbounded, so a share of
/// it would ease nothing where a lead is made, and the speed a catch-up needs is past what
/// full throttle reaches.
pub(super) fn eased_thrust(
    thrust: f32,
    line: &crate::Line,
    index: usize,
    band: Option<PackBand>,
    lead: Option<f32>,
) -> f32 {
    let (Some(band), Some(lead)) = (band, lead) else {
        return thrust;
    };
    if lead == 0.0
        || (lead < 0.0 && band.catch_up <= 0.0)
        || line.takeoff_within(index, super::planned::RUN_UP_REACH)
        || line.is_diving_approach(index)
    {
        return thrust;
    }
    thrust * band.share(lead)
}

/// The middle of a field on a closed lap of `length` units, from each craft's distance into
/// the lap (`0..length`): the ring is cut at its widest empty arc, and the mean of the
/// positions measured from that cut is the middle. `None` for no craft or no lap.
///
/// For a bunched field it is the circular mean; it needs no trigonometry, so it is the same
/// bits on every platform (`docs/architecture/determinism.md`).
#[must_use]
pub fn pack_middle(at: &[f32], length: f32) -> Option<f32> {
    if at.is_empty() || length <= 0.0 {
        return None;
    }
    let mut sorted = [0.0f32; 16];
    let n = at.len().min(sorted.len());
    for (dst, &a) in sorted.iter_mut().zip(at) {
        *dst = a.rem_euclid(length);
    }
    let sorted = &mut sorted[..n];
    sorted.sort_by(f32::total_cmp);
    // The widest gap, wrapping from the last craft round to the first.
    let mut cut = 0;
    let mut widest = sorted[0] + length - sorted[n - 1];
    for k in 1..n {
        let gap = sorted[k] - sorted[k - 1];
        if gap > widest {
            widest = gap;
            cut = k;
        }
    }
    let start = sorted[cut];
    let mut sum = 0.0f32;
    for &a in sorted.iter() {
        sum += (a - start).rem_euclid(length);
    }
    Some((start + sum / n as f32).rem_euclid(length))
}

/// How far `at` is ahead of `middle` along a closed lap of `length`, in `-length/2..length/2`.
#[must_use]
pub fn lead_over(at: f32, middle: f32, length: f32) -> f32 {
    let half = length * 0.5;
    (at - middle + half).rem_euclid(length) - half
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_a_pack_straddling_the_line_is_on_the_line() {
        let middle = pack_middle(&[990.0, 995.0, 5.0, 10.0], 1000.0).unwrap();
        assert!(lead_over(middle, 0.0, 1000.0).abs() < 1e-3, "{middle}");
        let middle = pack_middle(&[100.0, 200.0, 300.0], 1000.0).unwrap();
        assert!((middle - 200.0).abs() < 1e-3, "{middle}");
    }

    #[test]
    fn each_side_is_scaled_by_the_gap_and_never_past_the_range() {
        let band = PackBand {
            range: 600.0,
            ease: 0.1,
            catch_up: 0.0,
        };
        assert_eq!(band.share(-500.0), 1.0);
        assert_eq!(band.share(0.0), 1.0);
        assert!((band.share(300.0) - 0.95).abs() < 1e-6);
        assert!((band.share(6000.0) - 0.9).abs() < 1e-6);
        let both = PackBand {
            catch_up: 0.2,
            ..band
        };
        assert!((both.share(-300.0) - 1.1).abs() < 1e-6);
        assert!((both.share(-6000.0) - 1.2).abs() < 1e-6);
        assert!((both.share(300.0) - 0.95).abs() < 1e-6);
    }
}
