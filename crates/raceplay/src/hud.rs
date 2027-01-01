//! Reading a mode's HUD off the disc: which layout it authors, the widgets in
//! it, and the font role each one draws in.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::*;

mod model_raster;

/// What a race's `HUD STYLE` resolves to.
pub(super) struct HudRoots {
    pub(super) layouts: &'static oag_title::HudLayouts,
    pub(super) skin: Option<&'static oag_title::HudSkin>,
    /// `HUD STYLE` is [`oag_title::hud::HUD_STYLE_OFF`]: the HUD is loaded and not drawn.
    pub(super) off: bool,
}

/// The roots a race of `style` in `mode` reads on `title`: the named skin's, or the title's own
/// (the default skin) for no name, an unknown one, or a title with no `HUD STYLE` list.
///
/// An unknown name is reported, since a setting saved on another title's list is an
/// ordinary state (the file is shared) and the HUD would otherwise silently differ from
/// what the row says.
pub(super) fn hud_roots(
    title: &'static oag_title::Title,
    style: Option<&str>,
    add_on_campaign: Option<&str>,
    lineage: Option<&oag_title::race::CircuitLineage>,
    mode: (Mode, usize),
    report: &mut Vec<String>,
) -> HudRoots {
    // Gated on the list that offers the value: the settings file is shared between titles, and
    // a title with no row must not have its HUD taken away by another's choice.
    let off = !title.hud.skins.is_empty()
        && style.is_some_and(|name| {
            name.trim()
                .eq_ignore_ascii_case(oag_title::hud::HUD_STYLE_OFF)
        });
    if off {
        report.push("HUD Style: OFF; the race HUD is not drawn".to_string());
    }
    let style = if off { None } else { style };
    let plain = |layouts| HudRoots {
        layouts,
        skin: None,
        off,
    };
    // A circuit family raced under another game's rules draws that game's HUD, whatever the
    // `HUD Style` list says: the executable's 2048-lineage managers name their set outright.
    if let Some(lineage) = lineage {
        report.push(format!("HUD: the {} circuits' own layouts", lineage.prefix));
        return plain(lineage.layouts);
    }
    // A downloadable campaign's own race managers load their own files, ahead of any skin.
    if let Some(campaign) = add_on_campaign {
        match title
            .archives
            .add_ons
            .iter()
            .find(|add_on| add_on.campaign == campaign)
        {
            Some(add_on) => {
                report.push(format!("HUD: the {campaign} campaign's layouts"));
                return plain(add_on.hud);
            }
            None => report.push(format!(
                "HUD: this title has no {campaign:?} campaign; its own layouts are drawn"
            )),
        }
    }
    let Some(default) = title.hud.default_skin() else {
        return plain(title.hud);
    };
    let skin = match (
        style.map(str::trim).filter(|s| !s.is_empty()),
        title.hud.skin(style),
    ) {
        (_, Some(skin)) => skin,
        (None, None) => default,
        (Some(name), None) => {
            report.push(format!(
                "HUD Style {name:?} is not in this title's list; the {} skin is drawn",
                default.name
            ));
            default
        }
    };
    let (mode, people) = mode;
    let skin = if skin.default_where_shared
        && hud_layout_for(skin.layouts, mode, people)
            == hud_layout_for(default.layouts, mode, people)
    {
        report.push(format!(
            "HUD Style {} has no {mode:?} layout; the {} skin is drawn",
            skin.name, default.name
        ));
        default
    } else {
        skin
    };
    if !off {
        report.push(format!("HUD Style: {}", skin.name));
    }
    HudRoots {
        layouts: skin.layouts,
        skin: Some(skin),
        off,
    }
}

/// The skin's face for the chosen language: its own Japanese or Russian copy where the plugin is
/// that language's.
fn skin_font_file(
    files: oag_title::hud::SkinFontFile,
    chosen: Option<&oag_ui::language::Language>,
) -> &'static str {
    let plugin = chosen.map_or_else(String::new, |language| language.plugin.to_ascii_lowercase());
    if plugin.contains("japanese") {
        files.japanese
    } else if plugin.contains("russian") {
        files.russian
    } else {
        files.latin
    }
}

/// Which layout a mode draws its HUD from, on the title that is open.
///
/// **The names are the title's** ([`oag_title::HudLayouts`]) and the mapping is
/// this function's, for the reason `oag_pulse::race` states about the Zone
/// hull: `Mode` is the engine's type and a title package must not grow one.
///
/// `oag_pulse`'s names would work for HD only because PSARC path
/// normalisation folds `Data\XML\Arcade_HUD.xml` onto the
/// `/data/xml/arcade_hud.xml` its manifest stores, leaving HD's own tables
/// unread. The row where that breaks is **speed lap**: neither PSP disc
/// ships a `SpeedLap_HUD.xml`, so both draw the time trial's, while HD ships a
/// separate one that nothing here could ask for.
///
/// The single race's layout is the only shipped one that carries pickup widgets
/// at all: `PickupBackground`, `SubWeapon` and one `<Type>Icon` per weapon. The
/// time trial's and Zone's carry none, which is the disc agreeing from the
/// presentation side with what [`Mode::weapons_enabled`] reads out of the code.
/// See `docs/gameplay/pickups.md`.
///
/// Layouts no mode here reaches - HD's Duel and MPTag - stay in their own title crate waiting
/// for the readouts or the mode that uses them.
#[must_use]
pub const fn hud_layout(hud: &oag_title::HudLayouts, mode: Mode) -> &'static str {
    match mode {
        Mode::TimeTrial => hud.time_trial,
        Mode::SpeedLap => hud.speed_lap,
        Mode::Zone => hud.zone,
        // Measured, not assumed: `docs/formats/race-setup.md`'s own reading
        // of `docs/ui/hud.md`'s five-layout census finds no
        // `Tournament_HUD.xml` at all, and cites `Arcade_HUD.xml` as "the
        // single-race and tournament layout" - see `Mode::Tournament`'s own
        // doc comment. `Head2Head` shares it too - no `Head2Head_HUD.xml`
        // exists either, and `Hud_BindWidgets` reaches the disc's own
        // `HeadToHeadBar` widget through this same layout by branching on
        // the live game mode rather than loading a different file - see
        // `docs/ghidra/functions/psp-pulse-usa/head2head.md`.
        Mode::SingleRace | Mode::Tournament | Mode::Head2Head => hud.arcade,
        Mode::Eliminator => hud.elimination,
        Mode::Detonator => hud.detonator,
        Mode::ZoneBattle => hud.zone_battle,
    }
}

/// [`hud_layout`] for a race of `people` people: a Multiplayer Time Trial
/// ([`Mode::is_multiplayer_time_trial`]) draws the **arcade** layout, not the Time Trial's.
///
/// Measured on Pulse PSP (confidence 80, `docs/ghidra/functions/psp-pulse-usa/mp-time-trial.md`):
/// `MPTimeTrial_Construct` loads `Arcade_HUD.xml` with the clock and the place digits
/// (`POS n / m`) flagged on and the per-craft place list off, where the solo Time Trial
/// loads `TimeTrial_HUD.xml`. The other titles take Pulse's rule: **chosen, not measured**.
#[must_use]
pub const fn hud_layout_for(
    hud: &oag_title::HudLayouts,
    mode: Mode,
    people: usize,
) -> &'static str {
    if mode.is_multiplayer_time_trial(people) {
        hud.arcade
    } else {
        hud_layout(hud, mode)
    }
}

