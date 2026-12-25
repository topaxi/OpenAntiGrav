//! A player skin added from the chooser (`docs/ui/launcher.md`, "Adding a game").

use std::path::{Path, PathBuf};

use oag_livery::user_skin::{self, add::Addable};

use super::{super::package::Words, recognise::Extra};

/// What `file` adds to the skins folder of a title that takes skins, judged without opening one.
///
/// Reads the file: a worker.
pub(super) fn recognised(file: &Path, words: &Words) -> Option<Result<Extra, Vec<String>>> {
    oag_source::title::ALL.into_iter().find_map(|title| {
        let skins = title.race.player_skins?;
        let teams: Vec<String> = title.teams.iter().map(|team| team.id.to_string()).collect();
        let folder = PathBuf::from(skins.folder);
        Some(Ok(match user_skin::add::addable(file, skins, &teams)? {
            Addable::Nameless => {
                let into = super::recognise::skins_folder(user_skins()).join(skins.folder);
                let shown = file.file_name()?.to_string_lossy().into_owned();
                let into = into.display().to_string().replace('\\', "/");
                return Some(Err(vec![
                    format!("{shown}:"),
                    words.say("OAG_ADD_SKIN_NO_TEAM").replace("{folder}", &into),
                ]));
            }
            Addable::Picture { team, label } => {
                let shown = skins
                    .aliases
                    .iter()
                    .find(|(id, _)| *id == team)
                    .map_or(team.as_str(), |(_, alias)| *alias);
                Extra::Skin {
                    name: label,
                    team: Some(shown.to_string()),
                    folder: folder.join(&team),
                }
            }
            Addable::Pack => Extra::Skin {
                name: file.file_name()?.to_string_lossy().into_owned(),
                team: None,
                folder,
            },
        }))
    })
}

fn user_skins() -> Option<PathBuf> {
    dirs::data_dir().map(|data| data.join("oag").join("skins"))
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
