use super::*;

fn drawn(passes: &[Pass]) -> Vec<CallerPass> {
    Closing::from_list(Closing::list(passes)).collect()
}

#[test]
fn the_list_keeps_the_plans_order_and_leaves_the_races_own_passes_out() {
    use CallerPass::{BloomComposite, Hud};
    let under = [Pass::SplitBloom, Pass::BloomComposite, Pass::Hud];
    let over = [Pass::Hud, Pass::BloomComposite];
    assert_eq!(drawn(&under), [BloomComposite, Hud]);
    assert_eq!(drawn(&over), [Hud, BloomComposite]);
    assert_eq!(drawn(&[Pass::Hud]), [Hud]);
    assert_eq!(Closing::hud_only().collect::<Vec<_>>(), [Hud]);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "was never drawn")]
fn a_pass_the_caller_never_took_fails_a_debug_build() {
    let mut closing = Closing::from_list(Closing::list(&[Pass::Hud, Pass::BloomComposite]));
    assert_eq!(closing.next(), Some(CallerPass::Hud));
    drop(closing);
}
