//! Finding and opening the archives one source carries, whichever title it is.
//!
//! This is the *mechanism* half of [ADR-0022]. It knows how to walk a disc image
//! or an extracted directory, match archive names by trailing path component,
//! and read entries by name, hash or directory position. It knows no archive
//! name, no entry name and no title: those come in as an [`oag_title::Title`],
//! from `oag-pulse` or `oag-pure`.
//!
//! **Found by name, not derived from the console.** Candidates are tried in
//! order against the source's own file list, so a disc that identifies as
//! neither console still opens if it holds an archive one of them would
//! recognise, and a PS2 pressing whose serial directory is not `54748/` needs no
//! change here.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md

use std::sync::{Arc, Mutex};

use oag_disc::DiscImage;
use oag_title::Title;

/// Re-exported because [`Layout::platform`] is one, and a caller that reads that
/// field should not have to depend on `oag-disc` to name what it read.
pub use oag_disc::Platform;

use crate::blob_source::POISONED;
use crate::layers::{Hit as LayerHit, Kind as LayerKind, Layer};
use crate::read_ahead::ReadAhead;
use crate::{Container, Error, Result};

/// `Err(Error::WrongTitle)` when `serial` is positively known to belong to some
/// title other than the one being opened.
///
/// Called from [`survey`], before archive-name matching runs, so a Pure disc
/// never reaches a Pulse [`Layout::resolve`]'s `Data.wad`/`FE.wad` search - the
/// two ship those under identical names, so name matching alone would open one
/// exactly as if it were the other.
///
/// The list this consults belongs to the title, not to this crate, and it rules
/// a source *out* only; see [`oag_title::ForeignSerial`] for why an allow-list
/// would be worse than no check at all.
fn reject_foreign_title(looked_in: &str, serial: &str, title: &Title) -> Result<()> {
    if let Some(other) = title.foreign_title(serial) {
        return Err(Error::WrongTitle {
            looked_in: looked_in.to_string(),
            serial: serial.to_string(),
            title: other.to_string(),
        });
    }
    Ok(())
}

/// Where one source keeps its archives.
///
/// The two releases name their archives differently and put them in different
/// places, so nothing above this layer should spell either layout out. A caller
/// asks for the bulk archive and gets whichever of `Data.wad` and `WADS2.WAD`
/// the source actually carries.
///
/// **Found by name, not derived from the platform.** The candidates are tried in
/// order against the source's own file list, so a disc that identifies as
/// neither console still opens if it holds an archive one of them would
/// recognise, and a PS2 pressing whose serial directory is not `54748/` needs no
/// change here. This is unrelated to [`reject_foreign_title`]: that check runs on
/// the disc's *serial* in [`survey`], before this layer's name matching starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// What the source says it is, or what its archives imply when it says
    /// nothing. Carried for reports and error messages, and every *decode* is
    /// still chosen by the **data** rather than by the disc it came off.
    ///
    /// **One thing branches on it, and only because it cannot be read out of
    /// the data**: `oag_fx::psys::ColourScale`, the byte value a
    /// particle effect's colour table treats as fully bright. The PSP
    /// authors `0..=255` and the PS2 `0..=127.5` - the same effect, exported
    /// twice at scales differing by exactly two - and no `.pob` header word
    /// distinguishes them. See that type for the corpus evidence and why a
    /// per-file heuristic is unsafe. A second such case would be worth
    /// looking at hard before adding it - see [`Self::serial`] below for the
    /// one that turned up.
    pub platform: Platform,
    /// The bulk archive: tracks, ships, handling, and on the PSP the movies,
    /// screens and string tables too.
    pub data: String,
    /// Update archives mounted over [`Self::data`], in search order.
    ///
    /// See [`ArchiveCandidates::patch`](oag_title::ArchiveCandidates::patch).
    pub patch: Vec<String>,
    /// The [`UpdateFolder`] that belongs to this source, when one was handed in.
    pub update: Option<String>,
    /// The companion archive, when the source has one.
    pub fe: Option<String>,
    /// Every other archive this release ships, all of them, in candidate order.
    ///
    /// Empty for both PSP titles. See
    /// [`ArchiveCandidates::extra`](oag_title::ArchiveCandidates::extra) for why
    /// a third role exists and why it is a set rather than alternatives.
    pub extra: Vec<String>,
    /// The release's own serial, normalised to `AAAA-NNNNN`: a disc image's
    /// volume id, or the `TITLE_ID` of an extracted package's `param.sfo`
    /// (`PCSF-00007`). `None` for a directory with neither - see [`survey`].
    ///
    /// **The second exception [`Self::platform`]'s own doc predicted.** Wipeout
    /// Pure's `Title Screen->TitleFrame` (the "wipEout pure" wordmark) is
    /// assigned a texture by a literal, region-suffixed name baked into each
    /// pressing's own executable at compile time - `FMV_last_frame_EU.mip` on
    /// the EU disc, `FMV_last_frame_US.mip` on the USA one - and **both
    /// pressings ship both textures, byte-identical, in the same shared
    /// `Data.wad`**, so nothing in the archive's own data says which one a
    /// given disc actually draws. See `docs/formats/pure-status.md`'s "The
    /// Title screen wordmark" section and
    /// `docs/ghidra/functions/psp-pure-eu/title-screen.md`. Consulted by
    /// `oag_pure::frontend`'s per-pressing `TITLE_FRAME_EU`/`TITLE_FRAME_USA`
    /// through `oag_game::boot::load_shell`.
    pub serial: Option<String>,
}

impl Layout {
    /// Works out which archives `source` carries and how to open them.
    ///
    /// `source` is either a disc image or a directory previously extracted with
    /// `oag-unpack`, which is what ADR-0004 means by "load from the user's own
    /// originals".
    ///
    /// # Errors
    ///
    /// [`Error::NoArchive`] when nothing in the source matches any candidate,
    /// naming every candidate looked for. Reading the source itself propagates.
    pub fn resolve(source: &str, title: &Title) -> Result<Self> {
        Ok(Self::resolve_on(source, title, &[])?.0)
    }

