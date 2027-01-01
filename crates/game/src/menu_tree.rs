//! The menu tree a title shows with its mods: what a boot builds and what a live MODS
//! switch or LANGUAGE pick builds again, so the two cannot differ.

use anyhow::Result;
use oag_ui::menu;
use oag_ui::strings;

use crate::mods::{Listing, Mods};
use crate::settings;

/// The menu tree for `title` with `mods`' rows, the MODS page's listing and the mod
/// campaigns and tracks: what a boot builds and what a live rebuild builds
/// again. Logs what each mod did.
///
/// # Errors
///
/// The vanilla tree or the extras are wrong, which is a build defect.
pub fn mods_menu(
    mods: &Mods,
    language: Option<&str>,
    title: &'static oag_title::Title,
    platform: oag_assets::Platform,
    updated: bool,
) -> Result<(
    menu::Definition,
    Vec<Listing>,
    crate::campaign::custom::Installed,
)> {
    let built = mods.build(
        menu::BUILT_IN,
        language,
        Some(menu::For {
            title,
            platform,
            updated,
        }),
    )?;
    for line in &built.report {
        log::info!("{line}");
    }
    let mut definition = built.definition;
    let mut listing = built.listing;
    let installed = mods.installed_for(title, platform, &disc_probe());
    crate::campaign::custom::add_picker(
        &mut definition,
        &mut listing,
        &installed,
        title,
        &strings::project_table(language),
    );
    Ok((definition, listing, installed))
}

/// Whether a title's disc image (by [`oag_title::Title::slug`]) is on this machine: the same
/// survey a two-title race reads. Surveyed on the first question only, so a menu that asks
/// nothing (no campaign names another disc, no lender row) reads no image.
pub fn disc_probe() -> impl Fn(&str) -> bool {
    let discs = std::cell::OnceCell::new();
    move |slug: &str| {
        discs
            .get_or_init(|| {
                crate::launcher::distinct_titles(&crate::launcher::survey(
                    &oag_source::source::candidates(),
                ))
                .iter()
                .filter_map(|candidate| match &candidate.state {
                    oag_ui_screens::shell::launcher::State::Playable(title) => Some(title.slug()),
                    _ => None,
                })
                .collect::<Vec<_>>()
            })
            .iter()
            .any(|have| have == slug)
    }
}

/// Drops the TEXTURE DETAIL row on a PS2 disc: its textures author one level each, so no
/// preset moves anything (`docs/rendering/texture-level-per-title.md`, "What TEXTURE DETAIL
/// reaches").
pub fn trim_texture_detail_row(definition: &mut menu::Definition, platform: oag_assets::Platform) {
    if platform == oag_assets::Platform::Ps2 {
        definition.drop_settings(&["graphics.texture_detail"]);
    }
}

/// Drops the OPTIONS row that opens the AI PILOTS page: the pilot editor is hidden from
/// players, its page and wiring stay (`docs/architecture/menus.md`, "AI PILOTS: the axis
/// preview").
pub fn drop_pilots_row(definition: &mut menu::Definition) {
    definition.drop_submenus_to("pilots");
}

