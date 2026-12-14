//! The sprite flare's law and constants, read with the rest of a race load.

use oag_fx::exhaust::hd::SpriteTuning;

/// The sprite flare's law and constants: HD's, or the ones `title` reads from
/// its own tuning file. A file that does not read leaves HD's, and the report
/// says so.
pub(super) fn tuning(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> SpriteTuning {
    let oag_title::flare::Flare::PerTeam(authored) = title.flare else {
        return SpriteTuning::HD;
    };
    let oag_title::flare::SpriteLaw::Window { tuning } = authored.sprite_law else {
        return SpriteTuning::HD;
    };
    let read = archives
        .read_name(tuning)
        .map_err(|e| e.to_string())
        .and_then(|blob| SpriteTuning::from_window_tweaks(&String::from_utf8_lossy(&blob)));
    match read {
        Ok(read) => {
            report.push(format!("{tuning}: the sprite flare's window and size"));
            read
        }
        Err(why) => {
            report.push(format!(
                "{tuning}: {why} - the sprite flare takes HD's law and constants"
            ));
            SpriteTuning::HD
        }
    }
}