    /// As [`Layout::resolve`], also handing back the disc image it walked so
    /// the caller's archives can be mounted on it rather than on images of
    /// their own. `None` for a directory source. See [`survey`].
    ///
    /// # Errors
    ///
    /// As [`Layout::resolve`].
    pub(crate) fn resolve_on(
        source: &str,
        title: &Title,
        updates: &[UpdateFolder],
    ) -> Result<(Self, Option<Arc<Mutex<DiscImage>>>)> {
        let (mut platform, files, disc, serial) = survey(source, title)?;

        let data = pick(source, &files, title.archives.data).ok_or_else(|| Error::NoArchive {
            looked_in: source.to_string(),
            platform: platform.to_string(),
            looked_for: title.archive_names(),
        })?;
        let update = updates
            .iter()
            .find(|update| serial.as_deref() == Some(update.serial.as_str()))
            .map(|update| update.root.clone());
        let patch = pick_patch(source, &files, update.as_deref(), title.archives.patch);
        let fe = pick(source, &files, title.archives.fe);
        let mut extra = pick_all(source, &files, title.archives.extra);
        // A candidate list may name one archive in two roles (HD's `DATA03` is a
        // PSN install's bulk archive and a disc's extra); it mounts once, in the
        // role that came first.
        extra.retain(|spec| *spec != data.0 && fe.as_ref().is_none_or(|(fe, _)| fe != spec));

        // An extracted directory that holds only `USRDIR` has no `UMD_DATA.BIN`
        // and no `SYSTEM.CNF` to identify it, so the archive that matched is the
        // only thing left that knows. Never the other way round: a disc that
        // says what it is is believed.
        if platform == Platform::Unknown {
            platform = data.1;
        }

        Ok((
            Self {
                platform,
                data: data.0,
                patch,
                update,
                fe: fe.map(|(spec, _)| spec),
                extra,
                serial,
            },
            disc,
        ))
    }

    /// What is wrong with or missing from this source's update, for a loader
    /// report: `None` for a complete source, and for one with no update where
    /// the title ships a whole game without it.
    ///
    /// An update folder with no archive is the likely mistake on HD, where the last
    /// package of the chain carries none and a complete install needs them all
    /// (`docs/formats/hd-updates.md`).
    #[must_use]
    pub fn update_gap(&self, title: &Title) -> Option<String> {
        if let (Some(lacks), Some((first, _))) =
            (title.archives.base_only, title.archives.data.first())
            && !names(&self.data, first)
        {
            return Some(lacks.to_string());
        }
        let wanted = title.archives.patch.len();
        let mounted = self.patch.len();
        if mounted == wanted || (mounted == 0 && self.update.is_none()) {
            return None;
        }
        Some(format!(
            "partial update: {mounted} of {wanted} update archives found, \
             install every update package in order"
        ))
    }

    /// One line for a load report: what was found and what it was found on.
    #[must_use]
    pub fn describe(&self) -> String {
        let head = match &self.fe {
            Some(fe) => format!("{} source: {} and {}", self.platform, self.data, fe),
            None => format!(
                "{} source: {}, with no companion archive",
                self.platform, self.data
            ),
        };
        let head = match self.patch.len() {
            0 => head,
            n => format!("{head}, with {n} update archive(s) mounted over it"),
        };
        match self.extra.len() {
            0 => head,
            n => format!("{head}, and {n} more"),
        }
    }
}

/// A title update installed outside its source: the folder a console or RPCS3
/// installs a disc game's updates into, `PARAM.SFO` beside `USRDIR/`.
///
/// A disc cannot be patched in place, so its update lives elsewhere and is tied to
/// the disc by release alone, the way `.vpk` and PS4 `.pkg` patches are tied to
/// their base. Only [`ArchiveCandidates::patch`](oag_title::ArchiveCandidates::patch)
/// is looked for here. A package install is patched where it stands and needs none
/// of this. `oag_source` finds these; this crate only mounts one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateFolder {
    /// The release it updates, normalised as [`Layout::serial`] is.
    pub serial: String,
    /// The folder.
    pub root: String,
}

/// The archives one source carries, opened.
///
/// Each holds its own handle on the image. That costs a little memory and
/// nothing else, and it keeps every archive independently seekable.
#[derive(Debug)]
pub struct Archives {
    /// Which archives these are and where they came from.
    pub layout: Layout,
    /// The bulk archive: `Data.wad` on the PSP, `WADS2.WAD` on the PS2,
    /// `DATA00.PSARC` on the PS3.
    pub data: Container,
    /// Update archives searched before [`Self::data`], in the order the layout
    /// lists them. Empty unless the title declares
    /// [`ArchiveCandidates::patch`](oag_title::ArchiveCandidates::patch).
    pub patch: Vec<Container>,
    /// The companion archive: `FE.wad` on the PSP, `WADSP.WAD` on the PS2.
    pub fe: Option<Container>,
    /// Every other archive the release ships, all mounted, searched after
    /// [`Self::data`] and [`Self::fe`] and before [`Self::packs`].
    ///
    /// Empty for both PSP titles. Five archives on Wipeout HD, which is what
    /// this exists for; see
    /// [`ArchiveCandidates::extra`](oag_title::ArchiveCandidates::extra).
    pub extra: Vec<Container>,
    /// Mounted [downloadable content](crate::dlc), searched after the source's
    /// own archives so the disc always wins a collision.
    ///
    /// Empty unless the caller passed packs to [`Archives::open_with_packs`].
    /// Every shipped pack is a WAD; the type is a [`Container`] so that the
    /// search below is one rule rather than one rule and an exception.
    pub packs: Vec<Container>,
    /// What those packs declare: the `PI_Team` and `PI_Track` fragments out of
    /// [`crate::dlc::Pack::manifests`], concatenated in mount order.
    ///
    /// Carried here rather than handed back separately because every caller
    /// that mounts packs also needs to know what they added, and threading two
    /// values through the same six call sites is two chances to thread one.
    pub manifests: Vec<String>,
    /// The [`oag_title::AddOn`]s of the title that are mounted, in the title's
    /// order: the downloadable packages this player owns. Their circuit lists
    /// are already in [`Self::manifests`].
    pub add_ons: Vec<&'static oag_title::AddOn>,
    /// What [`Self::read_name`] has already read, once
    /// [`Self::memoising_reads`] asked for it. `None` reads every time.
    pub read_memo: Option<crate::read_memo::ReadMemo>,
    /// The store [`Self::read_name`] leaves what it reads in, or answers a read from, once
    /// [`Self::filling_read_ahead`] or [`Self::taking_read_ahead`] asked. `None` reads the disc.
    read_ahead: Option<ReadAheadRole>,
    /// Entries [`Self::serve_from`] pinned to one archive, names folded.
    pinned: Vec<(String, Held)>,
    /// The player's override, searched before everything above. `None` unless
    /// [`Self::with_override`] mounted one. See [`crate::layers`].
    pub overrides: Option<Layer>,
    /// The enabled mods' entries for this title, searched after [`Self::packs`]
    /// and before [`Self::fallback`], in the order [`Self::with_mods`] was given
    /// them. Empty unless it mounted one.
    pub mods: Vec<Layer>,
    /// This project's own substitutes, searched after everything above including
    /// [`Self::packs`]. `None` unless [`Self::with_fallback`] mounted one.
    pub fallback: Option<Layer>,
    /// Every name a layer answered, once each, until [`Self::take_layer_report`]
    /// drains them. Only layer answers are kept: a disc read is the ordinary
    /// case and would drown the line that matters.
    pub layer_hits: Vec<LayerHit>,
    /// Where the source's own files are ([`Self::program_picture`]).
    pub(crate) home: crate::program_picture::Home,
}

