//! A console lays a menu line with the pens the desktop's renderer has on that page
//! (`docs/ui/save-notice.md`, "The consoles").

use n3ds_drive::shell;
use n3ds_drive::ui::Screen;
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::quads::{HudStretch, Quad};

const SUPPORT: &str = include_str!("../menu-support.txt");

fn lefts(quads: &[Quad]) -> Vec<f32> {
    quads.iter().map(|quad| quad.rect[0]).collect()
}

/// The left edge of each glyph quad of one menu line, set by `rules`.
fn pens(rows: &Atlas, rules: HudStretch) -> Vec<f32> {
    lefts(&quads(rows, rules))
}

fn quads(rows: &Atlas, rules: HudStretch) -> Vec<Quad> {
    let line = Draw::Text {
        x: 50.3,
        y: 40.0,
        scale: 0.8,
        color: [1.0; 4],
        border: None,
        align: oag_ui::frontend::Align::Left,
        text: "TRACK SELECT, DON'T SHOW AGAIN".into(),
        wrap_width: None,
    };
    let mut screen = Screen::default();
    screen.list(&[line], rows, 0, rules);
    screen.quads().to_vec()
}

#[test]
#[ignore = "needs the Pulse and Pure PSP disc images"]
fn a_menu_line_has_the_desktops_pens() {
    let bearing = HudStretch {
        bearing_pens: true,
        ..HudStretch::default()
    };
    let snapped = HudStretch {
        snapped_pens: true,
        ..HudStretch::default()
    };
    for (image, title, expected) in [
        ("pulse-psp-eu.chd", oag_pulse::TITLE, bearing),
        ("pure-psp-eu.chd", oag_pure::TITLE, snapped),
    ] {
        let image = oag_testdata::image(image).expect("the image");
        let mut report = Vec::new();
        let shell = shell::load(&image.to_string_lossy(), SUPPORT, title, None, &mut report)
            .expect("the front end loads");
        let rows = shell.atlases[shell::ROWS].as_ref().expect("the rows' face");
        let desktop = pens(rows, expected);
        assert_ne!(desktop, pens(rows, HudStretch::default()), "{}", title.name);
        assert_eq!(pens(rows, shell.rules), desktop, "{}", title.name);
        assert_eq!(shell.rules.pens(), shell.pens, "measured as drawn");
    }
}

/// The 3DS draws the 480x272 layout at 400x240. There every glyph keeps its fractional size,
/// Pure's two-texel "I" included, on the desktop's pen positions.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn the_3ds_keeps_every_stem_of_pures_snapped_text() {
    let image = oag_testdata::image("pure-psp-eu.chd").expect("the image");
    let mut report = Vec::new();
    let shell = shell::load(
        &image.to_string_lossy(),
        SUPPORT,
        oag_pure::TITLE,
        None,
        &mut report,
    )
    .expect("the front end loads");
    let rows = shell.atlases[shell::ROWS].as_ref().expect("the rows' face");
    let scale = 400.0 / 480.0;
    let rules = shell::rules_at(shell.rules, scale);
    let quads = quads(rows, rules);
    let widths = |quads: &[Quad]| quads.iter().map(|quad| quad.rect[2]).collect::<Vec<_>>();
    assert_eq!(
        widths(&quads),
        widths(&self::quads(rows, HudStretch::default())),
        "a glyph drawn narrower than its own size"
    );
    assert_eq!(lefts(&quads), pens(rows, shell.rules), "the pens moved");
    assert!(!shell::rules_at(shell.rules, 1.0).unsnapped_quads);
}

/// The ports' page code is built for the console alone, so its use of the rules is read here.
#[test]
fn the_ports_pass_the_shells_rules_to_every_page_but_the_results() {
    let psp = include_str!("../../../psp/race/src/front.rs");
    assert!(psp.contains("self.paint_scaled(list, scale, self.rules);"));
    assert!(psp.contains("self.paint_scaled(&list, 1.0, self.rules);"));
    assert_eq!(psp.matches("self.paint_results(&list);").count(), 2);
    let n3ds = include_str!("../../app/src/race.rs");
    assert_eq!(n3ds.matches("shell.rules").count(), 2);
    assert!(n3ds.contains("if results_listed {"));
    let menu = include_str!("../../app/src/menu_gpu.rs");
    assert!(menu.contains("shell::rules_at("));
}