/// How many views a race is cut into, as the HUD load needs them
/// ([`Options::views`](crate::Options::views)). Which way they are cut is the drawing
/// window's, not the load's.
#[derive(Debug, Clone, Copy)]
pub(super) struct SplitViews {
    /// The views drawn; `0` and `1` are no split.
    pub(super) count: u8,
    /// How many people fly the race: a Time Trial of several draws the arcade layout
    /// ([`hud_layout_for`]).
    pub(super) people: usize,
}

impl SplitViews {
    /// The views and people a launch asks for.
    pub(super) fn of(options: &Options) -> Self {
        Self {
            count: options.views,
            people: usize::from(options.people_flying()),
        }
    }
}

/// The circuit lineage prefix that selects `track`'s HUD assets, for callers caching HUD loads.
#[must_use]
pub fn hud_lineage_key(title: &oag_title::Title, track: &str) -> Option<&'static str> {
    title.race.circuit_lineage(track).map(|l| l.prefix)
}

/// The HUD a race of `options` draws on `title`, off `archives`: what the desktop's load reads,
/// for a port that paints the draw list itself. No mod icons.
pub fn race_hud(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    options: &Options,
    report: &mut Vec<String>,
) -> oag_hud::Assets {
    let language_plugins = title
        .front_end
        .map_or::<&[&str], _>(&[], |front_end| front_end.language_plugins);
    load_hud(
        archives,
        title,
        options.mode,
        language_plugins,
        options.language.as_deref(),
        options,
        options.track.as_deref().unwrap_or_default(),
        SplitViews::of(options),
        &crate::extensions::ModIcons::default(),
        report,
    )
}