impl Archives {
    /// One label per mounted piece of downloadable content, for the boot log:
    /// every pack by its directory (a pack's archives all sit in one), then
    /// every owned add-on by its archive name.
    #[must_use]
    pub fn dlc_labels(&self) -> Vec<&str> {
        let mut labels: Vec<&str> = Vec::new();
        for archive in &self.packs {
            let label = archive.label();
            let dir = std::path::Path::new(label)
                .parent()
                .and_then(std::path::Path::to_str)
                .unwrap_or(label);
            if !labels.contains(&dir) {
                labels.push(dir);
            }
        }
        labels.extend(self.add_ons.iter().map(|add_on| add_on.archive));
        labels
    }

    /// Resolves the layout of `source` and opens what it names.
    ///
    /// # Errors
    ///
    /// Propagates [`Layout::resolve`], and a directory or blob that will not
    /// open or parse.
    pub fn open(source: &str, title: &Title) -> Result<Self> {
        Self::open_with_packs(source, title, Vec::new())
    }

    /// As [`Archives::open`], with the [`UpdateFolder`] among `updates` that belongs
    /// to `source`, if any, mounted over it.
    ///
    /// # Errors
    ///
    /// As [`Archives::open`].
    pub fn open_updated(source: &str, title: &Title, updates: &[UpdateFolder]) -> Result<Self> {
        Self::open_on_layout(source, title, Vec::new(), updates)
    }

    /// As [`Archives::open`], with downloadable content mounted behind the
    /// source's own archives.
    ///
    /// # Ordering, and why the disc wins
    ///
    /// A pack is searched only after `data` and `fe` have both missed. Nothing
    /// on the shipped discs collides with pack content - the four teams and
    /// four circuits a pack adds are absent from the base archives, which is
    /// what makes them downloadable content - so the order is not load-bearing
    /// for any real pack. It is chosen for the case that is not real: a
    /// modified pack that shadowed a disc entry would change the base game
    /// silently, and this makes that impossible.
    ///
    /// Between packs, first mounted wins. The shipped packs overlap only where
    /// they carry byte-identical copies of the same entry, so that rule cannot
    /// pick between differing content; see
    /// [`docs/formats/dlc-pack.md`](../../../docs/formats/dlc-pack.md).
    ///
    /// # Errors
    ///
    /// As [`Archives::open`]. The packs are already open, so mounting them
    /// cannot fail.
    ///
    /// # Why `title` is here too
    ///
    /// Packs are mounted *behind* a source, and which archives that source has
    /// is the title's question ([ADR-0022]) - so this needs the same axis
    /// [`Archives::open`] does. A pack does not change which title it is.
    ///
    /// [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md
    pub fn open_with_packs(
        source: &str,
        title: &Title,
        packs: Vec<crate::dlc::Pack>,
    ) -> Result<Self> {
        Self::open_on_layout(source, title, packs, &[])
    }

    fn open_on_layout(
        source: &str,
        title: &Title,
        packs: Vec<crate::dlc::Pack>,
        updates: &[UpdateFolder],
    ) -> Result<Self> {
        let (layout, disc) = Layout::resolve_on(source, title, updates)?;
        // On a disc source every archive is mounted on the one image `survey`
        // already opened and walked; a directory source has no image and each
        // archive is a file of its own, as an update folder's are beside a disc.
        let mount = |spec: &str| match &disc {
            Some(disc)
                if spec
                    .strip_prefix(source)
                    .is_some_and(|r| r.starts_with(':')) =>
            {
                Container::open_on(disc, spec)
            }
            _ => Container::open(spec),
        };
        let data = match mount(&layout.data) {
            Err(error) => {
                return Err(match &disc {
                    Some(disc) if layout.platform == Platform::Ps3 => {
                        let encrypted = disc.lock().expect(POISONED).ps3_state()
                            == oag_disc::Ps3State::Encrypted;
                        if encrypted {
                            let refusal = Error::EncryptedDisc {
                                looked_in: source.to_string(),
                            };
                            log::warn!("{source}: {refusal}");
                            refusal
                        } else {
                            error
                        }
                    }
                    _ => error,
                });
            }
            Ok(data) => data,
        };
        let update = layout.update.as_deref();
        let patch = layout
            .patch
            .iter()
            .map(|spec| match update.filter(|root| spec.starts_with(root)) {
                Some(_) => update::mount(spec),
                None => mount(spec),
            })
            .collect::<Result<Vec<_>>>();
        let patch = match (patch, update) {
            // The whole update goes, never part of it: the source opens as if it were not there.
            (Err(error), Some(root)) => {
                update::report(root, source, &error);
                return Self::open_on_layout(source, title, packs, &[]);
            }
            (patch, _) => patch?,
        };
        let fe = layout.fe.as_deref().map(mount).transpose()?;
        let mut extra = layout
            .extra
            .iter()
            .map(|spec| mount(spec))
            .collect::<Result<Vec<_>>>()?;

        let mut manifests = Vec::new();
        let add_ons = mount_add_ons(title, &layout, &mut extra, &mut manifests);
        let mut mounted = Vec::new();
        for pack in packs {
            manifests.extend(pack.manifests);
            mounted.extend(
                pack.archives
                    .into_iter()
                    .map(|archive| Container::Wad(Box::new(archive))),
            );
        }

        Ok(Self {
            layout,
            data,
            patch,
            fe,
            extra,
            packs: mounted,
            manifests,
            add_ons,
            read_memo: None,
            read_ahead: None,
            pinned: Vec::new(),
            overrides: None,
            mods: Vec::new(),
            fallback: None,
            layer_hits: Vec::new(),
            home: crate::program_picture::Home {
                source: source.to_string(),
                disc,
            },
        })
    }

    /// These archives, with [`Self::read_name`] answering a name it has read
    /// before from memory - see [`crate::read_memo`] for what is kept. For a
    /// load that drops the archives when it is done, so the memo goes with them.
    #[must_use]
    pub fn memoising_reads(mut self) -> Self {
        self.read_memo = Some(crate::read_memo::ReadMemo::default());
        self
    }

