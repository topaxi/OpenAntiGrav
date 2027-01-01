//! Which Studio Liverpool title a source is, when it might be more than one.
//!
//! **Every title this crate opens now reaches a race.** Pulse and Pure both
//! do it through their own boot chain, START at `Title Screen` and out.
//! **Wipeout 2048 does it through `--race` alone**, and that stopped being
//! "because its front end is unwired" on [ADR-0054] - its boot chain is real
//! and `Title::front_end` is `Some` - and started being "because its front
//! end draws no `MenuSkin`-shaped menu": `load_shell` refuses the
//! menu-driven boot by name on that narrower ground and points at `--race`
//! instead. See roadmap M8 for the dates each title's boot landed. DLC packs
//! remain Pulse-only - `open_source` drops `packs` rather than mounting
//! Pulse's own DLC behind a different title, since no other title's pack
//! format is described yet.
//!
//! [ADR-0054]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0054-a-touch-front-end-is-a-second-axis-not-a-menuskin-variant.md

use oag_assets::{Archives, Error, Result, dlc::Pack};
use oag_title::Title;

/// A source, opened as whichever title it turned out to be.
#[derive(Debug)]
pub struct Opened {
    pub archives: Archives,
    /// Which title identified it - carried rather than discarded.
    ///
    /// **This is the strongest evidence anyone gets about which title a source
    /// is**, and it is available before a line of front-end XML has been parsed:
    /// it comes from the serial in `UMD_DATA.BIN`, through the deny-list below.
    /// This build used to throw it away here and then re-derive it four separate
    /// times downstream by asking whether some screen name existed - three of
    /// those asking in different words, each a fresh chance to disagree.
    ///
    /// It carries [`oag_title::Title::boot`] with it, which is what
    /// [ADR-0023](../../../docs/architecture/adr/0023-boot-sequence-as-title-data.md)
    /// consumes.
    pub title: &'static Title,
}

/// Opens `source` as whichever title it identifies as.
///
/// Tries Wipeout Pulse first - the title every other call site in this crate
/// already assumes - and falls back to Wipeout Pure only when Pulse's own
/// deny-list names it explicitly. Any other failure (a directory with
/// nothing recognisable in it, an image that will not open at all) is
/// reported as Pulse's error, since Pulse is what a caller with no better
/// information should be told about.
///
/// **`packs` and `pure_packs` are two different lists, not a title guess.**
/// [`crate::dlc::packs`] and [`crate::dlc::pure_packs`] discover them
/// separately, from the same `data/dlc` folder - see those functions' docs
/// for why one shared list would leak a pack into the wrong title. `packs`
/// mounts behind Pulse; `pure_packs` mounts behind Pure only when the
/// fallback below actually fires, so a Pulse source never even asks Pure's
/// own list to exist.
///
/// # Errors
///
/// Propagates [`oag_pulse::open_with_packs`] and [`oag_pure::open_with_packs`].
pub fn open_source(source: &str, packs: Vec<Pack>, pure_packs: Vec<Pack>) -> Result<Opened> {
    open_source_in(
        source,
        packs,
        pure_packs,
        &crate::layers::Layering::player(),
    )
}

/// [`open_source`] with the player's layers `layering` names: the override directories and the
/// enabled mods' entries. [`crate::layers::Layering::none`] mounts only the fallback layer, which
/// is this project's own art (a benchmark that runs without the player's files).
///
/// # Errors
///
/// As [`open_source`].
pub fn open_source_in(
    source: &str,
    packs: Vec<Pack>,
    pure_packs: Vec<Pack>,
    layering: &crate::layers::Layering,
) -> Result<Opened> {
    let mut opened = open_unlayered(source, packs, pure_packs)?;
    opened.archives = crate::layers::mount_in(opened.archives, opened.title, layering);
    Ok(opened)
}