/// Reads the HUD's layout, atlas, fonts and strings.
///
/// Every piece degrades on its own and says so. The report matters more here than
/// it looks: a HUD drawn in the 5x7 fallback font looks like a rendering bug, and
/// a silent fallback would send someone looking in the shader.
///
/// `preferred_language` is `race::Options::language` - the player's saved
/// choice - passed straight through rather than read here: `None` when
/// nothing has been chosen yet, resolved the same way everywhere else a
/// chosen language is resolved, through [`oag_ui::language::load::chosen_language`].
///
/// `options.hud_style` and `options.add_on_campaign` are resolved by [`hud_roots`]. `track` is the
/// circuit's path, which picks a [`oag_title::race::CircuitLineage`].
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[expect(clippy::too_many_arguments, reason = "one load's worth of context")]
pub(super) fn load_hud(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    mode: Mode,
    language_plugins: &[&str],
    preferred_language: Option<&str>,
    options: &Options,
    track: &str,
    views: SplitViews,
    mod_icons: &crate::extensions::ModIcons,
    report: &mut Vec<String>,
) -> oag_hud::Assets {
    let lineage = title.race.circuit_lineage(track);
    let (style, add_on_campaign) = (
        options.hud_style.as_deref(),
        options.add_on_campaign.as_deref(),
    );
    let HudRoots {
        layouts: hud,
        skin,
        off,
    } = hud_roots(
        title,
        style,
        add_on_campaign,
        lineage,
        (mode, views.people),
        report,
    );
    let pressing = title
        .hud_ps2
        .filter(|_| archives.layout.platform == oag_title::Platform::Ps2);
    let hud = pressing.map_or(hud, |pressing| pressing.layouts);
    let art = lineage
        .map(|lineage| lineage.art)
        .or_else(|| skin.and_then(|skin| skin.art))
        .or_else(|| pressing.map(|pressing| pressing.art))
        .unwrap_or(title.hud_art);
    let entry = hud_layout_for(hud, mode, views.people);
    // **Through `compose`, on every title.** A Pulse or Pure layout includes
    // nothing and composes to itself, so this is the same read it always was
    // for them; HD's roots are *shells* that pull in up to sixteen fragments by
    // `<LoadXML SrcRel=>`, and reading only the root got what an HD race
    // actually drew before finding S2 was fixed - one fill, no sprites, no
    // labels. `oag_hd::hud`'s own docs called that out ("reading only the root
    // gets two empty rectangles") while nothing here composed.
    //
    // `fexml::text` inside `compose` decides shortened-versus-plain from each
    // blob's own first bytes, which is what lets one call serve both dialects:
    // the PSP shortens its layouts, the PS2 and HD ship plain `<?xml`, and
    // reaching for `expand` refused the PS2's outright and took the whole HUD
    // with it.
    let countdown = art.runtime.and_then(|runtime| runtime.shield.countdown);
    let composed = oag_hud::compose(entry, |path| read_layout(archives, path, countdown));
    let mut tree = None;
    let mut layout = match composed {
        Some(composed) => {
            let layout = composed.layout;
            report.push(format!(
                "HUD {entry}: {} sprite(s), {} fill(s), {} label(s), {} model(s){}",
                layout.sprites.len(),
                layout.fills.len(),
                layout.labels.len(),
                layout.models.len(),
                match composed.files.len() {
                    1 => String::new(),
                    n => format!(" composed from {n} file(s)"),
                }
            ));
            for missing in &composed.missing {
                report.push(format!("HUD: include {missing} is not in this source"));
            }
            for note in &layout.skipped {
                report.push(format!("HUD: skipped {note}"));
            }
            tree = Some(composed.tree);
            Some(layout)
        }
        None => {
            report.push(format!("HUD {entry} unavailable; no HUD"));
            None
        }
    };

    let binds_emp_ready = title
        .race
        .detonator
        .is_none_or(|detonator| detonator.binds_emp_ready.value);
    if let Some(layout) = layout
        .as_mut()
        .filter(|_| mode == Mode::Detonator && !binds_emp_ready)
    {
        let before = layout.sprites.len();
        layout.sprites.retain(|sprite| sprite.name != "EmpReady");
        if layout.sprites.len() != before {
            report.push(
                "HUD: EmpReady is authored but this title's executable does not bind it; \
                 not drawn"
                    .to_string(),
            );
        }
    }
    if let (Some(layout), Some(badge)) = (layout.as_mut(), title.hud_art.zone_medal_badge)
        && mode == Mode::Zone
    {
        oag_hud::zone_medal::add_variants(layout, badge);
    }
    let shows_medals = title
        .race
        .detonator
        .is_none_or(|detonator| detonator.shows_medals.value);
    if let Some(layout) = layout
        .as_mut()
        .filter(|_| mode == Mode::Detonator && !shows_medals)
    {
        let before = layout.image_models.len();
        layout.image_models.retain(|model| {
            !oag_hud::DETONATOR_MEDAL_WIDGETS
                .iter()
                .any(|(_, name)| *name == model.name)
        });
        if layout.image_models.len() != before {
            report.push(
                "HUD: the medal models are authored but this title does not show them; \
                 not drawn"
                    .to_string(),
            );
        }
    }
    let floats_score = title
        .race
        .detonator
        .is_some_and(|detonator| detonator.floats_score.value.is_some());
    if mode == Mode::Detonator && layout.is_some() {
        let unfloated = if floats_score {
            ""
        } else {
            " and no ScoreFeedBack0-15"
        };
        report.push(format!(
            "HUD: Detonator draws no EmpBarEffect (an ImageModel; its gauge is \
             RaceSim::detonator_emp_gauge), no bomb-ahead warning{unfloated}; \
             PulseScore, PulseMultiplier, EmpScore and PulseBankedScore are never bound by the \
             original; the reload gauge is the craft's own material constant, not a HUD widget"
        ));
    }

    let own_grid = lineage
        .and_then(|lineage| lineage.grid)
        .unwrap_or(archives.layout.platform);
    let space = oag_display::space::Space::of(skin.and_then(|skin| skin.grid).unwrap_or(own_grid));
    let grid_scale = space.size.0 / oag_display::space::Space::of(own_grid).size.0;
    let anchors = tree.map_or_else(Default::default, |tree| {
        oag_hud::anchor::Anchors::read(
            &tree,
            [0.0, 0.0, space.size.0, space.size.1],
            oag_hud::anchor::around_craft(art),
            art.span,
        )
    });
    let layout = layout.map(|layout| splice_assist_indicator(archives, title, layout, space, mode));
    let layout = layout
        .map(|layout| splice_field_strip(archives, title, layout, space, options, mode, report));

    let (mut split, mut split_columns) =
        split_assets(archives, hud, mode, views, space, art, report);
    for family in split.iter_mut().chain(&mut split_columns) {
        family.anchors.iter_mut().for_each(|a| a.inherit(&anchors));
    }
    // The sheet packs the textures of every layout this race can draw, the
    // whole-screen one first so a race with no split packs what it always did.
    let sheet = match (
        &layout,
        split.iter().chain(&split_columns).collect::<Vec<_>>(),
    ) {
        (Some(layout), families) if !families.is_empty() => {
            let mut every = layout.clone();
            for authored in families.iter().flat_map(|family| &family.layouts) {
                every.sprites.extend(authored.sprites.iter().cloned());
                every.models.extend(authored.models.iter().cloned());
            }
            load_atlases(
                archives,
                title,
                Some(&every),
                entry,
                &mod_icons.raster,
                report,
            )
        }
        _ => load_atlases(
            archives,
            title,
            layout.as_ref(),
            entry,
            &mod_icons.raster,
            report,
        ),
    };

    // The HUD's captions are `idstring` keys - `IG_HUD_LAP` on Pulse,
    // `HUD_Lap` on Pure, whatever the layout's own XML names - and without a
    // table `StringTable::get_or_id` falls back to the key itself, which put
    // `IG_HUD_LAP` on screen where `LAP` belongs. `preferred_language` is the
    // player's own saved choice, threaded down from `race::Options::language`
    // by every caller of [`load`] (`load::load`) - `None` only when nothing
    // has been chosen yet, in which case this takes the chain's own default
    // exactly as the front-end picker's own preselection does. **This used to
    // be `None` unconditionally here**, which is a bug this parameter closes:
    // a player who picked German still got whichever language a title's own
    // plugin order puts first - French on the PSP EU pressing - and it read
    // as correct only for whoever happened to test with that one.
    //
    // **Before the fonts now**, because the plugins parsed here are also what
    // name the two faces below - the same reordering `boot::load_shell` needed.
    let overlays = title.front_end.map_or(&[][..], |front_end| {
        front_end.language_overlays(archives.layout.serial.as_deref())
    });
    let languages = oag_ui::language::load::with_overlays(
        oag_ui::language::load::load_languages(
            archives,
            language_plugins,
            title.front_end.and_then(|front_end| front_end.disc_strings),
            report,
        ),
        overlays,
    );
    let chosen = oag_ui::language::load::chosen_language(&languages, preferred_language);
    let strings =
        oag_ui::language::load::load_strings(archives, &languages, preferred_language, report);

    if mode == Mode::Detonator {
        let missing: Vec<String> = [5, 10, 15]
            .into_iter()
            .map(oag_hud::detonator_chain_id)
            .filter(|id| strings.get(id).is_none())
            .collect();
        if !missing.is_empty() {
            report.push(format!(
                "HUD: {} are not in this title's language table; the streak line draws nothing",
                missing.join(", ")
            ));
        }
    }

    // The role names are this *title's* own, through `oag_title::HudArt` -
    // not the shared `oag_ui::language::roles::HUD`/`HUD_SMALL` literals
    // asked of every source regardless of what its own plugins
    // actually name. That literal ask draws 2048's HUD in the 5x7
    // fallback: none of its plugins fill `"HUD"`, they fill `"2048HUD"`
    // instead, and two of its seventeen plugins (`korean`,
    // `traditionalchinese`) carry a *leftover* `"HUD"`/`"HUDSmall"` role
    // pointing at files 2048 does not ship - which the literal ask could
    // pick up ahead of the plugin the player actually chose. See
    // `oag_title::HudArt::hud_font_role`.
    let font = hud_font(archives, &languages, chosen, art.hud_font_role, report);
    // `None` is a real gap on 2048's own plugins - see
    // `oag_title::HudArt::hud_small_font_role` - and the caption face falls
    // back to the value face's own atlas rather than to 5x7, chosen rather
    // than measured: a Vita3K race frame shows two on-screen sizes, but the
    // layout's own per-widget `scale` is what draws the difference, not a
    // second `.fnt` file this pass located.
    let small_font = match art.hud_small_font_role {
        Some(role) => hud_font(archives, &languages, chosen, role, report),
        None => {
            // Named as "reuse", not "draw in the {role} face": `font` above
            // may itself already be the 5x7 fallback if the value role
            // failed to resolve or decode, and this line must not claim a
            // face loaded when it did not.
            report.push(
                "HUD: this title names no caption font role; captions reuse the value face"
                    .to_string(),
            );
            font.clone()
        }
    };

    // The `Default` face, only for a layout with a widget that names it (on
    // Pulse, the Eliminator's kill column), so a layout without one costs no
    // second font decode and no report line about a role it never asked for.
    let default_font = if layout.as_ref().is_some_and(|layout| {
        layout
            .labels
            .iter()
            .any(|label| label.font == oag_hud::Font::Default)
    }) {
        hud_font(
            archives,
            &languages,
            chosen,
            oag_ui::language::roles::DEFAULT,
            report,
        )
    } else {
        font.clone()
    };

    // The skin's own face, only for a retro `HUD Style`; the value face again otherwise
    // (nothing draws in it), so a default-skin race costs no further font decode. A slot
    // that will not resolve is reported by `hud_font` and draws in the 5x7 set.
    let skin_font = match skin.and_then(|skin| skin.font_role.map(|role| (skin, role))) {
        Some((skin, role)) => {
            let copies = oag_ui::language::load::definition_copies_with_font(
                archives,
                language_plugins,
                role,
            );
            let preferred = chosen.and_then(|c| copies.iter().find(|l| l.plugin == c.plugin));
            match skin.font_file.filter(|_| copies.is_empty()) {
                Some(files) => {
                    let name = skin_font_file(files, chosen);
                    report.push(format!(
                        "HUD: no language plugin names a {role:?} font; reading the skin's own {name}"
                    ));
                    read_hud_font(archives, name, role, 0, report)
                }
                None => hud_font(archives, &copies, preferred, role, report),
            }
        }
        None => font.clone(),
    };
    let heights = oag_hud::split_hud::LineHeights {
        hud: font.line_height,
        small: small_font.line_height,
        default: default_font.line_height,
        skin: skin_font.line_height,
    };
    let split_hud = load_split_hud(
        archives,
        title,
        mode,
        views.count,
        layout.as_ref(),
        heights,
        split.is_some() || split_columns.is_some(),
        report,
    );

    let tag_label = load_tag_label(archives, hud, report);

    let mut assets = oag_hud::Assets {
        tag_label,
        anchors,
        layout,
        sheet,
        font,
        small_font,
        default_font,
        skin_font,
        strings,
        // The grid the layout's numbers are in, off the mounted source rather
        // than defaulted: `Space::default()` is the PSP's 480x272, and an HD
        // layout read in it lands every widget four times oversized and a
        // quarter of the way into the picture. Same call `boot::load_shell`
        // makes for the front end.
        space,
        art,
        split,
        split_columns,
        split_hud,
        hidden: off,
        grid_scale,
        vector_icons: mod_icons.vector.clone(),
        vector_base: None,
    };
    // One pixel per layout unit until the host knows the size it draws at and rasterises
    // again (`oag_hud::Assets::rasterise_vector_icons`).
    assets.rasterise_vector_icons(1.0, report);
    assets
}