    /// These archives, leaving every entry [`Self::read_name`] reads from an archive of the
    /// source in `ahead` (a layer's entry is not left: a loose file is cheap to read again and
    /// can change). For the reader that runs before the load; see [`crate::read_ahead`].
    #[must_use]
    pub fn filling_read_ahead(mut self, ahead: Arc<ReadAhead>) -> Self {
        self.read_ahead = Some(ReadAheadRole::Fill(ahead));
        self
    }

    /// These archives, answering [`Self::read_name`] from `ahead` where it holds the entry as
    /// the archive that holds it here read it, and keeping what it hands over as the memo keeps
    /// a read of the disc (and, for a large entry, held apart:
    /// [`crate::read_memo::ReadMemo::keep_taken`]). For the load; see [`crate::read_ahead`].
    #[must_use]
    pub fn taking_read_ahead(mut self, ahead: Arc<ReadAhead>) -> Self {
        self.read_ahead = Some(ReadAheadRole::Take(ahead));
        self
    }

    /// [`crate::read_memo::ReadMemo::summary`], when reads are memoised.
    #[must_use]
    pub fn read_memo_summary(&self) -> Option<String> {
        self.read_memo
            .as_ref()
            .map(crate::read_memo::ReadMemo::summary)
    }

    /// Which mounted archive holds this name, if any.
    ///
    /// The one place the search order lives. Returning a position rather than a
    /// reference keeps it usable from `&self` and from `&mut self` alike, which
    /// is what lets [`Self::locate`] stay immutable while the readers below
    /// share the same rule.
    ///
    /// **The question is put to each archive rather than answered here**, so a
    /// WAD hashes the name and a PSARC normalises it to the path spelling it
    /// stored - see [`Container::contains`]. This used to take a `u32` hash,
    /// which built the WAD's addressing into the search itself.
    fn holder_of(&self, name: &str) -> Option<Held> {
        if self
            .overrides
            .as_ref()
            .is_some_and(|layer| layer.contains(name))
        {
            return Some(Held::Override);
        }
        self.holder_of_archive(name)
            .or_else(|| {
                self.mods
                    .iter()
                    .position(|layer| layer.contains(name))
                    .map(Held::Mod)
            })
            .or_else(|| {
                self.fallback
                    .as_ref()
                    .is_some_and(|layer| layer.contains(name))
                    .then_some(Held::Fallback)
            })
    }

    /// The extra archive whose add-on package shadows the bulk archive's copy of `name`
    /// ([`oag_title::AddOn::shadows_base`]), where it holds one.
    fn shadowing_add_on(&self, name: &str) -> Option<usize> {
        if self.add_ons.is_empty() {
            return None;
        }
        let path = name
            .replace('\\', "/")
            .trim_start_matches('/')
            .to_ascii_lowercase();
        let file = |label: &str| {
            label
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(label)
                .to_string()
        };
        self.add_ons
            .iter()
            .filter(|add_on| {
                !add_on.shadows_base.is_empty() && path.starts_with(add_on.shadows_base)
            })
            .find_map(|add_on| {
                self.extra.iter().position(|extra| {
                    file(extra.label()).eq_ignore_ascii_case(&file(add_on.archive))
                        && extra.contains(name)
                })
            })
    }

    /// [`Self::holder_of`] over the mounted archives alone, the two loose layers
    /// left out: the question the hash and neighbour reads put, which a loose
    /// entry cannot answer.
    fn holder_of_archive(&self, name: &str) -> Option<Held> {
        if let Some(at) = self.pinned_holder(name) {
            return Some(at);
        }
        if let Some(index) = self.patch.iter().position(|patch| patch.contains(name)) {
            return Some(Held::Patch(index));
        }
        if let Some(index) = self.shadowing_add_on(name) {
            return Some(Held::Extra(index));
        }
        if self.data.contains(name) {
            return Some(Held::Data);
        }
        if self.fe.as_ref().is_some_and(|fe| fe.contains(name)) {
            return Some(Held::Fe);
        }
        if let Some(index) = self.extra.iter().position(|extra| extra.contains(name)) {
            return Some(Held::Extra(index));
        }
        self.packs
            .iter()
            .position(|pack| pack.contains(name))
            .map(Held::Pack)
    }

    /// Every archive holding `name`, in [`Self::holder_of`]'s own order.
    ///
    /// The same rule applied to completion instead of stopped at the first hit,
    /// so the two cannot disagree about precedence: the head of this is always
    /// [`Self::holder_of`]'s answer.
    fn holders_of(&self, name: &str) -> Vec<Held> {
        let mut out: Vec<Held> = Vec::new();
        if self
            .overrides
            .as_ref()
            .is_some_and(|layer| layer.contains(name))
        {
            out.push(Held::Override);
        }
        out.extend(
            self.patch
                .iter()
                .enumerate()
                .filter(|(_, patch)| patch.contains(name))
                .map(|(index, _)| Held::Patch(index)),
        );
        let shadowing = self.shadowing_add_on(name);
        out.extend(shadowing.map(Held::Extra));
        if self.data.contains(name) {
            out.push(Held::Data);
        }
        if self.fe.as_ref().is_some_and(|fe| fe.contains(name)) {
            out.push(Held::Fe);
        }
        out.extend(
            self.extra
                .iter()
                .enumerate()
                .filter(|(index, extra)| Some(*index) != shadowing && extra.contains(name))
                .map(|(index, _)| Held::Extra(index)),
        );
        out.extend(
            self.packs
                .iter()
                .enumerate()
                .filter(|(_, pack)| pack.contains(name))
                .map(|(index, _)| Held::Pack(index)),
        );
        out.extend(
            self.mods
                .iter()
                .enumerate()
                .filter(|(_, layer)| layer.contains(name))
                .map(|(index, _)| Held::Mod(index)),
        );
        if self
            .fallback
            .as_ref()
            .is_some_and(|layer| layer.contains(name))
        {
            out.push(Held::Fallback);
        }
        if let Some(pinned) = self.pinned_holder(name)
            && let Some(at) = out.iter().position(|held| *held == pinned)
        {
            let head = usize::from(out.first() == Some(&Held::Override));
            out[head..=at].rotate_right(1);
        }
        out
    }

    /// The specifier of the archive or layer that answers `name`, the bulk archive's when none does.
    #[must_use]
    pub fn holder_label(&self, name: &str) -> &str {
        self.holder_of(name)
            .map_or(self.data.label(), |at| self.label_at(at))
    }

