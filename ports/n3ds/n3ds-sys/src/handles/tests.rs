use super::*;

fn table() -> Table<u32> {
    Table::with_standard([10, 11, 12])
}

#[test]
fn the_lowest_free_descriptor_is_given() {
    let mut t = table();
    assert_eq!(t.insert(20), Ok(3));
    assert_eq!(t.close(1), Ok(Some(11)));
    assert_eq!(t.insert(21), Ok(1));
    assert_eq!(t.insert(22), Ok(4));
}

#[test]
fn a_descriptor_that_is_not_open_is_refused() {
    let mut t = table();
    for fd in [-1, 3, MAX_FDS as c_int, c_int::MAX] {
        assert_eq!(t.get(fd), Err(libc::EBADF));
        assert_eq!(t.close(fd), Err(libc::EBADF));
        assert_eq!(t.dup(fd), Err(libc::EBADF));
        assert_eq!(t.dup2(fd, 5), Err(libc::EBADF));
    }
    assert_eq!(t.dup2(0, -1), Err(libc::EBADF));
    assert_eq!(t.dup2(0, MAX_FDS as c_int), Err(libc::EBADF));
}

#[test]
fn a_file_lives_until_its_last_descriptor_closes() {
    let mut t = table();
    let fd = t.insert(20).unwrap();
    let copy = t.dup(fd).unwrap();
    assert_eq!(t.close(fd), Ok(None));
    assert_eq!(t.get(copy), Ok(20));
    assert_eq!(t.close(copy), Ok(Some(20)));
}

#[test]
fn a_file_in_use_outlives_its_close() {
    let mut t = table();
    let fd = t.insert(20).unwrap();
    let busy = t.borrow(fd).unwrap();
    assert_eq!(t.close(fd), Ok(None));
    assert_eq!(t.get(fd), Err(libc::EBADF));
    assert_eq!(t.release(busy.id), Some(20));
}

#[test]
fn dup2_drops_what_the_target_named() {
    let mut t = table();
    let a = t.insert(20).unwrap();
    let b = t.insert(21).unwrap();
    assert_eq!(t.dup2(a, a), Ok(None));
    assert_eq!(t.dup2(a, b), Ok(Some(21)));
    assert_eq!(t.get(b), Ok(20));
    assert_eq!(t.close(a), Ok(None));
    assert_eq!(t.close(b), Ok(Some(20)));
}

#[test]
fn a_full_table_says_so() {
    let mut t = table();
    for _ in 3..MAX_FDS {
        t.insert(1).unwrap();
    }
    assert_eq!(t.insert(1), Err(libc::EMFILE));
    assert_eq!(t.dup(0), Err(libc::EMFILE));
    assert_eq!(t.close(7), Ok(Some(1)));
    assert_eq!(t.insert(1), Ok(7));
}
