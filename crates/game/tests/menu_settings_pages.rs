//! The settings pages under OPTIONS: which rows sit where, on the title with every row and on
//! the titles that drop some. Moving a row is presentation only, so each row keeps its setting
//! key.

use oag_ui::menu::*;

fn built_in() -> Definition {
    Definition::built_in(&oag_ui::language::StringTable::default())
        .expect("the built-in menu must parse")
}

fn rows(definition: &Definition, id: &str) -> Vec<String> {
    let page = definition.page(id).unwrap_or_else(|| panic!("{id} exists"));
    page.entries
        .iter()
        .map(|entry| match entry {
            Entry::Submenu { target, .. } => format!("submenu:{}", definition.pages[*target].id),
            Entry::Back { .. } => "back".to_string(),
            Entry::Run { action, .. } => format!("action:{}", action.name()),
            other => other.setting().unwrap_or("binding").to_string(),
        })
        .collect()
}

/// The page's rows on `title`, once the rows it cannot honour are gone.
fn rows_on(title: &'static oag_title::Title, id: &str) -> Vec<String> {
    let mut definition = built_in();
    definition.drop_unavailable_boost_zoom(title);
    definition.drop_unavailable_glow_offset(title, oag_title::Platform::Psp);
    definition.drop_unavailable_scene_precision(title);
    definition.drop_unavailable_circuit_lighting(title);
    definition.drop_unavailable_reflection_resolution(title);
    definition.drop_unavailable_wingtip_contrails(title);
    definition.drop_unavailable_own_shield(title);
    definition.drop_unavailable_quake_fx(title);
    definition.drop_unavailable_trail_order(title);
    definition.drop_unavailable_scenery_sort(title);
    definition.drop_unavailable_trail_length(title);
    definition.drop_unavailable_weather(title);
    definition.drop_unavailable_chase_camera(title);
    rows(&definition, id)
}

/// `every` less the rows `title` has no use for.
fn less(every: &[&str], absent: &[(&str, bool)]) -> Vec<String> {
    every
        .iter()
        .filter(|row| !absent.iter().any(|(name, gone)| *gone && name == *row))
        .map(ToString::to_string)
        .collect()
}

const TITLES: [&oag_title::Title; 5] = [
    oag_pulse::TITLE,
    oag_pure::TITLE,
    oag_hd::TITLE,
    oag_omega::TITLE,
    oag_2048::TITLE,
];

#[test]
fn options_display_and_graphics_only_lead_on() {
    assert_eq!(
        rows(&built_in(), "options"),
        [
            "submenu:display",
            "submenu:graphics",
            "submenu:hud",
            "submenu:audio",
            "submenu:controls",
            "submenu:game",
            "language",
            "back"
        ]
    );
    assert_eq!(
        rows(&built_in(), "display"),
        [
            "submenu:window",
            "submenu:picture",
            "submenu:camera",
            "submenu:stereo",
            "back"
        ]
    );
    assert_eq!(
        rows(&built_in(), "graphics"),
        [
            "submenu:resolution",
            "submenu:detail",
            "submenu:effects",
            "submenu:system",
            "back"
        ]
    );
}