    /// The specifier of the archive a [`Held`] names.
    fn label_at(&self, at: Held) -> &str {
        match at {
            Held::Override => self
                .overrides
                .as_ref()
                .expect("holder_of found it here")
                .label(),
            Held::Mod(index) => self.mods[index].label(),
            Held::Fallback => self
                .fallback
                .as_ref()
                .expect("holder_of found it here")
                .label(),
            Held::Patch(index) => self.patch[index].label(),
            Held::Data => self.data.label(),
            Held::Fe => self.fe.as_ref().expect("holder_of found it here").label(),
            Held::Extra(index) => self.extra[index].label(),
            Held::Pack(index) => self.packs[index].label(),
        }
    }

    /// Which mounted archive holds this name *hash*, if any.
    ///
    /// The same search order as [`Self::holder_of`], for the entries whose names
    /// are not recovered. **PSARC archives are skipped rather than consulted**:
    /// a PSARC stores paths and no hashes, and its own per-entry digest is an
    /// MD5 of the path rather than anything a WAD hash could be compared to. A
    /// source made of them therefore answers `None` here, which is honest - the
    /// entries this addresses are Pulse's unmined ones.
    fn holder_of_hash(&self, hash: u32) -> Option<Held> {
        let has = |container: &Container| match container {
            Container::Wad(wad) => wad.index_of_hash(hash).is_some(),
            Container::Psarc(_) => false,
        };
        if let Some(index) = self.patch.iter().position(has) {
            return Some(Held::Patch(index));
        }
        if has(&self.data) {
            return Some(Held::Data);
        }
        if self.fe.as_ref().is_some_and(has) {
            return Some(Held::Fe);
        }
        if let Some(index) = self.extra.iter().position(has) {
            return Some(Held::Extra(index));
        }
        self.packs.iter().position(has).map(Held::Pack)
    }

    /// The archive a [`Held`] names. A loose layer is no archive: the callers
    /// that reach here ask a WAD-shaped question, and are handed
    /// [`Self::holder_of_archive`]'s answer, which never names one.
    fn held(&mut self, at: Held) -> &mut Container {
        match at {
            Held::Override | Held::Mod(_) | Held::Fallback => {
                unreachable!("a loose layer is read through read_at, never held")
            }
            Held::Patch(index) => &mut self.patch[index],
            Held::Data => &mut self.data,
            Held::Fe => self.fe.as_mut().expect("holder_of found it here"),
            Held::Extra(index) => &mut self.extra[index],
            Held::Pack(index) => &mut self.packs[index],
        }
    }

    /// [`Self::held`], to look at.
    fn held_ref(&self, at: Held) -> &Container {
        match at {
            Held::Override | Held::Mod(_) | Held::Fallback => {
                unreachable!("a loose layer is read through read_at, never held")
            }
            Held::Patch(index) => &self.patch[index],
            Held::Data => &self.data,
            Held::Fe => self.fe.as_ref().expect("holder_of found it here"),
            Held::Extra(index) => &self.extra[index],
            Held::Pack(index) => &self.packs[index],
        }
    }

    /// The specifier of the archive holding `name`, searching the bulk archive
    /// first.
    ///
    /// **Both are searched, and they have to be.** On the PSP `pulse_logo.mip`
    /// is in `FE.wad` *and* `Data.wad` at the same size, which makes one look
    /// sufficient; `gameshare_backdrop.mip` is in `Data.wad` only, which proves
    /// it is not. On the PS2 both `WADS2.WAD` and `WADSP.WAD` carry models.
    /// Mounted packs come last; see [`Self::open_with_packs`].
    #[must_use]
    pub fn locate(&self, name: &str) -> Option<&str> {
        Some(self.label_at(self.holder_of(name)?))
    }

    /// Every archive holding `name`, in the same order [`Self::locate`] searches.
    ///
    /// **[`Self::locate`] answers "which copy wins"; this answers "how many are
    /// there", and on one source the difference decides what a player reads.**
    /// Wipeout HD ships its language string table in five of its seven
    /// archives, and the copies disagree: `DATA02`'s numbers the circuits the
    /// way the base game did and `DATA06`'s the way the Fury-era front-end
    /// definition does. Precedence lands on the first, the circuit list comes
    /// out of the last, and the result was a confidently wrong name on eight
    /// circuits - see `oag_game::boot::load_circuit_names`, which uses this to
    /// pick the copy that agrees with the list rather than the copy that
    /// happens to be mounted first.
    ///
    /// Empty when nothing holds `name`. Both PSP titles return at most one
    /// element for any front-end file, so a caller written against this behaves
    /// there exactly as it would against [`Self::locate`].
    #[must_use]
    pub fn locations(&self, name: &str) -> Vec<&str> {
        self.holders_of(name)
            .into_iter()
            .map(|at| self.label_at(at))
            .collect()
    }

    /// Which asset layer answers `name`, or `None` when an archive does (or
    /// nothing does): how a caller tells a player's override from this project's
    /// own fallback, both of which [`Self::read_name`] reads the same way.
    #[must_use]
    pub fn layer_of(&self, name: &str) -> Option<crate::layers::Kind> {
        match self.holder_of(name)? {
            Held::Override => Some(LayerKind::Override),
            Held::Mod(_) => Some(LayerKind::Mod),
            Held::Fallback => Some(LayerKind::Fallback),
            _ => None,
        }
    }

    /// Mounts the player's override in front of every archive.
    ///
    /// Empty layers are not mounted, so the common case - the player has
    /// supplied nothing - is `None` and every lookup is the one it always was.
    #[must_use]
    pub fn with_override(mut self, layer: Layer) -> Self {
        debug_assert_eq!(layer.kind(), LayerKind::Override);
        self.overrides = (!layer.is_empty()).then_some(layer);
        self
    }

    /// Mounts enabled mods' entries behind every archive, DLC included, and ahead
    /// of this project's own fallback; empty layers are dropped.
    #[must_use]
    pub fn with_mods(mut self, layers: Vec<Layer>) -> Self {
        debug_assert!(layers.iter().all(|layer| layer.kind() == LayerKind::Mod));
        self.mods = layers
            .into_iter()
            .filter(|layer| !layer.is_empty())
            .collect();
        self
    }

    /// Mounts this project's own substitutes behind every archive, DLC included.
    #[must_use]
    pub fn with_fallback(mut self, layer: Layer) -> Self {
        debug_assert_eq!(layer.kind(), LayerKind::Fallback);
        self.fallback = (!layer.is_empty()).then_some(layer);
        self
    }

    /// One line per name a layer answered since the last call, for a load
    /// report; drains them. Empty when no layer answered anything, which is
    /// every load on a source with no mod and no fallback consumer.
    pub fn take_layer_report(&mut self) -> Vec<String> {
        std::mem::take(&mut self.layer_hits)
            .iter()
            .map(LayerHit::describe)
            .collect()
    }

