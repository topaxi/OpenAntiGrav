//! Pulse's main and RACE pages off the disc through [`oag_ui_screens::shell`] alone, the way
//! a port that links no `oag-game` and no `wgpu` builds them.
//!
//! `#[ignore]`d: needs a real image under `data/images/`. `just test-data`.

use oag_ui::frontend::Draw;
use oag_ui::menu::{Definition, For, Frame, Menu, Skin, draw_list, read_frame};
use oag_ui_screens::shell::{fonts, headings, screens, sprites};

/// What the port's loaders hand its renderer.
struct Shell {
    sprites: oag_hud::sprite::Sheet,
    frame: Frame,
    definition: Definition,
    skin: Skin,
    fonts: (oag_ui::font::Atlas, Option<oag_ui::font::Atlas>),
}

fn shell() -> Option<Shell> {
    let path = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let title = oag_pulse::TITLE;
    let front_end = title.front_end.expect("Pulse has a front end");
    let menu_skin = front_end.menu.expect("Pulse has a menu skin");
    let mut report = Vec::new();
    let mut archives =
        oag_assets::Archives::open(&path.to_string_lossy(), title).expect("the archives open");
    let languages = oag_ui::language::load::load_languages(
        &mut archives,
        front_end.offered_languages(None),
        front_end.disc_strings,
        &mut report,
    );
    let font = fonts::load_font(&mut archives, &languages, None, title.prompts, &mut report)
        .with_prompts(title.prompts);
    let shell_screens = screens::load_screens(
        &mut archives,
        front_end.root,
        title.plugin_definition,
        front_end.boot,
        screens::Own {
            fallback_images: front_end.boot.fallback_images,
            ..Default::default()
        },
        "EU",
        &mut report,
    )
    .expect("the front end's screens read");
    let strings =
        oag_ui::language::load::load_strings(&mut archives, &languages, None, &mut report);
    let (menu_font, _, _) = fonts::load_role_fonts(
        &mut archives,
        &languages,
        None,
        menu_skin,
        1.0,
        title.prompts,
        &mut report,
    );
    let sheet = sprites::load(
        &mut archives,
        &[&shell_screens],
        &[],
        front_end,
        &mut report,
        |_, _| Vec::new(),
    );
    let space = oag_display::space::Space::of(archives.layout.platform);
    let mut frame = read_frame(
        &shell_screens,
        sheet.entries(),
        space,
        front_end.menu_frame,
        menu_skin.strip.and_then(|strip| strip.selected_fill),
        None,
    );
    frame.settings = screens::read_settings_layout(
        &mut archives,
        menu_skin,
        &shell_screens.globals,
        sheet.entries(),
        &mut report,
    );
    frame.heading_scales = headings::read(
        &mut archives,
        front_end,
        &shell_screens.globals,
        &mut report,
    );
    let target = For {
        title,
        platform: archives.layout.platform,
        updated: false,
    };
    let definition = Definition::built_in_for(&strings, Some(target)).expect("the shared menu");
    let line_height = menu_font.as_ref().unwrap_or(&font).line_height;
    let skin = Skin::new(menu_skin, space, line_height);
    Some(Shell {
        sprites: sheet,
        frame,
        definition,
        skin,
        fonts: (font, menu_font),
    })
}

/// The words a page draws, in draw order.
fn words(list: &[Draw]) -> Vec<String> {
    list.iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } | Draw::FacedText { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_main_and_race_pages_draw_from_the_disc_without_the_desktop() {
    let Some(shell) = shell() else { return };
    let measure_font = shell.fonts.1.as_ref().unwrap_or(&shell.fonts.0);
    let measure = |text: &str| oag_ui::font::run_width(measure_font, text, 1.0, fonts_pens());
    let page = |menu: &Menu| {
        draw_list(
            menu,
            &shell.skin,
            &|_| Vec::new(),
            &measure,
            None,
            &shell.frame,
            false,
        )
    };

    assert!(!shell.frame.is_empty(), "the disc's frame did not read");
    assert!(
        shell
            .sprites
            .entries()
            .iter()
            .any(|(name, _)| name.to_ascii_lowercase().contains("pulse_assets")),
        "the menu sheet lacks the frame's art"
    );
    let mut menu = Menu::new(shell.definition.clone());
    menu.settle();
    let main = page(&menu);
    let drawn = words(&main.body);
    assert!(
        drawn
            .iter()
            .any(|word| word.eq_ignore_ascii_case("Racebox")),
        "{drawn:?}"
    );
    assert!(
        main.backdrop
            .iter()
            .chain(&main.chrome)
            .any(|draw| matches!(draw, Draw::Sprite { .. })),
        "the frame draws no picture"
    );
    let mut definition = shell.definition.clone();
    definition.root = definition
        .pages
        .iter()
        .position(|page| page.id == "race")
        .expect("the shared menu has a race page");
    let mut menu = Menu::new(definition);
    menu.settle();
    let drawn = words(&page(&menu).body);
    assert!(
        drawn.iter().any(|word| word.eq_ignore_ascii_case("MODE")),
        "{drawn:?}"
    );
}

fn fonts_pens() -> oag_ui::font::Pens {
    fonts::pens_of(
        oag_pulse::TITLE
            .front_end
            .and_then(|fe| fe.menu)
            .expect("a skin"),
    )
}
