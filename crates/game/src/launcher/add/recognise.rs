//! What a file dropped or picked on the chooser is besides a game: a Pulse or Pure DLC pack, or a
//! mod (`docs/ui/launcher.md`, "Adding a game, DLC or a mod").
//!
//! By content, never by extension: a `.zip` may be a DLC pack, a mod, a texture pack or a zipped
//! `.vpk`. Each kind is read by the reader the engine already has for it
//! ([`oag_source::dlc::probe`], [`oag_mod::Mod::open`] and [`oag_mod::candidates`]); nothing here parses a format.

use std::path::{Path, PathBuf};

use super::{
    super::package::Words,
    Verdict,
    team::{Choice, Unteamed},
};

/// What was recognised in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Extra {
    /// A DLC pack for `game`.
    Dlc {
        /// The game it is for.
        game: &'static str,
    },
    /// A player skin, or a zip of them.
    Skin {
        /// Its name, or the zip's.
        name: String,
        /// The team, as Ship Select shows it.
        team: Option<String>,
        /// Where it goes, under the skins folder.
        folder: PathBuf,
    },
    /// A skin that names no team.
    Nameless(Unteamed),
    /// A mod, or a texture pack.
    Mod {
        /// The name its manifest gives it.
        name: String,
        /// Whether it is a texture pack.
        texture_pack: bool,
        /// Whether it carries code the extension host runs.
        code: bool,
    },
}

impl Extra {
    /// `skin` for the team the player picked.
    pub(super) fn teamed(skin: Unteamed, choice: &Choice) -> Self {
        Self::Skin {
            name: skin.name,
            team: Some(choice.label.clone()).filter(|label| !label.is_empty()),
            folder: match choice.team.as_str() {
                "" => Path::new(choice.folder).to_path_buf(),
                team => Path::new(choice.folder).join(team),
            },
        }
    }
}

/// The folders each kind of file is put in, each one on the search path its reader walks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folders {
    /// Disc images and game packages: `<data dir>/oag/images`.
    pub games: PathBuf,
    /// DLC packs.
    pub dlc: PathBuf,
    /// Where a pack's zip is unpacked to be read.
    pub dlc_cache: PathBuf,
    /// Mods and texture packs.
    pub mods: PathBuf,
    /// Player skins.
    pub skins: PathBuf,
}

impl Folders {
    /// The folder each kind is added to: the per-user one when the search list holds it, else the
    /// first folder the list names (a command line, `$OAG_DLC` or `$OAG_MODS` replaces the list).
    #[must_use]
    pub fn resolve(dlc_roots: &[PathBuf], mod_bases: &[PathBuf]) -> Self {
        let user = |kind: &str| dirs::data_dir().map(|data| data.join("oag").join(kind));
        Self {
            games: oag_source::source::games_folder(),
            dlc: folder_in(dlc_roots, user("dlc")),
            dlc_cache: oag_source::cache::default_dlc_cache_dir(),
            mods: folder_in(mod_bases, oag_mod::user_mods_dir()),
            skins: skins_folder(user("skins")),
        }
    }
}

/// The per-user folder of [`oag_livery::user_skin::roots`], else the checkout's.
pub(super) fn skins_folder(user: Option<PathBuf>) -> PathBuf {
    user.unwrap_or_else(|| PathBuf::from("data/skins"))
}

fn folder_in(list: &[PathBuf], preferred: Option<PathBuf>) -> PathBuf {
    match preferred {
        Some(path) if list.contains(&path) || list.is_empty() => path,
        Some(path) => list.first().cloned().unwrap_or(path),
        None => list.first().cloned().unwrap_or_default(),
    }
}

/// What `file` is when it is a DLC pack, a skin or a mod, `Err` with the reason when it is one that
/// cannot be added, `None` when it is neither (it may still be a game).
///
/// Reads the file: a worker.
pub(super) fn extra(
    file: &Path,
    installed: &[String],
    words: &Words,
) -> Option<Result<Extra, Vec<String>>> {
    let kind = file
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    let shown = file
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    if kind.as_deref() == Some("png") {
        return super::skin::recognised(file, installed);
    }
    let is_zip = oag_source::dlc::is_zip(file);
    if !is_zip && kind.as_deref() != Some("oagmod") {
        return None;
    }
    if let Some(found) = super::packs::picked(file) {
        return Some(Ok(found));
    }
    if kind.as_deref() == Some("oagmod") {
        return Some(Err(vec![
            format!("{shown}:"),
            words.say("OAG_ADD_MOD_UNREADABLE"),
        ]));
    }
    let content = oag_source::dlc::probe(file);
    // A zip of WADs is a DLC pack, whatever pictures lie beside them.
    if content.is_none() {
        return super::skin::recognised(file, installed);
    }
    let content = content?;
    if content == oag_source::dlc::Content::PureEncrypted {
        return Some(Err(vec![
            format!("{shown}:"),
            words.say("OAG_NOTICE_PURE_DLC_ENCRYPTED"),
        ]));
    }
    let game = content.title()?.name;
    Some(Ok(Extra::Dlc { game }))
}

