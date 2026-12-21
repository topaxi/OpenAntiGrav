//! Wipeout 2048's campaign map and this build's two extra tiles, as the boot
//! hands them to the front end.
//!
//! Its own file rather than a stretch of `boot.rs`, for the reason every
//! sibling here gives: that file is baselined by `scripts/check-file-size.py`
//! and may shrink but not grow. Both halves are 2048's alone - the map is
//! `SP.xml`'s (`docs/formats/2048-campaign.md`) and the tiles are this
//! build's own additions to its mode grid (`oag_ui::frontend::touch`'s
//! module docs) - and both are read here, where the archives and the
//! language are in hand, so the front end receives text and cells and never
//! opens a file.

use oag_2048::campaign::callout::{Callout, ICONS, NAME_IDS, SEPARATOR, active_pads, texture};
use oag_2048::campaign::{EClass, EventKind, SPEED_LAP_SHAPES, shapes};
use oag_ui::frontend::{
    EventCard, EventIcon, ExtraTile, ICON_DENSITIES, Launch, MapEvent, icon_key,
};
use oag_ui::language::StringTable;

/// The campaign file's entry name.
const SP_XML: &str = oag_2048::campaign::SP_XML;

/// This title's own `XPRanks.xml`, which ranks the profile's shared XP total
/// ([`super::reveals2048`]).
pub(super) fn xp_ranks(archives: &mut oag_assets::Archives) -> Option<oag_tables::xp::Ranks> {
    oag_2048::campaign::xp_tables(archives).map(|(_, ranks)| ranks)
}

