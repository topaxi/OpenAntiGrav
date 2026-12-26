use std::collections::HashMap;

use oag_records::{CampaignCursor, Key, Medal, Observation, Store, ZoneRun, parse};
use oag_ui::language::StringTable;
use oag_ui_screens::campaign::footer::TickerLayout;
use oag_ui_screens::news::{self, Feed};

use super::*;

fn key(track: &str) -> Key {
    Key::new("pulse", Some(track), "single_race", "venom")
}

fn observation_with_medal(medal: Option<Medal>) -> Observation {
    Observation {
        finished: true,
        place: Some(1),
        laps_completed: 3,
        tick: 6000,
        best_lap_ticks: Some(1900),
        campaign_medal: medal,
        campaign_difficulty: None,
        zone: None,
    }
}

/// Saves that follow each other land in order: the newest copy is the file, however the writer
/// threads are scheduled, and a save after a join lands too.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn background_saves_land_in_order_and_none_is_lost() {
    let dir = oag_testdata::scratch::dir("records-order");
    let file = dir.join("records.toml");
    let with_cursor = |event: &str| {
        let mut store = Store::default();
        store.set_campaign_cursor(
            "wipeout pure",
            &CampaignCursor {
                grid: Some(event.to_string()),
                slot: None,
            },
        );
        store
    };
    for round in 0..40 {
        let (first, second) = (format!("first {round}"), format!("second {round}"));
        save_in_background_to(file.clone(), &with_cursor(&first));
        save_in_background_to(file.clone(), &with_cursor(&second));
        finish_background_saves();
        let kept = parse(&std::fs::read_to_string(&file).expect("the file landed"))
            .expect("parses")
            .0;
        assert_eq!(
            kept.campaign_cursor("wipeout pure").grid.as_deref(),
            Some(second.as_str()),
            "round {round}: the later save is the file"
        );
    }
    // A read right after a save sees it, whether or not the writer has run: no disk wait.
    save_in_background_to(file.clone(), &with_cursor("queued"));
    let seen = queued_for(&file).expect("the queued copy is returned");
    assert_eq!(
        seen.campaign_cursor("wipeout pure").grid.as_deref(),
        Some("queued")
    );
    finish_background_saves();
    // A save after the join is a new write, not swallowed by the earlier ones.
    save_in_background_to(file.clone(), &with_cursor("last"));
    finish_background_saves();
    let kept = parse(&std::fs::read_to_string(&file).expect("the file landed"))
        .expect("parses")
        .0;
    assert_eq!(
        kept.campaign_cursor("wipeout pure").grid.as_deref(),
        Some("last")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn scratch_records(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("records-{name}")).child("records.toml")
}

fn store_with_a_gold() -> Store {
    let mut store = Store::default();
    store.record(key("16_track"), observation_with_medal(Some(Medal::Gold)));
    store
}

/// A crash while the file is being written must not cost the player their medals: the file on
/// disk stays the previous save, and loading it neither moves it aside nor starts empty.
#[test]
fn a_save_cut_short_keeps_the_medals_of_the_save_before() {
    let file = scratch_records("cut");
    let before = store_with_a_gold();
    write_to(&file, &before).expect("the first save");

    let mut after = before.clone();
    after.record(key("17_track"), observation_with_medal(Some(Medal::Silver)));
    crate::profile::cut_the_next_write_after(40);
    assert!(write_to(&file, &after).is_err(), "the cut save fails");

    let loaded = load_at(&file);
    assert_eq!(loaded.rows(), before.rows(), "the previous save is whole");
    assert!(
        !file.with_file_name("records.toml.invalid").exists(),
        "nothing was moved aside as unparsable"
    );
}

#[test]
fn a_half_written_temp_file_is_ignored_on_load_and_replaced_by_the_next_save() {
    let file = scratch_records("stray");
    let before = store_with_a_gold();
    write_to(&file, &before).expect("a save");
    let stray = file.with_file_name("records.toml.tmp");
    std::fs::write(&stray, "[[records]]\nkey = \"1").expect("a stray temp file");

    assert_eq!(load_at(&file).rows(), before.rows());

    write_to(&file, &before).expect("the next save");
    assert!(!stray.exists(), "the next save replaced the stray");
    assert_eq!(load_at(&file).rows(), before.rows());
}

/// The desktop's file is the shared text, byte for byte.
#[test]
fn the_desktop_writes_the_shared_text() {
    let store = store_with_a_gold();
    let file = scratch_records("text");
    write_to(&file, &store).expect("writes");
    let written = std::fs::read_to_string(&file).expect("the file landed");
    assert_eq!(written, store.to_text().expect("serialises"));
}

/// Fails if the goal stays on the pass bar of an event the player holds.
#[test]
fn a_held_zone_event_aims_past_its_pass_bar() {
    use oag_2048::campaign::{EventKind, EventObjectives, ObjectiveRule};
    let rule = |target| ObjectiveRule {
        objective_type: None,
        target: Some(target),
    };
    let event = Campaign2048Progress {
        deals_grid: false,
        name: "2048 - Event 3-2".to_string(),
        objectives: Some(EventObjectives {
            kind: EventKind::Zone,
            pass: rule(15),
            elite: rule(25),
        }),
        ai: None,
        xp_awards: None,
        xp_ranks: None,
        xp_column: oag_tables::xp::Column::Zone,
    };
    let key = Key::new("Pulse", Some("16_track"), "zone", "");
    let mut store = Store::default();
    assert_eq!(zone_event_goal(&store, &key, None, &event), Some(15));
    for (medal, goal) in [(Medal::Bronze, 25), (Medal::Gold, 31)] {
        store.record(key.clone(), zone_run(31));
        store.record_campaign(&key.title, &event.name, Some(medal), None);
        assert_eq!(zone_event_goal(&store, &key, None, &event), Some(goal));
    }
}