/// The title's trims of a tree [`mods_menu`] built: rows this title, platform or input
/// lacks, and the rows its own words rename. Boot and a live rebuild both run it, so a
/// rebuilt tree has the rows a booted one has.
pub fn finish_definition(
    definition: &mut menu::Definition,
    title: &'static oag_title::Title,
    platform: oag_assets::Platform,
    strings: &oag_ui::language::StringTable,
    present: &dyn Fn(&str) -> bool,
) {
    // A no-op on every title but Wipeout Pure and Wipeout Pulse, whose
    // race defaults declare no variant axis at all - see
    // `menu::Definition::drop_unavailable_race_variant`.
    definition.drop_unavailable_race_variant(title);
    // The BOOST ZOOM row exists where a ring can be borrowed: Pulse and Pure.
    definition.drop_unavailable_boost_zoom(title);
    // And the SCENE PRECISION row, where the scene stores encoded values: HD.
    definition.drop_unavailable_scene_precision(title);
    // And the CIRCUIT LIGHTING row, where the circuits are shaded from their own materials:
    // HD, 2048, Omega.
    definition.drop_unavailable_circuit_lighting(title);
    definition.drop_unavailable_reflection_resolution(title);
    definition.drop_unavailable_reduced_bloom(title);
    // And the GLOW OFFSET row, where the glow is drawn off the picture: Pulse PS2.
    definition.drop_unavailable_glow_offset(title, platform);
    definition.drop_unavailable_wingtip_contrails(title);
    // And the OWN SHIELD row, where the original draws a shield of its own look: HD, 2048, Omega.
    definition.drop_unavailable_own_shield(title);
    definition.drop_unavailable_chase_camera(title);
    definition.drop_unavailable_quake_fx(title);
    // And the OWN ROCKETS row, on the same titles.
    // And the HUD STYLE row, where the disc authors the list: HD and Omega.
    definition.drop_unavailable_hud_style(title);
    definition.adapt_stereo(title, strings);
    // And the DYNAMIC HUD row, where the options list it: Pulse.
    definition.drop_unavailable_dynamic_hud(title);
    definition.drop_unavailable_opponent_paint(title);
    definition.drop_unavailable_game_options(title);
    // And the PLAYER NAME and PLAYER TAG rows, where the title keeps them: see `oag_title::profile`.
    definition.drop_unavailable_player_rows(title);
    drop_pilots_row(definition);
    // And the TRAIL ORDER row, where the ribbon is the PSP preset: Pulse and Pure.
    definition.drop_unavailable_trail_order(title);
    definition.drop_unavailable_trail_length(title);
    // And the SCENERY SORT row, where the circuit is the PSP preset's: the same titles.
    definition.drop_unavailable_scenery_sort(title);
    // And the WEATHER row, where the weather is played: Pulse.
    definition.drop_unavailable_weather(title);
    // And the RUMBLE row's `original` value, where the original plays patterns: HD and Omega.
    definition.drop_unavailable_rumble_original(title);
    // And TARGET FPS's `original` value, where the title has a width throttle: HD.
    definition.drop_unavailable_width_throttle(title);
    // And the TEXTURE COMPRESSION row, unless the device lacks BC and samples ASTC; kept while
    // no device exists yet, and trimmed again once one does (`Stage::loading`).
    crate::texture_cache::trim_row(definition, crate::texture_cache::offered());
    // And the WATER row's borrowed laws, where the lender's disc is absent or is this title.
    crate::water_setting::trim_row(definition, title, present);
    // And the TEXTURE DETAIL row, where there is no finer level for it to reach.
    trim_texture_detail_row(definition, platform);
    // And the three rows the race box's own screens pick, on a title
    // that authors them - see `menu::Definition::drop_rows_picked_on_screen`.
    // A desktop serves every row and draws the selection screens; this also takes out
    // a row another host would have to name.
    definition.adapt_to_host(title, &menu::Support::desktop());
    // The campaign row as the title's original words it (`SINGLE PLAYER` on
    // Pure) - see `menu::Definition::rename_campaign_row`.
    definition.rename_campaign_row(title, strings);
    // And the MULTIPLAYER row where the title's own is worded differently (Pulse's
    // `MULTIPLAYER & SHARING`) - see `menu::Definition::rename_multiplayer_row`.
    definition.rename_multiplayer_row(title, strings);
    // And each row's help line as the disc words it (Pulse's `FE_HELP_RC`, `FE_HELP_RB`,
    // `FE_HELP_OPT`) - see `menu::Definition::help_from_disc`.
    definition.help_from_disc(title, strings);
    // A pinned row's word as the disc has it (SPEED CLASS's `Zone`).
    definition.relabel_from_disc(strings);
    // `auto` in the player's language; the other values are the setting's own
    // spellings.
    definition.relabel_choice_from(
        "audio.spatial_audio",
        "auto",
        strings,
        "OAG_AUDIO_SPATIAL_AUTO",
    );
    definition.relabel_choice_from(
        "graphics.target_fps",
        "original",
        strings,
        "OAG_GRAPHICS_TARGET_FPS_ORIGINAL",
    );
    definition.relabel_choice_from(
        "graphics.reflection_resolution",
        "auto",
        strings,
        "OAG_GRAPHICS_REFLECTION_AUTO",
    );
    // The row is only shown where `auto` means ASTC, so the label can say so.
    definition.relabel_choice_from(
        "graphics.texture_compression",
        "auto",
        strings,
        "OAG_GRAPHICS_TEXTURE_COMPRESSION_AUTO",
    );
    // A phone app is left, not quit - see `menu::Definition::drop_quit`.
    if oag_mobile::MOBILE {
        definition.drop_quit();
    }
    // A page has no monitor to pick and one present mode, and a desktop
    // has no canvas: see `settings::web`.
    if cfg!(target_arch = "wasm32") {
        definition.drop_settings(&settings::web::HIDDEN_ROWS);
        definition.drop_settings(&["display.window_size"]);
        // The browser's words for the two modes.
        definition.relabel_choice("display.window_mode", "borderless", "FULLSCREEN");
    } else {
        definition.drop_settings(&settings::web::WEB_ONLY_ROWS);
    }
    // A phone's window is the whole panel: its monitor, mode and size rows have no choice.
    definition.drop_settings(settings::platform::hidden_rows(oag_mobile::MOBILE));
    // Secondary-display minimap control is only offered on Android.
    if !cfg!(target_os = "android") {
        definition.drop_settings(&["display.second_screen"]);
    }
    // Only a touchscreen has an overlay to set up.
    if !crate::touch_controls::available() {
        definition.drop_touch_controls();
    }
}

/// The tree, listing and mod content a live rebuild starts from: the mods read again off
/// `bases` (the search path) with the mods `switches` turn off turned off, `mods_menu` for `language`, then the title's trims
/// with `strings`, the new language's own words. What a boot builds, bar the disc reads.
///
/// # Errors
///
/// The mods cannot be searched, or the vanilla tree is wrong ([`mods_menu`]).
pub fn rebuilt(
    bases: &[std::path::PathBuf],
    switches: &crate::settings::Mods,
    language: Option<&str>,
    title: &'static oag_title::Title,
    platform: oag_assets::Platform,
    updated: bool,
    strings: &oag_ui::language::StringTable,
) -> Result<(
    menu::Definition,
    Vec<Listing>,
    crate::campaign::custom::Installed,
    crate::mods::ForLoads,
)> {
    let loaded = Mods::load_from(bases, switches)?;
    let (mut definition, listing, installed) =
        mods_menu(&loaded, language, title, platform, updated)?;
    finish_definition(&mut definition, title, platform, strings, &disc_probe());
    Ok((definition, listing, installed, loaded.for_loads()))
}
