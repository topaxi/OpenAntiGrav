//! The start gantry's own placement and the track's authored visibility
//! partition - two readings off the same track file, built back to back
//! because the gantry's billboard-placeholder strip has to land on
//! `track_model` before the visibility build reads its final geometry.
//!
//! Split out of `load.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::super::*;

/// The start-board mode of a race mode, for the modes this engine runs that a title
/// gives a board of their own. Combat has no `Mode` yet, so its board stays listed in
/// the title's table and nothing selects it.
fn gantry_mode(mode: Mode) -> Option<oag_title::adverts::GantryMode> {
    match mode {
        Mode::Zone => Some(oag_title::adverts::GantryMode::Zone),
        Mode::ZoneBattle => Some(oag_title::adverts::GantryMode::ZoneBattle),
        Mode::Detonator => Some(oag_title::adverts::GantryMode::Detonator),
        _ => None,
    }
}

/// Whether `mode` on `title` swaps the per-slot adverts for the one shared
/// texture of the stage's offscreen target ([`crate::zone_equaliser`]). `fallback` is the
/// title's where this circuit is graded by the title-wide table.
pub(super) fn zone_shares_texture(
    title: &oag_title::Title,
    mode: Mode,
    fallback: Option<&oag_title::ZoneFallback>,
) -> bool {
    title.adverts.is_some_and(|spec| match mode {
        Mode::Zone => spec.zone_shares_one_texture,
        Mode::Detonator => {
            spec.detonator_shares_one_texture
                || fallback.is_some_and(|f| f.detonator_shares_billboards)
        }
        _ => false,
    })
}

/// Which advert pass `title` runs in `mode`, and why none does when it does not.
///
/// A race whose zone effects bind one shared texture in place of
/// the per-slot targets draws no advert: slots 1 to 7 show that texture
/// instead.
pub(super) fn adverts_for<'a>(
    title: &'a oag_title::Title,
    mode: Mode,
    fallback: Option<&oag_title::ZoneFallback>,
) -> (Option<&'a oag_title::adverts::Adverts>, &'static str) {
    let zone_shared = zone_shares_texture(title, mode, fallback);
    let reason = if zone_shared {
        "a race on the Zone effects binds one shared billboard texture to every slot but 8 here"
    } else {
        "this title's advert pass is not measured"
    };
    (title.adverts.filter(|_| !zone_shared), reason)
}

/// The title's advert spec where slot 8 is drawn as a card
/// ([`oag_title::adverts::Adverts::gantry_card`]), whatever the mode does to
/// the other slots.
pub(super) fn gantry_card(title: &oag_title::Title) -> Option<&oag_title::adverts::Adverts> {
    title.adverts.filter(|spec| spec.gantry_card)
}

