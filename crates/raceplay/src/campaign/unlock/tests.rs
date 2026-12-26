use super::*;

fn row(team: &str, loyalty: u32, exclusive: bool) -> LoyaltyRow {
    LoyaltyRow {
        team: team.to_string(),
        loyalty,
        exclusive,
    }
}

const T: &oag_title::Title = oag_pulse::TITLE;

#[test]
fn no_rows_means_unlocked_and_a_missed_exclusive_row_means_locked() {
    let store = Store::default();
    assert!(loyalty_unlocked(&[], &store, T));
    assert!(!loyalty_unlocked(&[row("Feisar", 10, true)], &store, T));
}

#[test]
fn exclusive_rows_are_alternatives_and_any_is_the_best_team() {
    let mut store = Store::default();
    store.record_loyalty(T, "Qirex", 50);
    let rows = [row("Feisar", 10, true), row("any", 50, true)];
    assert!(
        loyalty_unlocked(&rows, &store, T),
        "Qirex alone reaches any"
    );
    store.record_loyalty(T, "Assegai", 30);
    let rows = [row("Feisar", 10, true), row("any", 80, true)];
    assert!(!loyalty_unlocked(&rows, &store, T), "50 and 30 are not 80");
}

#[test]
fn plain_rows_must_all_hold() {
    let mut store = Store::default();
    store.record_loyalty(T, "Feisar", 10);
    let rows = [row("Feisar", 10, false), row("Qirex", 5, false)];
    assert!(!loyalty_unlocked(&rows, &store, T));
    store.record_loyalty(T, "Qirex", 5);
    assert!(loyalty_unlocked(&rows, &store, T));
}

#[test]
fn hud_styles_gate_on_the_best_team_and_a_locked_saved_one_falls_back() {
    let hd = oag_hd::TITLE;
    let mut store = Store::default();
    assert_eq!(available_hud_style(Some("2097".into()), &store, hd), None);
    assert_eq!(
        available_hud_style(Some("HD".into()), &store, hd).as_deref(),
        Some("HD")
    );
    let locked = |s: &Store| {
        oag_ui::menu::hud_style_choices(hd, &oag_ui::language::StringTable::default(), |skin| {
            hud_skin_unlocked(skin, s, hd)
        })
        .iter()
        .map(|c| c.value.clone())
        .collect::<Vec<_>>()
    };
    assert_eq!(locked(&store), ["HD", "OFF"]);
    store.record_loyalty(hd, "Feisar", 6000);
    assert_eq!(locked(&store), ["HD", "2097", "OFF"]);
    assert_eq!(
        available_hud_style(Some("2097".into()), &store, hd).as_deref(),
        Some("2097")
    );
    assert_eq!(
        available_hud_style(Some("WIP3OUT".into()), &store, hd),
        None
    );
    store.record_loyalty(oag_pulse::TITLE, "Qirex", 10_000);
    assert_eq!(
        locked(&store),
        ["HD", "2097", "WIP3OUT", "OFF"],
        "Qirex's loyalty earned in Pulse opens HD's last skin"
    );
}

#[test]
fn a_team_only_another_title_has_does_not_open_this_titles_any_row() {
    let mut store = Store::default();
    store.record_loyalty(oag_omega::TITLE, "Tigron", 20_000);
    assert!(!loyalty_unlocked(&[row("any", 10, true)], &store, T));
    assert!(loyalty_unlocked(
        &[row("any", 10, true)],
        &store,
        oag_omega::TITLE
    ));
}

#[test]
fn a_teams_loyalty_earned_in_one_title_counts_in_another() {
    let mut store = Store::default();
    store.record_loyalty(oag_hd::TITLE, "Feisar", 6000);
    assert!(loyalty_unlocked(&[row("Feisar", 6000, false)], &store, T));
    assert!(loyalty_unlocked(
        &[row("any", 6000, true)],
        &store,
        oag_omega::TITLE
    ));
}

#[test]
fn a_fresh_pure_profile_is_offered_vector_and_venom_on_its_race_page() {
    assert_eq!(
        race_page_classes(oag_pure::TITLE, &Store::default()),
        ["VECTOR", "VENOM"]
    );
}

#[test]
fn every_other_title_keeps_its_four_classes_and_2048_no_superphantom() {
    let four = ["VENOM", "FLASH", "RAPIER", "PHANTOM"];
    let store = Store::default();
    for title in [
        oag_pulse::TITLE,
        oag_hd::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ] {
        assert_eq!(race_page_classes(title, &store), four, "{}", title.name);
    }
}
