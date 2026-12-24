//! A disc game added with the update folder lying beside it, over a generated PS3 image: an
//! ISO 9660 tree with a `PS3_DISC.SFB` and one empty archive, which is all identification reads.

use std::path::Path;

use super::*;

const SECTOR: usize = 2048;

fn both_endian(value: u32) -> [u8; 8] {
    let mut out = [0; 8];
    out[..4].copy_from_slice(&value.to_le_bytes());
    out[4..].copy_from_slice(&value.to_be_bytes());
    out
}

/// One ISO 9660 directory record.
fn record(name: &[u8], lba: u32, size: u32, directory: bool) -> Vec<u8> {
    let len = (33 + name.len()).next_multiple_of(2);
    let mut out = vec![0; len];
    out[0] = u8::try_from(len).unwrap();
    out[2..10].copy_from_slice(&both_endian(lba));
    out[10..18].copy_from_slice(&both_endian(size));
    out[25] = if directory { 2 } else { 0 };
    out[32] = u8::try_from(name.len()).unwrap();
    out[33..33 + name.len()].copy_from_slice(name);
    out
}

fn sector(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = records.concat();
    out.resize(SECTOR, 0);
    out
}

/// A `PS3_DISC.SFB` naming `serial`.
fn sfb(serial: &str) -> Vec<u8> {
    let mut out = vec![0; 0x60];
    out[..4].copy_from_slice(b".SFB");
    out[0x20..0x28].copy_from_slice(b"TITLE_ID");
    out[0x30..0x34].copy_from_slice(&0x60_u32.to_be_bytes());
    out[0x34..0x38].copy_from_slice(&0x10_u32.to_be_bytes());
    out.extend_from_slice(serial.as_bytes());
    out.resize(SECTOR, 0);
    out
}

/// A PSARC whose manifest names nothing.
fn psarc() -> Vec<u8> {
    let manifest = [0x78, 0x9c, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01];
    let toc_len = 32_u32 + 30 + 2;
    let mut out = b"PSAR".to_vec();
    out.extend_from_slice(&1_u16.to_be_bytes());
    out.extend_from_slice(&3_u16.to_be_bytes());
    out.extend_from_slice(b"zlib");
    for field in [toc_len, 30, 1, 65536, 3] {
        out.extend_from_slice(&field.to_be_bytes());
    }
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(&0_u32.to_be_bytes());
    out.extend_from_slice(&[0; 5]);
    out.extend_from_slice(&u64::from(toc_len).to_be_bytes()[3..]);
    out.extend_from_slice(&u16::try_from(manifest.len()).unwrap().to_be_bytes());
    out.extend_from_slice(&manifest);
    out.resize(SECTOR, 0);
    out
}

fn hd_image(path: &Path) {
    let dir = |name: &[u8], lba| record(name, lba, 2048, true);
    let own = |lba, parent| [dir(&[0], lba), dir(&[1], parent)];
    let mut image = vec![0; 16 * SECTOR];
    let mut volume = vec![0; SECTOR];
    volume[0] = 1;
    volume[1..6].copy_from_slice(b"CD001");
    volume[80..88].copy_from_slice(&both_endian(23));
    volume[156..190].copy_from_slice(&dir(&[0], 18));
    image.extend(volume);
    let mut end = vec![0; SECTOR];
    end[0] = 255;
    end[1..6].copy_from_slice(b"CD001");
    image.extend(end);
    let [a, b] = own(18, 18);
    let sfb_record = record(b"PS3_DISC.SFB;1", 21, 2048, false);
    image.extend(sector(&[a, b, sfb_record, dir(b"PS3_GAME", 19)]));
    let [a, b] = own(19, 18);
    image.extend(sector(&[a, b, dir(b"USRDIR", 20)]));
    let [a, b] = own(20, 19);
    let data = record(b"DATA00.PSARC;1", 22, 2048, false);
    image.extend(sector(&[a, b, data]));
    image.extend(sfb("BCES-00664"));
    image.extend(psarc());
    std::fs::write(path, image).unwrap();
}

