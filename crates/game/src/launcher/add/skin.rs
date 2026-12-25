//! A player skin added from the chooser (`docs/ui/launcher.md`, "Adding a game").

use std::path::{Path, PathBuf};

use super::Folders;
use log::debug;
use oag_livery::user_skin::{self, add::Addable};
use oag_title::player_skin::PlayerSkins;

use super::{
    recognise::Extra,
    team::{SkinGame, Unteamed},
};

/// A title that takes skins, and what a file adds to its folder.
struct Candidate {
    title: &'static oag_title::Title,
    skins: &'static PlayerSkins,
    teams: Vec<(String, String)>,
    adds: Addable,
}

/// What `file` adds to the skins folder of a title that takes skins, judged without opening one.
/// The game is the one its info names, else the only one that knows its team or is among the
/// `installed` games, else the player's to pick (`docs/ui/launcher.md`, "Player skins").
///
/// Reads the file: a worker.
pub(super) fn recognised(file: &Path, installed: &[String]) -> Option<Result<Extra, Vec<String>>> {
    let mut found: Vec<Candidate> = oag_source::title::ALL
        .iter()
        .filter_map(|&title| {
            let skins = title.race.player_skins?;
            let teams: Vec<(String, String)> = title
                .teams
                .iter()
                .map(|team| (team.id.to_string(), label(skins, team.id)))
                .collect();
            let ids: Vec<String> = teams
                .iter()
                .map(|(id, _)| id.clone())
                .chain(skins.downloadable_teams.iter().map(ToString::to_string))
                .collect();
            let adds = user_skin::add::addable(file, skins, &ids)?;
            Some(Candidate {
                title,
                skins,
                teams,
                adds,
            })
        })
        .collect();
    let named =
        user_skin::add::game_of(file).filter(|game| found.iter().any(|c| c.skins.folder == game));
    if let Some(game) = named {
        found.retain(|c| c.skins.folder == game);
    } else {
        if found.iter().any(|c| c.adds != Addable::Nameless) {
            found.retain(|c| c.adds != Addable::Nameless);
        }
        let present = |c: &Candidate| installed.iter().any(|g| g == c.title.name);
        if found.iter().any(present) {
            found.retain(present);
        }
    }
    let shown = || file.file_name().map(|n| n.to_string_lossy().into_owned());
    if let [only] = found.as_slice() {
        let folder = PathBuf::from(only.skins.folder);
        match &only.adds {
            Addable::Picture { team, label: name } => {
                return Some(Ok(Extra::Skin {
                    name: name.clone(),
                    team: Some(label(only.skins, team)),
                    folder: folder.join(team),
                }));
            }
            Addable::Pack => {
                return Some(Ok(Extra::Skin {
                    name: shown()?,
                    team: None,
                    folder,
                }));
            }
            Addable::Nameless => {}
        }
    }
    if found.is_empty() {
        return None;
    }
    let name = if oag_source::dlc::is_zip(file) {
        shown()?
    } else {
        user_skin::info_at(file)
            .name
            .or_else(|| Some(file.file_stem()?.to_string_lossy().into_owned()))?
    };
    let games = found
        .into_iter()
        .map(|c| SkinGame {
            name: c.title.name,
            folder: c.skins.folder,
            // A team the file names leaves only the game to ask; a zip of teams goes whole.
            teams: match c.adds {
                Addable::Picture { team, .. } => {
                    let shown = label(c.skins, &team);
                    vec![(team, shown)]
                }
                Addable::Pack => Vec::new(),
                Addable::Nameless => c.teams,
            },
        })
        .collect();
    Some(Ok(Extra::Nameless(Unteamed {
        file: file.to_path_buf(),
        name,
        games,
    })))
}

/// Adds to each title's team buttons the downloadable teams whose pack is in `dlc`.
///
/// Unzips and reads the packs: a worker.
pub fn offer_downloadable(pictures: &mut [Unteamed], folders: &Folders) {
    let asks = |game: &SkinGame| downloadable(game.folder).is_some_and(|_| game.teams.len() > 1);
    if !pictures
        .iter()
        .any(|picture| picture.games.iter().any(asks))
    {
        return;
    }
    let (packs, problems) =
        oag_source::dlc::pure_packs(std::slice::from_ref(&folders.dlc), &folders.dlc_cache);
    for problem in problems {
        debug!("{problem}");
    }
    let mut archives: Vec<_> = packs.into_iter().flat_map(|pack| pack.archives).collect();
    for game in pictures.iter_mut().flat_map(|picture| &mut picture.games) {
        let Some(skins) = downloadable(game.folder).filter(|_| game.teams.len() > 1) else {
            continue;
        };
        for team in skins.downloadable_teams {
            let hull = format!(r"Data\Ships\{team}\Ship.vex");
            if archives
                .iter_mut()
                .any(|archive| archive.read_name(&hull).is_ok())
            {
                game.teams.push(((*team).to_string(), label(skins, team)));
            }
        }
    }
}

/// The skins of the title whose folder is `folder`, where downloads add teams to it.
fn downloadable(folder: &str) -> Option<&'static PlayerSkins> {
    oag_source::title::ALL
        .iter()
        .filter_map(|title| title.race.player_skins)
        .find(|skins| skins.folder == folder && !skins.downloadable_teams.is_empty())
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
