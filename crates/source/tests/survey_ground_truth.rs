//! A folder of the four PSP images, surveyed as a console port does it, and what that reads.
//!
//! `#[ignore]`d: needs the PSP images under `data/images/`. `just test-data`. Unix only: the
//! folder is made of links.

#![cfg(unix)]

use oag_disc::chd_source::ChdSource;
use oag_disc::raw_source::RawSource;
use oag_disc::{Platform, SECTOR_SIZE, SectorSource, iso9660, platform};
use oag_source::{survey, title::by_serial};

const IMAGES: [(&str, &str, &str); 4] = [
    ("pulse-psp-eu.chd", "UCES-00465", "Wipeout Pulse"),
    ("pulse-psp-usa.chd", "UCUS-98712", "Wipeout Pulse"),
    ("pure-psp-eu.chd", "UCES-00001", "Wipeout Pure"),
    ("pure-psp-usa.chd", "UCUS-98612", "Wipeout Pure"),
];

/// Counts the sectors read through it.
#[derive(Debug)]
struct Counting {
    inner: Box<dyn SectorSource>,
    sectors: u64,
}

impl SectorSource for Counting {
    fn sector_count(&self) -> u32 {
        self.inner.sector_count()
    }

    fn read_sector(&mut self, lba: u32, buf: &mut [u8]) -> oag_disc::Result<()> {
        self.sectors += 1;
        self.inner.read_sector(lba, buf)
    }
}

#[test]
#[ignore = "needs the four PSP images in data/images/"]
fn a_folder_of_psp_images_names_each_title_from_its_serial_and_little_else() {
    let dir = oag_testdata::scratch::dir("survey-psp");
    for (name, _, _) in IMAGES {
        let Some(image) = oag_testdata::image(&format!("data/images/{name}")) else {
            return;
        };
        std::os::unix::fs::symlink(image, dir.path().join(name)).expect("links the image");
    }

    let found = survey::folder(dir.path());

    assert_eq!(found.compressed, 0);
    assert_eq!(found.found.len(), IMAGES.len());
    for (image, (name, serial, title)) in found.found.iter().zip(IMAGES) {
        assert_eq!(image.path.file_name().and_then(|n| n.to_str()), Some(name));
        assert_eq!(image.platform, Platform::Psp);
        assert_eq!(image.serial.as_deref(), Some(serial));
        assert_eq!(image.title.as_ref().map(|t| t.name), Ok(title));
        // Listed, so the survey never mounts this image's archives.
        assert_eq!(by_serial(serial).map(|t| t.name), Some(title));

        // The test images are a CHD, or the ISO `oag_testdata` transcoded from one.
        let inner: Box<dyn SectorSource> = match ChdSource::open(&image.path) {
            Ok(chd) => Box::new(chd),
            Err(_) => Box::new(RawSource::open(&image.path).expect("opens")),
        };
        let mut source = Counting { inner, sectors: 0 };
        let entries = iso9660::walk(&mut source).expect("walks");
        platform::identify(&mut source, &entries).expect("identifies");
        let bytes = source.sectors * SECTOR_SIZE as u64;
        println!("{name}: {bytes} bytes to name it");
        assert!(bytes <= 64 << 10, "{name}: {bytes} bytes");
    }
}