#[test]
fn the_pages_under_graphics_hold_their_rows_in_order_on_every_title() {
    for title in TITLES {
        // The titles that draw no HD boost ring, ribbon, shield and quake wave of their own:
        // Pulse and Pure.
        let hd_like = !title.race.borrows_zoom_ring;
        assert_eq!(
            rows_on(title, "resolution"),
            [
                "graphics.render_scale",
                "graphics.target_fps",
                "graphics.minimum_resolution",
                "graphics.reconstruction",
                "graphics.upscale_sharpness",
                "graphics.msaa",
                "back"
            ],
            "{}",
            title.name
        );
        assert_eq!(
            rows_on(title, "detail"),
            less(
                &[
                    "graphics.model_detail",
                    "graphics.texture_detail",
                    "graphics.anisotropy",
                    "graphics.shadows",
                    "graphics.shadow_resolution",
                    "graphics.circuit_lighting",
                    "graphics.water",
                    "graphics.reflection_resolution",
                    "back"
                ],
                &[
                    (
                        "graphics.circuit_lighting",
                        !title.looks.material_render_state.applies_everywhere()
                    ),
                    (
                        "graphics.reflection_resolution",
                        !title.looks.screen_space_target.applies_everywhere()
                            && !title.water.offers_enhanced()
                    ),
                ]
            ),
            "{}",
            title.name
        );
        assert_eq!(
            rows_on(title, "effects"),
            less(
                &[
                    "graphics.motion_blur",
                    "graphics.motion_blur_resolution",
                    "graphics.bloom",
                    "graphics.weather",
                    "graphics.trail_length",
                    "graphics.trail_order",
                    "graphics.wingtip_contrails",
                    "graphics.own_shield",
                    "graphics.quake_fx",
                    "graphics.advert_cards",
                    "graphics.mod_shaders",
                    "back"
                ],
                &[
                    ("graphics.weather", !title.weather.is_played()),
                    ("graphics.trail_length", hd_like),
                    ("graphics.trail_order", hd_like),
                    ("graphics.wingtip_contrails", hd_like),
                    ("graphics.own_shield", hd_like),
                    ("graphics.quake_fx", hd_like),
                ]
            ),
            "{}",
            title.name
        );
        assert_eq!(
            rows_on(title, "system"),
            less(
                &[
                    "graphics.perf_overlay",
                    "graphics.renderer",
                    "graphics.cpu_governor",
                    "graphics.scene_precision",
                    // Kept while no device has said whether it takes ASTC
                    // (`oag_game::texture_cache`).
                    "graphics.texture_compression",
                    "graphics.scenery_sort",
                    "back"
                ],
                &[
                    (
                        "graphics.scene_precision",
                        !title.looks.blends_encoded.applies_everywhere()
                    ),
                    ("graphics.scenery_sort", hd_like),
                ]
            ),
            "{}",
            title.name
        );
    }
}

/// No row leads to a page with nothing on it but BACK, on any title: 2048 and Omega have no 3D,
/// so OPTIONS, DISPLAY has no 3D row there.
#[test]
fn no_title_offers_a_settings_page_with_nothing_on_it() {
    use oag_title::Platform;
    for (title, platform) in [
        (oag_pulse::TITLE, Platform::Psp),
        (oag_pulse::TITLE, Platform::Ps2),
        (oag_pure::TITLE, Platform::Psp),
        (oag_hd::TITLE, Platform::Ps3),
        (oag_2048::TITLE, Platform::Vita),
        (oag_omega::TITLE, Platform::Ps4),
    ] {
        let mut definition = built_in();
        oag_game::menu_tree::finish_definition(
            &mut definition,
            title,
            platform,
            &oag_ui::language::StringTable::default(),
            &|_| false,
        );
        let mut walk = vec!["options".to_string()];
        while let Some(id) = walk.pop() {
            let rows = rows(&definition, &id);
            assert!(
                rows.len() > 1,
                "{} on {platform:?}: {id} is empty",
                title.name
            );
            walk.extend(
                rows.iter()
                    .filter_map(|row| row.strip_prefix("submenu:"))
                    // Filled from the AI pilots and the music sources found at run time.
                    .filter(|id| !["pilots", "music"].contains(id))
                    .map(str::to_string),
            );
        }
        assert_eq!(
            rows(&definition, "display").contains(&"submenu:stereo".to_string()),
            title.looks.stereo.is_some(),
            "{}",
            title.name
        );
    }
}

/// Pulse shows seven rows at once, so a page of up to seven needs no scrolling there; the pages
/// that are longer are named, so that one more cannot grow past it unnoticed.
#[test]
fn only_the_named_settings_pages_are_longer_than_pulse_shows() {
    let long: Vec<String> = built_in()
        .pages
        .iter()
        .filter(|page| {
            [
                "options",
                "display",
                "window",
                "picture",
                "camera",
                "stereo",
                "hud",
                "game",
                "graphics",
                "resolution",
                "detail",
                "effects",
                "system",
                "audio",
                "controls",
                "buttons",
            ]
            .contains(&page.id.as_str())
        })
        .filter(|page| page.entries.len() > 8)
        .map(|page| page.id.clone())
        .collect();
    // CONTROLS is one too long only where the TOUCH CONTROLS row stands on it.
    assert_eq!(
        long,
        [
            "window", "hud", "detail", "effects", "audio", "controls", "buttons"
        ]
    );
}