/// One layout file of the HUD. The file [`oag_title::hud::ShieldCountdown::layout_file`]
/// names is read from the copy that authors the countdown widget: HD/Fury ships it in
/// two copies and the original draws the widget (`docs/formats/hd-hud.md`, "Two copies of
/// the shield layout"). Every other file reads by name.
fn read_layout(
    archives: &mut oag_assets::Archives,
    path: &str,
    countdown: Option<oag_title::hud::ShieldCountdown>,
) -> Option<Vec<u8>> {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match countdown {
        Some(countdown) if file.eq_ignore_ascii_case(countdown.layout_file) => {
            archives.read_name_authoring(path, countdown.widget).ok()
        }
        _ => archives.read_name(path).ok(),
    }
}

/// `PlrTag0` of the title's player-tag layout. The eight
/// labels share a face, so the first stands for them. Reported when the layout is named and does
/// not read, in which case no tag draws.
fn load_tag_label(
    archives: &mut oag_assets::Archives,
    hud: &oag_title::HudLayouts,
    report: &mut Vec<String>,
) -> Option<oag_hud::Label> {
    let entry = hud.player_tags?.layout;
    let composed = oag_hud::compose(entry, |path| archives.read_name(path).ok());
    let label = composed.and_then(|composed| {
        composed
            .layout
            .labels
            .into_iter()
            .find(|label| label.name == "PlrTag0")
    });
    if label.is_none() {
        report.push(format!(
            "HUD {entry}: no PlrTag0; multiplayer tags draw nothing"
        ));
    }
    label
}

/// This project's split-screen layout file for a race of `views` views, cut for
/// `layout`, when the title names one.
///
/// **Read only for two or more views**: a single view draws the whole-screen
/// layout and never reads, reports or arranges anything of this. The entry goes
/// through the asset layers, so a player's override answers ahead of the disc and
/// the file this project ships answers behind it; which of them did decides where
/// it sits against the title's authored layout (`oag_hud::split_hud::source`). A
/// file that will not parse is reported by name and the whole-screen layout is
/// scaled into each view instead, so a bad override costs the player its own
/// layout and nothing else.
#[expect(clippy::too_many_arguments, reason = "one load's worth of context")]
fn load_split_hud(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    mode: Mode,
    views: u8,
    layout: Option<&oag_hud::Layout>,
    heights: oag_hud::split_hud::LineHeights,
    authored: bool,
    report: &mut Vec<String>,
) -> Option<oag_hud::split_hud::SplitHudAssets> {
    use oag_hud::split_hud::{Origin, SplitHud, SplitHudAssets};
    if views < 2 {
        return None;
    }
    let entry = title.hud.split_layout?;
    let layout = layout?;
    let origin = match archives.layer_of(entry) {
        Some(oag_assets::layers::Kind::Override) => Origin::Override,
        // A mod's entry sits behind the disc as the fallback does.
        Some(oag_assets::layers::Kind::Mod | oag_assets::layers::Kind::Fallback) => {
            Origin::Fallback
        }
        None => {
            report.push(format!("HUD split layout: {entry} is not in this source"));
            return None;
        }
    };
    let parsed = archives
        .read_name(entry)
        .map_err(|error| error.to_string())
        .and_then(|bytes| {
            String::from_utf8(bytes)
                .map_err(|error| error.to_string())
                .and_then(|text| SplitHud::parse(&text).map_err(|error| error.to_string()))
        });
    let file = match parsed {
        Ok(file) => file,
        Err(error) => {
            report.push(format!(
                "HUD split layout: {entry} refused: {error}; the whole-screen layout is scaled into each view"
            ));
            return None;
        }
    };
    let assets = SplitHudAssets::new(
        entry,
        origin,
        file,
        layout,
        heights,
        mode,
        usize::from(views),
    );
    let mut covering = 0;
    for (rule, pieces) in assets.file.rules.iter().zip(&assets.arranged) {
        if let Some(pieces) = pieces {
            covering += 1;
            report.push(format!(
                "HUD split layout: {entry} layout {:?}, {} group(s) placing {} widget(s), for {views} view(s)",
                rule.name,
                pieces.len(),
                pieces.iter().map(|p| p.layout.widget_count() + p.layout.models.len()).sum::<usize>(),
            ));
        }
    }
    report.push(match (covering, authored, origin) {
        (0, true, _) => format!("HUD split layout: {entry} has no layout for {views} view(s) in this mode; the authored layout draws"),
        (0, false, _) => format!("HUD split layout: {entry} has no layout for {views} view(s) in this mode; the whole-screen layout is scaled into each view"),
        (_, true, Origin::Override) => "HUD split layout: the player's file answers where it has a layout and the title's authored layout elsewhere".to_owned(),
        (_, true, Origin::Fallback) => "HUD split layout: the title's authored layout answers, and this project's file where it has none".to_owned(),
        (_, false, _) => "HUD split layout: answered by the file, the whole-screen layout elsewhere".to_owned(),
    });
    Some(assets)
}