/// Every `SP.xml` event that has a map cell, as the map draws it.
///
/// **Filtered by what the file says, not by a save.** The 21 instances with
/// no `M_X`/`M_Y` are the multiplayer twins (`MP_*`, also carried by
/// `SP.xml`) and have no cell to draw at; the five `E3_*` instances do carry
/// cells and are left out too, by name - they are the E3 demo's races,
/// authored in the same file, and whether the shipped game ever shows them
/// is unmeasured, so they are named here as the one exclusion rather than
/// drawn as campaign events. Every event past that filter gets a
/// [`MapEvent::requires`] off `oag_2048::campaign::unlock_gates` - disc-only,
/// same as everything else here - but this function alone never decides
/// which are actually locked: that needs a save, which nothing in `boot`
/// reads, so `Frontend::refresh_campaign_progress` is what a caller with one
/// (`Session::finish_loading`) calls once these events reach the front end.
pub(super) fn map_events(
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    nodes: &oag_title::NodeMap,
    report: &mut Vec<String>,
) -> Vec<MapEvent> {
    let text = match archives
        .read_name(SP_XML)
        .map_err(|e| e.to_string())
        .and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()))
    {
        Ok(text) => text,
        Err(why) => {
            report.push(format!(
                "{}: {why} - the campaign map has no events",
                SP_XML
            ));
            return Vec::new();
        }
    };
    let doc = oag_2048::campaign::parse(&text);
    let events = oag_2048::campaign::events(&doc);
    // Every event's own gate, by name - disc-only (no save, no `Store`), so
    // this stays a plain read even though what unlocks a gate is not
    // decided until `Frontend::refresh_campaign_progress` runs, later, once
    // a save is in hand. See `oag_2048::campaign::unlock_gates`'s own doc.
    let gates = oag_2048::campaign::unlock_gates(&doc);
    let roles = oag_2048::campaign::map_roles(&doc);
    // The rank test never decides a chain member.
    let chain = oag_tables::mjolnir::campaign::unlocks::chain_members(&doc);
    let mut out = Vec::new();
    let mut without_cell = 0usize;
    let mut demo = 0usize;
    for event in &events {
        let (Some(x), Some(y)) = (event.x, event.y) else {
            without_cell += 1;
            continue;
        };
        if event.name.starts_with("E3_") {
            demo += 1;
            continue;
        }
        let requires = gates
            .iter()
            .find(|(name, _)| *name == event.name)
            .and_then(|(_, gate)| gate.clone());
        let circuit = event
            .track
            .and_then(|track| oag_2048::campaign::track_for(&doc, track))
            .map(|track| track.display_name)
            .unwrap_or_else(|| "no circuit".to_string());
        let class = event
            .speed_class
            .and_then(EClass::from_ordinal)
            .map(|class| class.as_str());
        let mode = oag_2048::campaign::engine_mode(event).unwrap_or("unknown mode");
        // The disc's own four mode icons - see `EventIcon`'s own doc
        // comment. Chosen by the event's class the way the executable does:
        // each `GameMode_*` constructor writes its own icon ordinal
        // (`FUN_81061040`), `GameMode_SpeedLapRace` `3` - the stopwatch. That
        // takes all 53 of its events, the 13 timed races (`"2048 - Event 3"`,
        // laps and a `BEAT M:SS` pass) as well as the 40 with `laps == 0`.
        let kind = match event.typedef_id {
            oag_tables::mjolnir::campaign::typedef::RACE_A => EventIcon::SpeedLap,
            _ => match event.kind {
                EventKind::Zone => EventIcon::Zone,
                EventKind::Elimination => EventIcon::Elimination,
                EventKind::Race => EventIcon::Race,
            },
        };
        let mut detail = format!("{circuit} / {}", mode.replace('_', " "));
        if let Some(class) = class {
            detail.push_str(&format!(" / {class}"));
        }
        if let Some(laps) = event.laps.filter(|&laps| laps > 0) {
            detail.push_str(&format!(" / {laps} laps"));
        }
        // The description idstring is mostly empty on the disc
        // (`2048_EVENT_3` resolves to `""`); where it says something, it
        // is appended.
        if let Some(text) = event
            .description
            .as_deref()
            .and_then(|id| strings.get(id))
            .filter(|text| !text.trim().is_empty())
        {
            detail.push_str(&format!(" - {text}"));
        }
        // Both read off the same `Instance` this event's own fields already
        // came from - `oag_2048::campaign::craft`'s own doc comment for what
        // each means and why they never coexist on the real file.
        let (forced_craft, refused_craft) = match doc.instance(event.instance_id) {
            Some(instance) => (
                oag_2048::campaign::craft::forced_craft(&doc, instance),
                oag_2048::campaign::craft::refused_craft(&doc, instance),
            ),
            None => (None, Vec::new()),
        };
        let tweak = |tag: &str| {
            doc.instance(event.instance_id)
                .and_then(|instance| instance.field(tag))
                .and_then(oag_tables::mjolnir::Field::int)
                .and_then(|value| i32::try_from(value).ok())
                .unwrap_or(0)
        };
        let Some((col, row)) = nodes.nudged(
            0,
            (x, y),
            (tweak("M_CANVASTWEAK_X"), tweak("M_CANVASTWEAK_Y")),
        ) else {
            without_cell += 1;
            continue;
        };
        let card = event_card(&doc, event, kind, strings);
        out.push(MapEvent {
            shape: shapes::of(card.button_shape),
            name: event.name.clone(),
            #[expect(
                clippy::cast_precision_loss,
                reason = "a canvas cell is under 401 across and 120 down"
            )]
            x: col as f32,
            #[expect(
                clippy::cast_precision_loss,
                reason = "a canvas cell is under 401 across and 120 down"
            )]
            y: row as f32,
            detail,
            requires,
            kind,
            forced_craft,
            refused_craft,
            card,
            rank_gated: oag_2048::campaign::is_rank_gated(&doc, event),
            rank_required: event
                .rank_required
                .filter(|_| !chain.contains(&event.instance_id)),
            tier: None,
            role: roles
                .iter()
                .find(|(name, _)| *name == event.name)
                .map_or(oag_title::MapRole::Side, |(_, role)| *role),
        });
    }
    report.push(format!(
        "{}: {} event(s) on the campaign map, {without_cell} with no cell skipped, {demo} E3 demo event(s) left out",
        SP_XML,
        out.len()
    ));
    out
}

/// The campaign map and the extra tiles of a touch front end, both empty on a
/// title without one.
pub(super) fn touch_menus(
    touch: bool,
    (archives, strings, report): (&mut oag_assets::Archives, &StringTable, &mut Vec<String>),
    (language, title): (Option<&str>, &oag_title::Title),
) -> (Vec<MapEvent>, Vec<ExtraTile>) {
    let Some(nodes) = title
        .front_end
        .and_then(|front_end| front_end.touch.as_ref())
        .filter(|_| touch)
        .map(|touch| &touch.map_nodes)
    else {
        return (Vec::new(), Vec::new());
    };
    let updated = !archives.patch.is_empty();
    (
        map_events(archives, strings, nodes, report),
        extra_tiles(language, title, archives.layout.platform, updated),
    )
}

