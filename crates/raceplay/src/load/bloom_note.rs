//! The load report's line for `graphics.bloom`, where it changes what is drawn.

use oag_display::display::BloomLevel;

/// The line for `level` on a circuit whose title offers a reduced glow or not
/// (`oag_title::Looks::reduced_bloom`), or `None` for the title's own bloom: a saved value
/// with no form on this title falls back to the original, and says so
/// (`docs/rendering/bloom-setting.md`).
#[must_use]
pub(super) fn bloom_note(track: &str, level: BloomLevel, reduced_offered: bool) -> Option<String> {
    match level.drawn_by(reduced_offered) {
        BloomLevel::Original if level == BloomLevel::Reduced => Some(format!(
            "{track}: bloom reduced has no form on this title's chain; drawing the original's"
        )),
        BloomLevel::Original => None,
        BloomLevel::Reduced => Some(format!("{track}: bloom drawn at half size (reduced)")),
        BloomLevel::Off => Some(format!("{track}: bloom off, no glow drawn")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reduced_value_on_a_title_without_a_reduced_form_falls_back_and_says_so() {
        let line = bloom_note("track", BloomLevel::Reduced, false).expect("a line");
        assert!(
            line.contains("has no form") && line.contains("original"),
            "{line}"
        );
    }

    #[test]
    fn the_originals_bloom_is_silent_and_the_others_are_reported() {
        assert_eq!(bloom_note("track", BloomLevel::Original, false), None);
        assert_eq!(bloom_note("track", BloomLevel::Original, true), None);
        assert!(bloom_note("track", BloomLevel::Reduced, true).is_some_and(|l| l.contains("half")));
        assert!(bloom_note("track", BloomLevel::Off, false).is_some_and(|l| l.contains("off")));
    }
}
