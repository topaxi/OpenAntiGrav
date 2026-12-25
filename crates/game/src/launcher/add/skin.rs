//! A player skin added from the chooser (`docs/ui/launcher.md`, "Adding a game").

use std::path::{Path, PathBuf};

use oag_livery::user_skin::{self, add::Addable};
use oag_title::player_skin::PlayerSkins;

use super::{
    recognise::Extra,
    team::{SkinGame, Unteamed},
};

/// What `file` adds to the skins folder of a title that takes skins, judged without opening one.
///
/// Reads the file: a worker.
pub(super) fn recognised(file: &Path) -> Option<Result<Extra, Vec<String>>> {
    let mut unteamed = Vec::new();
    for title in oag_source::title::ALL {
        let Some(skins) = title.race.player_skins else {
            continue;
        };
        let teams: Vec<(String, String)> = title
            .teams
            .iter()
            .map(|team| (team.id.to_string(), label(skins, team.id)))
            .collect();
        let ids: Vec<String> = teams.iter().map(|(id, _)| id.clone()).collect();
        let shown = || file.file_name().map(|n| n.to_string_lossy().into_owned());
        let folder = PathBuf::from(skins.folder);
        match user_skin::add::addable(file, skins, &ids) {
            None => {}
            Some(Addable::Nameless) => unteamed.push(SkinGame {
                name: title.name,
                folder: skins.folder,
                teams,
            }),
            Some(Addable::Picture { team, label: name }) => {
                return Some(Ok(Extra::Skin {
                    name,
                    team: Some(label(skins, &team)),
                    folder: folder.join(&team),
                }));
            }
            Some(Addable::Pack) => {
                return Some(Ok(Extra::Skin {
                    name: shown()?,
                    team: None,
                    folder,
                }));
            }
        }
    }
    let name = if oag_source::dlc::is_zip(file) {
        file.file_name()?.to_string_lossy().into_owned()
    } else {
        user_skin::info_at(file)
            .name
            .or_else(|| Some(file.file_stem()?.to_string_lossy().into_owned()))?
    };
    (!unteamed.is_empty()).then(|| {
        Ok(Extra::Nameless(Unteamed {
            file: file.to_path_buf(),
            name,
            games: unteamed,
        }))
    })
}

/// `team` as Ship Select shows it.
fn label(skins: &PlayerSkins, team: &str) -> String {
    skins
        .aliases
        .iter()
        .find(|(id, _)| *id == team)
        .map_or_else(|| team.replace('_', " "), |(_, alias)| (*alias).to_string())
}

/// [`user_skin::add::into_team`].
pub fn into_team(picture: &Path, team: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    user_skin::add::into_team(picture, team)
}

/// Whether `file` is the info file of a picture among `files`.
pub(super) fn is_info_of(file: &Path, files: &[PathBuf]) -> bool {
    let is = |path: &Path, wanted: &str| {
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(wanted))
    };
    is(file, "toml")
        && files
            .iter()
            .any(|other| is(other, "png") && other.file_stem() == file.file_stem())
}

/// `files`, with the info file lying beside each picture.
#[must_use]
pub fn with_info(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = files.to_vec();
    for file in files {
        let info = user_skin::info_file(file);
        if info != *file && info.is_file() && is_info_of(&info, files) && !out.contains(&info) {
            out.push(info);
        }
    }
    out
}

/// [`user_skin::add::settle`].
pub fn settle(placed: Vec<PathBuf>) -> Vec<PathBuf> {
    user_skin::add::settle(placed)
}
