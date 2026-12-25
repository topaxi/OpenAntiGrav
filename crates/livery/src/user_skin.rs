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
use oag_race::Mode;
use oag_texture::replacer::Image;
use oag_texture::skin_picture::{self, MAX_BYTES, Picture};
use oag_title::player_skin::{PREFIX, PlayerSkins, Sheet};

pub mod add;
pub mod info;
pub mod pack;
pub mod place;

pub use info::Info;

/// The most pictures one team's folder gives Ship Select.
pub const MAX_SKINS: usize = 32;

/// The longest file name, without `.png`, taken as a skin's name.
pub const NAME_MAX: usize = 32;

/// A file's length and modification time: unchanged ones are the same file.
pub type FileStamp = (u64, Option<SystemTime>);

/// The picture's [`FileStamp`] and its info file's, `(0, None)` where there is none.
pub type Stamp = [FileStamp; 2];

/// One picture that passed the checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserSkin {
    /// The file's name without `.png`: what the row shows and the pick stores.
    pub name: String,
    /// The file.
    pub path: PathBuf,
    /// What the file looked like when it was checked: a change is a new picture.
    pub stamp: Stamp,
    /// What it says about itself.
    pub info: Info,
    /// The hull stem it is painted for, where not the team's own
    /// ([`PlayerSkins::hull_folders`]).
    pub hull: Option<&'static str>,
}

impl UserSkin {
    /// What Ship Select shows: the info's name, else the file's.
    #[must_use]
    pub fn label(&self) -> &str {
        self.info.name.as_deref().unwrap_or(&self.name)
    }