/// The title's own two-player split-screen layouts for `mode`, when the race is
/// loaded for exactly two views and the title ships them: the top-and-bottom family
/// and, where the title ships its `vert_` twins, the left-and-right one.
///
/// **Both families, whatever the cut**: which a view draws is its window's cut,
/// chosen at draw time ([`oag_hud::Assets::split_family`]); a `2h,2v` layout is one
/// race with both. **Two views only**: the authored family covers a pair, and nothing
/// more, so any other count, and every mode the family has no layout
/// for (Time Trial, Speed Lap, Zone: HD ships a Zone one that is not wired),
/// keep the whole-screen layout scaled into each view. A layout that does not
/// compose is reported and the whole-screen one is used instead, rather than a
/// half HUD.
fn split_assets(
    archives: &mut oag_assets::Archives,
    hud: &oag_title::HudLayouts,
    mode: Mode,
    views: SplitViews,
    space: oag_display::space::Space,
    art: &oag_title::HudArt,
    report: &mut Vec<String>,
) -> (Option<oag_hud::SplitAssets>, Option<oag_hud::SplitAssets>) {
    let SplitViews {
        count: views,
        people,
    } = views;
    let Some(authored) = hud.split.filter(|_| views == 2) else {
        return (None, None);
    };
    let pick = |(arcade, elimination): ([&'static str; 2], [&'static str; 2])| {
        match mode {
            Mode::SingleRace | Mode::Tournament | Mode::Head2Head => Some(arcade),
            Mode::Eliminator => Some(elimination),
            // The Multiplayer Time Trial draws the arcade HUD, so its split is the arcade one.
            Mode::TimeTrial if mode.is_multiplayer_time_trial(people) => Some(arcade),
            // Zone Battle's split layouts (`duel_hud/duel_splitscreen_hud`) are not wired.
            Mode::TimeTrial | Mode::SpeedLap | Mode::Zone | Mode::Detonator | Mode::ZoneBattle => {
                None
            }
        }
    };
    let rows = pick((authored.arcade, authored.elimination)).and_then(|roots| {
        let view = (space.size.0, authored.view_height as f32);
        compose_family(archives, &roots, view, (0.0, view.1), art, report)
    });
    let columns = authored.vertical.and_then(|vertical| {
        let roots = pick((vertical.arcade, vertical.elimination))?;
        let width = vertical.view_width as f32;
        compose_family(
            archives,
            &roots,
            (width, space.size.1),
            (width, 0.0),
            art,
            report,
        )
    });
    (rows, columns)
}

/// Composes the two roots of one authored pair into a [`oag_hud::SplitAssets`], or `None`
/// with a report line when either does not compose whole.
fn compose_family(
    archives: &mut oag_assets::Archives,
    roots: &[&str; 2],
    view: (f32, f32),
    step: (f32, f32),
    art: &oag_title::HudArt,
    report: &mut Vec<String>,
) -> Option<oag_hud::SplitAssets> {
    let mut layouts = Vec::new();
    let mut anchors = Vec::new();
    for (player, root) in roots.iter().enumerate() {
        let composed = oag_hud::compose(root, |path| archives.read_name(path).ok());
        let Some(composed) = composed.filter(|c| c.missing.is_empty()) else {
            report.push(format!(
                "HUD split {root} did not compose; the whole-screen layout is scaled into each view"
            ));
            return None;
        };
        report.push(format!(
            "HUD split {root}: {} sprite(s), {} label(s) composed from {} file(s)",
            composed.layout.sprites.len(),
            composed.layout.labels.len(),
            composed.files.len()
        ));
        let n = player as f32;
        let region = [step.0 * n, step.1 * n, view.0, view.1];
        anchors.push(oag_hud::anchor::Anchors::read(
            &composed.tree,
            region,
            oag_hud::anchor::around_craft(art),
            art.span,
        ));
        layouts.push(composed.layout);
    }
    let layouts: [oag_hud::Layout; 2] = layouts.try_into().ok()?;
    let anchors = anchors.try_into().ok()?;
    Some(oag_hud::SplitAssets {
        anchors,
        layouts,
        view,
        step,
    })
}

/// Splices Pilot Assist's indicator into a layout that does not author it, on a
/// title whose [`oag_title::hud::AssistIndicator::fragment`] names one.
///
/// The fragment is read through the archives like any entry, so it is **the
/// disc's or a pack's own when one exists and this project's fallback otherwise**;
/// on Pulse and Pure no disc has it, which is what the fallback is for. With no
/// fallback mounted the read finds nothing and the layout is returned as it was.
/// The fragment's grid is the PSP's; on another source's grid it is scaled
/// ([`oag_hud::assist::splice`]).
///
/// Zone gets none, as HD's own Zone layout has none. A layout that already carries the widgets (HD's, which embed them) is left
/// alone: the title's own layout is never overridden by a stand-in.
pub fn splice_assist_indicator(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    mut layout: oag_hud::Layout,
    space: oag_display::space::Space,
    mode: Mode,
) -> oag_hud::Layout {
    let Some(assist) = title.hud_art.assist else {
        return layout;
    };
    // **Not in Zone**, where the assist is gated off (`pilot_assist_input`) and HD's
    // own Zone layout carries none of the six widgets (0 of 6 in
    // `hd_hud_runtime_ground_truth::the_assist_indicator_is_authored_where_a_race_can_use_it`):
    // an "assist on" plate over a race it never acts in would say something false.
    if mode == Mode::Zone {
        return layout;
    }
    let Some(fragment) = assist.fragment else {
        return layout;
    };
    if layout.sprite(assist.background).is_some() {
        return layout;
    }
    if let Some(composed) = oag_hud::compose(fragment, |path| archives.read_name(path).ok()) {
        oag_hud::assist::splice(
            &mut layout,
            composed.layout,
            oag_display::space::SCREEN,
            space.size,
        );
    }
    layout
}

/// Splices the Eliminator's field strip into the layout of a race that plays the title's FURY
/// rules, on a title whose [`oag_title::eliminator::FuryRules::field_strip`] names a fragment.
///
/// Read through the archives like the assist indicator's: the disc's or a pack's own when one
/// exists, this project's fallback otherwise. A layout that already authors the race line
/// (HD's) is left alone. A fragment the layers do not answer leaves the layout as it was and
/// says so.
fn splice_field_strip(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    mut layout: oag_hud::Layout,
    space: oag_display::space::Space,
    options: &Options,
    mode: Mode,
    report: &mut Vec<String>,
) -> oag_hud::Layout {
    if mode != Mode::Eliminator || options.eliminator_rules != oag_title::eliminator::RuleSet::Fury
    {
        return layout;
    }
    let Some(fragment) = title
        .eliminator_fury
        .and_then(|fury| fury.value.field_strip)
    else {
        return layout;
    };
    if layout.sprite("EliminatorPositions").is_some() {
        return layout;
    }
    match oag_hud::compose(fragment, |path| archives.read_name(path).ok()) {
        Some(composed) => oag_hud::assist::splice(
            &mut layout,
            composed.layout,
            oag_display::space::SCREEN,
            space.size,
        ),
        None => report.push(format!("HUD: {fragment} not found; no field strip drawn")),
    }
    layout
}

