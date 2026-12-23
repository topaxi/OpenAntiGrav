//! A finished Detonator run ends on the title's own end screens, and their options work
//! (`docs/ui/endrace-screens.md`, "Omega's widget groups").

use super::{destroyed_race::vita, drive_args, omega, text};

/// A Racebox Detonator run, destroyed once it is racing, through the finish's own wait.
const TO_THE_RESULTS: &str = "boot; select racebox; press cross; until page=race; ticks 20; \
     set race.mode=detonator; ticks 20; select launch_race; press cross; until screen.id=track-select within 900; ticks 60; \
     press cross; until screen.id=ship-select within 900; ticks 60; press cross; until stage=race within 9000; \
     ticks 400; wreck 0; until endrace=other within 3000; ticks 100";

/// Red on an Omega with no `endrace_entry`: the run stays on the built-in table and never
/// reports `endrace_options`.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omegas_detonator_run_ends_on_its_own_screens_and_return_to_menu_leaves() {
    let Some(image) = omega() else { return };
    let shot = oag_testdata::scratch::dir("omega-detonator-end-shot");
    let results = shot.join("results.png");
    let menu = shot.join("menu.png");
    let run = drive_args(
        &image,
        "omega-detonator-end",
        &format!(
            "{TO_THE_RESULTS}; screenshot {}; press cross; until endrace_options=ER_RETURN_MENU within 600; \
             ticks 30; screenshot {}; expect endrace_options=ER_VIEW_AGAIN; press down; ticks 5; expect endrace_option=ER_VIEW_AGAIN; \
             press cross; until endrace=other within 600; press cross; \
             until endrace_options=ER_RETURN_MENU within 600; press up; ticks 5; \
             expect endrace_option=ER_RETURN_MENU; press cross; until stage=menu within 3000",
            results.display(),
            menu.display()
        ),
        None,
        &[],
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert!(
        run.states
            .iter()
            .any(|state| { text(state, &["endrace_headline"]) == Some("detonator") }),
        "the results page is Detonator's"
    );
    assert_eq!(text(run.last(), &["stage"]), Some("menu"));
}

/// Red on a 2048 whose end screen is the summary alone: no `endrace_page=results` comes.
#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_2048_detonator_run_turns_to_its_results_table_and_exits() {
    let Some(image) = vita() else { return };
    let run = drive_args(
        &image,
        "2048-detonator-end",
        "until frontend=\"Boot Intro Movie\" within 600; press start; \
         until frontend=TitleScreen within 600; press cross; \
         until frontend=GameModeChoice within 600; ticks 60; \
         press right; ticks 20; press right; ticks 20; press right; ticks 20; press right; \
         ticks 20; press cross; until page=race within 600; \
         set race.mode=detonator; set race.track=Moa_Therma; ticks 5; \
         select launch_race; press cross; until stage=race within 9000; ticks 400; wreck 0; \
         until endrace_page=summary within 3000; ticks 70; press down; \
         until endrace_page=results within 60; ticks 60; expect endrace_option=exit; \
         press cross; until stage!=race within 3000",
        None,
        &[],
        &[],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    assert_ne!(text(run.last(), &["stage"]), Some("race"));
}