/// [`open_source`] for the headless server, which may also be handed a server extraction
/// ([`crate::extract`]). A client never calls it: an extraction is the server's, and
/// [`open_source`] does not recognise one.
///
/// An extraction names its title in its manifest. Its archives are the source's own at the
/// same paths, so [`open_source`]'s search would take a Pure extraction for Pulse (the two
/// ship identical archive names, and a folder has no serial to tell them apart).
///
/// # Errors
///
/// As [`open_source`].
pub fn open_server_source(source: &str, packs: Vec<Pack>, pure_packs: Vec<Pack>) -> Result<Opened> {
    open_server_source_in(
        source,
        packs,
        pure_packs,
        &crate::layers::Layering::player(),
    )
}

/// [`open_server_source`] with the layers `layering` names.
///
/// # Errors
///
/// As [`open_source`].
pub fn open_server_source_in(
    source: &str,
    packs: Vec<Pack>,
    pure_packs: Vec<Pack>,
    layering: &crate::layers::Layering,
) -> Result<Opened> {
    if let Some(named) = crate::extract::title_named(source)
        && let Some(opener) = PULSE_DENY_LIST_OPENERS
            .iter()
            .find(|opener| opener.target.name == named)
    {
        let mut opened = (opener.open)(source, pure_packs).map(|archives| Opened {
            archives,
            title: opener.target,
        })?;
        opened.archives = crate::layers::mount_in(opened.archives, opened.title, layering);
        return Ok(opened);
    }
    open_source_in(source, packs, pure_packs, layering)
}

/// [`open_source`] before the asset layers are mounted around the archives.
fn open_unlayered(source: &str, packs: Vec<Pack>, pure_packs: Vec<Pack>) -> Result<Opened> {
    // **Tried before Pulse, and by a different test.** Pure is reached by
    // Pulse's deny-list naming it, because the two ship archives under identical
    // names; HD shares no archive name with either, so there is nothing for a
    // deny-list to catch and the question is simply whether this source carries
    // a `.PSARC`. Asking that first costs a Pulse open on an HD disc and keeps
    // the Pulse/Pure pair exactly as it was.
    // A `.vpk` is a Vita package, so only the Vita title may claim it: trying the
    // others would answer a refused one with a list of PSP archive names.
    if is_vpk(source) {
        return match oag_2048::open(source) {
            Ok(archives) => Ok(Opened {
                archives,
                title: oag_2048::TITLE,
            }),
            Err(error) => Err(vpk_refusal(source, &error)),
        };
    }

    let survey = oag_assets::Survey::of(source)?;

    // **Tried before HD, on the same rule and for the same reason.** Wipeout
    // 2048 shares no archive name with any of the other three - its bulk is
    // `PSP2/data.psarc` and nothing else in the lineage ships that - so the
    // question is again simply whether this source carries the one archive
    // this title names. Ahead of HD because 2048's package is a directory and
    // HD's candidates are `PS3_GAME/USRDIR/DATA0*.PSARC`, so neither can match
    // the other's source and the order between them is free; putting the
    // cheapest-to-refuse first is the only thing that decides it.
    if let Ok(archives) =
        oag_assets::Archives::open_surveyed(source, oag_2048::TITLE, &survey, Vec::new(), &[])
    {
        return Ok(Opened {
            archives,
            title: oag_2048::TITLE,
        });
    }

    // **HD's refusal is kept for one case.** An encrypted PS3 image is HD's
    // to name; falling through to Pulse would report it as a missing `Data.wad`.
    //
    // A server extraction records the source's own bytes: an update folder is not
    // on the image, and the chain changes no table a race reads
    // (`docs/formats/hd-updates.md`).
    let updates = if oag_assets::record::active() {
        Vec::new()
    } else {
        crate::source::ps3_updates(source)
    };
    let hd_encrypted = match oag_hd::open_surveyed(source, &survey, &updates) {
        Ok(archives) => {
            let title = oag_hd::title_of(&archives);
            return Ok(Opened { archives, title });
        }
        Err(error @ Error::EncryptedDisc { .. }) => Some(error),
        Err(_) => None,
    };

    // **Tried before Pulse, on the same rule as 2048's and HD's above.**
    // Omega shares no archive name with any of the other three either: its
    // bulk candidates are `uroot/data09.psarc` and, with no patch,
    // `uroot/data00.psarc`, tails neither Pulse/Pure's
    // `Data.wad`/`FE.wad`, HD's `PS3_GAME/USRDIR/DATA0*.PSARC` nor 2048's
    // `PSP2/data.psarc` can match - `crates/omega/tests/
    // omega_title_ground_truth.rs`'s `hd_and_2048_both_refuse_the_omega_source`
    // and `omega_refuses_hd_and_2048_sources` run this both ways rather than
    // arguing it. Ordered after 2048 and HD only because there is nothing to
    // order by - all three directory-sourced titles are equally cheap to
    // refuse, so this just keeps the newest addition last.
    if let Ok(archives) =
        oag_assets::Archives::open_surveyed(source, oag_omega::TITLE, &survey, Vec::new(), &[])
    {
        return Ok(Opened {
            archives,
            title: oag_omega::TITLE,
        });
    }

    if let Some(error) = hd_encrypted {
        return Err(error);
    }

    match oag_assets::Archives::open_surveyed(source, oag_pulse::TITLE, &survey, packs, &[]) {
        Ok(archives) => Ok(Opened {
            archives,
            title: oag_pulse::TITLE,
        }),
        Err(error) => match deny_list_opener(&error) {
            Some(opener) => {
                oag_assets::Archives::open_surveyed(source, opener.target, &survey, pure_packs, &[])
                    .map(|archives| Opened {
                        archives,
                        title: opener.target,
                    })
            }
            None => Err(error),
        },
    }
}