/// The CHASE CAMERA row is offered where the original's far rig sinks its eye (Pulse, Pure),
/// directly under CAMERA VIEW, and dropped where it does not (HD, Omega, 2048).
#[test]
fn the_chase_camera_row_is_offered_only_where_the_originals_far_eye_sinks() {
    let settings_on_camera = |definition: &Definition| -> Vec<String> {
        definition
            .page("camera")
            .expect("camera page")
            .entries
            .iter()
            .filter_map(|entry| entry.setting().map(str::to_string))
            .collect()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, true),
        (oag_pure::TITLE, true),
        (oag_hd::TITLE, false),
        (oag_omega::TITLE, false),
        (oag_2048::TITLE, false),
    ] {
        let mut definition = built_in();
        definition.drop_unavailable_chase_camera(title);
        let settings = settings_on_camera(&definition);
        let view = settings
            .iter()
            .position(|s| s == "graphics.camera_view")
            .expect("CAMERA VIEW");
        assert_eq!(
            settings
                .get(view + 1)
                .is_some_and(|s| s == "graphics.chase_camera"),
            offered,
            "{}",
            title.name
        );
    }
}

#[test]
fn target_fps_offers_default_after_the_fixed_rates_and_shows_the_live_rate() {
    let definition = built_in();
    let page = definition.page("resolution").expect("resolution page");
    let values: Vec<(String, String)> = page
        .entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Choice {
                setting, values, ..
            } if setting == "graphics.target_fps" => Some(
                values
                    .iter()
                    .map(|v| (v.value.clone(), v.label.clone()))
                    .collect(),
            ),
            _ => None,
        })
        .expect("a TARGET FPS row");
    let names: Vec<&str> = values.iter().map(|(value, _)| value.as_str()).collect();
    assert_eq!(
        names,
        [
            "off", "original", "30", "60", "90", "100", "120", "144", "default"
        ]
    );
    assert!(
        values[8].1.eq_ignore_ascii_case("default"),
        "{}",
        values[8].1
    );

    let mut menu = Menu::new(definition);
    menu.relabel_choice("graphics.target_fps", "default", "DEFAULT (144)");
    let page = menu
        .definition()
        .page("resolution")
        .expect("resolution page");
    let labelled = page.entries.iter().any(|entry| match entry {
        Entry::Choice {
            setting, values, ..
        } if setting == "graphics.target_fps" => values
            .iter()
            .any(|v| v.value == "default" && v.label == "DEFAULT (144)"),
        _ => false,
    });
    assert!(labelled);
}

/// TARGET FPS offers `original` only where the title has a width throttle of its own (HD),
/// keeps every other value everywhere, and greys MINIMUM RESOLUTION while it is chosen.
#[test]
fn target_fps_offers_original_only_where_the_title_throttles_its_width() {
    let values = |definition: &Definition| -> Vec<String> {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter_map(|entry| match entry {
                oag_ui::menu::Entry::Choice {
                    setting, values, ..
                } if setting == "graphics.target_fps" => Some(values),
                _ => None,
            })
            .flat_map(|values| values.iter().map(|choice| choice.value.clone()))
            .collect()
    };
    let every = values(&built_in());
    assert!(every.iter().any(|value| value == "original"), "{every:?}");
    let without: Vec<String> = every
        .iter()
        .filter(|value| *value != "original")
        .cloned()
        .collect();
    for (title, offered) in [
        (oag_pulse::TITLE, &without),
        (oag_pure::TITLE, &without),
        (oag_hd::TITLE, &every),
        (oag_omega::TITLE, &without),
        (oag_2048::TITLE, &without),
    ] {
        let mut definition = built_in();
        definition.drop_unavailable_width_throttle(title);
        assert_eq!(&values(&definition), offered, "{}", title.name);
    }
    let floor = built_in()
        .pages
        .iter()
        .flat_map(|page| page.entries.iter())
        .find(|entry| entry.setting() == Some("graphics.minimum_resolution"))
        .and_then(|entry| entry.disabled_by().cloned())
        .expect("MINIMUM RESOLUTION is greyed by something");
    assert_eq!(floor.setting, "graphics.target_fps");
    assert!(
        floor
            .values
            .contains(&oag_ui::menu::Value::Text("original".to_string())),
        "{:?}",
        floor.values
    );
}

