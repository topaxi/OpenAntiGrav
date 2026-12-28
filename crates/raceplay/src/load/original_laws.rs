//! The original driver's variant for this race: the title's
//! [`oag_title::original_driver::OriginalDriver`] (Pulse's driver where it has
//! none), with its halved-lookahead row resolved to this circuit and class.
//!
//! HD's rule names a `PI_Track` id (`05_Track`), and a race is handed a
//! `.vex` entry, so the id is looked up in the title's own plugin definition:
//! the entry with the race's environment directory and direction. HD spells a
//! race's path `/data/environments/<dir>/track.vex` and its definition
//! `Data\Environments\<Dir>`, so both are compared lower-cased with one kind
//! of separator.

use oag_ai::original::Laws;

/// `path` lower-cased, with `/` as `\` and no leading separator.
fn normal(path: &str) -> String {
    path.replace('/', "\\")
        .trim_start_matches('\\')
        .to_ascii_lowercase()
}

/// The `PI_Track` id of the circuit the `.vex` entry `track` races on.
fn track_id(tracks: &[crate::catalogue::Track], track: &str) -> Option<String> {
    let track = normal(track);
    let (directory, file) = track.rsplit_once('\\')?;
    let reversed = file.contains("reversed");
    tracks
        .iter()
        .find(|t| normal(&t.location) == directory && t.reversed == reversed)
        .map(|t| t.id.clone())
}

/// The `PI_Track` id of the circuit the `.vex` entry `track` races on, read from every plugin
/// definition the title's catalogue reads (its team and circuit definitions, and a mounted
/// pack's manifest: 2048's re-shipped circuits are declared there). `None` when no entry has
/// the race's environment directory and direction.
#[cfg(feature = "view")]
pub(crate) fn circuit_id(
    archives: &mut oag_assets::source::Archives,
    title: &'static oag_title::Title,
    track: &str,
) -> Option<String> {
    let names: Vec<&str> = std::iter::once(title.plugin_definition)
        .chain(title.track_plugin_definition)
        .collect();
    let documents = crate::catalogue::documents(archives, &names);
    track_id(&crate::catalogue::all_tracks(&documents), track)
}

/// This race's laws, said in `report` when the title has a variant.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn resolve(
    archives: &mut oag_assets::source::Archives,
    title: &'static oag_title::Title,
    track: &str,
    class: &str,
    report: &mut Vec<String>,
) -> Laws {
    let Some(driver) = title.race.original_driver else {
        return Laws::PULSE;
    };
    let halved_lookahead = if driver.halved_lookahead.is_empty() {
        None
    } else {
        // `PI_Track` sits in its own file on a title that splits its
        // definitions (Omega, 2048), in the one definition otherwise (HD).
        let definition = title
            .track_plugin_definition
            .unwrap_or(title.plugin_definition);
        let tracks = archives
            .read_name(definition)
            .ok()
            .and_then(|blob| oag_tables::fexml::text(&blob).ok())
            .map(|xml| crate::catalogue::tracks(&xml))
            .unwrap_or_default();
        match track_id(&tracks, track) {
            Some(id) => driver.halved_lookahead_for(&id, class),
            None => {
                report.push(format!(
                    "original AI: no PI_Track in {definition} matches {track}; its full \
                     lookahead is kept"
                ));
                None
            }
        }
    };
    let laws = Laws {
        finished_spread: driver.finished_spread.value,
        finished_wander_to_place: driver.finished_wander_to_place.value,
        eliminator_drops_when_behind: driver.eliminator_drops_when_behind.value,
        round_robin_pre_increment: driver.round_robin_pre_increment.value,
        halved_lookahead,
        every_tick: driver.every_tick.value,
        event_ring_rate: driver.event_ring_rate.value,
        coin_ordered_search: driver.coin_ordered_search.value,
        preferred_follows_choice: driver.preferred_follows_choice.value,
        rail_turns_velocity: driver.rail_turns_velocity.value,
        pitch_fade: driver.pitch_fade,
    };
    report.push(format!(
        "original AI: this title's driver variant, {laws:?}"
    ));
    laws
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, location: &str, reversed: bool) -> crate::catalogue::Track {
        crate::catalogue::Track {
            id: id.into(),
            location: location.into(),
            reversed,
            available_in_zone: false,
            unlock_grid: None,
            sound_register: None,
            string_id: None,
            model_pose: None,
            foreign: None,
            kind: None,
        }
    }

    #[test]
    fn an_hd_path_finds_its_definition_entry_and_direction() {
        let tracks = [
            track("05_Track", r"Data\Environments\05_Ubermall", false),
            track("06_Track", r"Data\Environments\05_Ubermall", true),
        ];
        assert_eq!(
            track_id(&tracks, "/data/environments/05_ubermall/track.vex").as_deref(),
            Some("05_Track")
        );
        assert_eq!(
            track_id(&tracks, r"Data\Environments\05_Ubermall\track_reversed.vex").as_deref(),
            Some("06_Track")
        );
        assert_eq!(
            track_id(&tracks, "/data/environments/amphiseum/track.vex"),
            None
        );
    }
}