/// An installed folder's `PARAM.SFO`.
fn param_sfo(serial: &str, category: &str) -> Vec<u8> {
    let fields = [("CATEGORY", category), ("TITLE_ID", serial)];
    let (mut keys, mut values, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for (key, value) in fields {
        index.extend_from_slice(&u16::try_from(keys.len()).unwrap().to_le_bytes());
        index.extend_from_slice(&0x0204_u16.to_le_bytes());
        let length = u32::try_from(value.len() + 1).unwrap().to_le_bytes();
        index.extend_from_slice(&length);
        index.extend_from_slice(&length);
        index.extend_from_slice(&u32::try_from(values.len()).unwrap().to_le_bytes());
        keys.extend_from_slice(key.as_bytes());
        keys.push(0);
        values.extend_from_slice(value.as_bytes());
        values.push(0);
    }
    let key_table = u32::try_from(20 + index.len()).unwrap();
    let data_table = key_table + u32::try_from(keys.len()).unwrap();
    let mut out = b"\0PSF".to_vec();
    for field in [0x101, key_table, data_table, 2] {
        out.extend_from_slice(&field.to_le_bytes());
    }
    out.extend(index);
    out.extend(keys);
    out.extend(values);
    out
}

fn install_folder(at: &Path, serial: &str, category: &str) {
    std::fs::create_dir_all(at.join("USRDIR")).unwrap();
    std::fs::write(at.join("PARAM.SFO"), param_sfo(serial, category)).unwrap();
    std::fs::write(at.join("USRDIR/data07.psarc"), psarc()).unwrap();
    std::fs::write(at.join("USRDIR/EBOOT.BIN"), vec![7; 5000]).unwrap();
}

struct Case {
    _root: oag_testdata::scratch::TempDir,
    from: PathBuf,
    folders: Folders,
    image: PathBuf,
}

fn case(name: &str) -> Case {
    let root = oag_testdata::scratch::dir(name);
    let from = root.join("downloads");
    std::fs::create_dir_all(&from).unwrap();
    let image = from.join("hd.iso");
    hd_image(&image);
    let folders = folders(&root);
    Case {
        _root: root,
        from,
        folders,
        image,
    }
}

impl Case {
    /// Asks and adds, as the chooser's workers do; the bytes the question counted, and the end.
    fn add(&self, mode: Mode) -> (u64, Added) {
        let (counted, _, added) = self.ask_and_add(mode);
        (counted, added)
    }

    /// [`Self::add`], with the question's notes.
    fn ask_and_add(&self, mode: Mode) -> (u64, Vec<String>, Added) {
        let words = launcher::package::Words::default();
        let files = vec![self.image.clone()];
        let checked = check(&files, &self.folders, &[], &words, &HashMap::new());
        let Checked::Ask {
            game, plan, notes, ..
        } = checked
        else {
            panic!("the image is asked about: {checked:?}")
        };
        let documents = HashMap::new();
        let adding = Adding {
            folders: &self.folders,
            installed: &[],
            words: &words,
            documents: &documents,
            confirm: &never_asked,
        };
        let added = copy(&files, mode, &Progress::default(), &game, &adding);
        (plan.total, notes, added)
    }

    fn updates_of_the_added_game(&self) -> Vec<oag_assets::UpdateFolder> {
        let image = self.folders.games.join("hd.iso");
        oag_source::source::ps3_updates_in(image.parent().unwrap())
    }
}

#[test]
fn an_hd_image_brings_the_update_folder_beside_it() {
    for mode in [Mode::Copy, Mode::Move] {
        let c = case("adding-update");
        install_folder(&c.from.join("BCES00664"), "BCES00664", "GD");
        let image_bytes = std::fs::metadata(&c.image).unwrap().len();
        let (counted, notes, added) = c.ask_and_add(mode);
        assert_eq!(notes, ["Includes the update."]);
        let whole = matches!(
            added,
            Added::Done {
                without_update: false,
                ..
            }
        );
        assert!(whole, "{added:?}");
        assert!(counted > image_bytes + 5000, "{mode:?} counted {counted}");
        assert_eq!(names(&c.folders.games), ["BCES00664", "hd.iso"]);
        assert_eq!(c.updates_of_the_added_game().len(), 1);
        let left: &[&str] = if mode == Mode::Copy {
            &["BCES00664", "hd.iso"]
        } else {
            &[]
        };
        assert_eq!(names(&c.from), left, "{mode:?}");
    }
}

#[test]
fn only_a_disc_update_of_the_same_release_is_taken() {
    let c = case("adding-update-not-ours");
    install_folder(&c.from.join("BCUS98170"), "BCUS98170", "GD");
    install_folder(&c.from.join("NPEA00057"), "BCES00664", "HG");
    install_folder(&c.from.join("deeper/BCES00664"), "BCES00664", "GD");
    let (_, added) = c.add(Mode::Move);
    assert!(matches!(added, Added::Done { .. }), "{added:?}");
    assert_eq!(names(&c.folders.games), ["hd.iso"]);
    assert_eq!(names(&c.from), ["BCUS98170", "NPEA00057", "deeper"]);
}

#[test]
fn an_update_the_games_folder_holds_stays_and_so_does_the_one_beside_the_image() {
    let c = case("adding-update-held");
    install_folder(&c.from.join("BCES00664"), "BCES00664", "GD");
    install_folder(&c.folders.games.join("mine"), "BCES00664", "GD");
    let (counted, added) = c.add(Mode::Move);
    assert!(matches!(added, Added::Done { .. }), "{added:?}");
    assert_eq!(
        counted,
        std::fs::metadata(c.folders.games.join("hd.iso"))
            .unwrap()
            .len()
    );
    assert_eq!(names(&c.folders.games), ["hd.iso", "mine"]);
    assert_eq!(names(&c.from), ["BCES00664"]);
}

/// A link in the update folder refuses the folder, never the game, and the screen can say so.
#[cfg(unix)]
#[test]
fn an_update_that_cannot_be_taken_is_not_announced_and_is_said_to_be_missing() {
    let c = case("adding-update-linked");
    let update = c.from.join("BCES00664");
    install_folder(&update, "BCES00664", "GD");
    std::os::unix::fs::symlink(&c.image, update.join("link")).unwrap();
    let (_, notes, added) = c.ask_and_add(Mode::Move);
    assert!(notes.is_empty(), "{notes:?}");
    let without = matches!(
        added,
        Added::Done {
            without_update: true,
            ..
        }
    );
    assert!(without, "{added:?}");
    assert_eq!(names(&c.folders.games), ["hd.iso"]);
    assert_eq!(names(&c.from), ["BCES00664", "hd.iso"]);
}

/// `image` under the name `link` without writing its 24 GB: a hard link, or a clone where the two
/// lie in different subvolumes of one drive, which no hard link crosses.
fn share(image: &Path, link: &Path) {
    if std::fs::hard_link(image, link).is_ok() {
        return;
    }
    let cloned = std::process::Command::new("cp")
        .arg("--reflink=always")
        .args([image, link])
        .status();
    assert!(
        cloned.is_ok_and(|status| status.success()),
        "scratch is on the images' drive"
    );
}

/// Omega's base package brings the patch package beside it, on the real pair. Linked or cloned,
/// so a move renames the files and writes nothing.
#[test]
#[ignore = "needs the Omega package pair in data/images/"]
fn an_omega_base_package_brings_the_patch_beside_it() {
    let (Some(base), Some(patch)) = (
        oag_testdata::image("omega-ps4-eu.pkg"),
        oag_testdata::image("omega-ps4-eu-patch.pkg"),
    ) else {
        return;
    };
    let root = oag_testdata::scratch::dir("adding-omega-update");
    let from = root.join("downloads");
    std::fs::create_dir_all(&from).unwrap();
    // Names that say nothing: the packages' own ids decide.
    let (game, update) = (from.join("one.pkg"), from.join("two.pkg"));
    for (image, link) in [(&base, &game), (&patch, &update)] {
        let image = std::fs::canonicalize(image).unwrap();
        share(&image, link);
    }
    let folders = folders(&root);
    let words = launcher::package::Words::default();
    let files = vec![game];
    let checked = check(&files, &folders, &[], &words, &HashMap::new());
    let Checked::Ask {
        game, plan, notes, ..
    } = checked
    else {
        panic!("the base package is asked about: {checked:?}")
    };
    assert_eq!(notes, ["Includes the update."]);
    let both = std::fs::metadata(&base).unwrap().len() + std::fs::metadata(&patch).unwrap().len();
    assert_eq!(plan.total, both);
    let documents = HashMap::new();
    let adding = Adding {
        folders: &folders,
        installed: &[],
        words: &words,
        documents: &documents,
        confirm: &never_asked,
    };
    let added = copy(&files, Mode::Move, &Progress::default(), &game, &adding);
    let whole = matches!(
        added,
        Added::Done {
            without_update: false,
            ..
        }
    );
    assert!(whole, "{added:?}");
    assert_eq!(names(&folders.games), ["one.pkg", "two.pkg"]);
    assert!(names(&from).is_empty(), "{:?}", names(&from));
}