    /// The archive that holds `name` here, unless a layer does: the one answer a read-ahead
    /// entry is checked against.
    fn ahead_archive(&self, holder: Option<Held>) -> Option<&str> {
        match holder {
            Some(Held::Override | Held::Mod(_) | Held::Fallback) => None,
            Some(at) => Some(self.label_at(at)),
            None => Some(self.data.label()),
        }
    }

    /// `name` out of the store this handle takes from, when the store read it out of the
    /// archive that holds it here.
    fn taken_ahead(&self, name: &str, holder: Option<Held>) -> Option<Vec<u8>> {
        let Some(ReadAheadRole::Take(ahead)) = &self.read_ahead else {
            return None;
        };
        ahead.take(name, self.ahead_archive(holder)?)
    }

    /// `name` out of [`crate::kept_reads`], for a load's read of an archive entry (not a layer's).
    fn kept(&self, name: &str, holder: Option<Held>) -> Option<Vec<u8>> {
        self.read_memo.as_ref()?;
        crate::kept_reads::get(self.ahead_archive(holder)?, name)
    }

    /// Leaves a load's read of an archive entry in [`crate::kept_reads`], when it cost a decode.
    fn left_kept(&self, name: &str, holder: Option<Held>, blob: &[u8]) {
        if self.read_memo.is_none() || crate::kept_reads::stats().budget == 0 {
            return;
        }
        let container = match holder {
            Some(Held::Override | Held::Mod(_) | Held::Fallback) => return,
            Some(at) => self.held_ref(at),
            None => &self.data,
        };
        if container.costs_decode(name) {
            crate::kept_reads::want(container.label(), name, blob.len());
        }
    }

    /// Leaves `blob` in the store this handle fills.
    fn left_ahead(&self, name: &str, holder: Option<Held>, blob: &[u8]) {
        if let (Some(ReadAheadRole::Fill(ahead)), Some(archive)) =
            (&self.read_ahead, self.ahead_archive(holder))
        {
            ahead.put(name, archive, blob);
        }
    }

    /// Reads `name` out of the archive or layer `at` names, recording a layer's
    /// answer for [`Self::take_layer_report`].
    fn read_at(&mut self, at: Held, name: &str) -> Result<Vec<u8>> {
        let (kind, layer) = match at {
            Held::Override => (LayerKind::Override, self.overrides.as_ref()),
            Held::Mod(index) => (LayerKind::Mod, self.mods.get(index)),
            Held::Fallback => (LayerKind::Fallback, self.fallback.as_ref()),
            _ => return self.held(at).read_entry(name),
        };
        let layer = layer.expect("holder_of found it here");
        let blob = layer.read(name)?;
        let hit = LayerHit {
            name: name.to_string(),
            kind,
            layer: layer.label().to_string(),
        };
        if !self.layer_hits.contains(&hit) {
            // Logged where it happens as well as reported at the end of a load, so a
            // consumer that keeps no report (the sound host, a preview) still says it.
            log::debug!("{}", hit.describe());
            self.layer_hits.push(hit);
        }
        Ok(blob)
    }

    /// Reads and decompresses `name` out of whichever archive holds it.
    ///
    /// # Errors
    ///
    /// [`Error::NoSuchEntry`] against the bulk archive when nothing has it, so
    /// the message names the archive a reader would look in first.
    pub fn read_name(&mut self, name: &str) -> Result<Vec<u8>> {
        let timing = crate::load_trace::EntryRead::start();
        if let Some(blob) = self.read_memo.as_mut().and_then(|memo| memo.get(name)) {
            if timing.on() {
                timing.hit(self.holder_label(name), name, blob.len());
            }
            return Ok(blob);
        }
        let holder = self.holder_of(name);
        if let Some(blob) = self.taken_ahead(name, holder) {
            if timing.on() {
                timing.ahead(self.holder_label(name), name, blob.len());
            }
            if let Some(memo) = self.read_memo.as_mut() {
                memo.keep_taken(name, &blob);
            }
            self.left_kept(name, holder, &blob);
            return Ok(blob);
        }
        if let Some(blob) = self.kept(name, holder) {
            if timing.on() {
                timing.kept(self.holder_label(name), name, blob.len());
            }
            if let Some(memo) = self.read_memo.as_mut() {
                memo.keep(name, &blob);
            }
            return Ok(blob);
        }
        let blob = match holder {
            Some(at) => self.read_at(at, name),
            None => self.data.read_entry(name),
        }?;
        self.left_kept(name, holder, &blob);
        crate::load_trace::note_inflated(blob.len() as u64);
        if timing.on() {
            let archive = holder.map_or(self.data.label(), |at| self.label_at(at));
            timing.done(archive, name, blob.len(), self.read_memo.is_some());
        }
        if let Some(memo) = self.read_memo.as_mut() {
            memo.keep(name, &blob);
        }
        self.left_ahead(name, holder, &blob);
        Ok(blob)
    }

    /// Reads the copy of `name` that contains `needle`, for an entry several
    /// archives ship and only some copies author the part the caller needs.
    ///
    /// A mod's override or an update archive holding `name` answers as in
    /// [`Self::read_name`], and so does a name no copy of which contains
    /// `needle`. Otherwise the first copy that does, in precedence order.
    ///
    /// # Errors
    ///
    /// As [`Self::read_name`].
    pub fn read_name_authoring(&mut self, name: &str, needle: &str) -> Result<Vec<u8>> {
        let layered = matches!(self.holder_of(name), Some(Held::Override | Held::Patch(_)));
        if !layered {
            let found = self.read_every_name(name).into_iter().find(|(_, blob)| {
                blob.windows(needle.len())
                    .any(|window| window == needle.as_bytes())
            });
            if let Some((_, blob)) = found {
                return Ok(blob);
            }
        }
        self.read_name(name)
    }

    /// A reader of `name`, out of whichever archive or layer [`Self::read_name`] would read
    /// it from, for a caller that does not want the whole of it at once. A layer's file is
    /// read whole.
    ///
    /// # Errors
    ///
    /// As [`Self::read_name`].
    pub fn entry_reader(&mut self, name: &str) -> Result<Box<dyn oag_video::mp4::ReadAt>> {
        match self.holder_of(name) {
            Some(at @ (Held::Override | Held::Mod(_) | Held::Fallback)) => {
                Ok(Box::new(self.read_at(at, name)?))
            }
            Some(at) => self.held(at).entry_reader(name),
            None => self.data.entry_reader(name),
        }
    }

