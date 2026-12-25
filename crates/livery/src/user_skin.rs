//! The player's skin folder: `skins/<title>/<team>/<name>.png`, read and checked off the frame
//! thread (`docs/gameplay/player-skins.md`).
//!
//! What is in the picture is [`oag_texture::skin_picture`]; putting it on a hull is
//! [`crate::ship_skin::apply`], which takes a [`entry`] in place of a disc's `.dat`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use oag_mesh::mesh::{self, Model};
use oag_texture::replacer::Image;
use oag_texture::skin_picture::{self, MAX_BYTES, Picture};
use oag_title::player_skin::{PREFIX, PlayerSkins};

/// The most pictures one team's folder gives Ship Select.
pub const MAX_SKINS: usize = 32;

/// The longest file name, without `.png`, taken as a skin's name.
pub const NAME_MAX: usize = 32;

/// One picture that passed the checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserSkin {
    /// The file's name without `.png`: what the row shows and the pick stores.
    pub name: String,
    /// The file.
    pub path: PathBuf,
}

impl UserSkin {
    /// The pick's id: [`PREFIX`] and the name.
    #[must_use]
    pub fn id(&self) -> String {
        format!("{PREFIX}{}", self.name)
    }
}

/// The pictures found, by team id, each list sorted by name.
pub type Listing = BTreeMap<String, Vec<UserSkin>>;

/// The entry [`crate::ship_skin::apply`] takes for the file at `path`.
#[must_use]
pub fn entry(path: &Path) -> String {
    format!("{PREFIX}{}", path.display())
}

/// The folders pictures are looked for under: `data/skins` of a checkout and the game's own data
/// folder, beside `mods/`. The first that holds a team's file wins.
#[must_use]
pub fn roots() -> Vec<PathBuf> {
    let mut roots = vec![PathBuf::from("data/skins")];
    roots.extend(dirs::data_dir().map(|data| data.join("oag").join("skins")));
    roots
}

/// A folder name as a team is matched: lowercase, with no spaces, `_` or `-`.
fn folded(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, ' ' | '_' | '-'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// The team of `teams` that a folder called `name` is, if any: its id or the name Ship Select
/// shows ([`PlayerSkins::aliases`]), in any case and spacing.
#[must_use]
pub fn team_of<'a>(skins: &PlayerSkins, teams: &'a [String], name: &str) -> Option<&'a str> {
    let wanted = folded(name);
    teams
        .iter()
        .find(|team| {
            folded(team) == wanted
                || skins
                    .aliases
                    .iter()
                    .any(|(id, alias)| id == team && folded(alias) == wanted)
        })
        .map(String::as_str)
}

/// A file's last check, so an unchanged one is not decoded again nor warned about twice.
type Checked = (u64, Option<SystemTime>, bool);

static CHECKED: Mutex<Option<HashMap<PathBuf, Checked>>> = Mutex::new(None);

/// Whether `path` is a usable picture, warning once when it is not.
fn usable(path: &Path) -> bool {
    let meta = std::fs::metadata(path).ok();
    let stamp = (
        meta.as_ref().map_or(0, std::fs::Metadata::len),
        meta.and_then(|meta| meta.modified().ok()),
    );
    let mut checked = CHECKED.lock().unwrap_or_else(PoisonError::into_inner);
    let checked = checked.get_or_insert_default();
    if let Some((len, modified, good)) = checked.get(path)
        && (*len, *modified) == stamp
    {
        return *good;
    }
    let good = match load(path) {
        Ok(_) => true,
        Err(why) => {
            log::warn!("skin {}: skipped, {why}", path.display());
            false
        }
    };
    checked.insert(path.to_path_buf(), (stamp.0, stamp.1, good));
    good
}

/// The picture in `path`.
///
/// # Errors
///
/// The reason, in words, for a file that is not read: unreadable, over
/// [`MAX_BYTES`], not a PNG, or of the wrong size.
pub fn load(path: &Path) -> Result<Picture, String> {
    use std::io::Read as _;
    let meta = std::fs::metadata(path).map_err(|error| error.to_string())?;
    if !meta.is_file() {
        return Err("not a file".to_string());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|error| error.to_string())?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Picture::parse(&bytes).map_err(|refused| refused.to_string())
}

/// The sub-directories or files of `dir`, sorted by name without regard to case. Empty when
/// `dir` cannot be read.
fn sorted(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = read.filter_map(|item| Some(item.ok()?.path())).collect();
    out.sort_by_cached_key(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        (name.to_lowercase(), name.into_owned())
    });
    out
}

/// The skin name of `path`, when it is a `.png` whose name can be a skin's.
fn name_of(path: &Path) -> Option<Result<String, &'static str>> {
    let extension = path.extension()?.to_str()?;
    if !extension.eq_ignore_ascii_case("png") {
        return None;
    }
    let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return Some(Err("its name is not valid text"));
    };
    if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
        return Some(Err(
            "its name is empty, over 32 characters or has control characters",
        ));
    }
    Some(Ok(name.to_string()))
}

