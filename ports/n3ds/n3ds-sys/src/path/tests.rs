use super::*;

fn at(cwd: &str, path: &str) -> Result<String, c_int> {
    resolve(cwd.as_bytes(), path.as_bytes())
        .map(|p| String::from_utf8(p.as_bytes().to_vec()).unwrap())
}

#[test]
fn a_relative_path_starts_at_the_working_directory() {
    assert_eq!(at("sdmc:/a/b", "c").unwrap(), "sdmc:/a/b/c");
    assert_eq!(at("sdmc:/a/b", "./c//d/.").unwrap(), "sdmc:/a/b/c/d");
    assert_eq!(at("sdmc:/", "c").unwrap(), "sdmc:/c");
}

#[test]
fn a_device_prefix_and_a_leading_slash_are_absolute() {
    assert_eq!(at("sdmc:/a", "romfs:/x").unwrap(), "romfs:/x");
    assert_eq!(at("sdmc:/a", "romfs:x").unwrap(), "romfs:/x");
    assert_eq!(at("sdmc:/a", "/x").unwrap(), "sdmc:/x");
    assert_eq!(at("sdmc:/a", "sdmc:x").unwrap(), "sdmc:/a/x");
}

#[test]
fn two_dots_go_up_and_stop_at_the_root() {
    assert_eq!(at("sdmc:/a/b", "..").unwrap(), "sdmc:/a");
    assert_eq!(at("sdmc:/a/b", "../..").unwrap(), "sdmc:/");
    assert_eq!(at("sdmc:/a", "../../../x").unwrap(), "sdmc:/x");
    assert_eq!(at("sdmc:/aa/bb", "../cc").unwrap(), "sdmc:/aa/cc");
}

#[test]
fn an_empty_or_too_long_path_is_refused() {
    assert_eq!(at("sdmc:/", ""), Err(libc::ENOENT));
    assert_eq!(at("sdmc:/", &"x".repeat(PATH_MAX)), Err(libc::ENAMETOOLONG));
    let deep = format!("sdmc:/{}", "x".repeat(PATH_MAX - 20));
    assert_eq!(at(&deep, &"y".repeat(20)), Err(libc::ENAMETOOLONG));
    assert_eq!(
        at("sdmc:/", &"z".repeat(PATH_MAX - 7)).unwrap().len(),
        PATH_MAX - 1
    );
    let one_more = "z".repeat(PATH_MAX - 6);
    assert_eq!(at("sdmc:/", &one_more), Err(libc::ENAMETOOLONG));
}

#[test]
fn a_path_keeps_its_zero() {
    let path = resolve(b"sdmc:/", b"a").unwrap();
    assert_eq!(path.with_nul(), b"sdmc:/a\0");
}