/// The mod or pack `file` is, or the packs a download of several holds, as one [`Extra`]: what
/// [`oag_mod::search`] will list once the file is in the mods folder.
pub(super) fn mods_in(file: &Path) -> Option<Extra> {
    let found: Vec<oag_mod::Mod> = match oag_mod::Mod::open(file) {
        Ok(module) => vec![module],
        Err(_) => oag_mod::candidates(file)
            .iter()
            .filter_map(|each| oag_mod::Mod::open(each).ok())
            .collect(),
    };
    if found.is_empty() {
        return None;
    }
    let names: Vec<&str> = found.iter().map(|m| m.manifest.name.as_str()).collect();
    Some(Extra::Mod {
        name: names.join(", "),
        texture_pack: found.iter().all(|m| m.manifest.texture_pack.is_some()),
        code: found.iter().any(|m| m.manifest.extension.is_some()),
    })
}

/// What a Vita package that is DLC (`ac`) is: DLC for the game its `TITLE_ID` names, kept beside
/// the game like a patch. A patch (`gp`) is `None`: it is judged with its base.
pub(super) fn vita_companion(file: &Path, category: &str, installed: &[String]) -> Option<Verdict> {
    if category != "ac" {
        return None;
    }
    let id = oag_disc::vpk::check(file).ok()?.title_id?;
    let game = oag_source::title::by_serial(&id)?.name;
    Some(Verdict::Dlc {
        name: file
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        game,
        installed: installed.iter().any(|g| g == game),
        in_games: true,
    })
}

/// Judges a batch in which at least one file is a DLC pack, a skin or a mod: all the files must be one
/// kind, for one game when DLC.
pub(super) fn batch(
    files: &[PathBuf],
    found: Vec<Extra>,
    installed: &[String],
    words: &Words,
) -> Verdict {
    let names = |files: &[PathBuf]| -> Vec<String> {
        files
            .iter()
            .filter_map(|f| f.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect()
    };
    if found.len() != files.len() {
        return Verdict::Refused(vec![words.say("OAG_ADD_MIXED")]);
    }
    let unteamed: Vec<Unteamed> = found
        .iter()
        .filter_map(|each| match each {
            Extra::Nameless(skin) => Some(skin.clone()),
            _ => None,
        })
        .collect();
    if !unteamed.is_empty() {
        let skins = |e: &Extra| matches!(e, Extra::Skin { .. } | Extra::Nameless(_));
        return if found.iter().all(skins) {
            Verdict::Unteamed(unteamed)
        } else {
            Verdict::Refused(vec![words.say("OAG_ADD_MIXED")])
        };
    }
    match &found[0] {
        Extra::Nameless(_) => unreachable!("answered above"),
        Extra::Dlc { game } => {
            if !found
                .iter()
                .all(|e| matches!(e, Extra::Dlc { game: g } if g == game))
            {
                return Verdict::Refused(vec![words.say("OAG_ADD_MIXED")]);
            }
            Verdict::Dlc {
                name: names(files).join(", "),
                game,
                installed: installed.iter().any(|g| g == game),
                in_games: false,
            }
        }
        Extra::Skin { team, folder, .. } => {
            let mut shown = Vec::new();
            let mut one_folder = true;
            let game = |folder: &Path| folder.iter().next().map(PathBuf::from);
            for each in &found {
                let Extra::Skin {
                    name,
                    folder: other,
                    ..
                } = each
                else {
                    return Verdict::Refused(vec![words.say("OAG_ADD_MIXED")]);
                };
                if game(other) != game(folder) {
                    return Verdict::Refused(vec![words.say("OAG_ADD_MIXED")]);
                }
                one_folder &= other == folder;
                shown.push(name.clone());
            }
            // Several teams, or a zip with a picture: beside the game's team folders, each naming
            // its own.
            let (team, folder) = if one_folder {
                (team.clone(), folder.clone())
            } else {
                (None, game(folder).unwrap_or_default())
            };
            Verdict::Skin {
                count: shown.len(),
                name: shown.join(", "),
                team,
                folder,
            }
        }
        Extra::Mod { .. } => {
            let mut shown = Vec::new();
            let (mut texture_pack, mut code) = (true, false);
            for each in &found {
                let Extra::Mod {
                    name,
                    texture_pack: pack,
                    code: runs,
                } = each
                else {
                    return Verdict::Refused(vec![words.say("OAG_ADD_MIXED")]);
                };
                shown.push(name.clone());
                texture_pack &= *pack;
                code |= *runs;
            }
            Verdict::Mod {
                name: shown.join(", "),
                texture_pack,
                code,
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