/// Places the start gantry (see [`gantry::place`]) and builds the track's
/// [`TrackVisibility`] partition, in that order - `track_model` is stripped
/// of its billboard-slot placeholders in between, which is why both live in
/// one function rather than two: a caller pulling them apart would have to
/// reproduce that ordering itself to get the same picture.
///
/// `ps3_geometry` is the `.rcsmodel` beside the `.vex`, and `geometry_name` the
/// name it was read under: the presence decides which path runs, and the bytes
/// are asked for one thing only - a 2048-lineage model's mesh-object count, to
/// check a `.pvs` against.
///
/// `board_from` is the host title's circuit whose card a track file's own start board shows
/// (`[art.start_board]`), `None` for a disc circuit and for a track file without a board. Its
/// manifest is read for slot 8 alone.
#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    archives: &mut oag_assets::Archives,
    track: &str,
    track_model: &mut Model,
    track_blob: &[u8],
    ai: &AiTrack,
    ps3_geometry: Option<&[u8]>,
    geometry_name: Option<&str>,
    vex_geometry: bool,
    (adverts_spec, adverts_off): (Option<&oag_title::adverts::Adverts>, &str),
    gantry_card: Option<&oag_title::adverts::Adverts>,
    board_from: Option<&str>,
    zone_shared: bool,
    title_wide_grade: bool,
    options: &crate::Options,
    start_position: Option<&StartPosition>,
    screens: Option<&mut crate::video_screens::Screens>,
    report: &mut Vec<String>,
) -> (
    Option<gantry::Placed>,
    Option<TrackVisibility>,
    Vec<crate::adverts::Card>,
    Vec<u32>,
) {
    let mode = options.mode;
    // The authored PVS. Skipped for a ribbon build, whose geometry is generated
    // from the spline rather than authored, so the section boxes have nothing
    // to say about it.
    // **What the circuit asks to be loaded with it, and what of that this
    // project does.** `trackstartup.xml` names up to eight billboard slots and
    // a sound bank; every model it names is on the disc. **Slots 1-7 are drawn
    // through their own camera into the texture the circuit's `billboardN`
    // quads show** (`crate::adverts`), where the circuit authors such a quad.
    // **Slot 8 is not a hoarding**: it is the start gantry, and the circuit's
    // own track geometry authors the surface it stands on. See
    // `oag_tables::trackstartup` and `docs/rendering/start-gantry.md`.
    //
    // **Not HD-only.** Pulse ships the same file per circuit, `fexml`-shortened
    // rather than plain - `TrackStartup::parse` expands either form - so this
    // also runs on real geometry (`vex_geometry`), whose paths are `\`-joined
    // where HD's are `/`-joined; `rfind('/')` alone found nothing on Pulse.
    let has_ps3_geometry = ps3_geometry.is_some();
    // A track file's own board has its picture upright on every title, and no other slot.
    let adverts_spec = adverts_spec.filter(|_| board_from.is_none());
    let mut gantry = None;
    let mut adverts = Vec::new();
    // Whether anything named a slot 8 at all, which is what separates "the gantry
    // did not load" (`place` says so itself) from "nothing asked for one", which
    // otherwise reports nothing at all - see the block after this one.
    let mut named_slot_8 = false;
    let mut unserved_why: Vec<(u32, String)> = Vec::new();
    let manifest_of = board_from.unwrap_or(track);
    if (has_ps3_geometry || vex_geometry || board_from.is_some())
        && let Some(name) = manifest_of
            .rfind(['/', '\\'])
            .map(|at| format!("{}/trackstartup.xml", &manifest_of[..at]))
        && let Ok(blob) = archives.read_name(&name)
    {
        let mut manifest =
            oag_tables::trackstartup::TrackStartup::parse(&String::from_utf8_lossy(&blob));
        // A campaign race shows its grid's own board in slot 7.
        if let Some(board) = options.campaign_board.as_deref() {
            manifest.replace_model(7, board);
        }
        let models = manifest
            .billboards
            .iter()
            .filter(|b| b.location().is_some())
            .count();
        report.push(format!(
            "{name}: {} billboard slot(s), {models} naming a model and {} a colour{}",
            manifest.billboards.len(),
            manifest.billboards.len() - models,
            match &manifest.sound_bank {
                Some(bank) => format!("; sound bank {bank}"),
                None => String::new(),
            },
        ));
        // An advert is drawn through its own camera into a texture the track's
        // placeholder quads show (`crate::adverts`), on a title whose pass was
        // measured. Which titles those are, and with what target, is
        // `oag_title::Title::adverts`: not geometry kind, because a 2048-lineage
        // model is PS3-shaped too and nothing of its pass is measured.
        if let Some(spec) = adverts_spec {
            let seed = crate::adverts::pool_seed(options, track);
            adverts = crate::adverts::load(archives, &manifest, track_model, spec, seed, report);
        }
        // Why each slot that got no advert got none, for the line that counts the
        // draws left undrawn below.
        for billboard in manifest.billboards.iter().filter(|b| b.num != 8) {
            if adverts.iter().any(|card| card.slot == billboard.num) {
                continue;
            }
            let why = match (adverts_spec, billboard.location()) {
                (None, _) => adverts_off.to_string(),
                (Some(spec), None) if spec.colour_pool == oag_title::adverts::ColourPool::None => {
                    "its colour fill's pool order is not measured on this title".to_string()
                }
                (Some(_), None) => "no catalogue entry answers its colour".to_string(),
                (Some(_), Some(_)) => "its advert did not load".to_string(),
            };
            unserved_why.push((billboard.num, why));
        }
        // The manifest's own spelling of the model, not a constant here:
        // every Pulse circuit names the same file, and a source that names
        // another gets that one drawn rather than Pulse's substituted for it.
        if let Some(model) = manifest.billboard(8).and_then(|b| b.location()) {
            named_slot_8 = true;
            // Pulse's clock is measured; the PS3 titles run HD's own
            // race-manager window off their asset's `GO` edge (`gantry::clock`).
            let hd_family = match board_from {
                Some(_) => !matches!(
                    archives.layout.platform,
                    oag_disc::Platform::Psp | oag_disc::Platform::Ps2
                ),
                None => has_ps3_geometry,
            };
            let clock = if hd_family {
                super::super::gantry::ClockRule::HdRaceManager
            } else {
                super::super::gantry::ClockRule::Measured
            };
            if let Some(spec) = gantry_card {
                // The mode picks the board (measured on HD, `GetMode()` 6).
                let zone_board = gantry_mode(mode).and_then(|m| spec.mode_gantry(m));
                adverts.extend(super::super::gantry::place_card(
                    archives,
                    zone_board.map_or(model, |zone| zone.entry),
                    track_model,
                    spec,
                    zone_board,
                    clock,
                    report,
                ));
            } else if board_from.is_none() {
                gantry = super::super::gantry::place(
                    archives,
                    model,
                    track_model,
                    start_position,
                    clock,
                    report,
                );
            }
        }
    }
    if board_from.is_some() && !adverts.iter().any(|card| card.slot == 8) {
        report.push(
            "art start board: this title counts down on no card, so the board draws nothing"
                .to_string(),
        );
        named_slot_8 = true;
    }
    // **Draw nothing and say so**, on the one route into `place` that reports
    // nothing itself: a circuit whose manifest is missing, unreadable, or
    // names no slot 8 never calls it. That circuit can still have a measurable
    // mount, so the silence would read exactly like a circuit that has none.
    if !named_slot_8 && let Some(mount) = oag_mesh::gantry::mount(track_model) {
        report.push(format!(
            "no start gantry: nothing named slot 8 - no manifest, or one that names no \
             model for it - although this circuit does author a mount for one, a \
             {:.1} x {:.1} panel at {:?}",
            mount.width,
            mount.height,
            mount.centre.to_array().map(|v| (v * 10.0).round() / 10.0),
        ));
    }
    // A slot is never artwork - see `strip_slot_placeholders`'s own doc. Slot 8's
    // quad is the start gantry's, and the slots with a card keep their draws:
    // `Scene::new` points those at the card's target.
    if gantry.is_some() {
        let replaced = oag_mesh::gantry::strip_slot_placeholder(track_model, 8);
        if replaced > 0 {
            report.push(format!(
                "{replaced} billboard8 placeholder draw(s) replaced by the start gantry"
            ));
        }
    }
    let placeholders = oag_mesh::gantry::placeholder_texture_slots(track_model);
    // Slots 1 to 7 of a Zone race on a title that binds the shared texture keep their draws.
    let equaliser: Vec<u32> = if zone_shared {
        placeholders
            .iter()
            .map(|&(_, num)| num)
            .filter(|&num| num != 8)
            .collect()
    } else {
        Vec::new()
    };
    let served: Vec<u32> = adverts.iter().map(|card| card.slot).collect();
    // The modes on the Zone grade. HD's `billboard8` chunk is authored to keep its own
    // program there; 2048's container carries no such flag, so the quad is named here
    // (`docs/rendering/start-gantry.md`, "The board's quad under the Zone grade").
    if matches!(mode, Mode::Zone | Mode::ZoneBattle | Mode::Detonator)
        && gantry_card.is_some()
        && served.contains(&8)
    {
        let (exempted, skipped) =
            oag_mesh::gantry::exempt_served_placeholders_from_zone(track_model, &[8]);
        if exempted + skipped > 0 {
            report.push(format!(
                "{mode:?} race: the Zone grade is switched off for {exempted} vertice(s) of the slot 8 \
                 card's quad so the board shows (HD authors that chunk to keep its own program; a \
                 title whose container has no such flag inherits it){}",
                if skipped > 0 {
                    format!("; {skipped} vertice(s) kept the grade (a glow entry already named, or the table full)")
                } else {
                    String::new()
                },
            ));
        }
    }
    // The equaliser's quads keep the shared target's picture too, on the circuits whose
    // container authors no such flag. HD's circuits are not graded by a fallback and are left
    // as authored.
    if title_wide_grade && !equaliser.is_empty() {
        let (exempted, skipped) =
            oag_mesh::gantry::exempt_served_placeholders_from_zone(track_model, &equaliser);
        if exempted + skipped > 0 {
            report.push(format!(
                "{mode:?} race: the Zone grade is switched off for {exempted} vertice(s) of the shared \
                 billboard texture's quads (inherited from HD){}",
                if skipped > 0 {
                    format!("; {skipped} vertice(s) kept the grade (a glow entry already named, or the table full)")
                } else {
                    String::new()
                },
            ));
        }
    }
    if adverts_spec.is_some_and(|spec| spec.flip_v) {
        let moved = oag_mesh::gantry::flip_served_placeholder_v(track_model, &served);
        if moved > 0 {
            report.push(format!(
                "{moved} billboard vertice(s) sample their advert with V negated, as the original's \
                 draws do (TEXSCALE V = -1)"
            ));
        }
    }
    if !equaliser.is_empty() {
        report.push(format!(
            "Zone race: billboard slot(s) {equaliser:?} show the stage's shared 512x512 \
             equaliser target ({})",
            crate::zone_equaliser::PROVENANCE,
        ));
    }
    let mut kept: Vec<u32> = served.iter().chain(&equaliser).copied().collect();
    // The other `billboardN` stubs a screen movie plays on, after the cards and the equaliser.
    if let Some(screens) = screens {
        let shown = screens.release(&kept);
        kept.extend(shown);
    }
    let stripped = oag_mesh::gantry::strip_unserved_slot_placeholders(track_model, &kept);
    if stripped > 0 {
        // Named by slot with the reason, so the line says what is missing rather than
        // only that something is.
        let mut named: Vec<String> = unserved_why
            .iter()
            .filter(|(num, _)| {
                !equaliser.contains(num) && placeholders.iter().any(|&(_, n)| n == *num)
            })
            .map(|(num, why)| format!("slot {num}: {why}"))
            .collect();
        if named.is_empty() {
            named.push(if adverts_spec.is_some() {
                let mut slots: Vec<u32> = placeholders
                    .iter()
                    .map(|&(_, n)| n)
                    .filter(|n| !kept.contains(n))
                    .collect();
                slots.sort_unstable();
                slots.dedup();
                format!("the circuit's manifest names no advert for slot(s) {slots:?}")
            } else {
                format!("{adverts_off}, or the circuit's manifest names no advert for them")
            });
        }
        report.push(format!(
            "{stripped} billboard-slot placeholder draw(s) suppressed: drawn nothing rather than the stub ({})",
            named.join("; ")
        ));
    }
    let visibility = if vex_geometry {
        TrackVisibility::build(track_model, track_blob, ai)
    } else if has_ps3_geometry {
        // A 2048-lineage model's `.pvs` is indexed by its mesh objects, whose
        // count is the check that the file belongs to it; HD's is not asked.
        let model_chunks = ps3_geometry
            .filter(|blob| oag_mesh::mesh::rcs::psp2::is_psp2(blob))
            .and_then(|blob| oag_rcs::rcsmodel::psp2::parse(blob).ok())
            .map(|model| model.scene.meshes.len());
        TrackVisibility::from_hd_pvs(archives, track, geometry_name, model_chunks, report)
    } else {
        None
    };
    // A PS3 circuit reports its own line from `from_hd_pvs`, so only the
    // section partition and its absence are described here.
    match &visibility {
        Some(v) if v.chunks().is_none() => report.push(format!(
            "{} authored visibility section(s); {} of {} draw call(s) governed by one \
             ({:.1}%), the rest always drawn; {} LOD-swap pair(s)",
            v.pvs.len(),
            v.placement.placed,
            v.placement.total(),
            v.placement.placed_fraction() * 100.0,
            v.swap_pairs(),
        )),
        None if vex_geometry => report.push(
            "no authored visibility sections: PVS culling is unavailable on this track".to_string(),
        ),
        _ => {}
    }
    (gantry, visibility, adverts, equaliser)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// HD binds the stage's shared equaliser target to billboard slots 1 to 7 in a Zone race
    /// and in a Detonator race (one byte gates both). Omega and 2048 do the same on the
    /// circuits their title-wide fallback grades, and keep a circuit's own per-slot adverts in
    /// Detonator elsewhere.
    #[test]
    fn a_detonator_race_shares_the_stage_target_where_the_fallback_grades_on_omega_and_2048() {
        assert!(zone_shares_texture(oag_hd::TITLE, Mode::Zone, None));
        assert!(zone_shares_texture(oag_hd::TITLE, Mode::Detonator, None));
        assert!(!zone_shares_texture(oag_hd::TITLE, Mode::SingleRace, None));
        for title in [oag_omega::TITLE, oag_2048::TITLE] {
            let fallback = title.race.zone_fallback;
            assert!(zone_shares_texture(title, Mode::Zone, None));
            assert!(zone_shares_texture(title, Mode::Detonator, fallback));
            assert!(!zone_shares_texture(title, Mode::Detonator, None));
            assert!(!zone_shares_texture(title, Mode::SingleRace, fallback));
        }
    }

    /// HD's mode picks the start board: Zone Battle shows its own, not the circuit's
    /// `3 2 1 GO` (`docs/rendering/start-gantry.md`, "Wipeout HD: the Zone Battle board").
    #[test]
    fn a_zone_battle_race_picks_the_zone_battle_board_on_hd() {
        let spec = oag_hd::TITLE.adverts.expect("HD measured its advert pass");
        let board = gantry_mode(Mode::ZoneBattle)
            .and_then(|m| spec.mode_gantry(m))
            .expect("Zone Battle has a board of its own");
        assert!(
            board.entry.ends_with("321Go_HD_Zone_Battle.vex"),
            "{}",
            board.entry
        );
        assert!(gantry_mode(Mode::SingleRace).is_none());
    }

    /// Omega's and 2048's mode boards start 180 ticks before the release and are held in the
    /// lap windows from it, read off each title's own countdown entry and race manager
    /// (`docs/ghidra/functions/vita-2048-eu-v104/gantry-clock.md`,
    /// `docs/ghidra/functions/ps4-omega-eu/gantry-clock.md`).
    #[test]
    fn omega_and_2048_mode_boards_take_their_own_countdown_lead_and_windows() {
        use oag_title::adverts::GantryMode::{Combat, Detonator, Zone, ZoneBattle};
        for title in [oag_omega::TITLE, oag_2048::TITLE] {
            let adverts = title.adverts.expect("an advert pass");
            for mode in [Zone, ZoneBattle, Detonator, Combat] {
                let board = adverts
                    .mode_gantry(mode)
                    .unwrap_or_else(|| panic!("{}: no {mode:?} board", title.name));
                assert_eq!(board.assembly_ticks, 180, "{} {mode:?}", title.name);
                assert!(board.race_windows, "{} {mode:?}", title.name);
            }
        }
    }
}