/// This build's own tiles: the rows of the menu tree built for 2048 that open the race
/// box, every submenu attached under it (REPLAYS, and RACE REMIX with `oag.remix` on) and
/// MULTIPLAYER, in that order, labelled as that tree labels them (so a mod that words
/// them differently, or the language, reaches the tile too). A row that is not there
/// (a mod turned off) is no tile.
///
/// 2048's grid is the disc's own touch front end and not a page of this tree, so
/// the tree supplies only the words and the destinations
/// ([`oag_ui::frontend::Launch::Page`]); the positions are chosen
/// (`oag_ui::frontend::EXTRA_TILES`). A language with no project file of its own
/// falls back to the English text, as every row does.
pub(super) fn extra_tiles(
    language: Option<&str>,
    title: &oag_title::Title,
    platform: oag_assets::Platform,
    updated: bool,
) -> Vec<ExtraTile> {
    let built = crate::mods::Mods::load_for_profile().and_then(|mods| {
        mods.build(
            oag_ui::menu::BUILT_IN,
            language,
            Some(oag_ui::menu::For {
                title,
                platform,
                updated,
            }),
        )
    });
    let built = match built {
        Ok(built) => built,
        Err(error) => {
            log::warn!("2048's own tiles: {error:#}");
            return Vec::new();
        }
    };
    tiles_of(&built.definition, title.main_menu.rows_for(updated))
}

/// Tells `frontend` how many pixels of a `size` picture one layout unit takes, for the
/// raster of an icon of ours.
pub(crate) fn scale_tile_icons(frontend: &mut oag_ui::frontend::Frontend, size: (u32, u32)) {
    frontend.set_pixels_per_unit(crate::render::hud_pixels_per_grid(
        frontend.space(),
        (0.0, 0.0, size.0 as f32, size.1 as f32),
    ));
}

