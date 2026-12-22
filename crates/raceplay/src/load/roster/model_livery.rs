//! The player's livery folder, out of the source's own plugin definition: the half of the
//! HD-era model repaint that needs the catalogue; the texture substitution is
//! `oag_livery::LiveryFolder`'s.

use oag_race::Mode;

/// The folder the player's craft `team` (a combined id, `Feisar_c1`) names in its materials, the
/// `texturelocation` of its directory's own model ([`crate::catalogue::Team::model_for_directory`]),
/// paired with `worn` as the definition spells it. `worn` is taken only when it is the
/// `texturelocation` of a model in that directory: it reaches a texture path, and a network race
/// hands another machine's value here. `None` outside a race that asks for one, in Zone (one
/// shared hull), and when the definition will not read, names no model in that directory or does
/// not list `worn` there - the last three say so in `report`.
pub(super) fn resolve(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    team: &str,
    worn: Option<&str>,
    mode: Mode,
    report: &mut Vec<String>,
) -> Option<(String, String)> {
    let worn = worn.filter(|_| oag_livery::entry::own_craft(title.race.ships(), mode).is_none())?;
    let definition = title.plugin_definition;
    let xml = match archives
        .read_name(definition)
        .map_err(|error| error.to_string())
        .and_then(|blob| oag_tables::fexml::text(&blob).map_err(|error| error.to_string()))
    {
        Ok(xml) => xml,
        Err(error) => {
            report.push(format!(
                "{definition} is unreadable ({error}) - {team} keeps its own livery, not {worn}"
            ));
            return None;
        }
    };
    let folders = folders(&crate::catalogue::teams(&xml), team, worn);
    if folders.is_none() {
        report.push(format!(
            "{team}: the definition lists no livery {worn:?} for a model in its directory - it \
             keeps its own livery"
        ));
    }
    folders
}

/// [`resolve`]'s half that needs no archive: the directory's own folder and `worn`'s spelling
/// among that directory's models.
fn folders(teams: &[crate::catalogue::Team], team: &str, worn: &str) -> Option<(String, String)> {
    let leaf = |path: &str| {
        path.rsplit(['\\', '/'])
            .next()
            .unwrap_or(path)
            .to_ascii_lowercase()
    };
    let wanted = leaf(team);
    teams.iter().find_map(|candidate| {
        let mut here = candidate
            .models
            .iter()
            .filter(|model| leaf(&model.model_location) == wanted)
            .peekable();
        let directory = &here.peek()?.model_location;
        let own = candidate
            .model_for_directory(directory)?
            .texture_location
            .clone()?;
        let listed = here
            .filter_map(|model| model.texture_location.as_deref())
            .find(|folder| folder.eq_ignore_ascii_case(worn))?;
        Some((own, listed.to_string()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<Screen>
<PI_Team name="Feisar"><Values type="Race" location="Data\Ships\Feisar"/>
<PI_TeamModel name="chrome_c1"><Values texturelocation="livery4" modellocation="Data\Ships\Feisar_c1"/><FE speed="8"/><Unlock MedalCountFURY="80"/></PI_TeamModel>
<PI_TeamModel name="concept1"><Values texturelocation="livery1" modellocation="Data\Ships\Feisar_c1"/><FE speed="8"/></PI_TeamModel>
<PI_TeamModel name="normal"><Values texturelocation="livery1" modellocation="Data\Ships\Feisar"/><FE speed="7"/></PI_TeamModel>
<PI_TeamModel name="SKIN1"><Values texturelocation="livery2" modellocation="Data\Ships\Feisar"/><FE speed="7"/><Unlock team="Feisar" loyalty="4000"/></PI_TeamModel>
</PI_Team></Screen>"#;

    /// The own folder is the directory's unlocked model's, whichever directory the craft flies.
    #[test]
    fn the_own_folder_is_the_directorys_own_models() {
        let teams = crate::catalogue::teams(XML);
        let of = |team, worn| folders(&teams, team, worn);
        let pair = |own: &str, worn: &str| Some((own.to_string(), worn.to_string()));
        assert_eq!(of("Feisar", "livery2"), pair("livery1", "livery2"));
        assert_eq!(of("Feisar_c1", "LIVERY4"), pair("livery1", "livery4"));
        assert_eq!(of("Qirex", "livery1"), None);
    }

    /// A livery that is no model's of the craft's directory is not worn: another team's or
    /// another directory's, a path, or nonsense off the wire.
    #[test]
    fn a_livery_the_table_does_not_list_for_the_directory_is_refused() {
        let teams = crate::catalogue::teams(XML);
        for worn in [
            "livery4",
            "livery9",
            "..",
            "livery2/../livery1",
            r"..\Qirex\livery2",
            "",
        ] {
            assert_eq!(folders(&teams, "Feisar", worn), None, "{worn:?}");
        }
        assert_eq!(folders(&teams, "Feisar_c1", "livery2"), None);
    }
}
