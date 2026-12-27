//! [`menu_page`] on its own: `--menu-page`'s picture, split out of
//! `capture.rs` once that file passed the 1,000-line rule -
//! `scripts/check-file-size.py`, which is the rule as a gate.

use super::preview_pass::PreviewRequest;
use anyhow::{Context, Result};
use oag_mesh_render::mesh_render::Anisotropy;

/// A draw's clip: its index in the flattened list, plus `(left, right)` in
/// screen space - what [`menu_page`] returns for the footer ticker and
/// `capture::run`'s own call site hands `Renderer::render` unchanged. Named
/// so the return type below reads rather than counting parentheses.
pub(super) type TickerClip = Option<(usize, f32, f32)>;

/// A Pulse picker's footer under `list`: the `Confirm`/`Back` legend and the
/// ticker frozen at `elapsed = 0.0`, as `MenuStage::picker_footer` draws them
/// live; `shown` is the prompts the screen shows ([`Prompts::of`]). Both in the `Default`
/// role, measured through `default_font`. Returns the ticker's clip.
pub(super) fn picker_footer(
    list: &mut Vec<oag_ui::frontend::Draw>,
    nav_legend: Option<&oag_ui_screens::campaign::footer::NavigationLegend>,
    shown: oag_ui_screens::campaign::footer::Prompts,
    ticker: Option<&oag_ui_screens::campaign::footer::TickerLayout>,
    strings: &oag_ui::language::StringTable,
    default_font: &oag_ui::font::Atlas,
    skin: &oag_ui::menu::Skin,
) -> TickerClip {
    let layout = ticker?;
    let tips = crate::records::ticker_tips(
        Some(layout),
        strings,
        &crate::records::load(),
        crate::records::TICKER_CAPTURE_SEED,
    );
    let faces = crate::prompts::footer_faces(skin);
    let measure = oag_ui_screens::shell::fonts::text_ink(default_font, skin.pens());
    if let Some(legend) = nav_legend {
        let mut legend_draws = legend.draw_prompts(&faces, shown);
        crate::campaign::drop_value_stamps(skin, &mut legend_draws);
        list.extend(skin.reach().placed(legend_draws));
    }
    let mut draw =
        oag_ui_screens::campaign::footer::ticker_draw(layout, 0.0, &tips, &faces, &measure)?;
    skin.reach().appended(std::slice::from_mut(&mut draw));
    let at = list.len();
    list.push(draw);
    let [x, _, width, _] = layout.viewport;
    Some((at, x, x + width))
}

/// What `--menu-picker-seconds` defaults to when absent: past every
/// `LeftLayer transition` the race box's two selection screens author
/// (measured at up to `0.5`s, `docs/ui/selection-screens.md`), so the
/// default capture reads exactly as it did before that flag existed.
const SETTLED_SECONDS: f32 = 1.0;

/// Draws one page of our own menus, with the source's own lists supplied.
///
/// The lists matter even for a still: a circuit row with nothing in it and one
/// showing this disc's twenty-four circuits are different pictures, and the
/// point of the flag is to look at the real one.
///
/// Returns the draw list alongside the footer ticker's own clip, when one is
/// on screen: `(index in the returned list, left, right)` in screen space -
/// what `capture::run`'s own call site hands `Renderer::render` so the
/// ticker's text is cut at its viewport's edges instead of overdrawing the
/// nav legend and running off the frame. Found by equality against the
/// ticker's own draw after the page's layers are flattened, the same
/// `position`-after-`flatten` idiom `MenuStage::render`'s own call site
/// uses for the Race Campaign's grid/cell screens - not a hand-tracked
/// index, which `flatten` would have been free to invalidate. `None` when
/// this page draws no ticker at all: no layout, no honest tip to show, or a
/// mid-transition capture, which skips the whole footer the way
/// `MenuStage::render`'s own gate does.
/// What [`menu_page`] draws a still from.
pub(super) struct MenuPageArgs<'a> {
    pub(super) settings: &'a crate::settings::Settings,
    pub(super) anisotropy: Anisotropy,
    /// Which title's own `[render_profiles.<key>]` the RENDER SCALE / UPSCALER
    /// / SHARPNESS / ANTI-ALIASING / MOTION BLUR rows read - see
    /// `crate::settings::menu_seeds` - and whose front end decides which RACE
    /// page rows exist at all. There is exactly one title open in a capture,
    /// the same as in a live session, so this is never a choice.
    pub(super) title: &'static oag_title::Title,
    /// The other half of that same row's key - see `crate::settings::profile_key`.
    pub(super) platform: oag_disc::Platform,
    pub(super) page: &'a str,
    pub(super) tracks: &'a [oag_raceplay::catalogue::Track],
    /// The circuits' own names, which label the TRACK rows.
    pub(super) circuit_names: &'a oag_ui::language::CircuitNames,
    pub(super) teams: &'a [oag_raceplay::catalogue::Team],
    pub(super) race_setup: &'a crate::boot::RaceSetup,
    pub(super) languages: &'a [oag_ui::language::Language],
    pub(super) strings: &'a oag_ui::language::StringTable,
    pub(super) music_discs: &'a oag_sound::MusicDiscs,
    /// The RECORDS page's own store, read the same read-only way
    /// `crate::race_capture::CaptureOptions::previous_best` is - see the call site in
    /// `capture.rs`. Taken rather than loaded in here so this function stays
    /// testable on a hand-built `Store` with no real `<config dir>` involved.
    pub(super) records: &'a oag_records::Store,
    pub(super) backdrop: Option<oag_ui::menu::Picture>,
    pub(super) skin: &'a oag_ui::menu::Skin,
    /// The width of a string in the face the entries are drawn in, which a
    /// horizontal strip needs and a column does not. The same face `skin`'s line
    /// height came off, for the same reason: a strip laid out with the wrong
    /// widths overlaps its own entries.
    pub(super) measure: &'a dyn Fn(&str) -> f32,
    /// The disc's own frame around the page - its clear colour and its rules.
    /// Read here rather than left out, because a captured page that is missing
    /// the frame the window draws is exactly the divergence this module exists
    /// to prevent.
    pub(super) frame: &'a oag_ui::menu::Frame,
    pub(super) phase: Option<f32>,
    /// Which modal prompt to draw over the page, if any - `--menu-prompt`. See
    /// [`prompt_draws`], and the block that calls it for why a prompt cannot
    /// otherwise appear on this path at all.
    pub(super) prompt: Option<&'a str>,
    /// The disc image path, `capture::Options::race`'s own `source` - `None`
    /// on the `--menu-page` leg with no race hand-off behind it at all.
    /// `prompt_draws`' only use is `tag-entry`/`tag-entry-typed`, which reads
    /// Pulse's own `TagInput` screens live off it - every other prompt kind
    /// ignores this.
    pub(super) source: Option<&'a str>,
    /// The front-end root's own `Confirm`/`Back` legend - `None` on a source
    /// whose root authors no `NavigationController` this build reads. See
    /// `crate::app::menu_stage::MenuStage::render`'s own call site for the
    /// identical draw this mirrors.
    pub(super) nav_legend: Option<&'a oag_ui_screens::campaign::footer::NavigationLegend>,
    /// The `Default`-role face `nav_legend`'s own word half draws through.
    pub(super) default_measure: &'a dyn Fn(&str) -> f32,
    /// The widths the reset prompt's rectangle is laid out from, by widget face and scale.
    pub(super) prompt_ink: &'a dyn Fn(&str, &str, f32) -> f32,
    /// The footer's own scrolling tip ticker layout - `None` on a source
    /// whose front-end root authors no `TextInfoIsAlwaysLast` viewport
    /// (every title but Pulse today). See
    /// `crate::app::menu_stage::MenuStage::render`'s own call site for the
    /// identical draw this mirrors, at a frozen `elapsed` of `0.0` since a
    /// still has no clock of its own to animate the scroll with.
    pub(super) ticker: Option<&'a oag_ui_screens::campaign::footer::TickerLayout>,
    /// This source's own honest tip rotation, off `records` - see
    /// `crate::records::ticker_tips`'s own doc.
    pub(super) ticker_tips: &'a [String],
}

