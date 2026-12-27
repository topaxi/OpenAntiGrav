//! Turning what a player downloaded into mountable archives.
//!
//! The composition root's half of the DLC path: unpack a downloaded zip into
//! the cache, then hand the result to [`oag_assets::dlc`], which does the
//! finding and reading. The split is deliberate - a decompressor is a
//! dependency, and keeping it here means no gameplay crate acquires one.
//!
//! The Pulse packs are distributed as `.zip`, each holding a `PACKn.edat` and
//! three `PACKn_UI*.edat` under a title-id folder. Those `.edat` files are
//! [ordinary WAD archives](../../../docs/formats/dlc-pack.md) despite the
//! extension, so once they are on disk `oag_assets::dlc` can open them exactly
//! as it opens a disc's own `Data.wad` - lazily, a range at a time.
//!
//! Getting them onto disk is this module's whole job, and it is deliberately
//! *extraction*, not a seek-inside-the-zip source. A pack is around 10 MiB and
//! a full set is four of them; decompressing that into memory on every boot
//! would be paid every run, for a file that never changes. Writing it once into
//! `crate::boot::default_dlc_cache_dir` keeps the read path identical to the
//! disc's and the resident cost at zero.
//!
//! ## Pure's packs
//!
//! Pure's `pi.wad` ships encrypted, and this engine does not decrypt it (ADR-0116).
//! A pack the player supplies already decrypted is a plain WAD named `pi.wad`,
//! and that name is what routes it: [`is_pure_pack`]. An encrypted `pi.wad` is
//! skipped and reported as data ([`Scan::encrypted`]) and once as a `warn`
//! line ([`encrypted_pack_warning`]).
//!
//! ## The title-id folder is dropped on purpose
//!
//! A member arrives as `UCES00465/PACK3.edat` and lands as `PACK3.edat`. That
//! folder is the *European* title id, and the whole point of this path is that
//! a pack works against whichever Pulse image the player owns. Flattening it
//! means nothing downstream can accidentally come to depend on it. It also
//! makes traversal impossible by construction: only a basename is ever joined
//! to the output directory.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result};
// How deep to look for a zip below a root. Shared with the walker that finds
// the unpacked result rather than spelled again here: a zip found deeper than
// that walker reaches would be extracted and then never discovered, and the
// player would see their pack quietly not load.
use oag_assets::dlc::{MAX_DEPTH, Pack};

// The console targets link no zip reader (`dlc/zip_absent.rs`): they are given no zip.
#[cfg_attr(
    any(target_os = "psp", target_os = "horizon"),
    path = "dlc/zip_absent.rs"
)]
mod unzip;

use unzip::ZipArchive;

/// The one file name Pure's own download check opens for a pack's archive,
/// compared without case (`docs/formats/dlc-pack.md`, "Pure's packs").
const PURE_ARCHIVE_NAME: &str = "pi.wad";

/// What one pass over the DLC folders found.
#[derive(Debug, Default)]
pub struct Scan {
    /// Packs for Wipeout Pulse: every plain archive pack that is not Pure's.
    pub pulse: Vec<Pack>,
    /// Packs for Wipeout Pure, see [`is_pure_pack`].
    pub pure: Vec<Pack>,
    /// One line per zip that could not be unpacked, plus one for the zips
    /// holding no archive.
    pub problems: Vec<String>,
    /// The file name of every zip holding a Pure pack that is still
    /// encrypted. Skipped; kept as data so a screen can name them.
    pub encrypted: Vec<String>,
}

/// Every Pulse pack under `roots`, unpacking any zip it finds into
/// `cache_dir` first.
///
/// Returns what to mount, plus one line per zip that could not be unpacked.
/// Those are reported rather than propagated: a corrupt download in a folder of
/// four should cost the player that one pack, not the game. A player with no
/// DLC at all gets two empty vectors and never sees the difference.
#[must_use]
pub fn packs(roots: &[PathBuf], cache_dir: &Path) -> (Vec<Pack>, Vec<String>) {
    let scan = scan(roots, cache_dir);
    (scan.pulse, scan.problems)
}

/// [`packs`]'s counterpart for Wipeout Pure: every Pure pack under `roots`.
#[must_use]
pub fn pure_packs(roots: &[PathBuf], cache_dir: &Path) -> (Vec<Pack>, Vec<String>) {
    let scan = scan(roots, cache_dir);
    (scan.pure, scan.problems)
}