    /// The first `len` bytes of `name` (all of it when shorter), out of
    /// whichever archive [`Self::read_name`] would read it from, reading only
    /// what holds them. A layer's file is read whole and cut.
    ///
    /// # Errors
    ///
    /// As [`Self::read_name`].
    pub fn peek_name(&mut self, name: &str, len: u64) -> Result<Vec<u8>> {
        let cut = usize::try_from(len).unwrap_or(usize::MAX);
        match self.holder_of(name) {
            Some(at @ (Held::Override | Held::Mod(_) | Held::Fallback)) => {
                let mut blob = self.read_at(at, name)?;
                blob.truncate(cut);
                Ok(blob)
            }
            Some(at) => self.held(at).peek_entry(name, len),
            None => self.data.peek_entry(name, len),
        }
    }

    /// Reads **every** archive's copy of `name`, labelled with the archive it
    /// came from, in [`Self::locations`] order.
    ///
    /// The many-copy counterpart of [`Self::read_name`], for a caller that has
    /// to choose between copies on their content rather than take the first.
    /// See [`Self::locations`] for the source that needs it.
    ///
    /// A copy that will not read is dropped rather than failing the lot: the
    /// question this answers is "what copies are there", and one unreadable
    /// archive does not make the others unusable. An empty result means either
    /// no copy or no *readable* copy, which a caller falling back to
    /// [`Self::read_name`] handles the same way.
    pub fn read_every_name(&mut self, name: &str) -> Vec<(String, Vec<u8>)> {
        self.holders_of(name)
            .into_iter()
            .filter_map(|at| {
                let label = self.label_at(at).to_string();
                self.read_at(at, name).ok().map(|blob| (label, blob))
            })
            .collect()
    }

    /// Reads the entry with this name hash out of whichever archive holds it.
    ///
    /// The hash-addressed counterpart of [`Self::read_name`], for the entries
    /// whose names are not recovered - see [`hashes`].
    ///
    /// # Errors
    ///
    /// [`Error::NoSuchEntry`] against the bulk archive when nothing has it.
    pub fn read_hash(&mut self, hash: u32) -> Result<Vec<u8>> {
        let at = self.holder_of_hash(hash).unwrap_or(Held::Data);
        self.held(at).as_wad_mut("a name hash")?.read_hash(hash)
    }
}

/// The title's [`oag_title::AddOn`]s among the `extra` archives that mounted,
/// with each one's own circuit list appended to `manifests`.
///
/// Read out of the package itself and not by name through the search order:
/// the base archive carries a skeleton of the same entry and wins a name. A
/// package whose entry will not read is still mounted, so its files resolve,
/// and says so in the log.
fn mount_add_ons(
    title: &Title,
    layout: &Layout,
    extra: &mut [Container],
    manifests: &mut Vec<String>,
) -> Vec<&'static oag_title::AddOn> {
    let mut mounted = Vec::new();
    for add_on in title.archives.add_ons {
        let Some(index) = layout.extra.iter().position(|spec| {
            let spec = spec.replace('\\', "/").to_ascii_lowercase();
            spec.ends_with(&format!("/{}", add_on.archive.to_ascii_lowercase()))
        }) else {
            continue;
        };
        match extra[index]
            .read_entry(add_on.tracks)
            .map_err(|e| e.to_string())
            .and_then(|blob| oag_tables::fexml::text(&blob).map_err(|e| e.to_string()))
        {
            Ok(xml) => manifests.push(xml),
            Err(error) => log::warn!(
                "{}: its circuit list {} will not read: {error}",
                add_on.archive,
                add_on.tracks
            ),
        }
        mounted.push(add_on);
    }
    mounted
}

/// Which mounted archive an entry was found in.
///
/// A position rather than a reference so [`Archives::holder_of`] can be
/// immutable; see it for the search order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Override,
    Mod(usize),
    Fallback,
    Patch(usize),
    Data,
    Fe,
    Extra(usize),
    Pack(usize),
}

/// Which end of a [`ReadAhead`] an [`Archives`] is.
#[derive(Debug, Clone)]
enum ReadAheadRole {
    /// Reads from the disc and leaves what it read in the store.
    Fill(Arc<ReadAhead>),
    /// Answers from the store where it can.
    Take(Arc<ReadAhead>),
}

/// Which side of an entry [`Archives::read_neighbour`] wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Neighbour {
    Before,
    After,
}

/// Reads a file that sits loose on `source`'s own filesystem - not inside any
/// WAD - trying each of `candidates` in order and matching the same way
/// [`Layout::resolve`] matches an archive: by trailing path components,
/// case-insensitively, so a disc's serial-named directory does not need to be
/// spelled out.
///
/// **The candidate order is the caller's preference and is honoured**, which
/// this took until 2026-09-08 to actually do: it used to walk the *source's*
/// entries and take the first one matching any candidate, so the disc's own
/// directory order decided. The only caller passing more than one candidate is
/// `oag_game::boot`'s movie loader, which lists the PS2's 60 Hz cut ahead of
/// its 50 Hz one and silently got `BG512.IPF` anyway, because that is what
/// `DATA/MOVIES/` lists first.
///
/// This is for containers no archive addresses by hash: the PS2's movies are
/// plain files under `DATA/MOVIES/`, unlike the PSP's, which are `Data.wad`
/// entries. See `docs/ps2/pulse-disc-layout.md`.
///
/// `Ok(None)` when nothing in the source matches any candidate. Not an error:
/// a caller answering a default treats "not present" as "this source has
/// none," the same distinction [`Archives`]'s own callers make for a WAD
/// entry. A name the caller actually asked for should still be an error, at
/// the call site rather than here.
///
/// # Errors
///
/// Propagates a source that will not open at all.
pub fn read_loose_file(source: &str, candidates: &[&str]) -> Result<Option<(String, Vec<u8>)>> {
    let path = std::path::Path::new(source);

    if path.is_dir() {
        let mut files = Vec::new();
        collect(path, "", &mut files);
        let Some(file) = candidates
            .iter()
            .find_map(|c| files.iter().find(|f| names(f, c)))
        else {
            return Ok(None);
        };
        let data = std::fs::read(path.join(file))?;
        crate::record::note_loose(&path.join(file).to_string_lossy());
        return Ok(Some((file.clone(), data)));
    }

    let mut disc = DiscImage::open(source)?;
    let entries = disc.entries()?;
    let found = candidates
        .iter()
        .find_map(|c| {
            entries
                .iter()
                .find(|entry| !entry.is_directory && names(&entry.path, c))
        })
        .cloned();
    let Some(entry) = found else {
        return Ok(None);
    };
    let data = disc.read_entry(&entry)?;
    crate::record::note_loose(&entry.path);
    Ok(Some((entry.path, data)))
}