    /// Whether a `mode` race on the hull `hull` offers it, where `painted` is whether the title
    /// paints every craft itself in an Eliminator.
    #[must_use]
    pub fn flies(&self, mode: Mode, painted: bool, hull: Option<&'static str>) -> bool {
        self.hull == hull && self.info.fits(mode, painted)
    }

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

/// A file's last check, so an unchanged one is not decoded again, and a bad one is not warned
/// about again until it has read well in between.
type Checked = (Stamp, Option<Info>);

static CHECKED: Mutex<Option<HashMap<PathBuf, Checked>>> = Mutex::new(None);

/// The info file beside the picture at `path`.
#[must_use]
pub fn info_file(path: &Path) -> PathBuf {
    path.with_extension("toml")
}

/// The stamp and info of `path` when it is a usable picture, warning when it stops being one.
fn usable(path: &Path) -> Option<(Stamp, Info)> {
    let stamp = [place::stamp(path), place::stamp(&info_file(path))];
    let mut checked = CHECKED.lock().unwrap_or_else(PoisonError::into_inner);
    let checked = checked.get_or_insert_default();
    let before = checked.get(path);
    if let Some((seen, info)) = before
        && *seen == stamp
    {
        return info.clone().map(|info| (stamp, info));
    }
    let was_good = before.is_none_or(|(_, info)| info.is_some());
    let info = match place::read(path, MAX_BYTES).and_then(|bytes| {
        Picture::parse(&bytes).map_err(|refused| refused.to_string())?;
        Ok(bytes)
    }) {
        Ok(bytes) => Some(info_of(path, &bytes)),
        Err(why) => {
            if was_good {
                log::warn!("skin {}: skipped, {why}", path.display());
            }
            None
        }
    };
    checked.insert(path.to_path_buf(), (stamp, info.clone()));
    info.map(|info| (stamp, info))
}

/// The info of the picture at `path`, whose file is `bytes`: the info file beside it, else the
/// picture's own text chunk, whole. What is not accepted is warned about in one line.
fn info_of(path: &Path, bytes: &[u8]) -> Info {
    let beside = info_file(path);
    let (from, text) = if place::is_file(&beside) {
        (beside.clone(), Some(read_text(&beside)))
    } else {
        let chunk = oag_texture::png::text_chunk(bytes, info::KEYWORD, info::LIMIT);
        (
            path.to_path_buf(),
            chunk.map(|text| text.map_err(str::to_string)),
        )
    };
    let (info, problems) = match text {
        None => return Info::default(),
        Some(Ok(text)) => info::parse(&text),
        Some(Err(why)) => (Info::default(), vec![why]),
    };
    if !problems.is_empty() {
        log::warn!("skin info {}: {}", from.display(), problems.join("; "));
    }
    info
}

fn read_text(path: &Path) -> Result<String, String> {
    let bytes = place::read(path, info::LIMIT as u64)?;
    if bytes.len() > info::LIMIT {
        return Err(format!("over {} bytes", info::LIMIT));
    }
    String::from_utf8(bytes).map_err(|_| "not UTF-8".to_string())
}

/// The info of the picture at `path`, read now.
#[must_use]
pub fn info_at(path: &Path) -> Info {
    usable(path).map_or_else(Info::default, |(_, info)| info)
}

/// The last picture read well from each file asked for by [`load_or_last`].
static LAST_GOOD: Mutex<Vec<(PathBuf, Picture)>> = Mutex::new(Vec::new());

/// How many pictures [`load_or_last`] keeps: the craft shown, and a few beside it.
const LAST_GOOD_KEPT: usize = 4;

/// [`load`], or the picture it last read from `path` when the file is now half-written or bad.
///
/// # Errors
///
/// [`load`]'s, when the file has never been read well.
pub fn load_or_last(path: &Path) -> Result<Picture, String> {
    let read = load(path);
    let mut last = LAST_GOOD.lock().unwrap_or_else(PoisonError::into_inner);
    match read {
        Ok(picture) => {
            last.retain(|(seen, _)| seen != path);
            if last.len() >= LAST_GOOD_KEPT {
                last.remove(0);
            }
            last.push((path.to_path_buf(), picture.clone()));
            Ok(picture)
        }
        Err(why) => last
            .iter()
            .find(|(seen, _)| seen == path)
            .map(|(_, picture)| picture.clone())
            .ok_or(why),
    }
}

/// The picture in `path`.
///
/// # Errors
///
/// The reason, in words, for a file that is not read: unreadable, over
/// [`MAX_BYTES`], not a PNG, or of the wrong size.
pub fn load(path: &Path) -> Result<Picture, String> {
    Picture::parse(&place::read(path, MAX_BYTES)?).map_err(|refused| refused.to_string())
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
///
/// A loose file is taken before a zip's of the same name, and a team folder before the title's
/// own folder.
#[must_use]
pub fn scan(roots: &[PathBuf], skins: &PlayerSkins, teams: &[String]) -> Listing {
    Scan {
        skins,
        teams,
        strays: true,
        listing: Listing::new(),
    }
    .run(roots)
}

/// [`scan`] for a `teams` that is not every team of the game, such as a race's grid: a folder of
/// another team is no mistake and is not warned about.
#[must_use]
pub fn scan_among(roots: &[PathBuf], skins: &PlayerSkins, teams: &[String]) -> Listing {
    Scan {
        skins,
        teams,
        strays: false,
        listing: Listing::new(),
    }
    .run(roots)
}

/// One look through the folders.
struct Scan<'a> {
    skins: &'a PlayerSkins,
    teams: &'a [String],
    /// Whether to warn about what names no team: not where `teams` is one team of many.
    strays: bool,
    listing: Listing,
}

impl Scan<'_> {
    fn run(mut self, roots: &[PathBuf]) -> Listing {
        for root in roots {
            let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) =
                sorted(&root.join(self.skins.folder))
                    .into_iter()
                    .partition(|path| path.is_dir());
            let folders: Vec<(String, PathBuf)> = folders
                .into_iter()
                .filter_map(|dir| {
                    let folder = dir.file_name().unwrap_or_default().to_string_lossy();
                    let team = team_of(self.skins, self.teams, &folder);
                    if team.is_none() && self.strays {
                        unknown(&dir);
                    }
                    Some((team?.to_string(), dir))
                })
                .collect();
            for (team, dir) in &folders {
                for path in sorted(dir) {
                    self.add(Some(team), None, path);
                }
                for (stem, folder) in self.skins.hull_folders {
                    for path in sorted(&dir.join(folder)) {
                        self.add(Some(team), Some(stem), path);
                    }
                }
            }
            for path in &files {
                self.add(None, None, path.clone());
            }
            for (team, dir) in &folders {
                for zip in sorted(dir).iter().filter(|path| place::is_zip(path)) {
                    for member in place::members(zip) {
                        let hull = self.hull_in_zip(&member);
                        self.add(Some(team), hull, member);
                    }
                }
            }
            for zip in files.iter().filter(|path| place::is_zip(path)) {
                for member in place::members(zip) {
                    let hull = self.hull_in_zip(&member);
                    let inside = place::folder_in_zip(&member, hull.is_some());
                    let team = inside
                        .and_then(|folder| team_of(self.skins, self.teams, &folder))
                        .map(str::to_string);
                    self.add(team.as_deref(), hull, member);
                }
            }
        }
        for found in self.listing.values_mut() {
            found.sort_by_cached_key(|skin| (skin.name.to_lowercase(), skin.name.clone()));
        }
        self.listing.retain(|_, found| !found.is_empty());
        self.listing
    }

    /// The hull a zip's member is painted for, off the folder it lies in.
    fn hull_in_zip(&self, member: &Path) -> Option<&'static str> {
        let folder = place::parent_in_zip(member)?;
        self.skins
            .hull_folders
            .iter()
            .find(|(_, own)| own.eq_ignore_ascii_case(&folder))
            .map(|(stem, _)| *stem)
    }

    /// Takes the picture at `path` for `team`, else for the team its info names.
    fn add(&mut self, team: Option<&str>, hull: Option<&'static str>, path: PathBuf) {
        let name = match name_of(&path) {
            None => return,
            Some(Err(why)) => {
                once(&path, why);
                return;
            }
            Some(Ok(name)) => name,
        };
        let taken = |listing: &Listing, team: &str| {
            listing.get(team).is_some_and(|found| {
                found
                    .iter()
                    .any(|skin| skin.name == name && skin.hull == hull)
            })
        };
        if team.is_some_and(|team| taken(&self.listing, team)) {
            return;
        }
        let Some((stamp, info)) = usable(&path) else {
            return;
        };
        let named = info
            .team
            .as_deref()
            .and_then(|team| team_of(self.skins, self.teams, team));
        let Some(team) = team.or(named) else {
            if self.strays {
                once(
                    &path,
                    "neither its folder nor its info names a team of this game",
                );
            }
            return;
        };
        if taken(&self.listing, team) {
            return;
        }
        let found = self.listing.entry(team.to_string()).or_default();
        if found.len() >= MAX_SKINS {
            once(&path, "the team already has 32 skins");
            return;
        }
        found.push(UserSkin {
            name,
            path,
            stamp,
            info,
            hull,
        });
    }
}

