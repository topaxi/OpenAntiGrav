//! 2048's Racebox keeps Sol out of the slow classes, Omega's rule
//! (`docs/ghidra/functions/ps4-omega-eu/track-selection.md`).

use super::{destroyed_race::vita, drive_with, text};

/// The reason the TRACK row gives in `state`, where it stands on a circuit it refuses.
fn refusal(state: &serde_json::Value) -> Option<&str> {
    let rows = state["screen"]["rows"].as_array()?;
    let row = rows.iter().find(|row| row["setting"] == "race.track")?;
    let picked = text(row, &["value"])?;
    let values = row["values"].as_array()?;
    let value = values
        .iter()
        .find(|v| text(v, &["value"]) == Some(picked))?;
    text(value, &["unavailable"])
}

/// In VENOM and RAPIER START does nothing on Sol and the row says why; PHANTOM takes the reason
/// away and the race starts there.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn sol_starts_in_phantom_alone_from_the_race_box() {
    let Some(image) = vita() else { return };
    let run = drive_with(
        &image,
        "sol-class-2048",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; ticks 60; \
         press right; ticks 20; press right; ticks 20; press right; ticks 20; press right; \
         ticks 20; press cross; until page=race within 600; \
         set race.mode=single_race; set race.class=phantom; set race.track=sol; ticks 5; \
         set race.class=venom; ticks 5; \
         select launch_race; press cross; ticks 60; expect page=race; \
         set race.class=rapier; ticks 5; \
         select launch_race; press cross; ticks 60; expect page=race; \
         set race.class=phantom; ticks 5; \
         select launch_race; press cross; until stage=race within 6000",
        None,
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let raced = run.last()["race"].to_string();
    assert!(raced.to_lowercase().contains("sol"), "{raced}");
    let setting = |state: &serde_json::Value, key: &str| {
        let rows = state["screen"]["rows"].as_array().cloned()?;
        let row = rows.into_iter().find(|row| row["setting"] == key)?;
        text(&row, &["value"]).map(str::to_string)
    };
    let mut seen = std::collections::BTreeSet::new();
    for state in &run.states {
        if setting(state, "race.track").as_deref() != Some("sol") {
            continue;
        }
        let mode = setting(state, "race.mode").unwrap_or_default();
        let class = setting(state, "race.class").unwrap_or_default();
        let refused = refusal(state).is_some_and(|why| !why.is_empty());
        seen.insert((mode, class, refused));
    }
    for want in [
        ("single_race", "venom", true),
        ("single_race", "rapier", true),
        ("single_race", "phantom", false),
    ] {
        let want = (want.0.to_string(), want.1.to_string(), want.2);
        assert!(seen.contains(&want), "{want:?} not in {seen:?}");
    }
}
