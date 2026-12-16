//! The sprite flare's law and constants, read with the rest of a race load.

use oag_fx::exhaust::hd::SpriteTuning;

/// The sprite flare's law and constants: HD's, or the ones `title` reads from
/// its own tuning file. A title that names a file it cannot read gets no
/// sprite, and the report says so.
pub(super) fn tuning(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> SpriteTuning {
    let oag_title::flare::Flare::PerTeam(authored) = title.flare else {
        return SpriteTuning::HD;
    };
    let oag_title::flare::SpriteLaw::Window {
        tuning,
        reference_half_fov_deg,
        jitter_low,
        ..
    } = authored.sprite_law
    else {
        return SpriteTuning::HD;
    };
    let read = archives
        .read_name(tuning)
        .map_err(|e| e.to_string())
        .and_then(|blob| {
            SpriteTuning::from_window_tweaks(
                &String::from_utf8_lossy(&blob),
                reference_half_fov_deg,
                jitter_low,
            )
        });
    match read {
        Ok(read) => {
            report.push(format!("{tuning}: the sprite flare's window and size"));
            read
        }
        Err(why) => {
            report.push(format!("{tuning}: {why} - no sprite flare is drawn"));
            SpriteTuning::NONE
        }
    }
}

/// Each slot's [`StartDelay`](oag_title::flare::StartDelay): the title's, on a craft of its
/// roster directory; `None` for every other craft.
pub(super) fn delays(
    title: &oag_title::Title,
    slot_teams: &[String],
) -> Vec<Option<oag_title::flare::StartDelay>> {
    let law = match title.flare {
        oag_title::flare::Flare::PerTeam(authored) => match authored.sprite_law {
            oag_title::flare::SpriteLaw::Window { start_delay, .. } => start_delay,
            oag_title::flare::SpriteLaw::Falloff => None,
        },
        _ => None,
    };
    slot_teams
        .iter()
        .map(|team| {
            law.filter(|law| {
                title
                    .race
                    .ships_for(team)
                    .dir
                    .eq_ignore_ascii_case(law.roster_dir)
            })
        })
        .collect()
}