/// Every file in `source`, and what `source` says it is.
///
/// A disc is asked directly, and rejected with [`Error::WrongTitle`] if its
/// serial positively identifies it as a title other than Pulse. A directory
/// is walked and identified from the files it turned out to hold - it carries
/// no disc serial to check, which is intentional: ADR-0004's "load from your
/// own already-unpacked originals" workflow stays permitted unconditionally.
fn survey(source: &str, title: &Title) -> Result<Surveyed> {
    let path = std::path::Path::new(source);
    if path.is_dir() {
        let mut files = Vec::new();
        collect(path, "", &mut files);
        // Sorted so that two candidates matching the same role resolve the same
        // way on every filesystem, rather than in readdir order.
        files.sort();
        let platform = platform_of(&files);
        let serial = package_title_id(path, &files);
        return Ok((platform, files, None, serial));
    }

    let disc = Arc::new(Mutex::new(DiscImage::open(source)?));
    let info = disc.lock().expect(POISONED).identify()?;
    if let Some(serial) = &info.serial {
        reject_foreign_title(source, serial, title)?;
    }
    let files = disc
        .lock()
        .expect(POISONED)
        .entries()?
        .iter()
        .filter(|entry| !entry.is_directory)
        .map(|entry| entry.path.clone())
        .collect();
    // **Handed back rather than dropped here.** This walk is the expensive part
    // of opening a source, and dropping the image threw away both the entry
    // list it just built and the CHD hunk it warmed - so every archive mounted
    // behind it paid for the walk again. `Archives::open_with_packs` mounts two
    // on a Pulse disc and eight on a Wipeout HD one.
    Ok((info.platform, files, Some(disc), info.serial))
}

/// What [`survey`] found: the platform, the files, the disc image it walked
/// them out of - `None` for a directory source, which has no image to share -
/// and the disc's own serial, `None` for the same reason. See [`Layout::serial`].
type Surveyed = (
    Platform,
    Vec<String>,
    Option<Arc<Mutex<DiscImage>>>,
    Option<String>,
);

/// Every file under `dir`, as paths relative to the walk's root.
///
/// Errors are swallowed rather than propagated: an unreadable subdirectory of an
/// extract is a reason to not find an archive there, and the caller's
/// "nothing matched, here is what I looked for" says more than an `io::Error`
/// about one directory would.
fn collect(dir: &std::path::Path, prefix: &str, into: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let relative = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => collect(&entry.path(), &relative, into),
            Ok(_) => into.push(relative),
            Err(_) => {}
        }
    }
}

/// The release an extracted package names in its own `param.sfo`, first match in
/// the sorted file list (a Vita tree lists `base` before its patch and DLC).
///
/// `None` when the tree kept no `param.sfo`, as this project's PS4 extract does
/// not; the caller then has no release to key anything on.
fn package_title_id(root: &std::path::Path, files: &[String]) -> Option<String> {
    files
        .iter()
        .filter(|f| names(f, "PARAM.SFO"))
        .find_map(|f| {
            let bytes = std::fs::read(root.join(f)).ok()?;
            crate::record::note_loose(&root.join(f).to_string_lossy());
            oag_disc::sfo::title_id(&bytes)
        })
}

/// Which console a file list belongs to, by the file each one identifies itself
/// with. The same two files [`oag_disc::platform`] reads.
fn platform_of(files: &[String]) -> Platform {
    if files.iter().any(|f| names(f, "UMD_DATA.BIN")) {
        Platform::Psp
    } else if files.iter().any(|f| names(f, "SYSTEM.CNF")) {
        Platform::Ps2
    } else {
        Platform::Unknown
    }
}

/// The first candidate present in `files`, as an openable specifier.
fn pick(
    source: &str,
    files: &[String],
    candidates: &[(&str, Platform)],
) -> Option<(String, Platform)> {
    candidates.iter().find_map(|(candidate, platform)| {
        files
            .iter()
            .find(|file| names(file, candidate))
            .map(|file| (archive_spec(source, file), *platform))
    })
}

/// Every candidate present in `files`, in candidate order.
///
/// The set-shaped counterpart of [`pick`], for
/// [`ArchiveCandidates::extra`](oag_title::ArchiveCandidates::extra). A
/// candidate that is absent is skipped rather than reported: the field says
/// what a release *might* carry, and Fury's archives are on a disc that a
/// base-game pressing is not obliged to match.
fn pick_all(source: &str, files: &[String], candidates: &[(&str, Platform)]) -> Vec<String> {
    candidates
        .iter()
        .filter_map(|(candidate, _)| {
            files
                .iter()
                .find(|file| names(file, candidate))
                .map(|file| archive_spec(source, file))
        })
        .collect()
}

/// [`pick_all`] for the update role, each candidate taken from `update` when that
/// folder holds it and from the source otherwise.
fn pick_patch(
    source: &str,
    files: &[String],
    update: Option<&str>,
    candidates: &[(&str, Platform)],
) -> Vec<String> {
    let mut installed = Vec::new();
    if let Some(root) = update {
        collect(std::path::Path::new(root), "", &mut installed);
        installed.sort();
    }
    candidates
        .iter()
        .filter_map(|candidate| {
            let candidate = std::slice::from_ref(candidate);
            update
                .and_then(|root| pick_all(root, &installed, candidate).pop())
                .or_else(|| pick_all(source, files, candidate).pop())
        })
        .collect()
}

/// Whether `path` names `candidate`: the same trailing path components,
/// case-insensitively.
///
/// Matching a tail rather than a whole path is what lets one candidate list hold
/// both `PSP_GAME/USRDIR/Data.wad`, which is a fixed location, and `WADS2.WAD`,
/// which sits in a directory named after the disc's serial.
fn names(path: &str, candidate: &str) -> bool {
    let path = path.replace('\\', "/");
    let candidate = candidate.replace('\\', "/");
    let (path, candidate) = (path.as_bytes(), candidate.as_bytes());

    let Some(start) = path.len().checked_sub(candidate.len()) else {
        return false;
    };
    if !path[start..].eq_ignore_ascii_case(candidate) {
        return false;
    }
    start == 0 || path[start - 1] == b'/'
}

/// Builds the specifier for one archive inside `source`.
///
/// What a reader that opens an archive on its own (not through [`Archives`]) uses, so it reads a
/// folder or a server extraction as it reads an image.
///
/// A directory is joined with a separator; anything else is treated as a disc
/// image and joined with a colon, which is the form [`Archive::open`] takes.
pub fn archive_spec(source: &str, relative: &str) -> String {
    if std::path::Path::new(source).is_dir() {
        let trimmed = source.trim_end_matches(['/', '\\']);
        format!("{trimmed}/{relative}")
    } else {
        format!("{source}:{relative}")
    }
}

mod neighbour;
mod pinned;
mod stored;
mod update;

#[cfg(test)]
mod layer_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod texture_tests;
