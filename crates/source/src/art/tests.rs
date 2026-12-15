use std::cell::Cell;

use super::*;

/// An unpacked Omega folder's marker: the base package's own archive, empty.
fn omega_root(label: &str) -> oag_testdata::scratch::TempDir {
    let scratch = oag_testdata::scratch::dir(label);
    let archive = scratch
        .path()
        .join("omega-eu")
        .join(oag_omega::archives::DATA00);
    std::fs::create_dir_all(archive.parent().unwrap()).unwrap();
    std::fs::write(archive, b"").unwrap();
    scratch
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let pixels = vec![200; (width * height * 4) as usize];
    oag_texture::png::encode_rgba(width, height, &pixels)
}

fn place(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// What `read_with` offers for `root`, and whether it went looking for a package.
fn offered(root: &Path) -> (Option<Art>, bool) {
    let asked = Cell::new(false);
    let art = read_with(
        &root.to_string_lossy(),
        || {
            asked.set(true);
            Vec::new()
        },
        |_| None,
    );
    (art, asked.get())
}

#[test]
fn an_unpacked_folders_own_pictures_are_read_without_a_package() {
    let root = omega_root("art-own-pic0");
    place(root.path(), "sce_sys/pic0.png", &png(8, 4));
    place(root.path(), "sce_sys/pic1.png", &png(2, 2));
    let (art, asked) = offered(root.path());
    let art = art.expect("the folder's own art");
    assert_eq!(
        (art.name, art.picture.width, art.picture.height),
        ("pic0", 8, 4)
    );
    assert!(
        !asked,
        "a folder with its own art never searches for a package"
    );
}

#[test]
fn pic1_stands_in_when_the_folder_keeps_no_pic0() {
    let root = omega_root("art-own-pic1");
    place(root.path(), "sce_sys/pic1.png", &png(2, 2));
    let (art, asked) = offered(root.path());
    assert_eq!(art.expect("pic1").name, "pic1");
    assert!(!asked);
}

#[test]
fn a_folder_with_no_pictures_falls_back_to_the_package_search() {
    let root = omega_root("art-no-pictures");
    let (art, asked) = offered(root.path());
    assert!(art.is_none(), "no package was offered");
    assert!(asked, "the package search is the fallback");
}

#[test]
fn pictures_beside_a_folder_that_is_not_omega_are_not_its_art() {
    let scratch = oag_testdata::scratch::dir("art-not-omega");
    place(scratch.path(), "sce_sys/pic0.png", &png(8, 4));
    let (art, asked) = offered(scratch.path());
    assert!(art.is_none());
    assert!(!asked);
}

#[test]
fn the_writer_refuses_a_folder_that_is_not_an_unpacked_omega() {
    let scratch = oag_testdata::scratch::dir("art-write-refused");
    let error = write_ps4_folder_art(scratch.path(), &[]).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(!scratch.path().join("sce_sys").exists());
}

#[test]
fn a_picture_write_leaves_another_processs_staging_file_alone() {
    let scratch = oag_testdata::scratch::dir("art-shared-write");
    let path = scratch.path().join("sce_sys").join("pic0.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let foreign = path.with_file_name("pic0.png.tmp");
    std::fs::write(&foreign, "another process, half way").unwrap();
    let bytes = png(4, 4);
    assert!(matches!(put(&path, &bytes).unwrap(), Written::Placed));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(
        std::fs::read_to_string(&foreign).unwrap(),
        "another process, half way"
    );
    assert!(matches!(put(&path, &bytes).unwrap(), Written::Unchanged));
}