/// Every texture this layout's sprites name, decoded into one sheet.
///
/// **Every, not the first**, and that is the whole of the difference between an
/// HD HUD that draws and one that draws the right patch of the wrong picture.
/// Pulse's and Pure's nine layouts name at most one texture each - measured,
/// and still pinned by `the_layouts_name_at_most_one_texture` - so on those this
/// builds the same one-image sheet it always did. HD's eighteen name twelve
/// between them, up to six in one layout: 45 of the arcade HUD's 138 sprites
/// name something other than `HUD_Components.gtf`, and each must be placed by
/// its own texture, not `HUD_Components`'s.
///
/// Keyed by the reference the layout spells, which is what
/// [`oag_hud::sprite_draw`] looks up. Which entry that reference resolves to
/// is [`oag_assets::Archives::read_texture`]'s business: the declared name
/// first, then the platform's own spelling of it, which is `.gtf` on HD, where a
/// `src` names the exporter's input rather than the shipped file.
///
/// A texture that will not resolve or will not decode costs its own sprites and
/// nothing else: they are reported here and skipped at draw time rather than
/// drawn out of a neighbour's pixels.
fn load_atlases(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    layout: Option<&oag_hud::Layout>,
    entry: &str,
    mod_icons: &[oag_hud::sprite::DecodedImage],
    report: &mut Vec<String>,
) -> oag_hud::sprite::Sheet {
    let references = layout.map(oag_hud::Layout::textures).unwrap_or_default();
    // **A layout that names no `.mip` may still have sight art**, and taking the
    // early return before [`sight_art`] is what made Pure's reticle draw
    // nothing: all four of its HUD layouts are `<Model>` geometry with no atlas
    // at all, so this branch is the *only* one they ever take. The report line
    // stays - it is still true and still worth saying - but the sheet is built
    // either way.
    if references.is_empty() {
        report.push(format!(
            "HUD {entry} names no texture; its sprites are drawn from <Model> \
             geometry rather than an atlas"
        ));
        let ModelArt { mut images, scales } = vex_model_art(archives, title, layout, report);
        images.extend(mod_icons.iter().cloned());
        if images.is_empty() {
            return oag_hud::sprite::Sheet::default();
        }
        let mut notes = Vec::new();
        let mut sheet = oag_hud::sprite::Sheet::build_with(&[], images, &mut notes);
        sheet.drawn_larger(&scales);
        report.extend(notes);
        return sheet;
    }

    let mut blobs: Vec<(String, Vec<u8>)> = Vec::new();
    for reference in &references {
        match archives.read_texture(reference) {
            Ok((_, blob)) => blobs.push(((*reference).to_string(), blob)),
            Err(why) => report.push(format!("HUD atlas {reference} unavailable ({why})")),
        }
    }

    let mut notes = Vec::new();
    let ModelArt { mut images, scales } = vex_model_art(archives, title, layout, report);
    images.extend(mod_icons.iter().cloned());
    let mut sheet = oag_hud::sprite::Sheet::build_replaced(&blobs, images, &mut notes);
    sheet.drawn_larger(&scales);
    report.extend(notes);
    report.push(format!(
        "HUD {entry}: {} of {} texture(s) in a {}x{} sheet",
        sheet.len(),
        references.len(),
        sheet.width,
        sheet.height
    ));
    for reference in &references {
        if sheet.get(reference).is_none() {
            report.push(format!(
                "HUD atlas {reference} did not decode; its sprites draw nothing"
            ));
        }
    }
    sheet
}

/// A HUD `<Mode3D>` model as a [`oag_mesh::mesh::Model`], with its picture.
///
/// The HUD models' pictures for the sheet.
#[derive(Default)]
struct ModelArt {
    images: Vec<oag_hud::sprite::DecodedImage>,
    /// The images drawn flat, by `src`, with the pixels each has per unit.
    scales: Vec<(String, u32)>,
}

/// A HUD model read off the disc and built, with the file it was built from.
fn read_model(
    archives: &mut oag_assets::Archives,
    src: &str,
) -> anyhow::Result<(oag_mesh::mesh::Model, Vec<u8>)> {
    use anyhow::Context as _;
    let blob = archives.read_name(src).context("unavailable")?;
    let model = build_model(archives, src, &blob).context("did not build")?;
    Ok((model, blob))
}

/// The first texture a HUD model of the disc draws with, as the model's reader hands it over.
///
/// # Errors
///
/// Fails when the model does not read or build, or embeds no decoded texture.
#[cfg(feature = "view")]
pub fn hud_model_texture(
    archives: &mut oag_assets::Archives,
    src: &str,
) -> anyhow::Result<oag_hud::sprite::DecodedImage> {
    let (model, _) = read_model(archives, src)?;
    let texture = model
        .textures
        .iter()
        .flatten()
        .next()
        .ok_or_else(|| anyhow::anyhow!("{src} embeds no texture"))?;
    let rgba = texture
        .rgba()
        .ok_or_else(|| anyhow::anyhow!("{src}'s texture is block-compressed"))?;
    Ok(oag_hud::sprite::DecodedImage {
        src: src.to_string(),
        width: texture.width,
        height: texture.height,
        rgba: rgba.to_vec(),
        quad_extent: None,
        quad_centre: None,
        blend: None,
    })
}

/// A PS2 model embeds an empty texture block by design; its picture is the
/// texture set in the entry before it. Only tried when every slot is empty, so
/// a PSP model never reaches the directory-position rule.
pub(super) fn build_model(
    archives: &mut oag_assets::Archives,
    src: &str,
    blob: &[u8],
) -> anyhow::Result<oag_mesh::mesh::Model> {
    // The PS3's and PS2's own readers come with `view`: without it those discs' models are
    // reported and not drawn.
    // A PS3 `.vex` keeps its geometry in the `.rcsmodel` beside it (HD's `<ImageModel>` medals).
    if oag_vex::vex::geometry_is_external(blob) {
        #[cfg(not(feature = "view"))]
        anyhow::bail!("its geometry is in an .rcsmodel, which this build does not read");
        #[cfg(feature = "view")]
        {
            let mut report = Vec::new();
            return oag_livery::entry::ps3_scene_model(archives, src, blob, None, &mut report)
                .map(|(model, _)| model);
        }
    }
    let model = oag_mesh::mesh::build(src, blob)?;
    if !model.textures.is_empty() && model.textures.iter().all(Option::is_none) {
        #[cfg(feature = "view")]
        if let Some(external) = oag_livery::entry::ps2_texture_set(archives, src) {
            let mut rebuilt = oag_mesh::mesh::build_with_textures(src, blob, Some(&external))?;
            rebuilt.keep_nearest();
            return Ok(rebuilt);
        }
        #[cfg(not(feature = "view"))]
        let _ = archives;
    }
    Ok(model)
}

