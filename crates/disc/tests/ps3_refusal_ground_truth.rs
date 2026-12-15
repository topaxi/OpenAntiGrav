//! An encrypted PS3 image is recognised (and so refused by the callers); a decrypted
//! copy of the same disc is not. Nothing here decrypts anything.
//!
//! `#[ignore]`d: needs `hdfury-ps3-eu.iso` (the redump image as shipped) and
//! `hdfury-ps3-eu-dec.iso` in `data/images/`; the encrypted one is read from
//! `data/encrypted/images/`, else from `data/images/`.

use oag_disc::{DiscImage, Ps3State};

#[test]
#[ignore = "needs the encrypted HD image"]
fn the_encrypted_hd_image_is_reported_encrypted() {
    let Some(path) = oag_testdata::encrypted(oag_testdata::Encrypted::Image, "hdfury-ps3-eu.iso")
    else {
        return;
    };
    let disc = DiscImage::open(path).expect("an encrypted image still opens");
    assert_eq!(disc.ps3_state(), Ps3State::Encrypted);
}

#[test]
#[ignore = "needs the decrypted HD image"]
fn the_decrypted_hd_image_is_left_plain() {
    let Some(path) = oag_testdata::exact("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let disc = DiscImage::open(path).expect("open");
    assert_eq!(
        disc.ps3_state(),
        Ps3State::AlreadyPlain,
        "a decrypted dump keeps sector 0's table but reads as plaintext"
    );
}
