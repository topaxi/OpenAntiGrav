//! The circuit's own `stats.xml`: the authored `<RaceTimes>` and `<LapTimes>`
//! the HUD's `RECORD` readout counts down to.
//!
//! Pulse's PSP disc keeps it in `FEData.wad`, beside the per-track front-end
//! screens, **not** in the `Data.wad` the race reads its geometry from (a
//! downloadable circuit's sits in its pack, beside its geometry) -
//! `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s `TrackStats_Load`
//! opens `"<track directory>\stats.xml"` (`stats_reversed.xml` for a reversed
//! circuit). Every other pressing keeps it among the race's own archives under
//! the same entry name: Pulse PS2, and HD, whose circuits author
//! `/data/environments/<dir>/stats.xml` (`<RaceTimes Venom="599" .../>` on the
//! thirteen Time Trial circuits, measured as the `RECORD` the original counts
//! down from; `docs/ui/hud.md`, "HD's RECORD"). The campaign's AI-skill lookup
//! reads the same file the same way (`Session::resolve_campaign_ai_skill_scale`).

use oag_tables::track_stats::{self, TrackStats};

/// The circuit's authored `<Physical Length>`, the figure Pulse's `Track Creation` prints as
/// `Distance(m)` (`TrackStats_ParseElement` `0x088c46f8` into the definition's `+0xdc`, then
/// `%d` at `0x088ede50`). Read the way a race reads its stats, so a PSP disc's `FEData.wad`
/// copy and a PS2 disc's race-archive copy both resolve. `None` when the file is absent, does
/// not parse or authors no length; the caller then has nothing authored to show.
pub fn authored_length(
    source: &str,
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    track: &str,
) -> Option<f32> {
    circuit_stats(source, archives, title, track)?.length
}

/// The whole record [`authored_length`] takes one field of, read the way a race reads it.
pub fn circuit_stats(
    source: &str,
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    track: &str,
) -> Option<TrackStats> {
    let in_fedata = super::pulse_psp::is_pulse_psp(title, archives);
    read(source, archives, track, in_fedata, &mut Vec::new())
}

/// The stats for `track` (a `.vex` entry name), or `None` where the file is
/// absent or unreadable. Says which in `report`. `in_fedata` is Pulse's PSP
/// disc, whose file sits in `FEData.wad`; every other title reads it out of the
/// race's own `archives`, which also hold a mounted pack's.
pub(super) fn read(
    source: &str,
    archives: &mut oag_assets::Archives,
    track: &str,
    in_fedata: bool,
    report: &mut Vec<String>,
) -> Option<TrackStats> {
    let entry = stats_entry(track)?;
    let blob = if in_fedata {
        open_fedata(source)
            .and_then(|mut archive| archive.read_name(&entry))
            .or_else(|_| archives.read_name(&entry))
    } else {
        archives.read_name(&entry)
    }
    .map_err(|e| report.push(format!("track stats: {entry} did not read ({e})")))
    .ok()?;
    match track_stats::from_blob(&blob) {
        Ok(stats) => {
            report.push(format!(
                "track stats: {entry}, race times {:?} s, lap times {:?} s, Pure medals {:?}",
                stats.race_times, stats.lap_times, stats.pure_medals
            ));
            Some(stats)
        }
        Err(e) => {
            report.push(format!("track stats: {entry} did not parse ({e})"));
            None
        }
    }
}

/// Pulse's PSP disc's `FEData.wad` on `source`, where its circuits' `stats.xml` sit.
fn open_fedata(source: &str) -> oag_assets::Result<oag_assets::Archive> {
    oag_assets::Archive::open(&oag_assets::source::archive_spec(
        source,
        oag_pulse::archives::FEDATA,
    ))
}

/// The `stats.xml` entry beside `track` (a `.vex` entry name): `stats_reversed.xml` for a
/// reversed circuit, as `TrackStats_Load` opens it.
pub fn stats_entry(track: &str) -> Option<String> {
    let track = track.replace('/', "\\");
    let (directory, file) = track.trim_start_matches('\\').rsplit_once('\\')?;
    let name = if file.to_ascii_lowercase().contains("reversed") {
        "stats_reversed.xml"
    } else {
        "stats.xml"
    };
    Some(format!(r"{directory}\{name}"))
}

/// The curve a craft's title races on a circuit whose `stats.xml` authors none: each class's
/// median over every race circuit the title declares ([`track_stats::median_skill_curves`]),
/// read off the craft's own `source` and `archives` (`in_fedata` as for [`read`]). `None`, said
/// in `report`, when none of them reads with a curve. See `docs/gameplay/ai.md`, "The original
/// driver's skill off a circuit that authors none".
pub(super) fn own_median_curves(
    source: &str,
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    in_fedata: bool,
    report: &mut Vec<String>,
) -> Option<[[f32; 3]; 4]> {
    let names: Vec<&str> = std::iter::once(title.plugin_definition)
        .chain(title.track_plugin_definition)
        .collect();
    let documents = crate::catalogue::documents(archives, &names);
    let entries: Vec<String> = crate::catalogue::all_tracks(&documents)
        .iter()
        .filter_map(|track| stats_entry(&track.entry_name()))
        .collect();
    let mut fedata = in_fedata.then(|| open_fedata(source).ok()).flatten();
    let files: Vec<TrackStats> = entries
        .iter()
        .filter_map(|entry| match fedata.as_mut() {
            Some(archive) => archive.read_name(entry).ok(),
            None => archives.read_name(entry).ok(),
        })
        .filter_map(|blob| track_stats::from_blob(&blob).ok())
        .collect();
    let curves = track_stats::median_skill_curves(&files);
    match curves {
        Some(curves) => report.push(format!(
            "track stats: the circuit authors no skill curve; {}'s median over {} of its {} \
             circuits, Venom..Phantom {curves:?}",
            title.name,
            files
                .iter()
                .filter(|stats| stats.authors_skill_levels)
                .count(),
            entries.len()
        )),
        None => report.push(format!(
            "track stats: the circuit authors no skill curve and none of {}'s {} circuits read \
             with one; the parser's default curve stands",
            title.name,
            entries.len()
        )),
    }
    curves
}