/// Whether `source` is a Vita `.vpk` file.
#[must_use]
pub fn is_vpk(source: &str) -> bool {
    let path = std::path::Path::new(source);
    // A browser's picked file is a registered blob, not a file on a disk.
    if cfg!(target_arch = "wasm32") {
        return path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("vpk"));
    }
    oag_disc::mount::is_file(path) && oag_disc::vpk::is_package(path)
}

/// Why the `.vpk` `source`, which did not open (`error`), did not.
fn vpk_refusal(source: &str, error: &Error) -> Error {
    let reason = match oag_disc::vpk::check(std::path::Path::new(source)) {
        Err(problem) => problem.to_string(),
        Ok(checked) if checked.index > 0 => format!(
            "its game archive is compressed and has to be indexed once ({} bytes): start \
             the file in the game, or re-pack it stored",
            checked.index
        ),
        Ok(checked) => {
            let id = checked.title_id.as_deref().unwrap_or("no title ID");
            match by_serial(id) {
                Some(title) => format!(
                    "this {} package ({id}) holds no game files this engine can read: {error}",
                    title.name
                ),
                None => format!("this Vita game ({id}) is not one we know"),
            }
        }
    };
    Error::UnreadableVpk {
        path: source.to_string(),
        reason,
    }
}

/// The opener for the title `error` says the source belongs to, when Pulse's
/// deny-list named one this build can open.
fn deny_list_opener(error: &Error) -> Option<&'static DenyListOpener> {
    let Error::WrongTitle { title: named, .. } = error else {
        return None;
    };
    PULSE_DENY_LIST_OPENERS
        .iter()
        .find(|opener| opener.target.name == named)
}

/// A title Pulse's deny-list can hand a source over to, and how to open it.
struct DenyListOpener {
    target: &'static Title,
    open: fn(&str, Vec<Pack>) -> Result<Archives>,
}

/// The titles whose serials Pulse's own deny-list names (it rules them out by
/// the name of the title they belong to), each with its opener. A source Pulse
/// refuses as a title not listed here is still reported as Pulse's error.
const PULSE_DENY_LIST_OPENERS: &[DenyListOpener] = &[DenyListOpener {
    target: oag_pure::TITLE,
    open: oag_pure::open_with_packs,
}];