/// The lock-on reticle's and Pure's weapon icons' art, decoded out of the
/// `<Mode3D>` models that carry them.
///
/// **These are the HUD widgets whose picture is not in a texture file.**
/// `Arcade_HUD.xml` authors nine sight widgets - `missile_sight_1` … `_4` and
/// `missile_sight_inner`, then `leachbeam_sight_1` … `_4` - over **three**
/// `.vex` models, each a single flat quad with its texture embedded; Pure adds
/// ten weapon-icon widgets plus their shared backdrop grid, eleven more
/// models, one apiece (`oag_title::HudArt::pickup_icon_models` and
/// `pickup_icon_backdrop_model`). So the art is reached by building the model
/// and taking the texture it unpacked, which is what
/// [`oag_hud::sprite::Sheet::build_with`] exists for. See
/// `docs/ghidra/functions/psp-pulse-usa/lock-sight.md` for the sights' law and
/// `docs/gameplay/pickups.md` for the icons' colour finding.
///
/// Keyed by the model's own `Src`, so [`crate::Race`]'s draw looks it up
/// the way a sprite looks up its atlas.
///
/// **Each entry's quad extent is read off its own vertices**, not carried as a
/// per-model constant the way the sights' `SIGHT_SIZE` is - see
/// [`oag_hud::sprite::Placed::quad_extent`]'s own doc for why the two do not (yet)
/// share a reading.
///
/// **A model that will not read costs its own widget and nothing else.** It is
/// reported and skipped; the draw then finds no entry and puts nothing on
/// screen, which is this project's rule for an asset it cannot play rather than
/// a stand-in that reads as plausible.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
fn vex_model_art(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    layout: Option<&oag_hud::Layout>,
    report: &mut Vec<String>,
) -> ModelArt {
    let Some(layout) = layout else {
        return ModelArt::default();
    };

    let icon_names: Vec<&str> = title
        .hud_art
        .pickup_icon_models
        .into_iter()
        .flatten()
        .flatten()
        .chain(title.hud_art.pickup_icon_backdrop_model)
        .collect();

    let bars = title.hud_art.bar_models;
    let bar_names = bars.map_or(Vec::new(), |b| vec![b.speed, b.shield, b.outline]);
    let mut bar_srcs: Vec<&str> = Vec::new();
    let mut icon_srcs: Vec<&str> = Vec::new();
    let mut wanted: Vec<&str> = Vec::new();
    for model in &layout.models {
        let is_bar = bar_names.contains(&model.name.as_str());
        if is_bar && !model.src.is_empty() {
            bar_srcs.push(model.src.as_str());
        }
        if !model.src.is_empty()
            && (title.hud_art.pickup_icon_backdrop_model == Some(model.name.as_str())
                || title.hud_art.pickup_icon_models.is_some_and(|names| {
                    names.into_iter().flatten().any(|name| name == model.name)
                }))
        {
            icon_srcs.push(model.src.as_str());
        }
        let is_wanted = is_bar
            || oag_race::sight::is_sight_widget(&model.name)
            || icon_names.contains(&model.name.as_str());
        if !is_wanted || model.src.is_empty() {
            continue;
        }
        // Several widgets can share one model (four sight brackets do); the
        // sheet wants it once.
        if !wanted.contains(&model.src.as_str()) {
            wanted.push(model.src.as_str());
        }
    }

    let mut out = Vec::new();
    let mut scales = Vec::new();
    for src in wanted {
        let (model, blob) = match read_model(archives, src) {
            Ok(read) => read,
            Err(why) => {
                report.push(format!("HUD model {src}: {why:#}"));
                continue;
            }
        };
        // A gauge model is a polygon strip, not a quad: rasterised flat, in the state of a full
        // bar (the model's own texture track at its end) so the draw can crop it. A weapon icon
        // is a shaped mesh over a strip of several glyphs (Pure's are 128x16 sheets), so it is
        // rasterised too, at the state its offset track holds the glyph in (`held_at`), rather than stretching the whole texture over its
        // bounding box.
        let is_icon = icon_srcs.contains(&src);
        if bar_srcs.contains(&src) || is_icon {
            let seconds = if is_icon {
                model_raster::held_at(&model)
            } else {
                model_raster::end_of_tracks(&model)
            };
            let scale = model_raster::pack_factor(&model, &blob);
            match model_raster::raster(&model, seconds, scale) {
                Some(flat) => {
                    let pixels = [flat.width * flat.scale, flat.height * flat.scale];
                    // The look-back markers want the empty slot's shape in white.
                    if title
                        .hud_art
                        .pickup_icon_backdrop_model
                        .is_some_and(|backdrop| {
                            layout
                                .models
                                .iter()
                                .any(|m| m.name == backdrop && m.src == src)
                        })
                    {
                        let mask = oag_hud::reverse_view::white_mask(
                            src, pixels[0], pixels[1], &flat.rgba,
                        );
                        scales.push((mask.src.clone(), flat.scale));
                        out.push(mask);
                    }
                    report.push(format!(
                        "HUD model {src}: drawn flat, {}x{} at {:?} from its origin, {} pixel(s) a unit",
                        flat.width, flat.height, flat.centre, flat.scale
                    ));
                    scales.push((src.to_string(), flat.scale));
                    out.push(oag_hud::sprite::DecodedImage {
                        src: src.to_string(),
                        width: pixels[0],
                        height: pixels[1],
                        rgba: flat.rgba,
                        quad_extent: Some([flat.width as f32, flat.height as f32]),
                        quad_centre: Some(flat.centre),
                        blend: if is_icon {
                            quad_blend(src, &model, report)
                        } else {
                            None
                        },
                    });
                }
                None => report.push(format!(
                    "HUD model {src} could not be drawn flat (no triangles or no texture)"
                )),
            }
            continue;
        }
        // One texture apiece, and the widget is what it draws. A model that
        // embeds none is reported rather than drawn untextured, which for a
        // white-on-nothing bracket would be an invisible quad.
        let Some(texture) = model.textures.iter().flatten().next() else {
            report.push(format!("HUD model {src} embeds no texture"));
            continue;
        };
        // The sheet is composed on the CPU, so this needs texels rather than a
        // binding. Every HUD model on both PSP titles is a `.vex`, whose
        // textures are always decoded RGBA8; only Wipeout HD's `.gtf` keeps
        // its blocks, and HD draws no sight or icon this way. Reported rather
        // than unwrapped, so the day that stops being true it says so instead
        // of panicking.
        let Some(rgba) = texture.rgba() else {
            report.push(format!(
                "HUD model {src}: its texture is block-compressed, which this sheet cannot compose"
            ));
            continue;
        };
        let blend = quad_blend(src, &model, report);
        report.push(format!(
            "HUD model {src}: {}x{}, quad {:?}, blend {blend:?}",
            texture.width,
            texture.height,
            quad_extent(&model)
        ));
        out.push(oag_hud::sprite::DecodedImage {
            src: src.to_string(),
            width: texture.width,
            height: texture.height,
            rgba: rgba.to_vec(),
            quad_extent: quad_extent(&model),
            quad_centre: None,
            blend,
        });
    }
    ModelArt {
        images: out,
        scales,
    }
}