/// Both titles' packs from one extraction pass; the shape every real caller
/// wants, since [`crate::title::open_source`] needs both lists before it knows
/// which title the source turned out to be.
#[must_use]
pub fn packs_from_defaults(roots: &[PathBuf], cache_dir: &Path) -> Scan {
    scan(roots, cache_dir)
}

/// Whether `pack` is Wipeout Pure's: one of its archives is named `pi.wad`.
///
/// **The name routes, the contents do not.** Pure and Pulse manifests share the
/// `PI_Team`/`PI_Track` schema, so a manifest cannot tell them apart; all seven
/// Pure packs ship exactly `pi.wad` (plus `PARAM.sfo`) while the four Pulse
/// packs ship `PACKn*.edat`. A Pulse pack is therefore any plain archive pack
/// that does not carry that name, and a Pure pack never mounts behind Pulse.
/// A Pure pack renamed away from `pi.wad` is not recognised.
#[must_use]
pub fn is_pure_pack(pack: &Pack) -> bool {
    pack.archives.iter().any(|archive| {
        Path::new(archive.label())
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(PURE_ARCHIVE_NAME))
    })
}

/// The exact line logged once per zip holding an encrypted Pure pack.
#[must_use]
pub fn encrypted_pack_warning(zip_name: &str) -> String {
    format!(
        "{zip_name}: This Pure DLC pack is encrypted. OpenAntiGrav needs a decrypted pack from your own copy."
    )
}

/// Whether this process has not yet reported `zip_name`.
fn first_sighting(zip_name: &str) -> bool {
    static SEEN: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(BTreeSet::new()))
        .lock()
        .is_ok_and(|mut seen| seen.insert(zip_name.to_owned()))
}

/// Logs [`encrypted_pack_warning`] once per zip per process: several callers
/// re-run the scan in one start.
fn warn_encrypted_once(zip_name: &str) {
    if first_sighting(zip_name) {
        log::warn!("{}", encrypted_pack_warning(zip_name));
    }
}

/// Unpacks every zip under `roots`, then discovers once and sorts each
/// discovered pack by [`is_pure_pack`], loose directories included.
fn scan(roots: &[PathBuf], cache_dir: &Path) -> Scan {
    let mut all_roots = roots.to_vec();
    let mut problems = Vec::new();
    let mut encrypted = Vec::new();
    let mut empty = Vec::new();

    for zip in zips(roots) {
        if holds_encrypted_pure_archive(&zip) {
            let name = name_of(&zip);
            warn_encrypted_once(&name);
            encrypted.push(name);
            // Not extracted either: the cache folder goes by the zip's name, and may still
            // hold a decrypted pack an earlier zip of that name left there.
            continue;
        }
        match ensure_extracted(&zip, cache_dir) {
            // A zip holding no archive is not a failure - a player's DLC folder
            // legitimately holds zips that are nothing to do with this game. Gathered
            // into one line rather than one each, so an unrelated folder of zips does
            // not print a line on every boot.
            Ok(unpacked) if !unpacked.is_dir() => empty.push(name_of(&zip)),
            Ok(unpacked) => {
                if !all_roots.contains(&unpacked) {
                    all_roots.push(unpacked);
                }
            }
            Err(e) => problems.push(format!("{}: {e:#}", zip.display())),
        }
    }

    if !empty.is_empty() {
        problems.push(format!(
            "{} zip(s) hold no WAD archive and were skipped: {}",
            empty.len(),
            empty.join(", ")
        ));
    }

    let (pure, pulse) = oag_assets::dlc::discover(&all_roots)
        .into_iter()
        .partition(is_pure_pack);
    Scan {
        pulse,
        pure,
        problems,
        encrypted,
    }
}

/// Whether `zip` holds a member named `pi.wad` that is not a WAD: Pure's
/// archive, still encrypted. Another zip has no such member and is never
/// flagged; a plain `pi.wad` passes the header test.
fn holds_encrypted_pure_archive(zip: &Path) -> bool {
    use std::io::Read as _;
    let Ok(file) = std::fs::File::open(zip) else {
        return false;
    };
    let Ok(mut archive) = ZipArchive::new(std::io::BufReader::new(file)) else {
        return false;
    };
    for index in 0..archive.len() {
        let Ok(mut member) = archive.by_index(index) else {
            continue;
        };
        let is_pure_name = member
            .enclosed_name()
            .and_then(|name| name.file_name().map(std::ffi::OsString::from))
            .is_some_and(|base| base.eq_ignore_ascii_case(PURE_ARCHIVE_NAME));
        if !is_pure_name {
            continue;
        }
        let mut header = [0u8; oag_formats::wad::HEADER_LEN];
        if member.read_exact(&mut header).is_ok()
            && oag_formats::wad::Directory::peek_entry_count(&header).is_err()
        {
            return true;
        }
    }
    false
}