/// The TRACK rows' choices: the circuit's own name, as the live menus label them
/// ([`oag_raceplay::catalogue::label`]).
fn track_choices(
    tracks: &[oag_raceplay::catalogue::Track],
    names: &oag_ui::language::CircuitNames,
    strings: &oag_ui::language::StringTable,
    (title, raced): (&oag_title::Title, oag_raceplay::campaign::unlock::Raced<'_>),
) -> Vec<oag_ui::menu::Choice> {
    let label = |track| oag_raceplay::catalogue::label(track, names, strings, tracks);
    let named = tracks.iter().map(|track| (track, label(track)));
    crate::track_rows::choices(title, named, raced, strings)
}

/// The page a still's marquee reads once the renderer's faces are up.
pub(super) struct Still {
    menu: oag_ui::menu::Menu,
    /// How many draws at the front of the list are the page's own, what the live stage hands its
    /// marquee before it adds the footer and any prompt.
    rows: usize,
}

impl Still {
    /// Runs the live stage's marquee over the page's draws in `list`, with the focused row held for
    /// `elapsed` seconds, and hands the renderer its clips.
    pub(super) fn marquee(
        self,
        list: &mut Vec<oag_ui::frontend::Draw>,
        renderer: &mut crate::render::Renderer,
        skin: &oag_ui::menu::Skin,
        frame: &oag_ui::menu::Frame,
        plain: &dyn Fn(&str) -> f32,
        elapsed: f32,
    ) {
        let footer = list.split_off(self.rows);
        let (mut page, clips) = oag_ui_screens::marquee::apply_page(
            std::mem::take(list),
            &self.menu,
            skin,
            frame,
            &|role, text| renderer.text_width(role, text),
            plain,
            elapsed,
        );
        page.extend(footer);
        *list = page;
        renderer.set_clips(clips);
    }
}

pub(super) fn menu_page(
    args: MenuPageArgs<'_>,
) -> Result<(Vec<oag_ui::frontend::Draw>, TickerClip, Option<Still>)> {
    let MenuPageArgs {
        settings,
        anisotropy,
        title,
        platform,
        page,
        tracks,
        circuit_names,
        teams,
        race_setup,
        languages,
        strings,
        music_discs,
        records,
        backdrop,
        skin,
        measure,
        frame,
        phase,
        prompt,
        source,
        nav_legend,
        default_measure,
        prompt_ink,
        ticker,
        ticker_tips,
    } = args;

    // `page:ROW` puts the cursor on the row with that id once the page is open
    // (`--menu-page main:records`), which is how a revealing strip is looked at with
    // each of its rows in focus.
    let (page, focus) = match page.split_once(':') {
        Some((page, row)) => (page, Some(row)),
        None => (page, None),
    };
    let loaded = crate::mods::Mods::load(&settings.mods)?;
    let built = loaded
        .build_with_strings(
            oag_ui::menu::BUILT_IN,
            strings,
            Some(oag_ui::menu::For {
                title,
                platform,
                updated: false,
            }),
        )
        .context("building the menu definition")?;
    let mut mods = built.listing;
    let mut definition = built.definition;
    // The same two trims `crate::prepare` makes before a live menu opens, so
    // a captured RACE page has the rows a player's has.
    definition.drop_unavailable_race_variant(title);
    definition.adapt_to_host(title, &oag_ui::menu::Support::desktop());
    crate::menu_tree::drop_pilots_row(&mut definition);
    definition.drop_unavailable_trail_order(title);
    definition.drop_unavailable_scene_precision(title);
    definition.drop_unavailable_circuit_lighting(title);
    definition.drop_unavailable_reflection_resolution(title);
    definition.drop_unavailable_reduced_bloom(title);
    definition.drop_unavailable_glow_offset(title, platform);
    crate::texture_cache::trim_row(&mut definition, crate::texture_cache::offered());
    definition.drop_unavailable_scenery_sort(title);
    definition.drop_unavailable_trail_length(title);
    definition.drop_unavailable_weather(title);
    definition.drop_unavailable_rumble_original(title);
    definition.drop_unavailable_width_throttle(title);
    crate::water_setting::trim_row(&mut definition, title, &crate::menu_tree::disc_probe());
    definition.drop_unavailable_dynamic_hud(title);
    definition.drop_unavailable_opponent_paint(title);
    definition.adapt_stereo(title, strings);
    definition.drop_unavailable_game_options(title);
    crate::menu_tree::trim_texture_detail_row(&mut definition, platform);
    definition.rename_campaign_row(title, strings);
    definition.rename_multiplayer_row(title, strings);
    definition.help_from_disc(title, strings);
    definition.relabel_pins(strings);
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
    // A mod campaign's picker, as `crate::prepare` adds it; a cross-disc one
    // is kept here, since a still never races it.
    let installed = loaded.installed_for(title, platform, &|_| true);
    crate::campaign::custom::add_picker(&mut definition, &mut mods, &installed, title, strings);
    let disc_screen = super::disc_screen_page::spec(title, page);
    if let Some(spec) = disc_screen {
        let source = source.context("a disc screen needs the disc it is read off")?;
        let own = definition.pages.len();
        definition.pages.push(super::disc_screen_page::page(
            title, spec, source, strings, own,
        )?);
    }
    if definition.page(page).is_none() {
        anyhow::bail!(
            "no menu page named {page:?}; this definition has {}",
            definition
                .pages
                .iter()
                .map(|p| format!("{:?}", p.id))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    // The MUSIC page: a still waits for the survey and the other discs' scan, so it shows what
    // a player would see once they have landed.
    music_discs.wait_surveyed();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while music_discs.pool().scanning_discs() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    crate::music_pool::expand(&mut definition, music_discs.pool(), strings);
    crate::mods::expand(
        &mut definition,
        &mods,
        strings,
        crate::mods::name_room(skin),
    );
    oag_ui_screens::licences::expand(&mut definition);
    let mut model = oag_ui::menu::Menu::new(definition);
    let mode = oag_race::Mode::from_name(&settings.race.mode).unwrap_or_default();
    let offered: Vec<_> = (tracks.iter())
        .filter(|track| crate::title_lists::offers_circuit(title, mode, track))
        .cloned()
        .collect();
    let class = &settings.race.class;
    let raced = oag_raceplay::campaign::unlock::Raced { mode, class };
    let track_choices = track_choices(&offered, circuit_names, strings, (title, raced));
    let circuit = crate::class_names::circuit_of(&offered, &settings.race.track);
    race_sources::supply(
        &mut model,
        title,
        (&track_choices, circuit),
        teams,
        race_setup,
        strings,
        settings,
    );
    let modes = oag_ui::menu::mode_choices(strings, &race_setup.modes(title));
    let union = query_sources::supply(
        &mut model,
        title,
        &track_choices,
        teams,
        settings,
        strings,
        &modes,
    );
    model.supply(
        oag_ui::menu::ValueSource::Mods,
        &crate::mods::choices(&mods, strings, crate::mods::name_room(skin)),
    );
    model.supply(
        oag_ui::menu::ValueSource::Languages,
        &languages
            .iter()
            .map(|language| oag_ui::menu::Choice::labelled(&language.name, &language.native_name))
            .collect::<Vec<_>>(),
    );
    // No monitor either, so the size rows hold `native` and the saved sizes only.
    let (window_sizes, fullscreen_resolutions) =
        crate::settings::platform::size_choices(None, &settings.display);
    model.supply(
        oag_ui::menu::ValueSource::WindowSizes,
        &window_sizes
            .iter()
            .map(oag_ui::menu::Choice::plain)
            .collect::<Vec<_>>(),
    );
    model.supply(
        oag_ui::menu::ValueSource::FullscreenResolutions,
        &fullscreen_resolutions
            .iter()
            .map(oag_ui::menu::Choice::plain)
            .collect::<Vec<_>>(),
    );
    // No window here, so no screens to enumerate: the list is `default` plus
    // whatever the settings already name. That is enough for the row to draw
    // the player's own value, which is all `--menu-page` is for, and it does
    // not invent a monitor this machine may not have.
    model.supply(
        oag_ui::menu::ValueSource::Monitors,
        &oag_display::display::Monitor::offered(
            &settings
                .display
                .monitor
                .name()
                .map(ToString::to_string)
                .into_iter()
                .collect::<Vec<_>>(),
        )
        .into_iter()
        .map(oag_ui::menu::Choice::plain)
        .collect::<Vec<_>>(),
    );
    // The same treatment, and for a closer reason than it looks: enumerating
    // adapters here would work, but with no surface to be compatible with it
    // would list ones the window's own row would have dropped. A page drawn to
    // show a player their settings should not offer a wider choice than the
    // page they can actually use.
    model.supply(
        oag_ui::menu::ValueSource::Renderers,
        &oag_display::display::Renderer::offered(
            &settings
                .graphics
                .renderer
                .name()
                .map(ToString::to_string)
                .into_iter()
                .collect::<Vec<_>>(),
        )
        .into_iter()
        .map(oag_ui::menu::Choice::plain)
        .collect::<Vec<_>>(),
    );
    model.supply(
        oag_ui::menu::ValueSource::MsaaLevels,
        &crate::settings::msaa_choices(),
    );
    // The same list the live menus offer, this machine's own `shaders/`
    // directory included - a still of the GRAPHICS page should show the row a
    // player would actually see.
    let screen_filters = crate::screen::Catalogue::load(crate::screen::Catalogue::directory());
    model.supply(
        oag_ui::menu::ValueSource::ScreenFilters,
        &screen_filters.choices(),
    );
    // Straight off the boot survey, not off the settings file, and that is
    // the difference from the two rows above: what a player may choose here
    // depends on which discs they own rather than on what they last picked, so
    // a still drawn from the file alone would show a row that is always
    // usable. Empty draws it unusable, which is what most machines would see.
    // The survey runs on a worker; a still waits for its answer.
    music_discs.wait_surveyed();
    model.supply(
        oag_ui::menu::ValueSource::MusicSources,
        &if music_discs.both() {
            oag_sound::MusicSource::ALL
                .iter()
                .map(|source| oag_ui::menu::Choice::plain(source.name()))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        },
    );
    // Seeded after supplying, and from the same list the live menus use, so
    // what the flag draws is what a player would see rather than whatever each
    // row's list happened to start on.
    //
    // No `Menu::in_effect` to go with it, deliberately: the RENDERER row's
    // restart note is the gap between the settings file and a *running* game,
    // and there is no running game here - this path makes a device of its own to
    // draw one frame with. Supplying the settings value would draw a note that
    // is silent by construction; supplying this capture's adapter would say a
    // player had changed something they have not touched.
    for (key, value) in crate::settings::mod_settings::seeds(&settings.mod_settings) {
        model.seed(&key, &value);
    }
    for (key, value) in crate::settings::menu_seeds(settings, anisotropy, title, platform) {
        model.seed(key, &value);
    }
    // After the seed, which is what puts the saved circuit on a mod page's TRACK row.
    crate::class_names::name_union_rows(&mut model, &union, strings, |name, id| {
        let track = offered.iter().find(|track| track.id == id)?;
        (name == title.name).then(|| (title, track.location.clone()))
    });
    crate::settings::supply_reset(&mut model, title, platform, strings);
    crate::screen::offer_strength_row(&mut model, &screen_filters);
    crate::water_setting::offer_reflection_row(&mut model, title);
    // The AI PILOTS page's own three sources. Read off the player's real
    // pilot directory rather than invented, for the reason the circuits above
    // are read off the disc: a `PILOT` row showing nothing and one showing
    // this machine's five are different pictures, and looking at the real one
    // is what the flag is for. A machine with no directory yet still gets the
    // four built-ins, which is `Roster::built_in`'s job and not a fallback
    // here.
    let roster =
        oag_raceplay::pilots::load().unwrap_or_else(|_| oag_raceplay::pilots::Roster::built_in());
    model.supply(
        oag_ui::menu::ValueSource::Pilots,
        &roster
            .entries()
            .iter()
            .map(|entry| {
                let label = if entry.from_file {
                    entry.name.clone()
                } else {
                    format!("{} (built-in)", entry.name)
                };
                oag_ui::menu::Choice::labelled(&entry.name, label)
            })
            .collect::<Vec<_>>(),
    );
    model.supply(
        oag_ui::menu::ValueSource::PilotAxes,
        &oag_raceplay::pilots::AXES
            .iter()
            .map(|(name, _)| oag_ui::menu::Choice::plain(*name))
            .collect::<Vec<_>>(),
    );
    // `LOW`/`HIGH` are resupplied off whichever pilot and axis the other two
    // rows land on, which needs a live session; a still shows the first
    // pilot's first axis, which is what opening the page shows too.
    let bounds = roster
        .entries()
        .first()
        .map(|entry| oag_raceplay::pilots::AXES[0].1(&entry.pilot));
    for (source, value) in [
        (
            oag_ui::menu::ValueSource::PilotAxisLow,
            bounds.map(|b| b.low),
        ),
        (
            oag_ui::menu::ValueSource::PilotAxisHigh,
            bounds.map(|b| b.high),
        ),
    ] {
        model.supply(
            source,
            &value
                .map(|number| vec![oag_ui::menu::Choice::plain(format!("{number}"))])
                .unwrap_or_default(),
        );
    }
    model.open(page);
    model.set_reveal_attached(title.main_menu.attached == oag_title::Attached::Revealed);
    // On the mod detail page the suffix is a mod id (`--menu-page mod_detail:example.garage`):
    // what a still needs to choose is which mod it is on.
    if page == crate::mods::DETAIL
        && let Some(id) = focus
    {
        anyhow::ensure!(
            model.seed(
                crate::mods::SELECTED,
                &oag_ui::menu::Value::Text(id.to_string())
            ),
            "no mod {id:?} is listed"
        );
    } else if let Some(row) = focus
        && !model.focus_row(row)
    {
        anyhow::bail!("page {page:?} has no row with id {row:?}");
    }
    // The ENABLED row for whichever mod the MOD row now holds, as the live page has it.
    crate::mods::resupply_switch(&mut model, &mods, strings);
    // A still shows the page at rest, not the tick it arrived on - see
    // `Menu::settle` for what the arrival tick would otherwise draw.
    model.settle();
    // The same window the live menus use, so a captured page scrolls where a
    // played one does rather than where a default happened to put it - the
    // AI PILOTS page's own reservation included, off the page just opened
    // rather than a live `AXIS` value. See `pilots::page_reserves_axis_preview`.
    let reserve_note = oag_raceplay::pilots::page_reserves_axis_preview(model.page())
        || model.reserves_unavailable_note();
    model.set_visible_rows(oag_ui::menu::visible_rows(skin, frame, reserve_note));
    model.set_lines_below(crate::mods::table_for(&model, &mods, strings).map_or(0, |t| t.len()));
    // The file's own table, not the built-in default: a settings file that
    // rebound a key should show that key here too. See
    // `crate::settings::Controls::live_bindings`.
    let bindings = settings.controls.live_bindings();
    let layers = oag_ui::menu::draw_list(
        &model,
        skin,
        &|button| bindings.names_for(button),
        measure,
        backdrop,
        frame,
        // `--menu-page` builds this `Menu` from scratch with no `Session`
        // behind it, so there is never a parked race to show through - see
        // `oag_ui::menu::draw_list`'s own doc for the parameter.
        false,
    );
    // What the `AXIS` row currently means, read live off `model`'s own rows -
    // `None` off any page but AI PILOTS. The one function the live session
    // draws this line through too; see `oag_raceplay::pilots::axis_preview_for`'s
    // own doc.
    let axis_preview = oag_raceplay::pilots::axis_preview_for(&model, Some(strings));
    // The legend's own draw list - empty on a source with none. **`Back`
    // never shows here**: `model.open(page)` above replaces the stack
    // outright rather than walking to it (`Menu::open`'s own doc - "a page
    // reached this way was not reached through anything"), so
    // `model.depth()` is always `1` regardless of which page was named.
    // See `crate::app::menu_stage::MenuStage::render`'s own call site,
    // which this mirrors, for the live session's own gate.
    let mut nav_legend_draws: Vec<oag_ui::frontend::Draw> =
        nav_legend.map_or_else(Vec::new, |legend| {
            legend.draw_gated(
                &crate::prompts::footer_faces(skin),
                model.depth() > 1 || disc_screen.is_some_and(|spec| spec.back),
            )
        });
    // The reset prompt, as the live footer draws it (`MenuStage::footer_overlay`).
    nav_legend_draws.extend(
        crate::prompts::reset_prompt(
            &model,
            nav_legend,
            &crate::prompts::footer_faces(skin),
            &|button| settings.controls.live_bindings().names_for(button),
            prompt_ink,
            skin.space().size.0,
            &frame.mark_rects(),
        )
        .map(|(draws, _)| draws)
        .unwrap_or_default(),
    );
    crate::campaign::drop_value_stamps(skin, &mut nav_legend_draws);
    skin.reach().appended(&mut nav_legend_draws);
    // The footer's own scrolling tip ticker, frozen at `elapsed = 0.0` - a
    // still has no clock of its own to animate the scroll with, so this
    // shows whichever tip the rotation starts on rather than one mid-scroll.
    // `default_measure`: the ticker draws in the `Default` role, as the live
    // stage's does (`MenuStage::ticker_overlay`).
    let ticker_draw: Option<oag_ui::frontend::Draw> = ticker.and_then(|layout| {
        oag_ui_screens::campaign::footer::ticker_draw(
            layout,
            0.0,
            ticker_tips,
            &oag_ui_screens::picker::FaceScales::default(),
            default_measure,
        )
    });
    let ticker_draw = ticker_draw.map(|mut draw| {
        skin.reach().appended(std::slice::from_mut(&mut draw));
        draw
    });
    let ticker_draws: Vec<oag_ui::frontend::Draw> = ticker_draw.clone().into_iter().collect();
    // The ticker's own clip window, `(left, right)` in screen space - see
    // this function's own doc. Resolved against `list` after every draw is
    // in it, the same `position`-by-equality idiom `MenuStage::render`'s own
    // call site uses, rather than a hand-tracked index a later `extend`
    // could silently invalidate.
    let ticker_clip = |list: &[oag_ui::frontend::Draw]| {
        let draw = ticker_draw.as_ref()?;
        let index = list.iter().position(|d| d == draw)?;
        let [x, _, width, _] = ticker?.viewport;
        Some((index, x, x + width))
    };

    // A modal prompt over the page, when one was asked for.
    //
    // **The only way to look at one headlessly.** `--menu-page` runs no clock
    // and calls no `Menu::update`, so a prompt - which exists precisely
    // because a row was activated - can never appear here by itself. Without
    // this flag the on-screen keyboard's layout is reviewable only by playing
    // the game on a machine with a display, and this project's own rule is to
    // judge a screen by looking at it. The models are the live ones
    // (`oag_ui_screens::prompt`) and the labels come from the same lookup the live
    // path resolves them with (`session::pilot_editor` for rename/delete,
    // `crate::rebind::prompt` for `binding`), so what this draws is what a
    // player sees rather than a mock-up of it.
    if let Some(kind) = prompt {
        // `binding` names a button, not a pilot: the CONTROLS page's own
        // key-capture prompt names whichever button a `binding` row's
        // confirm press would be capturing for, off the page this capture
        // already opened - the first one on it, if there is one, since a
        // still has no selected row to prefer over another. `CIRCLE` covers
        // a page with none, which the built-in CONTROLS page never is but a
        // `--menu` override in principle could be.
        let name = if kind == "binding" {
            model
                .page()
                .entries
                .iter()
                .find_map(|entry| match entry {
                    oag_ui::menu::Entry::Binding { button, .. } => {
                        Some(button.to_string().to_ascii_uppercase())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| "CIRCLE".to_string())
        } else {
            roster
                .entries()
                .first()
                .map_or_else(|| "winston".to_string(), |entry| entry.name.clone())
        };
        let mut list = layers.flatten();
        let rows = list.len();
        if let Some(text) = &axis_preview {
            list.push(oag_ui_screens::prompt::axis_preview_draw(
                &model, skin, text,
            ));
        }
        list.extend(records_draws(
            &model,
            Look {
                skin,
                frame_ink: frame.ink,
            },
            title,
            tracks,
            records,
            &mods,
            strings,
        ));
        list.extend(nav_legend_draws);
        list.extend(ticker_draws);
        let clip = ticker_clip(&list);
        let back = crate::prompts::roles(
            title,
            platform,
            settings.controls.menu_back_value(),
            oag_gameplay::input::Button::Triangle,
        )
        .back;
        let mut over = prompt_draws(kind, &name, &settings.player, strings, skin, source, back)?;
        for draw in &mut over {
            skin.reach().content(draw);
        }
        list.extend(over);
        return Ok((list, clip, Some(Still { menu: model, rows })));
    }
    let Some(phase) = phase else {
        let mut list = layers.flatten();
        let rows = list.len();
        if let Some(text) = &axis_preview {
            list.push(oag_ui_screens::prompt::axis_preview_draw(
                &model, skin, text,
            ));
        }
        list.extend(records_draws(
            &model,
            Look {
                skin,
                frame_ink: frame.ink,
            },
            title,
            tracks,
            records,
            &mods,
            strings,
        ));
        list.extend(nav_legend_draws);
        list.extend(ticker_draws);
        let clip = ticker_clip(&list);
        return Ok((list, clip, Some(Still { menu: model, rows })));
    };
    // The same arithmetic the live stage runs, through the same easing, so what
    // this draws is a frame of the real transition rather than a picture of one.
    // No axis-preview line and no records table here, matching
    // `MenuStage::render`'s own gate: the row list is a zoomed, mid-tween
    // picture at this point, and both are positioned against the still one.
    let shape = oag_ui::menu::Transition::default();
    let mut tween = oag_ui::anim::Tween::new(1.0);
    tween.advance(phase.clamp(0.0, 1.0));
    let (_, arriving) = shape.poses(&tween, 0.0, oag_ui::menu::Step::Forward, skin.page_zoom());
    Ok((
        layers
            .zoomed(shape.origin, arriving.scale, arriving.alpha)
            .flatten(),
        None,
        None,
    ))
}

/// One prompt's draws, for `--menu-prompt`.
///
/// **Every label goes through `strings` here too**, which is the half of this
/// that is not merely convenience: the live path resolves them in
/// `session::pilot_editor` for the pilot-editor prompts and in
/// `crate::rebind::prompt` for `binding` (called from `session::draw`, which
/// has no pure lookup of its own to duplicate), so a capture that spelled its
/// own English would be the one place a translation could silently fail to
/// show. `name` is the pilot a rename or delete confirm is about, or the
/// button a `binding` capture is waiting on - both taken from the real data
/// by the caller rather than invented here.
///
/// # Errors
///
/// If `kind` is not one of the prompts this flag knows, or - `tag-entry`/
/// `tag-entry-typed` only - if `source` is `None` or its disc does not carry
/// Pulse's own `TagInput` screens intact. Every other kind ignores `source`
/// entirely.
fn prompt_draws(
    kind: &str,
    name: &str,
    player: &oag_ui_screens::player::Player,

    strings: &oag_ui::language::StringTable,
    skin: &oag_ui::menu::Skin,
    source: Option<&str>,
    back: oag_gameplay::input::Button,
) -> Result<Vec<oag_ui::frontend::Draw>> {
    let say = |id: &str, english: &str| strings.get_or_fallback(id, english).to_string();
    let say_of = |id: &str, english: &str| strings.get_or_fallback(id, english).replace("%s", name);
    // A typing prompt's way out for a finger, as `Session::tick_prompt` sets it.
    let way_out = if crate::touch_controls::available() {
        say("OAG_MENU_BACK", "BACK")
    } else {
        String::new()
    };
    match kind {
        "tag-entry" | "tag-entry-typed" => {
            let source = source.context("tag-entry needs a --race source open")?;
            let mut tag_entry = pulse_tag_entry(
                source,
                "Name",
                oag_ui_screens::tag_entry::Labels {
                    title: say("OAG_PILOT_RENAME_TITLE", "RENAME PILOT"),
                    confirm: say("OAG_KEYBOARD_ACCEPT", "OK"),
                    hint: oag_ui_screens::prompt::hints::tag_entry_hint(Some(strings), back),
                },
                oag_ui_screens::prompt::accepts,
                name,
            )?;
            if kind == "tag-entry-typed" {
                // A few glyph changes past what `name` opened on, so a
                // before/after pair actually differs - the same reason
                // `rename-note` exists beside `rename` above.
                for edit in [
                    oag_ui_screens::prompt::Edit::Type('z'),
                    oag_ui_screens::prompt::Edit::Type('9'),
                    oag_ui_screens::prompt::Edit::Delete,
                    oag_ui_screens::prompt::Edit::Type('-'),
                ] {
                    tag_entry.edit(edit);
                }
            }
            Ok(tag_entry.draw(skin))
        }
        // The first-run name and tag entries and the OPTIONS rows' prompts
        // (`session::player_name`): Pulse's own row where the source is Pulse, the grid
        // otherwise (`player-name-grid`, the shape every other title gets).
        "player-name" | "player-tag" => {
            let source = source.context("player-name needs a --race source open")?;
            let (widget, id, english, accepts): (_, _, _, fn(char) -> bool) =
                if kind == "player-name" {
                    (
                        "Name",
                        "OAG_PLAYER_NAME_TITLE",
                        "ENTER YOUR NAME",
                        oag_ui_screens::player::allowed,
                    )
                } else {
                    (
                        "Tag",
                        "OAG_PLAYER_TAG_TITLE",
                        "ENTER YOUR TAG",
                        oag_ui_screens::player::allowed_in_tag,
                    )
                };
            let mut tag_entry = pulse_tag_entry(
                source,
                widget,
                oag_ui_screens::tag_entry::Labels {
                    title: say(id, english),
                    confirm: say("OAG_KEYBOARD_ACCEPT", "OK"),
                    hint: oag_ui_screens::prompt::hints::tag_entry_hint(Some(strings), back),
                },
                accepts,
                if kind == "player-name" {
                    &player.name
                } else {
                    &player.tag
                },
            )?;
            tag_entry.set_back_word(&way_out);
            Ok(tag_entry.draw(skin))
        }
        "player-name-grid" | "player-tag-grid" => {
            let (id, english, keys, limit) = if kind == "player-name-grid" {
                (
                    "OAG_PLAYER_NAME_TITLE",
                    "ENTER YOUR NAME",
                    oag_ui_screens::player::NAME_KEYS,
                    oag_ui_screens::player::MAX_NAME,
                )
            } else {
                (
                    "OAG_PLAYER_TAG_TITLE",
                    "ENTER YOUR TAG",
                    oag_ui_screens::player::TAG_KEYS,
                    oag_ui_screens::player::MAX_TAG,
                )
            };
            let mut keyboard = oag_ui_screens::prompt::Keyboard::with_keys(
                oag_ui_screens::prompt::Labels {
                    title: say(id, english),
                    delete: say("OAG_KEYBOARD_DELETE", "DEL"),
                    accept: say("OAG_KEYBOARD_ACCEPT", "OK"),
                    hint: oag_ui_screens::prompt::hints::keyboard_hint(Some(strings), back),
                },
                if kind == "player-name-grid" {
                    &player.name
                } else {
                    &player.tag
                },
                limit,
                keys,
            );
            keyboard.set_back_word(&way_out);
            Ok(keyboard.draw(skin))
        }
        "rename" | "rename-note" => {
            let mut keyboard = oag_ui_screens::prompt::Keyboard::new(
                oag_ui_screens::prompt::Labels {
                    title: say("OAG_PILOT_RENAME_TITLE", "RENAME PILOT"),
                    delete: say("OAG_KEYBOARD_DELETE", "DEL"),
                    accept: say("OAG_KEYBOARD_ACCEPT", "OK"),
                    hint: oag_ui_screens::prompt::hints::keyboard_hint(Some(strings), back),
                },
                name,
                oag_raceplay::pilots::MAX_NAME,
            );
            if kind == "rename-note" {
                // The note is the live path's own, set every keystroke from
                // what the text *means*; a still cannot type, so this is the
                // one place it has to be asked for.
                keyboard.set_note(Some(say_of(
                    "OAG_PILOT_RENAME_SHADOWS",
                    "%s IS BUILT IN: A FILE OF THAT NAME REPLACES IT",
                )));
            }
            keyboard.set_back_word(&way_out);
            Ok(keyboard.draw(skin))
        }
        // The longest message either prompt draws, which is exactly why it is
        // worth a flag of its own: the built-in-restore sentence is the whole
        // reason delete asks, and whether it fits is a question for a
        // screenshot rather than for arithmetic.
        "delete" | "delete-built-in" => {
            let message = if kind == "delete-built-in" {
                say_of(
                    "OAG_PILOT_DELETE_BUILT_IN",
                    "%s IS BUILT IN AND YOUR FILE REPLACES IT. \
                     DELETING THE FILE RESTORES THE BUILT-IN INSTEAD OF REMOVING %s.",
                )
            } else {
                say_of("OAG_PILOT_DELETE_ASK", "DELETE %s? THIS CANNOT BE UNDONE.")
            };
            Ok(
                oag_ui_screens::prompt::Confirm::new(oag_ui_screens::prompt::ConfirmLabels {
                    title: say("OAG_PILOT_DELETE_TITLE", "DELETE PILOT"),
                    message,
                    yes: say("OAG_PILOT_DELETE_YES", "DELETE"),
                    no: say("OAG_PILOT_DELETE_NO", "KEEP"),
                })
                .draw(skin),
            )
        }
        // The CONTROLS page's key-capture prompt - `oag_ui_screens::prompt::
        // message_draw` is the same function `MenuStage::render` calls in
        // the binary, off `Session::awaiting_binding`, so this and a live
        // capture cannot draw two different pictures for the same state.
        // See `docs/architecture/menus.md`'s Rebinding section.
        "binding" => Ok(oag_ui_screens::prompt::message_draw(
            skin,
            &say_of(
                "OAG_BINDING_CAPTURE_PROMPT",
                "PRESS A KEY FOR %s - ESCAPE CANCELS",
            ),
        )),
        other => anyhow::bail!(
            "no prompt named {other:?}; this build has rename, rename-note, delete, \
             delete-built-in, binding, tag-entry, player-name, player-tag, \
             player-name-grid, player-tag-grid"
        ),
    }
}

/// Pulse's own `<TagInput name="{widget}">` row, read live off `source`.
fn pulse_tag_entry(
    source: &str,
    widget: &str,
    labels: oag_ui_screens::tag_entry::Labels,
    accepts: impl Fn(char) -> bool,
    text: &str,
) -> Result<oag_ui_screens::tag_entry::TagEntry> {
    let mut archives = oag_pulse::open(source).context("this source is not Pulse's own")?;
    let title = oag_pulse::TITLE;
    let (root, screens) =
        oag_ui_screens::tag_entry::Rows::sources(title).map_err(anyhow::Error::msg)?;
    let root = archives
        .read_name(root)
        .context("no front-end root on this disc")?;
    let screens = archives
        .read_hash(screens)
        .context("no TagInput screens entry on this disc")?;
    oag_ui_screens::tag_entry::Rows::parse(title, &root, &screens)
        .and_then(|rows| rows.row(widget, text, labels, accepts))
        .map_err(anyhow::Error::msg)
}

/// Whether a `--menu-page` name asks for the shared two-person ship page
/// (`Team SelectionSplit`) rather than one player's.
#[must_use]
pub(super) fn is_split_ship(page: &str) -> bool {
    matches!(page, "ship-select-split" | "ship_select_split")
}

/// Which selection screen a `--menu-page` name asks for, if either.
#[must_use]
pub(super) fn picker_kind(page: &str) -> Option<oag_ui_screens::picker::Kind> {
    match page {
        "track-select" | "track_select" => Some(oag_ui_screens::picker::Kind::Track),
        "ship-select" | "ship_select" | "ship-select-split" | "ship_select_split" => {
            Some(oag_ui_screens::picker::Kind::Ship)
        }
        _ => None,
    }
}

/// Draws one of the race box's selection screens on the settings' own
/// selection, the same way the live session opens it - see
/// `session::picker` for the flow this is the still of.
///
/// Every list is the source's: the circuits and teams off its definition,
/// the labels off its string table, the ratings off each team's own `<FE>`
/// element. The livery axis is the title's own variant table, which is
/// empty on Pulse and draws no row there.
/// What [`picker_page`] draws a still from.
pub(super) struct PickerPageArgs<'a> {
    pub(super) kind: oag_ui_screens::picker::Kind,
    pub(super) circuit_names: &'a oag_ui::language::CircuitNames,
    pub(super) layout: &'a oag_ui_screens::picker::Layout,
    pub(super) settings: &'a crate::settings::Settings,
    pub(super) title: &'static oag_title::Title,
    pub(super) tracks: &'a [oag_raceplay::catalogue::Track],
    pub(super) teams: &'a [oag_raceplay::catalogue::Team],
    pub(super) model_gate: &'a oag_raceplay::campaign::unlock::model_gate::ModelGate,
    pub(super) strings: &'a oag_ui::language::StringTable,
    pub(super) backdrop: Option<oag_ui::menu::Picture>,
    pub(super) skin: &'a oag_ui::menu::Skin,
    pub(super) frame: &'a oag_ui::menu::Frame,
    pub(super) sprites: &'a oag_hud::sprite::Sheet,
    pub(super) measure: &'a dyn Fn(&str) -> f32,
    /// The selected circuit's lap length, measured by the caller off the
    /// disc - `None` draws the dash an unmeasured one draws live.
    pub(super) distance: Option<f32>,
    /// `--menu-picker-seconds` - `None` draws the screen settled, past every
    /// `LeftLayer transition` it authors. See [`SETTLED_SECONDS`].
    pub(super) seconds: Option<f32>,
    /// `--menu-picker-step-seconds` - seconds since a selection step, for the
    /// craft's swap on a title that draws the race hull.
    pub(super) step_seconds: Option<f32>,
    /// `--menu-entry-seconds` - seconds since the page became current, for its `vwipe` images;
    /// `None` draws them finished.
    pub(super) entry_seconds: Option<f32>,
    /// `--menu-title-seconds` - where the panel's glow ladder stands; `None` follows `seconds`.
    pub(super) text_seconds: Option<f32>,
    /// `--menu-ring-seconds` - where the hex ring's pulse stands; `None` follows `seconds`.
    pub(super) ring_seconds: Option<f32>,
    /// Draw over what is already on screen rather than over the screen's own backdrop: the
    /// second half of the shared two-person page.
    pub(super) over: bool,
}

pub(super) fn picker_page(
    args: PickerPageArgs<'_>,
) -> (Vec<oag_ui::frontend::Draw>, Option<PreviewRequest>) {
    let PickerPageArgs {
        kind,
        circuit_names,
        layout,
        settings,
        title,
        tracks,
        teams,
        model_gate,
        strings,
        backdrop,
        skin,
        frame,
        sprites,
        measure,
        distance,
        seconds,
        step_seconds,
        entry_seconds,
        text_seconds,
        ring_seconds,
        over,
    } = args;

    use oag_ui_screens::picker::{Details, Entry, Kind, Picker};
    let mut grid_columns = 0;
    let mode = settings.race.page_mode().unwrap_or_default();
    // The live screen relabels its stat rows in Zone: `session::picker::track_screen`.
    let zone_layout;
    let layout = match title.front_end {
        Some(front_end) if kind == Kind::Track && mode == oag_race::Mode::Zone => {
            let mut relabelled = layout.clone();
            relabelled.override_labels(front_end.track_zone_labels, strings);
            zone_layout = relabelled;
            &zone_layout
        }
        _ => layout,
    };
    let (entries, previews): (Vec<Entry>, Vec<Option<String>>) = match kind {
        Kind::Track => {
            let (entries, previews, columns) = track_entries::track_entries(
                title,
                settings,
                circuit_names,
                strings,
                tracks,
                layout,
                distance,
            );
            grid_columns = columns;
            (entries, previews)
        }
        Kind::Ship => {
            let gates = oag_raceplay::campaign::unlock::gates_variants(title);
            let shows_loyalty = gates || model_gate.gates() || layout.hd.is_some();
            let saved = if shows_loyalty {
                crate::records::load()
            } else {
                oag_records::Store::default()
            };
            if let Some(skins) = title.race.player_skins {
                let ids: Vec<String> = teams.iter().map(|team| team.id.clone()).collect();
                let roots = oag_livery::user_skin::roots();
                let listing = oag_livery::user_skin::scan(&roots, skins, &ids);
                oag_livery::user_skin::publish(listing);
            }
            teams
                .iter()
                .map(|team| {
                    // The live screen's own rule: `session::picker::open_ship_picker`.
                    let variants = oag_raceplay::ship_select::livery_row::ship_livery(
                        title,
                        &team.id,
                        Some(team),
                        strings,
                        &saved,
                        model_gate,
                        oag_raceplay::ship_select::livery_row::RaceOn {
                            mode,
                            pictures: &crate::player_pictures::listed(
                                title,
                                &team.id,
                                (
                                    mode,
                                    oag_raceplay::ship_select::livery_row::circuit_hull(
                                        title,
                                        tracks,
                                        &settings.race.track,
                                    ),
                                ),
                            ),
                        },
                    )
                    .variants;
                    let join = title.race.join_for(&team.id);
                    let stats =
                        team.variant_stats(join, variants.iter().map(|(id, _)| id.as_str()));
                    // The live screen's rule, `session::picker`.
                    let own_entry = crate::preview::own_craft_entry(title, &team.id, mode);
                    let models = if own_entry.is_some() {
                        oag_raceplay::ship_select::livery_row::own_craft_model_cells()
                    } else {
                        oag_raceplay::ship_select::livery_row::model_cells(
                            title, team, &variants, mode,
                        )
                    };
                    (
                        Entry {
                            id: team.id.clone(),
                            label: team.label(strings).to_string(),
                            details: Details::Ship {
                                loyalty: shows_loyalty
                                    .then(|| saved.loyalty_total(title, &team.id)),
                                rating: oag_raceplay::ship_select::livery_row::ship_rating(
                                    title,
                                    Some(team),
                                    mode,
                                ),
                                variants,
                                stats,
                                models,
                                logo: Some(oag_ui_screens::picker::hd::logo_src(&team.location)),
                            },
                        },
                        Some(own_entry.unwrap_or_else(|| {
                            crate::preview::ship_entry(title, &team.location, mode)
                        })),
                    )
                })
                .unzip()
        }
    };
    let skinned = oag_raceplay::ship_select::livery_row::skin_row(
        title,
        teams.iter().find(|t| t.id == settings.race.team),
    );
    let (selected, variant) = match kind {
        Kind::Track => (settings.race.track.as_str(), None),
        Kind::Ship if skinned => (
            settings.race.team.as_str(),
            Some(settings.race.skin.as_str()),
        ),
        Kind::Ship => (
            settings.race.team.as_str(),
            Some(settings.race.opening_variant(title)),
        ),
    };
    let mut picker =
        Picker::new(kind, entries, Some(selected), variant).with_fixed_livery(|team| {
            kind == Kind::Ship
                && oag_raceplay::ship_select::livery_row::fixed_row(
                    title,
                    team,
                    mode,
                    &crate::player_pictures::listed(title, team, (mode, None)),
                )
        });
    if kind == Kind::Track {
        let raced = oag_raceplay::campaign::unlock::Raced {
            mode,
            class: settings.race.class.trim(),
        };
        let hint = |entry: &Entry| {
            let track = tracks.iter().find(|track| track.id == entry.id)?;
            crate::unlock::refused_hint(title, track, raced)
        };
        let refused = picker.entries().iter().map(hint).collect();
        picker = picker.with_refused(refused);
    }
    if layout.hd_track.is_some() {
        picker = picker.with_rows(grid_columns);
    }
    picker.fit(layout);
    picker.tick(seconds.unwrap_or(SETTLED_SECONDS));
    picker.set_entry(
        entry_seconds.map_or(oag_ui::screen::EntryClock::finished(), |s| {
            oag_ui::screen::EntryClock::at(s)
        }),
    );
    picker.set_text_seconds(text_seconds);
    picker.set_ring_seconds(ring_seconds);
    if let Some(since) = step_seconds {
        picker.set_since_selection(since);
    }
    let skin_entry = match kind {
        Kind::Ship => teams.get(picker.index()).and_then(|team| {
            // What the row is on: the saved skin while it is offered, the forced one in an
            // Eliminator race.
            let id = picker.variant().map_or("", |(id, _)| id.as_str());
            team.skin(id).map(|skin| skin.location.clone()).or_else(|| {
                oag_livery::user_skin::listed(&team.id)
                    .iter()
                    .find(|skin| skin.id() == id)
                    .map(|skin| oag_livery::user_skin::entry(&skin.path))
            })
        }),
        Kind::Track => None,
    };
    // HD's variants each race out of a directory of their own, and the
    // preview follows the selected one; the default hull stands in where a
    // variant ships none.
    let variant_entry = match kind {
        // Not in a mode that fixes the livery: Zone's one hull has no variant directory.
        Kind::Ship if crate::preview::draws_hull(title, kind) && !picker.fixed_livery() => {
            let chosen = picker.variant().map_or("", |(id, _)| id.as_str());
            teams.get(picker.index()).map(|team| {
                crate::preview::ship_entry(
                    title,
                    &crate::preview::variant::variant_location(
                        title.race.team_variants_for(&team.id).map(|v| v.join),
                        &team.location,
                        chosen,
                    ),
                    oag_race::Mode::default(),
                )
            })
        }
        _ => None,
    };
    // The live screen's rule, `PickerStage::draw_preview`.
    let ship_fit = title
        .front_end
        .and_then(|front_end| front_end.ship_preview_fit)
        .filter(|_| kind == Kind::Ship)
        .and_then(|fit| {
            let box_of = |index: usize, length: Option<f32>| {
                let own_craft = teams.get(index).and_then(|team| {
                    crate::preview::own_craft_entry(title, &team.id, mode).map(|_| mode)
                });
                crate::preview::ship_model::box_z(&fit, own_craft, length)
            };
            let aspect = skin.space().display_aspect;
            let now = box_of(
                picker.index(),
                oag_ui_screens::picker::hd::selected_length(&picker),
            )?;
            let frames = step_seconds
                .filter(|since| *since < seconds.unwrap_or(SETTLED_SECONDS))
                .map(|since| (since / crate::preview::ship_model::FRAME_SECONDS).round());
            let framing = match frames {
                // The model before a step, which a right press arrives from: the
                // entry above, wrapping. Which neighbour is chosen; the film's
                // team order is not read.
                Some(frames) => {
                    let before =
                        (picker.index() + picker.entries().len() - 1) % picker.entries().len();
                    let from = box_of(
                        before,
                        oag_ui_screens::picker::hd::entry_length(&picker, before),
                    )
                    .unwrap_or(now);
                    crate::preview::ship_model::FitMotion::stepped(
                        &fit,
                        aspect,
                        from,
                        now,
                        frames as usize,
                    )
                    .framing()
                }
                None => crate::preview::ship_model::rest(&fit, aspect, now),
            };
            Some((fit, framing))
        });
    let request = previews
        .get(picker.index())
        .and_then(Option::as_ref)
        .map(|entry| PreviewRequest {
            entry: variant_entry.clone().unwrap_or_else(|| entry.clone()),
            fallback: variant_entry.is_some().then(|| entry.clone()),
            skin: skin_entry,
            // The live screen's rule, `session::picker::ship_source`.
            livery: match kind {
                Kind::Ship => teams.get(picker.index()).and_then(|team| {
                    crate::preview::variant::picked_folders(
                        title,
                        team,
                        mode,
                        picker.fixed_livery(),
                        picker.variant().map_or("", |(id, _)| id.as_str()),
                    )
                }),
                Kind::Track => None,
            },
            race_hull: match kind {
                Kind::Ship => teams
                    .get(picker.index())
                    .and_then(|team| crate::preview::race_hull_entry(title, &team.id, mode)),
                Kind::Track => None,
            },
            rect: layout.preview,
            kind,
            // Filled in by the caller, which already has `picker_stills`'s own
            // slideshow read - see `capture.rs`.
            mode3d: None,
            hull_only: crate::preview::draws_hull(title, kind),
            ship_model: layout.hd.as_ref().and_then(|screen| screen.ship_model),
            // The live screen's rule, `PickerStage::draw_preview`.
            ship_fit,
            track_model: layout.hd_track.as_ref().and_then(|screen| screen.model),
            track_posing: crate::preview::track_model::Posing::after(
                title.front_end,
                &picker,
                seconds.unwrap_or(SETTLED_SECONDS),
            ),
            seconds: seconds.unwrap_or(SETTLED_SECONDS),
            hull_clock: {
                let open = seconds.unwrap_or(SETTLED_SECONDS);
                (open, step_seconds.unwrap_or(open))
            },
            fury: frame.blocks.as_ref().is_some_and(|blocks| blocks.fury),
            adapted_luma: None,
        });
    let layers = oag_ui_screens::picker::draw_list(
        &picker,
        layout,
        skin,
        frame,
        backdrop,
        over,
        &|src| sprites.get(src),
        measure,
    );
    let layers = crate::campaign::gate_glow(title.campaign.frontend_glow.is_some(), skin, layers);
    (layers.flatten(), request)
}

/// The selected entry's stills, on the front end's sheet extended the way the
/// live screen extends it, at the moment the screen opens: the first card
/// alone.
///
/// **A team's as well as a circuit's**, or a capture of Pure's `Team
/// Selection` would show an empty panel where the live screen shows the
/// craft. `screens` supplies the `FEGlobals` table the per-entity
/// `screen.xml` tints its stills through. See `oag_raceplay::ship_select::show::slideshow`.
#[allow(
    clippy::too_many_arguments,
    reason = "the same argument picker_page makes: each is a separate thing the still needs \
              - which screen, the settings, the two rosters, the disc, the globals and the sheet"
)]
pub(super) fn picker_stills(
    kind: oag_ui_screens::picker::Kind,
    // The layout whose preview the still draws: the first half's on the shared page.
    layout: &oag_ui_screens::picker::Layout,
    settings: &crate::settings::Settings,
    track: Option<&oag_raceplay::catalogue::Track>,
    tracks: &[oag_raceplay::catalogue::Track],
    teams: &[oag_raceplay::catalogue::Team],
    archives: Option<&mut oag_assets::Archives>,
    screens: &oag_ui::screen::Screens,
    strings: &oag_ui::language::StringTable,
    sprites: &mut oag_hud::sprite::Sheet,
    // `--menu-picker-seconds` - `None` draws the first card, fully arrived
    // (`SETTLED_SECONDS`). `Some` also advances which card is stacked up, so
    // a low value shows both effects the screen's own arrival authors: the
    // fade in and the first card sliding under a second.
    seconds: Option<f32>,
) -> (Vec<oag_ui::frontend::Draw>, Option<oag_ui::screen::Model>) {
    // The entry the *picker* selects, which falls back to the first when the
    // setting names none this source offers - `Picker::new`'s own rule. A
    // second lookup that stopped at `None` instead would leave a capture of
    // another title's disc showing a highlighted row with no picture beside
    // it, which is a disagreement with the live screen and not a finding.
    let source = match kind {
        oag_ui_screens::picker::Kind::Track => track.or(tracks.first()).map(|track| {
            (
                track.location.clone(),
                oag_race::Mode::from_name(&settings.race.mode) == Some(oag_race::Mode::Zone),
            )
        }),
        oag_ui_screens::picker::Kind::Ship => teams
            .iter()
            .find(|team| team.id == settings.race.team)
            .or(teams.first())
            .map(|team| (team.location.clone(), false)),
    };
    let (Some(archives), Some((location, zone))) = (archives, source) else {
        return (Vec::new(), None);
    };
    let globals: Vec<(&str, &str)> = screens
        .globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let mut report = Vec::new();
    let (stills, mode3d) = match oag_raceplay::ship_select::show::slideshow(
        archives,
        &location,
        zone,
        &globals,
        strings,
        &mut report,
    ) {
        Ok((show, blobs)) => {
            *sprites = sprites.extended(&blobs, &mut report);
            let alpha = (seconds.unwrap_or(SETTLED_SECONDS) / crate::preview::CARD_FADE_SECONDS)
                .clamp(0.0, 1.0);
            let draws = show
                .draws_fading(
                    seconds.unwrap_or(0.0),
                    oag_ui_screens::picker::slideshow::STEP_FADE_SECONDS,
                    &|src| sprites.get(src),
                )
                .into_iter()
                .map(|draw| crate::preview::fade_draw(draw, alpha))
                .collect();
            (draws, layout.mode3d_model(&show))
        }
        Err(error) => {
            log::warn!("{error:#} - {location} shows no stills");
            (Vec::new(), None)
        }
    };
    oag_raceplay::loader_log::lines(report);
    (stills, mode3d)
}

// A plain `mod tests;`, not `#[path]`ed: this file has no `#[path]` of its
// own (it is a normal child of `capture.rs`'s `mod menu_page;`), so this
// resolves to `menu_page/tests.rs` beside it, the same move
// `crates/physics/src/airbrake.rs` made when a `#[cfg(test)] mod` crossed
// its own 200-line cap. This module was still under that cap on its own,
// but adding `records_draws`'s own test and its `layers_text_y` fixture put
// the *file* - code plus inline tests together - one line over
// `scripts/check-file-size.py`'s separate 1,000-line cap on the file
// itself, and moving the tests out is the same fix either cap asks for.
mod query_sources;
mod race_sources;
mod records_draws;
use records_draws::{Look, records_draws};
mod track_entries;

#[cfg(test)]
mod tests;
