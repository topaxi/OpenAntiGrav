//! Pure's save icon is read out of the program on the disc, on both pressings, and only when it
//! checks out (`docs/ui/save-notice.md`, "The icon").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! ```sh
//! just test-data
//! ```

use oag_assets::Archives;
use oag_title::save_icon::ProgramPicture;

const KNOWN: ProgramPicture = oag_pure::save_icon::PICTURE;

#[test]
#[ignore = "needs the Pure disc images under data/images/"]
fn both_pressings_give_the_picture_and_a_wrong_check_gives_none() {
    for name in ["pure-psp-eu.chd", "pure-psp-usa.chd"] {
        let Some(image) = oag_testdata::image(name) else {
            continue;
        };
        let mut archives = Archives::open(&image.display().to_string(), oag_pure::TITLE)
            .unwrap_or_else(|why| panic!("{name}: {why}"));
        let (rgba, width, height) = archives
            .program_picture(&KNOWN)
            .unwrap_or_else(|why| panic!("{name}: {why}"));
        assert_eq!((width, height), (64, 64), "{name}");
        assert_eq!(rgba.len(), 64 * 64 * 4, "{name}");
        let [r, g, b] = KNOWN.tint;
        assert!(
            rgba.as_chunks::<4>().0.contains(&[r, g, b, 255]),
            "{name}: the white of the picture takes the tint whole"
        );

        let wrong = ProgramPicture {
            crc32: !KNOWN.crc32,
            ..KNOWN
        };
        let refused = archives
            .program_picture(&wrong)
            .expect_err("a read that does not check out is not used");
        assert!(refused.contains(KNOWN.path), "{name}: {refused}");
    }
}
