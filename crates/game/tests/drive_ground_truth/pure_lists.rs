//! Wipeout Pure's selection lists with every DLC pack: nine rows, the focused one among them.
//!
//! The law is the original's (`docs/ui/selection-screens.md`, "Pure's lists scroll"); the wheel,
//! the drag and the pointer are ours. Drives the real session from RACEBOX, so a picker that
//! reached the screen without its window fails here.

use serde_json::Value;

use super::{Run, drive_in, text};

/// The pixel of the middle of the row in window slot `slot` in a 960x544 window (twice the
/// PSP's grid): rows start at line 45 and step 18.
fn row_pixel(slot: u32) -> (u32, u32) {
    (100, (45 + 18 * slot + 9) * 2)
}

/// One state of a listing picker.
#[derive(Debug, Clone, Copy)]
struct Seen {
    first: usize,
    last: usize,
    focus: usize,
    entries: usize,
}

fn seen(state: &Value, id: &str) -> Option<Seen> {
    if text(state, &["screen", "id"]) != Some(id) {
        return None;
    }
    let (first, last) = text(state, &["screen", "window"])?.split_once('-')?;
    Some(Seen {
        first: first.parse().ok()?,
        last: last.parse().ok()?,
        focus: usize::try_from(state["screen"]["focus"]["index"].as_u64()?).ok()?,
        entries: state["screen"]["rows"].as_array()?.len(),
    })
}

/// Every state of `id` shows nine rows with the focused one among them.
fn assert_windowed(run: &Run, id: &str) -> Vec<Seen> {
    let states: Vec<Seen> = run.states.iter().filter_map(|s| seen(s, id)).collect();
    assert!(!states.is_empty(), "{id} reported no window");
    for state in &states {
        assert!(
            state.entries > 9,
            "{id}: only {} entries; are the packs in data/dlc?",
            state.entries
        );
        assert_eq!(state.last - state.first, 8, "{id}: {state:?}");
        assert!(
            (state.first..=state.last).contains(&state.focus),
            "{id}: the focused row is off screen: {state:?}"
        );
    }
    states
}

fn downs(count: usize) -> String {
    "press down; ticks 4; ".repeat(count)
}

fn ups(count: usize) -> String {
    "press up; ticks 4; ".repeat(count)
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and decrypted Pure packs under data/ (oag_testdata::decrypted_pure_dlc)"]
fn pure_selection_lists_scroll_the_originals_way_with_every_pack() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let Some(decrypted) = oag_testdata::decrypted_pure_dlc() else {
        return;
    };
    let decrypted = decrypted.to_string_lossy().into_owned();
    let mods = oag_testdata::scratch::dir("drive-pure-lists-mods");
    let mods = mods.to_string_lossy().into_owned();
    let (hover_x, hover_y) = row_pixel(2);
    let script = format!(
        "boot; until stage=menu within 3000; select racebox; press cross; until page=race; \
         select launch_race; press cross; until screen.id=track-select within 600; ticks 30; \
         expect screen.window=0-8; press up; ticks 4; expect screen.window=0-8; \
         {eight}expect screen.window=0-8; press down; ticks 4; expect screen.window=1-9; \
         {past_end}ticks 4; \
         press up; ticks 4; \
         {to_top}expect screen.window=0-8; \
         wheel 3; ticks 4; expect screen.window=3-11; \
         wheel -1; ticks 4; expect screen.window=2-10; \
         wheel -9; ticks 4; expect screen.window=0-8; \
         touch drag 100 380 100 270 30; ticks 90; expect screen.window!=0-8; \
         {to_top}\
         mouse {hover_x} {hover_y}; ticks 4; click; until screen.id=ship-select within 600; ticks 30; \
         expect screen.window=0-8; press up; ticks 4; expect screen.window=0-8; \
         {past_end}ticks 4; \
         {to_top}expect screen.window=0-8",
        eight = downs(8),
        past_end = downs(30),
        to_top = ups(30),
    );
    let profile = oag_testdata::scratch::dir("drive-pure-lists");
    let config = profile.join("config/oag");
    std::fs::create_dir_all(&config).expect("a profile");
    std::fs::write(
        config.join("settings.toml"),
        "[display]\nwindow_size = \"960x544\"\n",
    )
    .expect("a settings file");
    let run = drive_in(
        profile,
        "state.jsonl",
        &image,
        &script,
        None,
        &[("OAG_MODS", &mods), ("OAG_DLC", &decrypted)],
        &[],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());

    for id in ["track-select", "ship-select"] {
        let states = assert_windowed(&run, id);
        let entries = states[0].entries;
        // The last entry is reachable, and the window stops there rather than wrapping.
        let end = states
            .iter()
            .position(|s| s.focus == entries - 1)
            .unwrap_or_else(|| panic!("{id}: never reached the last of {entries}"));
        assert_eq!(states[end].first, entries - 9, "{id}: {:?}", states[end]);
        assert_eq!(states[end].last, entries - 1);
        // One step back up from the end moves the cursor and not the window.
        let up = states[end..]
            .iter()
            .find(|s| s.focus != entries - 1)
            .unwrap_or_else(|| panic!("{id}: never came back up"));
        assert_eq!((up.focus, up.first), (entries - 2, entries - 9), "{id}");
        // And the first row is reachable again.
        assert!(
            states[end..].iter().any(|s| s.focus == 0 && s.first == 0),
            "{id}: never back on the first row"
        );
    }
    // The hover put the cursor on the third row shown and the click confirmed it.
    let hovered = run
        .states
        .iter()
        .filter_map(|s| seen(s, "track-select"))
        .next_back()
        .expect("a track select");
    assert_eq!(hovered.focus, hovered.first + 2, "{hovered:?}");
}
