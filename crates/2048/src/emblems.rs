//! The team and class emblems 2048 draws beside a craft: `Team_Logos/Icon_Team_*` and
//! `Icon_Ship_*`, with `Icon_Team_HD_%s` and `Icon_Ship_HD` for the content it re-ships
//! (`docs/ghidra/functions/vita-2048-eu-v104/endrace-summary.md`, "Zone Battle's `Results`").

macro_rules! texture {
    ($name:literal) => {
        concat!(r"Data\FE\NewImages\Team_Logos\", $name, ".gtf")
    };
}

/// The class emblem of an HD craft.
const HD_CLASS_ICON: &str = texture!("Icon_Ship_HD");

/// The logo of each HD team the executable names one for.
const HD_LOGOS: [(&str, &str); 12] = [
    ("Feisar", texture!("Icon_Team_HD_Feisar")),
    ("Qirex", texture!("Icon_Team_HD_Qirex")),
    ("Piranha", texture!("Icon_Team_HD_Piranha")),
    ("AG_Systems", texture!("Icon_Team_HD_AG_Systems")),
    ("Triakis", texture!("Icon_Team_HD_Triakis")),
    ("Goteki", texture!("Icon_Team_HD_Goteki")),
    ("EGX", texture!("Icon_Team_HD_EGX")),
    ("Assegai", texture!("Icon_Team_HD_Assegai")),
    ("Mirage", texture!("Icon_Team_HD_Mirage")),
    ("Harimau", texture!("Icon_Team_HD_Harimau")),
    ("Auricom", texture!("Icon_Team_HD_Auricom")),
    ("Icaras", texture!("Icon_Team_HD_Icaras")),
];

const NATIVE_LOGOS: [(&str, &str); 5] = [
    ("Feisar2048", texture!("Icon_Team_Feisar")),
    ("AG_Systems2048", texture!("Icon_Team_AG-SYS")),
    ("Qirex2048", texture!("Icon_Team_Qirex")),
    ("Auricom2048", texture!("Icon_Team_Auricom")),
    ("Piranha2048", texture!("Icon_Team_Pirhana")),
];

/// `FUN_8105dcb8` loads one texture per native team and `FUN_81061808` picks it by the
/// team's own string. Piranha's file is spelt `Pirhana` on the disc, and AG Systems'
/// `AG-SYS`.
#[must_use]
pub fn team_logo(team: &str) -> Option<&'static str> {
    NATIVE_LOGOS
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(team))
        .map(|(_, logo)| *logo)
}

/// `FUN_81061808`'s class icon for a `(team, variant)` id: variants `1`-`3` are combat,
/// agility and speed (`Icon_Ship_Combat`, `_Agility`, `_Racer`), `4` is the prototype,
/// whose icon depends on which class the team's prototype is (AG Systems agility, Qirex
/// and Auricom combat, the rest speed).
#[must_use]
pub fn ship_class_icon(team: &str, variant: &str) -> Option<&'static str> {
    let is = |known: &str| team.eq_ignore_ascii_case(known);
    Some(match variant {
        "1" => texture!("Icon_Ship_Combat"),
        "2" => texture!("Icon_Ship_Agility"),
        "3" => texture!("Icon_Ship_Racer"),
        "4" if is("AG_Systems2048") => texture!("Icon_Ship_Agility_proto"),
        "4" if is("Qirex2048") || is("Auricom2048") => texture!("Icon_Ship_Combat_proto"),
        "4" => texture!("Icon_Ship_Racer_proto"),
        _ => return None,
    })
}

/// The emblems of the craft `id`: a 2048 craft's by its variant, an HD craft's by its team.
fn of(id: &str) -> [Option<&'static str>; 2] {
    let craft = id.split('@').next().unwrap_or(id);
    if let Some((team, variant)) = craft.split_once('\\')
        && let Some(logo) = team_logo(team)
    {
        return [Some(logo), ship_class_icon(team, variant)];
    }
    let team = crate::TITLE.team_key(id);
    let logo = HD_LOGOS
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(&team))
        .map(|(_, logo)| *logo);
    [logo, logo.map(|_| HD_CLASS_ICON)]
}

pub(crate) const EMBLEMS: oag_title::CraftEmblems = oag_title::CraftEmblems {
    of,
    all: &[
        texture!("Icon_Team_HD_Feisar"),
        texture!("Icon_Team_HD_Qirex"),
        texture!("Icon_Team_HD_Piranha"),
        texture!("Icon_Team_HD_AG_Systems"),
        texture!("Icon_Team_HD_Triakis"),
        texture!("Icon_Team_HD_Goteki"),
        texture!("Icon_Team_HD_EGX"),
        texture!("Icon_Team_HD_Assegai"),
        texture!("Icon_Team_HD_Mirage"),
        texture!("Icon_Team_HD_Harimau"),
        texture!("Icon_Team_HD_Auricom"),
        texture!("Icon_Team_HD_Icaras"),
        HD_CLASS_ICON,
        texture!("Icon_Team_Feisar"),
        texture!("Icon_Team_AG-SYS"),
        texture!("Icon_Team_Qirex"),
        texture!("Icon_Team_Auricom"),
        texture!("Icon_Team_Pirhana"),
        texture!("Icon_Ship_Combat"),
        texture!("Icon_Ship_Agility"),
        texture!("Icon_Ship_Racer"),
        texture!("Icon_Ship_Combat_proto"),
        texture!("Icon_Ship_Agility_proto"),
        texture!("Icon_Ship_Racer_proto"),
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The pages load [`EMBLEMS`]' list ahead of the race's end, so a name outside it draws
    /// nothing.
    #[test]
    fn every_emblem_a_craft_names_is_in_the_list_that_is_loaded() {
        let natives = ["Feisar2048", "AG_Systems2048", "Qirex2048", "Piranha2048"];
        let ids = natives
            .iter()
            .flat_map(|team| ["1", "2", "3", "4"].map(|variant| format!("{team}\\{variant}")))
            // A slot loaded from the player's ship folder carries the folder's spelling.
            .chain([r"feisar2048\3".to_string()])
            .chain(HD_LOGOS.iter().map(|(team, _)| (*team).to_string()));
        for id in ids {
            for name in of(&id) {
                let name = name.unwrap_or_else(|| panic!("{id} has no emblem"));
                assert!(EMBLEMS.all.contains(&name), "{name} is not loaded");
            }
        }
    }
}