/// Every usable picture under `roots` for `teams`, warning about what is skipped. Reads and
/// decodes files: never on the frame thread.
#[must_use]
pub fn scan(roots: &[PathBuf], skins: &PlayerSkins, teams: &[String]) -> Listing {
    let mut listing = Listing::new();
    for root in roots {
        for dir in sorted(&root.join(skins.folder)) {
            if !dir.is_dir() {
                continue;
            }
            let folder = dir.file_name().unwrap_or_default().to_string_lossy();
            let Some(team) = team_of(skins, teams, &folder) else {
                unknown(&dir);
                continue;
            };
            let found = listing.entry(team.to_string()).or_default();
            for path in sorted(&dir) {
                let name = match name_of(&path) {
                    None => continue,
                    Some(Err(why)) => {
                        once(&path, why);
                        continue;
                    }
                    Some(Ok(name)) => name,
                };
                if found.iter().any(|skin| skin.name == name) {
                    continue;
                }
                if found.len() >= MAX_SKINS {
                    once(&path, "the team already has 32 skins");
                    continue;
                }
                if usable(&path) {
                    found.push(UserSkin { name, path });
                }
            }
            found.sort_by_cached_key(|skin| (skin.name.to_lowercase(), skin.name.clone()));
        }
    }
    listing.retain(|_, found| !found.is_empty());
    listing
}

/// Warns about `path` once for as long as the game runs.
fn once(path: &Path, why: &str) {
    static WARNED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    let mut warned = WARNED.lock().unwrap_or_else(PoisonError::into_inner);
    if !warned.iter().any(|seen| seen == path) {
        log::warn!("skin {}: skipped, {why}", path.display());
        warned.push(path.to_path_buf());
    }
}

fn unknown(dir: &Path) {
    once(dir, "no team of this game has that name");
}

static LISTED: Mutex<Option<Listing>> = Mutex::new(None);

/// Makes `listing` what [`listed`] answers.
pub fn publish(listing: Listing) {
    *LISTED.lock().unwrap_or_else(PoisonError::into_inner) = Some(listing);
}

/// The last published pictures of `team`. Reads nothing: a scan publishes them.
#[must_use]
pub fn listed(team: &str) -> Vec<UserSkin> {
    LISTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .and_then(|listing| listing.get(team))
        .cloned()
        .unwrap_or_default()
}

/// The file of `team`'s skin called `name`, for a race load.
///
/// # Errors
///
/// The reason, in words, when no folder holds it.
pub fn find(
    roots: &[PathBuf],
    skins: &PlayerSkins,
    team: &str,
    name: &str,
) -> Result<PathBuf, String> {
    let wanted = [team.to_string()];
    for root in roots {
        for dir in sorted(&root.join(skins.folder)) {
            let folder = dir.file_name().unwrap_or_default().to_string_lossy();
            if team_of(skins, &wanted, &folder).is_none() {
                continue;
            }
            if let Some(path) = sorted(&dir)
                .into_iter()
                .find(|path| matches!(name_of(path), Some(Ok(found)) if found == name))
            {
                return Ok(path);
            }
        }
    }
    Err(format!(
        "no {name}.png for {team} under skins/{}",
        skins.folder
    ))
}

/// The starting picture for `hull`'s own textures ([`skin_picture::compose`]): the PSP hull's
/// `texture1` to `texture3`, or the quadrants of a PS2 hull's atlas. `None` for a hull that has
/// neither.
#[must_use]
pub fn template(hull: &Model, skins: &PlayerSkins, team: &str) -> Option<Image> {
    let mut slots: [Option<Image>; 3] = [None, None, None];
    for slot in hull.textures.iter().flatten() {
        let base = match &slot.texels {
            mesh::Texels::Rgba8(rgba) => rgba,
            mesh::Texels::Chain(levels) | mesh::Texels::Authored(levels) => levels.first()?,
            _ => continue,
        };
        let image = Image {
            width: slot.width,
            height: slot.height,
            rgba: base.clone(),
        };
        if mesh::ship_skin::is_ps2_atlas(&slot.label) {
            let tile = slot.width / 2;
            return Some(skin_picture::compose(&skins.atlas_of(team).map(
                |(column, row)| {
                    skin_picture::cut_tile(&image, (u32::from(column), u32::from(row)), tile)
                },
            )));
        }
        if let Some(index) = mesh::ship_skin::slot_of(&slot.label)
            && let Some(slot) = slots.get_mut(index)
        {
            *slot = Some(image);
        }
    }
    let [Some(first), Some(second), Some(third)] = slots else {
        return None;
    };
    Some(skin_picture::compose(&[first, second, third]))
}

/// Scans [`roots`] for `teams` on a worker and publishes what it finds. A caller may wait a
/// moment on the returned value, or drop it: the worker carries on.
pub fn rescan(
    skins: &'static PlayerSkins,
    teams: Vec<String>,
) -> oag_thread::prepared::Prepared<()> {
    oag_thread::prepared::Prepared::spawn("skin-scan", move || {
        publish(scan(&roots(), skins, &teams));
    })
}

#[cfg(test)]
mod tests;
