//! The Racebox's AI DRIVER row: which of the two drivers a race's opponents fly,
//! the recovered original or this project's own, and where there is a choice.

/// `[ai] driver` for this project's own driver; anything else is the recovered original.
const OURS_SETTING: &str = "openantigrav";

/// Whether an `[ai] driver` token picks this project's driver.
#[must_use]
pub fn setting_is_ours(driver: &str) -> bool {
    driver.eq_ignore_ascii_case(OURS_SETTING)
}

/// Whether a Racebox race of this mode and class could fly either driver: it fields opponents,
/// this project's driver covers the class, and the original's tables name it.
#[must_use]
pub fn drivers_to_choose(title: &oag_title::Title, mode: oag_race::Mode, class: &str) -> bool {
    mode.has_opponents()
        && oag_ai::coverage::project_driver_covers(class)
        && crate::original_driver_names_class(title.race, class)
}

/// The AI DRIVER row's values, the `[ai] driver` token and what the row draws for it: none where
/// there is nothing to choose, which leaves the row out.
#[cfg(any(feature = "hud", feature = "view", feature = "front"))]
#[must_use]
pub fn driver_choices(
    title: &oag_title::Title,
    mode: oag_race::Mode,
    class: &str,
) -> Vec<oag_ui::menu::Choice> {
    if !drivers_to_choose(title, mode, class) {
        return Vec::new();
    }
    [("original", "ORIGINAL"), (OURS_SETTING, "OPENANTIGRAV")]
        .into_iter()
        .map(|(value, label)| oag_ui::menu::Choice::labelled(value, label))
        .collect()
}
