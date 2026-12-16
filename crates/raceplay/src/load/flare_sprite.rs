//! The engine flare's laws and constants, read with the rest of a race load.

use oag_fx::exhaust::hd::{FlameLaw, RibbonLaw, SpriteTuning};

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

/// How `title`'s flame blends move: HD's law where it authors no flare model.
pub(super) fn flame(title: &oag_title::Title) -> FlameLaw {
    let oag_title::flare::Flare::PerTeam(authored) = title.flare else {
        return FlameLaw::HD;
    };
    let law = authored.flame;
    FlameLaw {
        steps_per_tick: law.steps_per_tick,
        rate: law.rate,
        boost_hold: law.boost_hold,
        analogue_throttle: law.analogue_throttle,
    }
}

/// How `title`'s authored exhaust ribbon is laid: HD's law where it authors none.
pub(super) fn ribbon(title: &oag_title::Title) -> RibbonLaw {
    let oag_title::exhaust::Exhaust::Authored { law, .. } = title.exhaust else {
        return RibbonLaw::HD;
    };
    RibbonLaw {
        ticks: law.ticks,
        scroll: law.scroll,
        speed_gain: law.speed_gain,
        straighten: law.straighten,
    }
}

/// Which slots fly a craft of the title's 2048-era roster
/// ([`NativeCraft`](oag_title::flare::NativeCraft)).
pub(super) fn native_crafts(
    title: &oag_title::Title,
    slot_teams: &[String],
) -> [bool; oag_gameplay::MAX_SHIPS] {
    let native = match title.flare {
        oag_title::flare::Flare::PerTeam(authored) => authored.native,
        _ => None,
    };
    std::array::from_fn(|slot| {
        native
            .zip(slot_teams.get(slot))
            .is_some_and(|(native, team)| {
                title
                    .race
                    .ships_for(team)
                    .dir
                    .eq_ignore_ascii_case(native.roster_dir)
            })
    })
}

/// Which slots lay no exhaust ribbon: the native craft, where the title leaves it off them.
pub(super) fn without_ribbon(
    title: &oag_title::Title,
    native: [bool; oag_gameplay::MAX_SHIPS],
) -> [bool; oag_gameplay::MAX_SHIPS] {
    let bare = matches!(title.flare, oag_title::flare::Flare::PerTeam(authored)
        if authored.native.is_some_and(|native| !native.ribbon));
    native.map(|native| native && bare)
}

/// Which slots lay 2048's wake: its native craft, where the title draws it.
pub(super) fn wakes(
    title: &oag_title::Title,
    native: [bool; oag_gameplay::MAX_SHIPS],
) -> [bool; oag_gameplay::MAX_SHIPS] {
    let lays = matches!(title.flare, oag_title::flare::Flare::PerTeam(authored)
        if authored.native.is_some_and(|native| native.wake));
    native.map(|native| native && lays)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 2048's update draws a held boost at 0.8 and takes 33.1 steps a second; Omega's is the
    /// same code at 60 Hz (`docs/ghidra/functions/vita-2048-eu-v104/exhaust.md`, "The flame").
    #[test]
    fn a_2048_race_moves_its_flame_by_2048s_law_and_hd_by_its_own() {
        let era = flame(oag_2048::TITLE);
        let steps_a_second = 60.0 * (1.0 - era.rate).ln() / 0.8_f32.ln();
        assert!((steps_a_second - 33.1).abs() < 0.1, "{steps_a_second}");
        assert_eq!((era.steps_per_tick, era.boost_hold), (1, 0.8));
        assert!(era.analogue_throttle);
        let omega = flame(oag_omega::TITLE);
        assert_eq!(
            (omega.steps_per_tick, omega.rate, omega.boost_hold),
            (1, 0.2, 0.8)
        );
        assert_eq!(flame(oag_hd::TITLE), FlameLaw::HD);
        assert_eq!(flame(oag_pulse::TITLE), FlameLaw::HD);
    }

    /// HD's numbers on HD, and neither 2048's nor Omega's ribbon is laid by them.
    #[test]
    fn each_title_lays_its_ribbon_by_its_own_law() {
        assert_eq!(ribbon(oag_hd::TITLE), RibbonLaw::HD);
        let era = ribbon(oag_2048::TITLE);
        assert_eq!((era.ticks, era.scroll, era.speed_gain), (20, 0.5, 1.0));
        let omega = ribbon(oag_omega::TITLE);
        assert_eq!((omega.ticks, omega.scroll), (18, 1.0));
        assert!(era.straighten == 0.9 && (omega.straighten - 0.729).abs() < 1e-6);
    }

    /// 2048's and Omega's own rosters are native, the HD-era craft they also field are not, and
    /// HD has none.
    #[test]
    fn a_native_craft_is_one_of_the_2048_roster() {
        let slots = |title, team: &str| native_crafts(title, &[team.to_owned()])[0];
        assert!(slots(oag_2048::TITLE, r"Feisar2048\1"));
        assert!(!slots(oag_2048::TITLE, "Assegai_c1"));
        assert!(slots(oag_omega::TITLE, r"Feisar2048\1"));
        assert!(!slots(oag_omega::TITLE, "Assegai_c1"));
        assert!(!slots(oag_hd::TITLE, "feisar"));
        assert!(!slots(oag_pulse::TITLE, "feisar"));
    }

    /// 2048's native craft go without the ribbon; every other title's craft lay one.
    #[test]
    fn only_2048_leaves_the_ribbon_off_its_native_craft() {
        let mut native = [false; oag_gameplay::MAX_SHIPS];
        native[1] = true;
        assert_eq!(without_ribbon(oag_2048::TITLE, native), native);
        for title in [&oag_omega::TITLE, &oag_hd::TITLE, &oag_pulse::TITLE] {
            assert_eq!(
                without_ribbon(title, native),
                [false; oag_gameplay::MAX_SHIPS]
            );
        }
    }

    /// 2048's native craft lay a wake. Omega keeps the craft and dropped the wake.
    #[test]
    fn only_2048_lays_a_wake_and_only_for_its_own_craft() {
        let mut native = [false; oag_gameplay::MAX_SHIPS];
        native[1] = true;
        assert_eq!(wakes(oag_2048::TITLE, native), native);
        for title in [&oag_omega::TITLE, &oag_hd::TITLE, &oag_pulse::TITLE] {
            assert_eq!(wakes(title, native), [false; oag_gameplay::MAX_SHIPS]);
        }
    }
}
