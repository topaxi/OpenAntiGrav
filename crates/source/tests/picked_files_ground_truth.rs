//! Which of the files handed over together is opened
//! ([`oag_source::source::primary_of`]): the web page's picker, over a folder
//! holding only what the player picked.
//!
//! **`#[ignore]`d and never run in CI**: needs `data/images/omega-ps4-eu*.pkg`.

#![cfg(unix)]

use std::path::{Path, PathBuf};

use oag_source::source::{Picked, primary_of};

fn linked(into: &Path, image: &Path) -> PathBuf {
    let at = into.join(image.file_name().expect("a file name"));
    std::os::unix::fs::symlink(image, &at).expect("a symlink in scratch");
    at
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu*.pkg"]
fn a_ps4_package_boots_only_with_its_partner_and_always_as_the_base() {
    let (Some(base), Some(patch)) = (
        oag_testdata::exact("omega-ps4-eu.pkg"),
        oag_testdata::exact("omega-ps4-eu-patch.pkg"),
    ) else {
        return;
    };
    let base = base.canonicalize().expect("the base package");
    let patch = patch.canonicalize().expect("the patch package");

    for alone in [&base, &patch] {
        let dir = oag_testdata::scratch::dir("picked");
        let one = linked(dir.path(), alone);
        assert_eq!(
            primary_of(std::slice::from_ref(&one)),
            Some(Picked::NeedsPair(one.clone())),
            "{one:?}"
        );
    }

    let dir = oag_testdata::scratch::dir("picked");
    std::fs::create_dir_all(dir.path()).expect("the scratch folder");
    let first = linked(dir.path(), &base);
    let second = linked(dir.path(), &patch);
    for picked in [
        vec![first.clone(), second.clone()],
        vec![second.clone(), first.clone()],
        // The patch picked on its own after the base: the base is opened.
        vec![second.clone()],
    ] {
        assert_eq!(
            primary_of(&picked),
            Some(Picked::Boot(first.clone())),
            "{picked:?}"
        );
    }
}
