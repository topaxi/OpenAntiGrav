use super::*;

const DT: f32 = 1.0 / 60.0;
const TRAVEL: f32 = 25.0;

fn line(group: &str, xp: u32) -> Line {
    Line {
        group: group.to_owned(),
        xp,
    }
}

/// Ticks until the shown line changes, returning how many ticks that took.
fn until_gone(popup: &mut Popup, earned: u32) -> u32 {
    let shown = popup.view().line;
    for tick in 1..600 {
        popup.advance(DT, earned, TRAVEL);
        if popup.view().line != shown {
            return tick;
        }
    }
    panic!("the line never left");
}

/// 25 units at 50 a second is half a second, and the value takes the tally only on arrival.
#[test]
fn the_value_takes_the_tally_when_the_line_arrives() {
    let mut popup = Popup::default();
    popup.push(line("AWARD_GROUP_AGILITY", 10));
    for _ in 0..28 {
        popup.advance(DT, 10, TRAVEL);
    }
    assert_eq!(popup.total(), 0, "still rising");
    let rise = popup.view().rise;
    assert!((rise - 28.0 * DT * 50.0).abs() < 1e-3, "{rise}");
    for _ in 0..4 {
        popup.advance(DT, 10, TRAVEL);
    }
    assert_eq!(popup.total(), 10);
    assert_eq!(popup.view().line, None);
}

/// A push tries only the shown slot and the next: a third award while two wait never shows.
#[test]
fn a_third_line_while_two_wait_is_dropped() {
    let mut popup = Popup::default();
    popup.push(line("AWARD_GROUP_SPEED", 30));
    popup.push(line("AWARD_GROUP_AGILITY", 10));
    popup.push(line("AWARD_GROUP_CHAIN", 10));
    assert_eq!(popup.view().line, Some(line("AWARD_GROUP_SPEED", 30)));
    until_gone(&mut popup, 50);
    assert_eq!(popup.view().line, Some(line("AWARD_GROUP_AGILITY", 10)));
    assert_eq!(
        popup.view().rise,
        0.0,
        "the next line starts from its place"
    );
    until_gone(&mut popup, 50);
    assert_eq!(popup.view().line, None, "the third was never queued");
    assert_eq!(popup.total(), 50, "the tally still counts it");
}

/// Every push restarts the rise, even one the queue has no room for.
#[test]
fn a_push_restarts_the_rise() {
    let mut popup = Popup::default();
    popup.push(line("AWARD_GROUP_SPEED", 30));
    popup.push(line("AWARD_GROUP_AGILITY", 10));
    for _ in 0..12 {
        popup.advance(DT, 40, TRAVEL);
    }
    assert!(popup.view().rise > 5.0);
    popup.push(line("AWARD_GROUP_CHAIN", 10));
    assert_eq!(popup.view().rise, 0.0);
}

/// The value swells over the last quarter of the rise and settles: up to twice its size, by the
/// sine of a phase that runs at 6 rad/s to the peak and 10 after it.
#[test]
fn the_value_swells_once_as_the_line_arrives() {
    let mut popup = Popup::default();
    popup.push(line("AWARD_GROUP_AGILITY", 10));
    let mut first_swell = None;
    let mut peak: f32 = 0.0;
    let mut last_swell = 0;
    for tick in 1..200 {
        popup.advance(DT, 10, TRAVEL);
        let swell = popup.view().swell;
        if swell > 0.0 {
            first_swell.get_or_insert((tick, popup.view().rise));
            peak = peak.max(swell);
            last_swell = tick;
        }
    }
    let (first, rise) = first_swell.expect("it swells");
    assert!(rise >= TRAVEL * 0.75, "{rise}");
    assert!(first <= 23, "{first}");
    assert!(peak > 1.95 && peak <= 2.0, "{peak}");
    // Pi/2 at 6 rad/s is 0.26 s and the other half at 10 rad/s 0.16 s: about 25 ticks.
    let ticks = last_swell - first + 1;
    assert!((24..=27).contains(&ticks), "{ticks}");
    assert_eq!(popup.view().swell, 0.0);
}

/// A rewound tally takes the printed value back with it.
#[test]
fn a_rewound_tally_lowers_the_value() {
    let mut popup = Popup::default();
    popup.push(line("AWARD_GROUP_AGILITY", 10));
    until_gone(&mut popup, 100);
    assert_eq!(popup.total(), 100);
    popup.advance(DT, 40, TRAVEL);
    assert_eq!(popup.total(), 40);
}

/// 2048's `HUD_award_xp.xml`: `RaceXP` middle at y 10, `AwardXP` middle at y 45, so the line
/// rises to half the value's height below it.
#[test]
fn the_rise_ends_half_the_value_height_below_it() {
    let layout = Layout::from_xml(
        r#"<Screen><Screen name="HUD">
<Text name="RaceXP"><Values string="" scale="0.6" font="HUD" align="right" vertalign="middle" x="0" y="10"/></Text>
<Text name="AwardXP"><Values string="" scale="0.6" font="HUD" align="right" vertalign="middle" x="0" y="45"/></Text>
</Screen></Screen>"#,
    );
    let travel = travel(&layout, 40.0).expect("both widgets are authored");
    assert!((travel - (35.0 - 12.0)).abs() < 1e-4, "{travel}");
    assert_eq!(super::travel(&Layout::from_xml("<Screen/>"), 40.0), None);
}