/// Every title this build opens, one entry per release family (Wipeout HD's
/// PSN variant shares [`oag_hd::TITLE`]'s name, so its slug too).
pub const ALL: [&Title; 5] = [
    oag_pulse::TITLE,
    oag_pure::TITLE,
    oag_hd::TITLE,
    oag_omega::TITLE,
    oag_2048::TITLE,
];

/// The title a disc `serial` belongs to, in either spelling (`UCES00465`, `UCES-00465`), when
/// this build knows it: a serial a title lists for its own releases (language manifests,
/// pressings), or one a sibling's deny-list names as this title's
/// ([`oag_title::ForeignSerial`]). `None` means unknown, not "no title": the lists are what
/// was measured, not every pressing there is.
#[must_use]
pub fn by_serial(serial: &str) -> Option<&'static Title> {
    let bare = |s: &str| s.replace('-', "").to_ascii_uppercase();
    let wanted = bare(serial);
    ALL.into_iter().find(|title| {
        let own = title
            .front_end
            .iter()
            .flat_map(|front_end| front_end.language_manifests)
            .map(|manifest| manifest.serial)
            .chain(
                title
                    .pressings
                    .iter()
                    .flat_map(|pressings| pressings.listed)
                    .map(|pressing| pressing.serial),
            );
        let named_by_sibling = ALL
            .into_iter()
            .filter(|other| other.name != title.name)
            .flat_map(|other| other.foreign_serials)
            .filter(|foreign| foreign.title == title.name)
            .map(|foreign| foreign.serial);
        own.chain(named_by_sibling)
            .chain(title.other_serials.iter().copied())
            .any(|s| bare(s) == wanted)
    })
}

/// The title whose [`crate::layers::slug`] is `slug` (`wipeout-pulse`), the
/// spelling a track file's `track.host` and a mod's `titles` use.
#[must_use]
pub fn by_slug(slug: &str) -> Option<&'static Title> {
    ALL.into_iter().find(|t| crate::layers::slug(t) == slug)
}

/// Which title a source is, for a caller that needs the answer before it has
/// any other reason to open the archives.
///
/// **`None` means "could not tell", not "neither"** - an unreadable path, a
/// directory with nothing recognisable in it. Every caller so far is choosing a
/// *default* (`oag-game`'s `--track` and `--team`, which name different files on
/// the two discs), and there the right response to not knowing is to carry on
/// and let the real load report the real problem. An error return would make
/// that awkward for no gain.
///
/// This does open the source, so it is not free - the same work [`open_source`]
/// does, with the archives dropped. Deliberate rather than an oversight:
/// threading a half-opened source through argument parsing to save one archive
/// open would put the disc's layout into the shape of the command line. If it
/// ever shows up in a profile, the serial in `UMD_DATA.BIN` is what actually
/// answers this and reading it alone is far cheaper than mounting anything.
#[must_use]
pub fn identify(source: &str) -> Option<&'static Title> {
    open_source(source, Vec::new(), Vec::new())
        .ok()
        .map(|opened| opened.title)
}

/// What the content id of the package behind the unpacked PS4 folder `root`
/// holds, or `None` when `root` is not such a folder: a parent with the base
/// package's `omega-eu`, the patch's `omega-eu-patch`, or both. Here for the
/// reason [`borrowed_zoom_ring`] is.
#[must_use]
pub fn ps4_folder_content_id(root: &std::path::Path) -> Option<&'static str> {
    (ps4_folder_has_patch(root)
        || root
            .join("omega-eu")
            .join(oag_omega::archives::DATA00)
            .is_file())
    .then_some(oag_omega::archives::PKG_CONTENT_ID)
}

/// Whether the unpacked PS4 folder `root` holds the patch.
pub(crate) fn ps4_folder_has_patch(root: &std::path::Path) -> bool {
    root.join("omega-eu-patch")
        .join(oag_omega::archives::DATA09)
        .is_file()
}