/// `sheet` with the rasters of every drawing of ours among `tiles`, for a grid whose tiles
/// are those of `title`.
pub(super) fn with_tile_icons(
    sheet: oag_hud::sprite::Sheet,
    tiles: &[ExtraTile],
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> oag_hud::sprite::Sheet {
    let Some(side) = title
        .front_end
        .and_then(|front_end| front_end.touch.as_ref())
        .and_then(|touch| touch.game_mode_choice.first())
        .map(|button| button.width)
    else {
        return sheet;
    };
    let images = tiles
        .iter()
        .filter_map(|tile| tile.icon)
        .flat_map(|icon| icon_images(icon, side, report))
        .collect();
    sheet.extended_with(&[], images, report)
}

/// `icon`'s rasters for the front end's sheet, one per [`ICON_DENSITIES`] step of a tile
/// `side` layout units wide.
fn icon_images(
    icon: oag_title::main_menu::TileIcon,
    side: f32,
    report: &mut Vec<String>,
) -> Vec<oag_hud::sprite::DecodedImage> {
    let drawing = match oag_hud::svg::VectorIcon::parse(icon.key.to_string(), icon.svg) {
        Ok(drawing) => drawing,
        Err(error) => {
            report.push(format!("tile icon {}: {error}", icon.key));
            return Vec::new();
        }
    };
    ICON_DENSITIES
        .iter()
        .enumerate()
        .filter_map(|(step, density)| {
            let pixels = (side * density).round() as u32;
            Some(oag_hud::sprite::DecodedImage {
                src: icon_key(icon.key, step),
                width: pixels,
                height: pixels,
                rgba: drawing.rasterise(pixels, pixels)?,
                quad_extent: None,
                quad_centre: None,
                blend: None,
            })
        })
        .collect()
}

/// [`extra_tiles`] off a built tree, `rows` being the title's own main-menu rows: a row
/// one of them names takes that disc tile's place (`oag_title::OriginalRow::tile`).
pub(super) fn tiles_of(
    definition: &oag_ui::menu::Definition,
    rows: &[oag_title::OriginalRow],
) -> Vec<ExtraTile> {
    let page = &definition.pages[definition.root];
    let racebox = page.row_with_id("racebox");
    let under_racebox = (0..page.entries.len())
        .filter(|&row| page.is_attached(row) && Some(page.family_of(row)) == racebox);
    racebox
        .into_iter()
        .chain(under_racebox)
        .chain(page.row_with_id("multiplayer"))
        .filter_map(|row| match &page.entries[row] {
            oag_ui::menu::Entry::Submenu { label, target } => {
                let original = rows.iter().find_map(|original| {
                    let tile = original.tile?;
                    (page.row_with_id(tile.row) == Some(row)).then_some((original.disc_id, tile))
                });
                Some(ExtraTile {
                    label: label.clone(),
                    launch: Launch::Page(definition.pages[*target].id.clone()),
                    replaces: original.map(|(disc_id, _)| disc_id),
                    icon: original.and_then(|(_, tile)| tile.icon),
                })
            }
            _ => None,
        })
        .collect()
}

/// The ten circuits `FUN_81060744` (`0x810f1196`'s photo call) and
/// `FUN_81060584` (the emblem) name-match `M_TRACKNAME` against. The
/// executable's own table also carries the DLC circuits and their `_R`
/// reverses, none of which `SP.xml` authors an event on.
const CARD_TRACKS: [&str; 10] = [
    "square",
    "park",
    "tower",
    "mall",
    "bridge",
    "arena",
    "subway",
    "cathedral",
    "sol",
    "altima",
];

/// `GameModeObjective_FormatText` (`FUN_812b671a`)'s ordinal-to-wording table
/// plus the per-mode override it offers first (`vtable+0x6c`; eight
/// `GameMode_*` vtables share the slot). The override matters for
/// `BEAT_VALUE` (`2`) only. Of the eight, `GameMode_ZoneRace`'s (mode icon
/// ordinal `0`) is `FUN_812c4a2a` (`"%s : %d"` over `FE_ZONE_TARGET`),
/// `GameMode_SpeedLapRace`'s (ordinal `3`) is `FUN_812c1011`
/// (`MP-Objective_Beat_1` over the target as `M:SS`, `FUN_8114f252`), and the
/// other six keep the base class's `return 0` (`0x813ea238`), so their
/// `BEAT_VALUE` falls through to `FE_SCORE_POINTS` (`SCORE %d POINTS`) -
/// Elimination (ordinal `1`) among them. The class of an event is its
/// typedef, not its [`EventKind`], which merges the two race typedefs.
pub(crate) fn objective_text(
    strings: &StringTable,
    typedef_id: i64,
    objective_type: i64,
    target: i64,
) -> Option<String> {
    use oag_tables::mjolnir::campaign::typedef;
    if objective_type == 2 {
        if typedef_id == typedef::ZONE {
            let head = strings.get("FE_ZONE_TARGET")?;
            return Some(format!("{head} : {target}"));
        }
        if typedef_id == typedef::RACE_A {
            let beat = strings.get("MP-Objective_Beat_1")?;
            return Some(beat.replace("%s", &centiseconds_as_clock(target)));
        }
    }
    let id = match (objective_type, target) {
        (1, _) => "SP_Objective_Finish",
        (2, _) => "FE_SCORE_POINTS",
        (4, 1) => "ER_FINISH_1ST",
        (4, 2) => "ER_FINISH_2ND",
        (4, 3) => "ER_FINISH_3RD",
        (4, _) => "ER_FINISH_IN_POS",
        (7, _) => "FE_ELIMINATE_OPP",
        _ => return None,
    };
    let text = strings.get(id)?;
    Some(text.replace("%d", &target.to_string()))
}

/// `FUN_8114f252`: hundredths of a second as `M:SS`, saturating at `9:59`,
/// with `0xffff` (the "no time" sentinel) reading as zero.
fn centiseconds_as_clock(centiseconds: i64) -> String {
    let centiseconds = if centiseconds == 0xffff {
        0
    } else {
        centiseconds.max(0)
    };
    let seconds = centiseconds / 100;
    let (minutes, seconds) = if seconds / 60 > 9 {
        (9, 59)
    } else {
        (seconds / 60, seconds % 60)
    };
    format!("{minutes}:{seconds:02}")
}

/// `FUN_8105dcb8` loads one `Team_Logos` texture per native team; `FUN_81061808`
/// picks it by the team's own string. Piranha's file is spelt `Pirhana` on the
/// disc, and AG Systems' `AG-SYS`.
fn team_logo(team: &str) -> Option<&'static str> {
    Some(match team {
        "Feisar2048" => r"Data\FE\NewImages\Team_Logos\Icon_Team_Feisar.gtf",
        "AG_Systems2048" => r"Data\FE\NewImages\Team_Logos\Icon_Team_AG-SYS.gtf",
        "Qirex2048" => r"Data\FE\NewImages\Team_Logos\Icon_Team_Qirex.gtf",
        "Auricom2048" => r"Data\FE\NewImages\Team_Logos\Icon_Team_Auricom.gtf",
        "Piranha2048" => r"Data\FE\NewImages\Team_Logos\Icon_Team_Pirhana.gtf",
        _ => return None,
    })
}

