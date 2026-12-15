use super::*;

fn table(bounds: &[u32]) -> Vec<u8> {
    let mut s = vec![0u8; SECTOR_SIZE];
    s[..4].copy_from_slice(&u32::try_from(bounds.len() / 2).unwrap().to_be_bytes());
    for (i, b) in bounds.iter().enumerate() {
        s[8 + 4 * i..12 + 4 * i].copy_from_slice(&b.to_be_bytes());
    }
    s
}

#[test]
fn regions_follow_the_hd_layout() {
    let r = Regions::parse(
        &table(&[0, 0x75f, 0xecac0, 0xecb00, 0xed040, 0xed4df]),
        0xed4e0,
    )
    .unwrap();
    assert!(!r.is_encrypted(0x75f));
    assert!(r.is_encrypted(0x760));
    assert!(r.is_encrypted(0xecabf));
    assert!(!r.is_encrypted(0xecac0));
    assert!(r.has_encrypted());
}

#[test]
fn a_table_that_does_not_tile_the_image_is_refused() {
    assert!(Regions::parse(&table(&[0, 99]), 200).is_none());
    assert!(Regions::parse(&table(&[5, 99]), 100).is_none());
    assert!(Regions::parse(&table(&[0, 50, 40, 99]), 100).is_none());
    assert!(Regions::parse(&[0u8; SECTOR_SIZE], 100).is_none());
    assert!(
        !Regions::parse(&table(&[0, 99]), 100)
            .unwrap()
            .has_encrypted()
    );
}

/// A source of zeroed sectors with sector 0 replaced.
#[derive(Debug)]
struct Blank {
    sector0: Vec<u8>,
    count: u32,
}

impl SectorSource for Blank {
    fn sector_count(&self) -> u32 {
        self.count
    }

    fn read_sector(&mut self, lba: u32, buf: &mut [u8]) -> Result<()> {
        buf.fill(0);
        if lba == 0 {
            buf.copy_from_slice(&self.sector0);
        }
        Ok(())
    }
}

#[test]
fn an_image_declaring_encrypted_regions_with_no_readable_directory_is_encrypted() {
    let mut source = Blank {
        sector0: table(&[0, 0x75f, 0xecac0, 0xecb00, 0xed040, 0xed4df]),
        count: 0xed4e0,
    };
    assert_eq!(classify(&mut source).unwrap(), Ps3State::Encrypted);
}

#[test]
fn an_image_declaring_no_encrypted_region_is_left_alone() {
    let mut source = Blank {
        sector0: table(&[0, 99]),
        count: 100,
    };
    assert_eq!(classify(&mut source).unwrap(), Ps3State::NotEncrypted);
    let mut no_table = Blank {
        sector0: vec![0u8; SECTOR_SIZE],
        count: 100,
    };
    assert_eq!(classify(&mut no_table).unwrap(), Ps3State::NotEncrypted);
}