fn zone_run(zones: u32) -> Observation {
    Observation {
        finished: true,
        place: Some(1),
        laps_completed: 3,
        tick: 9000,
        best_lap_ticks: Some(1500),
        campaign_medal: None,
        campaign_difficulty: None,
        zone: Some(ZoneRun {
            zones,
            perfect_zones: 0,
            score: 0,
        }),
    }
}

fn layout(xml_items: &str) -> TickerLayout {
    let skin = r#"<Screen><Viewport name="TextInfoIsAlwaysLast" OffsetX="85" OffsetY="235">
        <Values width="370" height="32"></Values>
        <TextInfo><Values type="bar" x="0" y="0" scale="1.0"></Values></TextInfo></Viewport></Screen>"#;
    let mut layout = TickerLayout::read(&oag_ui::screen::parse(skin), &HashMap::new())
        .expect("the viewport is authored");
    layout.news = Feed {
        title: "pulse".to_string(),
        items: news::parse(xml_items),
    };
    layout
}

/// What the ticker plays is the profile's own counters through the disc's own items: drop the
/// store from the call and the song name is not in the rotation.
#[test]
fn the_ticker_plays_the_profiles_favourite_song() {
    let items = r#"<Screen>
        <PI_News><Values NewsID="TKR_FAVMUS" NewsClass="Profile" NewsMember="3" NewsFrequency="0"></Values></PI_News>
        <PI_News><Values NewsID="TKR_SONGS" NewsFormat="int" NewsClass="GenStats" NewsMember="69" NewsFrequency="0"></Values></PI_News>
        </Screen>"#;
    let strings = StringTable::from_xml(
        r#"<Entry ID="TKR_FAVMUS" String="Your most listened to music track is %s"></Entry>
           <Entry ID="TKR_SONGS" String="You've listened to a total of %d songs"></Entry>"#,
    );
    let layout = layout(items);
    let mut store = Store::default();
    assert!(ticker_tips(Some(&layout), &strings, &store, 1).is_empty());
    for _ in 0..6 {
        store.count_song("pulse", "Fenix Funk 5 (Wipeout Edit)");
    }
    let tips = ticker_tips(Some(&layout), &strings, &store, 1);
    assert!(
        tips.iter()
            .any(|tip| tip == "Your most listened to music track is Fenix Funk 5 (Wipeout Edit)"),
        "{tips:?}"
    );
    assert!(
        tips.iter()
            .any(|tip| tip == "You've listened to a total of 6 songs")
    );
    assert!(
        ticker_tips(None, &strings, &store, 1).is_empty(),
        "no layout, no ticker"
    );
}

/// A capture that pins one message gets that one and no other, whatever the rotation would draw.
#[test]
fn a_pinned_ticker_plays_only_its_item() {
    let items = r#"<Screen>
        <PI_News><Values NewsID="TKR_FAVMUS" NewsClass="Profile" NewsMember="3" NewsFrequency="0"></Values></PI_News>
        <PI_News><Values NewsID="TKR_SONGS" NewsFormat="int" NewsClass="GenStats" NewsMember="69" NewsFrequency="0"></Values></PI_News>
        </Screen>"#;
    let strings = StringTable::from_xml(
        r#"<Entry ID="TKR_FAVMUS" String="Your most listened to music track is %s"></Entry>
           <Entry ID="TKR_SONGS" String="%d songs"></Entry>"#,
    );
    let mut layout = layout(items);
    let mut store = Store::default();
    store.count_song("pulse", "Fenix Funk 5 (Wipeout Edit)");
    layout.pin = Some(oag_ui_screens::campaign::footer::TickerPin {
        item: "tkr_songs".to_string(),
        head_x: 131.0,
    });
    assert_eq!(ticker_tips(Some(&layout), &strings, &store, 9), ["1 songs"]);
    layout.pin = Some(oag_ui_screens::campaign::footer::TickerPin {
        item: "TKR_NOPE".to_string(),
        head_x: 0.0,
    });
    assert!(ticker_tips(Some(&layout), &strings, &store, 9).is_empty());
}

/// Overtaken writers leave nothing pending, and a write that fails is reported until one lands.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_save_notice_hears_of_every_writer_and_no_more() {
    use oag_ui::save_notice::{Source, Sources};

    let dir = oag_testdata::scratch::dir("records-notice");
    let file = dir.join("records.toml");
    let store = Store::default();
    for _ in 0..4 {
        save_in_background_to(file.clone(), &store);
    }
    finish_background_saves();
    // The join is of the newest writer; an overtaken one may still be on its way out.
    let started = std::time::Instant::now();
    while crate::save_report::snapshot() != (Sources::NONE, Sources::NONE) {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "a writer still counts as writing"
        );
        std::thread::yield_now();
    }

    // A directory where the file goes cannot be written.
    let blocked = dir.join("blocked.toml");
    std::fs::create_dir(&blocked).expect("a directory in the way");
    save_in_background_to(blocked.clone(), &store);
    finish_background_saves();
    assert_eq!(
        crate::save_report::snapshot(),
        (Sources::NONE, Sources::NONE.with(Source::Records))
    );

    std::fs::remove_dir(&blocked).expect("out of the way");
    save_in_background_to(blocked, &store);
    finish_background_saves();
    assert_eq!(
        crate::save_report::snapshot(),
        (Sources::NONE, Sources::NONE)
    );
}