#[test]
fn frame_limit_ends_with_refresh_rate_and_shows_the_live_rate() {
    let mut menu = Menu::new(built_in());
    menu.relabel_choice("display.frame_limit", "refresh_rate", "REFRESH RATE (144)");
    let found = menu.definition().pages.iter().flat_map(|page| &page.entries).any(|entry| {
        matches!(entry, Entry::Choice { setting, values, .. }
            if setting == "display.frame_limit"
                && values.last().is_some_and(|v| v.value == "refresh_rate" && v.label == "REFRESH RATE (144)"))
    });
    assert!(found);
}

/// REFLECTION RESOLUTION is on the titles that draw the glass or sea target (HD, 2048, Omega)
/// whatever WATER says, and on Pulse and Pure only while WATER is `enhanced`, the one setting
/// that gives them a target (its planar reflection).
#[test]
fn the_reflection_resolution_row_follows_the_target_a_title_can_draw() {
    let row = "graphics.reflection_resolution";
    for (title, own_target) in [
        (oag_pulse::TITLE, false),
        (oag_pure::TITLE, false),
        (oag_hd::TITLE, true),
        (oag_omega::TITLE, true),
        (oag_2048::TITLE, true),
    ] {
        let mut definition = built_in();
        definition.drop_unavailable_reflection_resolution(title);
        let mut menu = Menu::new(definition);
        let shown = |menu: &mut Menu, water: &str| {
            menu.seed("graphics.water", &Value::Text(water.to_string()));
            oag_game::water_setting::offer_reflection_row(menu, title);
            menu.value_of(row).is_some()
        };
        assert_eq!(shown(&mut menu, "original"), own_target, "{}", title.name);
        assert_eq!(shown(&mut menu, "off"), own_target, "{}", title.name);
        // Every title here either has its own target or offers `enhanced`, so it can be shown.
        assert!(shown(&mut menu, "enhanced"), "{}", title.name);
        assert_eq!(shown(&mut menu, "original"), own_target, "{}", title.name);
    }
}

/// BLOOM is on every title (every one runs a glow of its own), and offers `reduced` only where
/// the chain has a form at half size: HD.
#[test]
fn the_bloom_row_offers_reduced_only_where_the_chain_has_a_reduced_form() {
    for (title, values) in [
        (oag_pulse::TITLE, &["original", "off"][..]),
        (oag_pure::TITLE, &["original", "off"]),
        (oag_2048::TITLE, &["original", "off"]),
        (oag_hd::TITLE, &["original", "reduced", "off"]),
        (oag_omega::TITLE, &["original", "off"]),
    ] {
        let mut definition = built_in();
        definition.drop_unavailable_reduced_bloom(title);
        let offered: Vec<&str> = definition
            .pages
            .iter()
            .flat_map(|page| &page.entries)
            .find_map(|entry| match entry {
                Entry::Choice {
                    setting, values, ..
                } if setting == "graphics.bloom" => {
                    Some(values.iter().map(|v| v.value.as_str()).collect())
                }
                _ => None,
            })
            .expect("the BLOOM row");
        assert_eq!(offered, values, "{}", title.name);
    }
}

/// GLOW OFFSET is offered only where the bloom is drawn off the picture, Pulse on PS2, and
/// the trim every boot and live rebuild runs drops it everywhere else.
#[test]
fn the_glow_offset_row_is_offered_on_pulse_ps2_alone() {
    use oag_title::Platform;
    for (title, platform, offered) in [
        (oag_pulse::TITLE, Platform::Ps2, true),
        (oag_pulse::TITLE, Platform::Psp, false),
        (oag_pure::TITLE, Platform::Psp, false),
        (oag_hd::TITLE, Platform::Ps3, false),
        (oag_2048::TITLE, Platform::Vita, false),
        (oag_omega::TITLE, Platform::Ps4, false),
    ] {
        let mut definition = built_in();
        oag_game::menu_tree::finish_definition(
            &mut definition,
            title,
            platform,
            &oag_ui::language::StringTable::default(),
            &|_| false,
        );
        assert_eq!(
            rows(&definition, "effects").contains(&"graphics.glow_offset".to_string()),
            offered,
            "{} on {platform:?}",
            title.name
        );
    }
}