/// What a downloaded zip holds, judged by its members' own bytes and no extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// A pack for Wipeout Pulse: a WAD archive that is not named `pi.wad`.
    Pulse,
    /// A pack for Wipeout Pure: a plain `pi.wad` ([`is_pure_pack`]).
    Pure,
    /// A Pure pack whose `pi.wad` is still encrypted: refused, see [`encrypted_pack_warning`].
    PureEncrypted,
}

impl Content {
    /// The game this pack is for.
    #[must_use]
    pub fn title(self) -> Option<&'static oag_title::Title> {
        crate::title::by_slug(match self {
            Self::Pulse => "wipeout-pulse",
            Self::Pure | Self::PureEncrypted => "wipeout-pure",
        })
    }
}

/// What `zip` is as a pack, or `None` when it is not one (a mod, a texture pack, a zipped game).
///
/// Reads headers only and writes nothing, where [`ensure_extracted`] unpacks: the answer to give a
/// player before anything is copied. The same tests the scan applies, in the same order.
#[must_use]
pub fn probe(zip: &Path) -> Option<Content> {
    use std::io::Read as _;
    if holds_encrypted_pure_archive(zip) {
        return Some(Content::PureEncrypted);
    }
    let file = std::fs::File::open(zip).ok()?;
    let mut archive = ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    let mut found = None;
    for index in 0..archive.len() {
        let Ok(mut member) = archive.by_index(index) else {
            continue;
        };
        let Some(base) = member
            .enclosed_name()
            .and_then(|name| name.file_name().map(std::ffi::OsString::from))
        else {
            continue;
        };
        let mut header = [0u8; oag_formats::wad::HEADER_LEN];
        if member.read_exact(&mut header).is_err()
            || oag_formats::wad::Directory::peek_entry_count(&header).is_err()
        {
            continue;
        }
        if base.eq_ignore_ascii_case(PURE_ARCHIVE_NAME) {
            return Some(Content::Pure);
        }
        found = Some(Content::Pulse);
    }
    found
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Every zip under `roots`, sorted, so a run does not depend on `read_dir`
/// order.
fn zips(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        collect_zips(root, 0, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

fn collect_zips(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut children = Vec::new();
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            if !oag_assets::dlc::is_hidden(&path) {
                children.push(path);
            }
        } else if is_zip(&path) {
            out.push(path);
        }
    }
    if depth >= MAX_DEPTH {
        return;
    }
    children.sort();
    for child in children {
        collect_zips(&child, depth + 1, out);
    }
}

/// The first four bytes of any zip, central-directory or not.
const ZIP_MAGIC: [u8; 4] = [b'P', b'K', 0x03, 0x04];

/// Whether this path is a zip we should try to unpack.
///
/// By content, not by extension, for the same reason
/// [`oag_disc::DiscImage::open`] sniffs a container rather than trusting `.chd`:
/// a renamed file is a real thing that happens, and the cost of looking is four
/// bytes.
#[must_use]
pub fn is_zip(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    use std::io::Read as _;
    file.read_exact(&mut magic).is_ok() && magic == ZIP_MAGIC
}

/// Extract every archive member of `zip` into `<cache_dir>/<zip stem>/`,
/// returning that directory - which does **not** exist if the zip held none.
///
/// A member is an archive if its first bytes read as a WAD header, exactly the
/// test [`oag_assets::dlc`] applies on disk. Not the `.edat` extension: this
/// project's whole DLC path promises that a renamed or repacked download still
/// works, and gating here on a spelling would quietly break that promise one
/// step before the code that keeps it. `PARAM.pbp` and anything else a repacker
/// added fail the test and are skipped rather than refused - a pack with an
/// unexpected extra file is still a usable pack. An encrypted `pi.wad` fails it
/// too and is skipped; [`scan`] reports it.
///
/// Idempotent: a member already present at its recorded size is left alone, so
/// the second call does no work and no writes. Size rather than a hash: a member
/// is renamed into place whole ([`oag_io::write_shared`]), so the right length is
/// a finished one, and another length is another download's.
///
/// Every member's top-level folder is dropped - see the module docs -
/// **unless the zip holds more than one distinct one**, which only Pure's
/// Omega pack does: it bundles two content ids (`UCES00001DOMEGAPAK` and
/// `UCES00001DOMEGAPAKS`) as two folders in one zip, each with its own
/// `pi.wad`. Flattening both would let the second overwrite the first on
/// disk. Keeping the folder in that case still does not leak a *region*:
/// Pure's per-pack folder is a content id, not a territory, and a single
/// folder (the common case, including every Pulse zip) still flattens.
pub fn ensure_extracted(zip: &Path, cache_dir: &Path) -> Result<PathBuf> {
    let stem = zip
        .file_stem()
        .context("a zip path with no file name")?
        .to_string_lossy()
        .into_owned();
    let out = cache_dir.join(&stem);

    let file = std::fs::File::open(zip).with_context(|| format!("opening {}", zip.display()))?;
    let mut archive = ZipArchive::new(std::io::BufReader::new(file))
        .with_context(|| format!("reading {} as a zip", zip.display()))?;

    // Whether flattening to a bare basename is safe. It is for every Pulse
    // zip, which carries exactly one top-level folder (a region's title id)
    // holding every member of one pack - dropping it is the point, see the
    // module docs. It is also safe for a zip with no folder at all, which a
    // repacked or renamed download can be. It is **not** safe for a zip like
    // Pure's Omega pack, which bundles two distinct content ids as two
    // top-level folders, each with its own `pi.wad` - flattening both to
    // `pi.wad` would let the second silently overwrite the first. Two or
    // more distinct top-level folders means keep them, so two same-named
    // members never collide.
    //
    // Only a member with a real subfolder counts: a root-level member's own
    // filename is its first path component too, so counting every member
    // rather than only folder-nested ones would see three "folders" in a
    // three-file zip with no folder structure at all, and wrongly keep it.
    let mut top_level_folders = std::collections::BTreeSet::new();
    for index in 0..archive.len() {
        let Ok(entry) = archive.by_index(index) else {
            continue;
        };
        if let Some(name) = entry.enclosed_name()
            && name.components().count() > 1
            && let Some(first) = name.components().next()
        {
            top_level_folders.insert(first.as_os_str().to_os_string());
        }
    }
    let keep_folder = top_level_folders.len() > 1;
    let target_in = |name: &Path, base: &std::ffi::OsStr| -> PathBuf {
        if keep_folder {
            match name.components().next() {
                Some(first) => out.join(first.as_os_str()).join(base),
                None => out.join(base),
            }
        } else {
            out.join(base)
        }
    };

    for index in 0..archive.len() {
        let mut member = archive
            .by_index(index)
            .with_context(|| format!("reading member {index} of {}", zip.display()))?;

        // `enclosed_name` is `None` for a member whose path escapes the
        // archive; taking only the file name would already make that harmless,
        // but skipping it means such an archive is reported by what it is
        // rather than silently half-extracted.
        let Some(name) = member.enclosed_name() else {
            continue;
        };
        let Some(base) = name.file_name().map(std::ffi::OsString::from) else {
            continue;
        };

        let target = target_in(&name, &base);
        if std::fs::metadata(&target).is_ok_and(|m| m.len() == member.size()) {
            continue;
        }

        // The header decides, not the name. Read before creating anything, so
        // a zip of holiday photos leaves no empty directory behind.
        let mut header = [0u8; oag_formats::wad::HEADER_LEN];
        use std::io::Read as _;
        if member.read_exact(&mut header).is_err() {
            continue;
        }
        if oag_formats::wad::Directory::peek_entry_count(&header).is_err() {
            continue;
        }

        // `target`'s parent is `out` itself when `keep_folder` is false, and
        // `out/<top-level folder>` when it is true - either way, creating it
        // creates `out`, which is all the "no members, no directory" contract
        // above actually needs.
        let parent = target.parent().unwrap_or(&out);
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;

        let context = || {
            format!(
                "extracting {} from {}",
                base.to_string_lossy(),
                zip.display()
            )
        };
        // The header was consumed by the sniff above and has to go back.
        let mut bytes = header.to_vec();
        member.read_to_end(&mut bytes).with_context(context)?;
        // Renamed into place, never truncated and rewritten: another process may be
        // reading `target` now, or extracting this member too. Staged in `cache_dir`,
        // which no pack walk reads, so a half-written member is never mounted.
        oag_io::write_shared(&target, cache_dir, &bytes).with_context(context)?;
    }

    Ok(out)
}

#[cfg(test)]
mod tests;