/// `FUN_81061808`'s class icon for a `(team, variant)` id: variants `1`-`3`
/// are combat, agility and speed (`Icon_Ship_Combat`, `_Agility`, `_Racer`),
/// `4` is the prototype, whose icon depends on which class the team's
/// prototype is (AG Systems agility, Qirex and Auricom combat, the rest
/// speed).
fn ship_class_icon(team: &str, variant: &str) -> Option<&'static str> {
    Some(match (variant, team) {
        ("1", _) => r"Data\FE\NewImages\Team_Logos\Icon_Ship_Combat.gtf",
        ("2", _) => r"Data\FE\NewImages\Team_Logos\Icon_Ship_Agility.gtf",
        ("3", _) => r"Data\FE\NewImages\Team_Logos\Icon_Ship_Racer.gtf",
        ("4", "AG_Systems2048") => r"Data\FE\NewImages\Team_Logos\Icon_Ship_Agility_proto.gtf",
        ("4", "Qirex2048" | "Auricom2048") => {
            r"Data\FE\NewImages\Team_Logos\Icon_Ship_Combat_proto.gtf"
        }
        ("4", _) => r"Data\FE\NewImages\Team_Logos\Icon_Ship_Racer_proto.gtf",
        _ => return None,
    })
}

/// The speed class glyph's texture for an `M_SPEEDCLASS` ordinal.
pub(super) fn class_icon(class: i64) -> Option<String> {
    let class = usize::try_from(class).ok()?;
    oag_ui::frontend::CARD_TEXTURES
        .iter()
        .copied()
        .filter(|t| t.contains(r"speedclass\"))
        .nth(class)
        .map(str::to_string)
}

/// The class's caption under the glyph on the rules page. `FUN_812b26cc`:
/// ordinals `0` and `1` both read `Speed_Class_C_0`.
pub(super) fn class_label(strings: &StringTable, class: i64) -> Option<String> {
    let id = match class {
        0 | 1 => "Speed_Class_C_0",
        2 => "Speed_Class_B_0",
        3 => "Speed_Class_A_0",
        4 => "Speed_Class_A_Plus_0",
        _ => return None,
    };
    strings.get(id).map(str::to_string)
}

/// The leaderboard page's own words.
pub(super) fn card_tabs(strings: &StringTable) -> oag_ui::frontend::CardTabs {
    let word = |id: &str| strings.get(id).map(str::to_string).unwrap_or_default();
    oag_ui::frontend::CardTabs {
        tabs: [word("FE_PERSONAL"), word("FE_FRIENDS"), word("FE_GLOBAL")],
        current_best: word("FE_CURRENT_BEST"),
    }
}

/// The mode page's paragraph for the event whose kind word is `kind_id`
/// (`CampaignEventCard_DrawModePage`: `Tut_Event_Zone_1`, `_Combat_1`, `_Race_1`,
/// `_Speed_Lap_1`, `_Time_Trial_1`), resolved.
pub(super) fn mode_body(strings: &StringTable, kind_id: &str) -> Option<String> {
    let id = match kind_id {
        "IG_HUD_RACE" => "Tut_Event_Race_1",
        "Speed Lap" => "Tut_Event_Speed_Lap_1",
        "Time Trial" => "Tut_Event_Time_Trial_1",
        "Zone" => "Tut_Event_Zone_1",
        "FE_GAMEMODE_ELIM" => "Tut_Event_Combat_1",
        _ => return None,
    };
    strings.get(id).map(str::to_string)
}

/// What one event's card says, off the same instances the map already read.
fn event_card(
    doc: &oag_2048::campaign::Document,
    event: &oag_2048::campaign::Event,
    kind: EventIcon,
    strings: &StringTable,
) -> EventCard {
    let track = event
        .track
        .and_then(|track| oag_2048::campaign::track_for(doc, track));
    let known = track
        .as_ref()
        .map(|track| track.track_name.as_str())
        .filter(|name| CARD_TRACKS.contains(name));
    let photo = known.map(|name| {
        let mut chars = name.chars();
        let head: String = chars
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect();
        // `FUN_81060744`'s `isZone` (`event+0x190 == 0`, the Zone class) picks
        // the `Zone<Name>` file of the same circuit.
        let zone = if kind == EventIcon::Zone { "Zone" } else { "" };
        format!(
            r"Data\FE\NewImages\trackscreens\{zone}{head}{}.gtf",
            chars.as_str()
        )
    });
    let emblem = known.map(|name| format!(r"Data\FE\NewImages\tracks\{name}.gtf"));
    let objective = event
        .pass_objective
        .and_then(|reference| oag_2048::campaign::objective_for(doc, reference));
    // `FUN_810535fe` and `FUN_81055150` draw the class glyph only when the
    // mode ordinal `+0x190` is not `0`: a Zone event has none.
    let has_class = kind != EventIcon::Zone;
    let class_icon = event.speed_class.filter(|_| has_class).and_then(class_icon);
    // `FUN_812b021a`: the line under the title, by the same ordinal. The
    // timed class says `SPEED LAP` when `M_BUTTONSHAPE` is `5` or `6` and
    // `TIME TRIAL` otherwise; Elimination's own word is `FE_GAMEMODE_ELIM`
    // (`COMBAT`).
    let shape = doc
        .instance(event.instance_id)
        .and_then(|instance| instance.field("M_BUTTONSHAPE"))
        .and_then(oag_2048::campaign::Field::int);
    let kind_id = match kind {
        EventIcon::Race => "IG_HUD_RACE",
        EventIcon::SpeedLap if shape.is_some_and(|shape| SPEED_LAP_SHAPES.contains(&shape)) => {
            "Speed Lap"
        }
        EventIcon::SpeedLap => "Time Trial",
        EventIcon::Zone => "Zone",
        EventIcon::Elimination => "FE_GAMEMODE_ELIM",
    };
    let instance = doc.instance(event.instance_id);
    let class_label = event
        .speed_class
        .filter(|_| has_class)
        .and_then(|class| class_label(strings, class));
    let lap_label = event.laps.filter(|&laps| laps > 0).and_then(|laps| {
        let id = if laps == 1 {
            "Callout_Lap"
        } else {
            "Callout_Laps"
        };
        Some(strings.get(id)?.replace("%d", &laps.to_string()))
    });
    let forced_craft = instance
        .and_then(|instance| oag_2048::campaign::craft::forced_craft(doc, instance))
        .map(|id| {
            let (team, variant) = id.split_once(['\\', '/']).unwrap_or((&id, ""));
            let team = team.to_string();
            oag_ui::frontend::CardCraft {
                logo: team_logo(&team).map(str::to_string),
                type_icon: ship_class_icon(&team, variant).map(str::to_string),
                caption: craft_caption(strings, &team, variant),
            }
        });
    // `FUN_810535fe` draws a glyph for each class `GameModeBase_IsShipTypeAllowed`
    // still allows, but only when any of the four prevent flags is set.
    let restriction = instance.map(oag_2048::campaign::craft::restriction);
    let allowed_classes = match restriction {
        Some(flags) if flags.iter().any(|&flag| flag) => [
            ("Icon_Ship_Combat_1col", "FE_SHIP_COMBAT_ONLY", flags[0]),
            ("Icon_Ship_Agility_1col", "FE_SHIP_AGILITY_ONLY", flags[1]),
            ("Icon_Ship_Racer_1col", "FE_SHIP_SPEED_ONLY", flags[2]),
        ]
        .into_iter()
        .filter(|(_, _, prevented)| !prevented)
        .filter_map(|(icon, id, _)| {
            Some(oag_ui::frontend::CardRestriction {
                icon: format!(r"Data\FE\NewImages\Team_Logos\{icon}.gtf"),
                label: strings.get(id)?.to_string(),
            })
        })
        .collect(),
        _ => Vec::new(),
    };
    let word = |id: &str| strings.get(id).map(str::to_string).unwrap_or_default();
    let trophy = oag_2048::campaign::trophy::art_for(&event.name, shape).map(|art| {
        oag_ui::frontend::CardTrophy {
            texture: art.texture,
            header: word(&art.header_id),
            callout: word(&art.callout_id),
        }
    });
    let weapons = oag_2048::campaign::callout::for_event(doc, event)
        .and_then(|callout| card_weapons(strings, callout));
    let elite = event
        .elite_objective
        .and_then(|reference| oag_2048::campaign::objective_for(doc, reference));
    EventCard {
        weapons,
        active_weapon_pads: active_pads(doc, event),
        button_shape: shape,
        elite_label: strings.get("FE_ELITE_PASS").map(str::to_string),
        elite_objective: elite.and_then(|objective| {
            objective_text(
                strings,
                event.typedef_id,
                objective.objective_type?,
                objective.target.unwrap_or(0),
            )
        }),
        has_trophy_page: oag_2048::campaign::trophy::has_page(shape),
        trophy,
        class_label,
        lap_label,
        forced_craft,
        allowed_classes,
        tabs: card_tabs(strings),
        title: track.map(|track| track.display_name).unwrap_or_default(),
        kind_label: strings.get(kind_id).map(str::to_string),
        description: instance
            .and_then(|instance| instance.field("M_DESCRIPTION"))
            .and_then(|field| field.value())
            .and_then(|id| strings.get(id))
            .filter(|text| !text.is_empty())
            .map(str::to_string),
        mode_body: mode_body(strings, kind_id),
        pass_label: strings.get("FE_PASS").map(str::to_string),
        has_objective: objective.is_some(),
        objective: objective.and_then(|objective| {
            objective_text(
                strings,
                event.typedef_id,
                objective.objective_type?,
                objective.target.unwrap_or(0),
            )
        }),
        laps: event.laps.filter(|&laps| laps > 0),
        class_icon,
        photo,
        emblem,
        target: None,
    }
}

/// `FUN_81061808`'s caption: `"%s %s"` of the team's label and the craft
/// class's (`WOShipModelData_LiveryLabelId`: variants `1`-`3` are combat,
/// agility and speed, `4` the prototype).
fn craft_caption(strings: &StringTable, team: &str, variant: &str) -> String {
    let team_label = strings
        .get(team)
        .map_or_else(|| team.to_string(), str::to_string);
    let class_id = match variant {
        "1" => "FE_SHIP_COMBAT",
        "2" => "FE_SHIP_AGILITY",
        "3" => "FE_SHIP_SPEED",
        "4" => "FE_SHIP_PROTO",
        _ => return team_label,
    };
    match strings.get(class_id) {
        Some(class) => format!("{team_label} {class}"),
        None => team_label,
    }
}

/// What the weapon callout draws for `callout`, `None` when it draws nothing.
pub(super) fn card_weapons(
    strings: &StringTable,
    callout: Callout,
) -> Option<oag_ui::frontend::CardWeapons> {
    let single = |stem: &str, id: &str| oag_ui::frontend::CardWeapons {
        icons: vec![texture(stem)],
        caption: strings.get(id).map(str::to_string).unwrap_or_default(),
    };
    Some(match callout {
        Callout::Nothing => return None,
        Callout::WeaponsOff => single("weapons_off", "Event_Variable_Weapons_Off_0"),
        Callout::OffensiveOff => single("offensive_off", "Event_Variable_Offensive_1"),
        Callout::DefensiveOff => single("defensive_off", "Event_Variable_Defensive_1"),
        Callout::Weapons(bits) => oag_ui::frontend::CardWeapons {
            icons: bits.iter().map(|&bit| texture(ICONS[bit])).collect(),
            caption: bits
                .iter()
                .filter_map(|&bit| strings.get(NAME_IDS[bit]))
                .collect::<Vec<_>>()
                .join(SEPARATOR),
        },
    })
}

/// The weapon callout of a cell that races with weapons off.
pub(super) fn weapons_off(strings: &StringTable) -> Option<oag_ui::frontend::CardWeapons> {
    card_weapons(strings, Callout::WeaponsOff)
}

/// The ordinal of the speed class `name` spells, `None` for a name that is not
/// one (a Zone cell's `class` is the word `Zone`).
pub(super) fn class_ordinal(name: &str) -> Option<i64> {
    EClass::ALL
        .into_iter()
        .find(|class| class.as_str().eq_ignore_ascii_case(name))
        .map(EClass::ordinal)
}

/// Every texture the cards of `events` ask for beyond the fixed set.
pub(super) fn card_textures(events: &[MapEvent]) -> Vec<&str> {
    let mut names: Vec<&str> = oag_ui::frontend::CARD_TEXTURES.to_vec();
    for card in events.iter().map(|event| &event.card) {
        let craft = card.forced_craft.as_ref();
        let logo = craft.map(|c| &c.logo).unwrap_or(&None);
        let icon = craft.map(|c| &c.type_icon).unwrap_or(&None);
        let art = card.trophy.as_ref().map(|t| &t.texture);
        let weapon_icons = card.weapons.iter().flat_map(|w| w.icons.iter());
        for name in weapon_icons {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        for name in [
            card.photo.as_ref(),
            card.emblem.as_ref(),
            logo.as_ref(),
            icon.as_ref(),
            art,
        ]
        .into_iter()
        .flatten()
        {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
    }
    names
}

/// Names each circuit `tracks` offers that `names` left unnamed from the
/// campaign file's `TrackDefinition`s, where the source has one.
///
/// The ten circuits of 2048 carry no key into `entries.xml` on Vita, but the
/// file authors a `TrackDefinition` for each: `M_TRACKNAME` is the `PI_Track` id
/// and `M_DISPLAYNAME` its name (`docs/formats/2048-campaign.md`,
/// "`TrackDefinition` resolves to a circuit by its own `M_TRACKNAME`"). A source
/// with no such file leaves `names` as it was.
pub(super) fn name_circuits(
    archives: &mut oag_assets::Archives,
    tracks: &[oag_raceplay::catalogue::Track],
    names: &mut oag_ui::language::CircuitNames,
) {
    let Some(text) = archives
        .read_name(SP_XML)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
    else {
        return;
    };
    let document = oag_tables::mjolnir::parse(&text);
    for definition in oag_tables::mjolnir::campaign::tracks(&document) {
        if let Some(track) = tracks
            .iter()
            .find(|track| track.id.eq_ignore_ascii_case(&definition.track_name))
        {
            names.name_if_absent(&track.id, &definition.display_name, SP_XML);
        }
    }
}

/// The screens of a campaign map a title's own menus hand off to
/// ([`oag_title::TouchFrontEnd::canvas_definition`]), parsed with the skin's
/// globals as fallbacks. `None` on a title whose touch front end is its whole
/// front end (2048: the root includes the map), and on one that names no
/// definition; a file that will not read is reported and leaves no map.
pub(super) fn map_screens(
    archives: &mut oag_assets::Archives,
    front_end: &oag_title::FrontEnd,
    skin: &oag_ui::screen::Screens,
    report: &mut Vec<String>,
) -> Option<oag_ui::screen::Screens> {
    let touch = front_end.touch.filter(|_| front_end.menu.is_some())?;
    let name = touch.canvas_definition?;
    match super::load_included_screens(archives, name, skin) {
        Ok(screens) if screens.by_name(touch.canvas_screen).is_some() => Some(screens),
        Ok(_) => {
            report.push(format!(
                "{name}: no screen {:?} - the campaign map has no canvas",
                touch.canvas_screen
            ));
            None
        }
        Err(error) => {
            report.push(format!("{name}: {error:#} - no campaign map"));
            None
        }
    }
}