/// The blend equation a `<Mode3D>` model's own batch declares, for the sheet
/// entry its texture becomes.
///
/// **Read off the file, not tabulated per model.** Every one of these widgets
/// is a single flat quad, so "the model's blend" is well defined: whatever its
/// one transparent batch put in `pass_mask`. All three of Pulse's sight models
/// declare `0x120e`, whose `0x0200` bit is
/// [`oag_vex::vex::BlendClass::Additive`] - and their textures are named
/// `gunsight_ADD.tga`, `gunsightdot_ADD.tga` and `LeachBeamSight_ADD_nomip.tga`
/// with alpha pinned at 250/255, so the shape lives in the *colour* channels
/// over a black field and an ordinary alpha blend can only draw it on a black
/// tile. Reading it here rather than naming the three models is what makes
/// Pure's ten icon models right the day a Pure disc is present to measure.
///
/// `None` when the model's batches are all opaque, which draws exactly as
/// before. A model whose batches **disagree** is reported and treated as
/// opaque rather than having one of them picked for it: none of the widgets
/// this walks is such a model, and guessing which batch speaks for a quad that
/// is not a quad is the invention this project's asset rule forbids. See
/// [`oag_hud::sprite::Placed::blend`].
fn quad_blend(
    src: &str,
    model: &oag_mesh::mesh::Model,
    report: &mut Vec<String>,
) -> Option<oag_vex::vex::BlendClass> {
    let mut declared: Vec<oag_vex::vex::BlendClass> = Vec::new();
    for draw in model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
    {
        if let Some(blend) = draw.blend
            && !declared.contains(&blend)
        {
            declared.push(blend);
        }
    }
    match declared.as_slice() {
        [] => None,
        [one] => Some(*one),
        several => {
            report.push(format!(
                "HUD model {src}: its batches declare {several:?}, which a single \
                 sheet quad cannot honour; drawn with the pipeline's own blend"
            ));
            None
        }
    }
}

/// A model's own flat quad, read off its vertex positions rather than
/// hand-measured: the widest span on `x` and on `y` across every vertex the
/// model carries.
///
/// `None` for a model with fewer than two vertices - not a quad at all - which
/// none of the sight or icon models are, but a reader elsewhere handing this a
/// track or a ship should not get a bogus `[0.0, 0.0]` back.
fn quad_extent(model: &oag_mesh::mesh::Model) -> Option<[f32; 2]> {
    let mut min = [f32::MAX, f32::MAX];
    let mut max = [f32::MIN, f32::MIN];
    for vertex in &model.vertices {
        for axis in 0..2 {
            min[axis] = min[axis].min(vertex.position[axis]);
            max[axis] = max[axis].max(vertex.position[axis]);
        }
    }
    if model.vertices.len() < 2 {
        return None;
    }
    Some([max[0] - min[0], max[1] - min[1]])
}

/// Reads the `.fnt` this source's language plugins fill `role` in with.
///
/// The same shape as `crate::boot::load_font`, which reads the front end's
/// `Default` face, and now the same read *and* the same resolution: both take
/// the filename off a `<Font>` slot rather than naming one, through the same
/// [`oag_ui::language::load::role_font`], and both go through
/// [`oag_assets::Archives::read_font`], so a PS2 source finds the glyph atlas
/// the disc keeps in the entry after the `.fnt` rather than falling back to 5x7.
/// Kept separate only so the report line says which font is being talked about.
///
/// `preferred` is the chosen language - the same one [`load_hud`] resolved
/// `strings` from - asked for `role` first; `role_font`'s own fallback across
/// every plugin only fires when the chosen one names nothing for it. **Scanning
/// every plugin in source order with no preference** would give a HUD asking
/// for the caption face whichever plugin was first, not the one the player
/// picked.
///
/// A source whose plugins fill in no such slot draws in 5x7 and says which role
/// went unanswered - see `oag_ui::language::roles` for what each disc fills in.
///
/// Both HUD fonts are pre-outlined on both Pulse pressings - six distinct greys,
/// alpha covering glyph *plus* border - so `Atlas::from_font`'s body/outline
/// split applies unchanged there; see `docs/formats/fnt.md`. Whether Pure's own
/// `HUDFont.fnt` is outlined the same way has not been measured.
pub(super) fn hud_font(
    archives: &mut oag_assets::Archives,
    languages: &[oag_ui::language::Language],
    preferred: Option<&oag_ui::language::Language>,
    role: &str,
    report: &mut Vec<String>,
) -> oag_ui::font::Atlas {
    let Some(name) = oag_ui::language::load::role_font(languages, preferred, role) else {
        report.push(format!(
            "no language plugin names a {role:?} font on this source; drawing with 5x7"
        ));
        return oag_ui::font::Atlas::build();
    };
    let border = oag_ui::language::load::role_border(languages, preferred, role);
    read_hud_font(archives, &name, role, border, report)
}

/// The face at `name`, drawn as the role `role`, with `border` pixels of `borderExtendPixels`.
fn read_hud_font(
    archives: &mut oag_assets::Archives,
    name: &str,
    role: &str,
    border: u32,
    report: &mut Vec<String>,
) -> oag_ui::font::Atlas {
    match archives.read_font(name).map_err(|e| e.to_string()) {
        Ok(font) => {
            report.push(format!(
                "HUD font {name} (role {role:?}): {}x{} atlas, {} glyph(s), line height {}",
                font.width,
                font.height,
                font.glyphs.len(),
                font.line_height
            ));
            // Omega's HUD faces are HD's at twice the pixel size under layouts that
            // author HD's numbers; the front end already lays its text out through
            // this scale (`1.0` on every other source), see
            // `oag_display::space::Space::font_texel_scale`.
            let (atlas, border) = oag_ui::font::Atlas::from_pack(
                archives, name, &font, border, "HUD font", None, report,
            )
            .unwrap_or_else(|| (oag_ui::font::Atlas::from_font(&font), border));
            atlas.with_border_extend(border).with_texel_scale(
                oag_display::space::Space::font_texel_scale(archives.layout.platform),
            )
        }
        Err(why) => {
            report.push(format!(
                "HUD font {name} (role {role:?}) unavailable ({why}); drawing with 5x7"
            ));
            oag_ui::font::Atlas::build()
        }
    }
}

/// What `--hud-head-to-head` cannot do on `layout`, or `None` when the layout carries the bar.
///
/// The pinned readout is drawn by `oag_hud`'s Head to Head swap, which needs the layout's
/// `HeadToHeadBar` (Pulse's arcade layout). Without it the gap sits under the `Position` label
/// as a stand-in, and a layout with neither draws nothing, which the pin must not do quietly.
#[cfg(feature = "view")]
pub(super) fn head_to_head_pin_gap(layout: Option<&oag_hud::Layout>) -> Option<&'static str> {
    let Some(layout) = layout else {
        return Some("no HUD layout was read, so nothing is drawn");
    };
    if layout.fill("HeadToHeadBar").is_some() {
        None
    } else if layout.label("Position").is_some() {
        Some("the layout has no HeadToHeadBar, so the gap is drawn under the place as a stand-in")
    } else {
        Some("the layout has no HeadToHeadBar and no place readout, so nothing is drawn")
    }
}

#[cfg(test)]
mod tests;