/// Whether the `.pkg` at `path` is this title's, by its content id.
pub(crate) fn is_omega_package(path: &std::path::Path) -> bool {
    oag_disc::ps4_pkg::header::content_id(path)
        .is_some_and(|id| id.contains(oag_omega::archives::PKG_CONTENT_ID))
}

/// The zoom-streak ring a title with none of its own may borrow
/// (`graphics.boost_zoom`, `oag_title::RaceDefaults::borrows_zoom_ring`): HD/Fury's.
/// Here, the one place a title package is named for another's data, so no generic
/// crate has to. **Chosen, not measured** on the borrowing title.
#[must_use]
pub fn borrowed_zoom_ring() -> &'static oag_title::ZoomRing {
    &oag_hd::race::ZOOM_RING
}

/// The medal atlas a mod's `[campaign-medals]` may borrow, Wipeout HD's `Hexmedal_HD.gtf`
/// (`oag_hd::campaign::MEDAL_ATLAS`). Here for the reason [`borrowed_zoom_ring`] is.
pub const MEDAL_ATLAS: &str = oag_hd::campaign::MEDAL_ATLAS;

/// Whether `title` is the one wingtip contrails are preferably lent from
/// (`graphics.wingtip_contrails`): Wipeout HD/Fury. Here for the reason
/// [`borrowed_zoom_ring`] is: the one place a title package is named for another's data.
#[must_use]
pub fn is_preferred_effect_lender(title: &Title) -> bool {
    // By slug: a `const` title has no one address to compare.
    title.slug() == oag_hd::TITLE.slug()
}

/// Whether `title`'s disc lends the flying ships behind the menus and the music under them to a
/// front-end style another title ships without them (Omega's `FURY`): Wipeout HD/Fury. Here for the reason
/// [`borrowed_zoom_ring`] is.
#[must_use]
pub fn lends_fury_front_end(title: &Title) -> bool {
    title.slug() == oag_hd::TITLE.slug()
}

/// The title whose water law `graphics.water`'s `value` borrows, or `None` for `off`,
/// `original` and `enhanced` (this project's own). Here for the reason [`borrowed_zoom_ring`] is: the one place a title package is
/// named for another's data.
#[must_use]
pub fn water_lender(value: oag_display::display::Water) -> Option<&'static Title> {
    use oag_display::display::Water;
    match value {
        Water::Off | Water::Original | Water::Enhanced => None,
        Water::Hd => Some(oag_hd::TITLE),
        Water::Vita2048 => Some(oag_2048::TITLE),
        Water::Omega => Some(oag_omega::TITLE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pulse's and Pure's serials resolve in either spelling through the deny-lists, and one
    /// no table lists is unknown rather than a guess.
    #[test]
    fn a_serial_resolves_to_its_title_in_either_spelling() {
        let name = |serial| by_serial(serial).map(|title| title.name);
        assert_eq!(name("UCES-00465"), Some(oag_pulse::TITLE.name));
        assert_eq!(name("UCES00465"), Some(oag_pulse::TITLE.name));
        assert_eq!(name("ucus98712"), Some(oag_pulse::TITLE.name));
        assert_eq!(name("UCUS98612"), Some(oag_pure::TITLE.name));
        assert_eq!(name("UCES-00001"), Some(oag_pure::TITLE.name));
        assert_eq!(name("UCJS10007"), None);
    }

    /// A source that will not open is `None` rather than a guess.
    #[test]
    fn a_source_that_cannot_be_opened_identifies_as_nothing() {
        assert!(identify("does/not/exist.chd").is_none());
    }

    /// A source neither title's deny-list names anything about - the
    /// ordinary "no such file" case - stays Pulse's error, unchanged by this
    /// module existing.
    #[test]
    fn a_source_that_is_neither_titles_error_is_pulses() {
        let error = open_source("does/not/exist.chd", Vec::new(), Vec::new()).unwrap_err();
        assert!(!matches!(error, Error::WrongTitle { .. }), "{error}");
    }
}