/// `scanned`, with every skin of `before` whose file is still there but no longer reads put back
/// as it was: a picture being saved keeps its row and its last good paint.
#[must_use]
pub fn keep_last_good(mut scanned: Listing, before: &Listing) -> Listing {
    for (team, old) in before {
        let found = scanned.entry(team.clone()).or_default();
        for skin in old {
            if !found
                .iter()
                .any(|new| new.name == skin.name && new.hull == skin.hull)
                && found.len() < MAX_SKINS
                && place::still_there(&skin.path)
            {
                found.push(skin.clone());
            }
        }
        found.sort_by_cached_key(|skin| (skin.name.to_lowercase(), skin.name.clone()));
    }
    scanned.retain(|_, found| !found.is_empty());
    scanned
}

/// The last published listing.
#[must_use]
pub fn published() -> Listing {
    LISTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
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

/// The file of `team`'s skin called `name`, for a race load: the one the last listing holds,
/// so a file half way through being saved races its last good paint, else off the folders.
///
/// # Errors
///
/// The reason, in words, when no folder holds it.
pub fn find(
    roots: &[PathBuf],
    skins: &PlayerSkins,
    team: &str,
    name: &str,
    hull: Option<&'static str>,
) -> Result<PathBuf, String> {
    let pick = |listing: &Listing| {
        let found = listing
            .get(team)?
            .iter()
            .find(|skin| skin.name == name && skin.hull == hull)?;
        (roots.iter().any(|root| found.path.starts_with(root)) && place::still_there(&found.path))
            .then(|| found.path.clone())
    };
    if let Some(path) = pick(&published()) {
        return Ok(path);
    }
    let teams = [team.to_string()];
    let listing = Scan {
        skins,
        teams: &teams,
        strays: false,
        listing: Listing::new(),
    }
    .run(roots);
    pick(&listing).ok_or_else(|| format!("no {name}.png for {team} under skins/{}", skins.folder))
}

/// The starting picture for `hull`'s own textures ([`skin_picture::compose`]): the PSP hull's
/// `texture1` to `texture3`, or the quadrants of a PS2 hull's atlas. `None` for a hull that has
/// neither.
#[must_use]
pub fn template(hull: &Model, skins: &PlayerSkins, team: &str) -> Option<Image> {
    if skins.sheet == Sheet::NameOrder {
        let textures: Vec<Image> = mesh::ship_skin::paintable(hull)
            .into_iter()
            .filter_map(|(_, slots)| {
                let slot = hull.textures[*slots.first()?].as_ref()?;
                let disc = mesh::ship_skin::disc_size(slot);
                let base = mesh::ship_skin::base_level(slot)?;
                Some(sampled(&base, disc))
            })
            .collect();
        return (!textures.is_empty()).then(|| skin_picture::compose_quarters(&textures));
    }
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
            return Some(skin_picture::compose(&skins.atlas_of(team)?.map(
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

/// `image` at `size`, nearest.
fn sampled(image: &Image, (width, height): (u32, u32)) -> Image {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let at = ((y * image.height / height) * image.width + x * image.width / width) as usize;
            rgba.extend_from_slice(&image.rgba[at * 4..at * 4 + 4]);
        }
    }
    Image {
        width,
        height,
        rgba,
    }
}

/// [`scan`], keeping the last good entry of a file that is being saved
/// ([`keep_last_good`]). Reads files: never on the frame thread.
#[must_use]
pub fn rescanned(roots: &[PathBuf], skins: &PlayerSkins, teams: &[String]) -> Listing {
    keep_last_good(scan(roots, skins, teams), &published())
}

/// Scans [`roots`] for `teams` on a worker and publishes what it finds. A caller may wait a
/// moment on the returned value, or drop it: the worker carries on.
pub fn rescan(
    skins: &'static PlayerSkins,
    teams: Vec<String>,
) -> oag_thread::prepared::Prepared<()> {
    oag_thread::prepared::Prepared::spawn("skin-scan", move || {
        publish(rescanned(&roots(), skins, &teams));
    })
}

#[cfg(test)]
mod tests;
