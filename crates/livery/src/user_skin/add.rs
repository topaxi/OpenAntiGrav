//! What a file added to the game is to the skins folder, judged by the same checks Ship Select's
//! scan makes, so that a file accepted is a file listed (`docs/gameplay/player-skins.md`).

use std::path::{Path, PathBuf};

use oag_title::player_skin::PlayerSkins;

use super::{NAME_MAX, info_file, name_of, place, team_of, usable};

/// A file the skins folder takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Addable {
    /// A picture whose info names `team`: it goes in that team's folder.
    Picture {
        /// The team's id.
        team: String,
        /// The info's name, else the file's.
        label: String,
    },
    /// A zip with pictures in it: it goes whole beside the team folders.
    Pack,
    /// A skin picture, or a zip of nothing but skins, that names no team of this game.
    Nameless,
}

/// What `file` adds for a game whose teams are `teams`, `None` when it adds no skin.
///
/// Reads the file: a worker.
#[must_use]
pub fn addable(file: &Path, skins: &PlayerSkins, teams: &[String]) -> Option<Addable> {
    let named = |team: Option<String>| Some(team_of(skins, teams, &team?)?.to_string());
    if place::is_zip(file) {
        let members = place::members(file);
        let mut pictures = 0;
        for member in &members {
            let Some(Ok(_)) = name_of(member) else {
                continue;
            };
            let Some((_, info)) = usable(member) else {
                continue;
            };
            pictures += 1;
            let nested = place::parent_in_zip(member).is_some_and(|parent| {
                skins
                    .hull_folders
                    .iter()
                    .any(|(_, own)| own.eq_ignore_ascii_case(&parent))
            });
            if named(place::folder_in_zip(member, nested))
                .or_else(|| named(info.team))
                .is_some()
            {
                return Some(Addable::Pack);
            }
        }
        // Only a zip with nothing else in it is taken for skins: it may be anything.
        let only_skins = members.iter().all(|member| {
            member.extension().is_some_and(|extension| {
                ["png", "toml", "txt", "md"]
                    .iter()
                    .any(|kind| extension.eq_ignore_ascii_case(kind))
            })
        });
        return (pictures > 0 && only_skins).then_some(Addable::Nameless);
    }
    let name = name_of(file)?.ok()?;
    let (_, info) = usable(file)?;
    Some(match named(info.team) {
        Some(team) => Addable::Picture {
            team,
            label: info.name.unwrap_or(name),
        },
        None => Addable::Nameless,
    })
}

/// The game the info of `file` names, for a zip the first of its pictures that names one.
///
/// Reads the file: a worker.
#[must_use]
pub fn game_of(file: &Path) -> Option<String> {
    let game = |picture: &Path| usable(picture).and_then(|(_, info)| info.game);
    if place::is_zip(file) {
        return place::members(file)
            .iter()
            .filter(|member| matches!(name_of(member), Some(Ok(_))))
            .find_map(|member| game(member));
    }
    game(file)
}

/// Moves an added picture, or zip, and the info file beside it into the folder `team`, giving a
/// taken name a number: where it now lies, and the info. `None` when it could not be moved.
#[must_use]
pub fn into_team(picture: &Path, team: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    if let Err(why) = std::fs::create_dir_all(team) {
        log::warn!("{}: {why}", team.display());
        return None;
    }
    let stem = picture.file_stem()?.to_str()?;
    let extension = picture.extension()?.to_str()?;
    let beside = info_file(picture);
    let to = std::iter::once(team.join(picture.file_name()?))
        .chain((2..).map(|n| team.join(format!("{stem} ({n}).{extension}"))))
        .find(|to| !to.exists() && !info_file(to).exists())?;
    let moved = rename(picture.to_path_buf(), &to);
    if moved != to {
        return None;
    }
    let info = (beside != *picture && beside.is_file()).then(|| rename(beside, &info_file(&to)));
    Some((moved, info))
}

/// Makes each added picture of `placed` and its info file share a name, and that name one a skin
/// can have: the copy renames a taken name file by file. A file that cannot be renamed stays.
#[must_use]
pub fn settle(placed: Vec<PathBuf>) -> Vec<PathBuf> {
    let is = |path: &Path, wanted: &str| {
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(wanted))
    };
    let (mut infos, rest): (Vec<PathBuf>, Vec<PathBuf>) =
        placed.into_iter().partition(|path| is(path, "toml"));
    let mut out = Vec::new();
    for mut path in rest {
        if is(&path, "png") {
            let info = infos
                .iter()
                .position(|info| {
                    info.parent() == path.parent() && unnumbered(info) == unnumbered(&path)
                })
                .map(|at| infos.remove(at));
            path = shortened(path);
            if let Some(info) = info {
                out.push(rename(info, &info_file(&path)));
            }
        }
        out.push(path);
    }
    out.append(&mut infos);
    out
}

/// The stem of `path` without the ` (2)` a taken name was given.
fn unnumbered(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    stem.rsplit_once(" (")
        .filter(|(_, tail)| {
            tail.strip_suffix(')')
                .is_some_and(|n| n.parse::<u32>().is_ok())
        })
        .map_or_else(|| stem.to_string(), |(head, _)| head.to_string())
}

/// `path` under a name no longer than a skin's, its ` (2)` kept.
fn shortened(path: PathBuf) -> PathBuf {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return path;
    };
    if stem.chars().count() <= NAME_MAX {
        return path;
    }
    let base = unnumbered(&path);
    let number = &stem[base.len()..];
    for n in 1.. {
        let suffix = if n == 1 {
            number.to_string()
        } else {
            format!(" ({n})")
        };
        let kept: String = base
            .chars()
            .take(NAME_MAX - suffix.chars().count())
            .collect();
        let to = path.with_file_name(format!("{kept}{suffix}.png"));
        if !to.exists() {
            return rename(path, &to);
        }
    }
    path
}

fn rename(from: PathBuf, to: &Path) -> PathBuf {
    if from == to || to.exists() {
        return from;
    }
    match std::fs::rename(&from, to) {
        Ok(()) => to.to_path_buf(),
        Err(why) => {
            log::warn!("{}: not renamed: {why}", from.display());
            from
        }
    }
}
