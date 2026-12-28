use super::*;

const fn named(name: &'static CStr) -> Devoptab {
    Devoptab::empty(name.as_ptr())
}

static NONE: Device = Device(named(NULL_NAME));
static SDMC: Device = Device(named(c"sdmc"));
static ROMFS: Device = Device(named(c"romfs"));
static SDMC_AGAIN: Device = Device(named(c"sdmc"));

struct Device(Devoptab);
// SAFETY: only read.
unsafe impl Sync for Device {}

fn empty() -> List {
    [&NONE.0 as *const Devoptab; STD_MAX]
}

#[test]
fn devices_take_the_slots_past_the_standard_streams() {
    let mut list = empty();
    // SAFETY: every device is a static.
    unsafe {
        assert_eq!(add(&mut list, &SDMC.0), Some(3));
        assert_eq!(add(&mut list, &ROMFS.0), Some(4));
        assert_eq!(add(&mut list, &SDMC_AGAIN.0), Some(3), "one of a name");
        assert_eq!(find(&list, 0, b"romfs:/a"), Ok(4));
        assert_eq!(find(&list, 0, b"sdmc:"), Ok(3));
        assert_eq!(find(&list, 4, b"a/b"), Ok(4), "no prefix is the default");
        assert_eq!(find(&list, 0, b"rom:/a"), Err(libc::ENODEV));
        assert_eq!(find(&list, 0, b"romfsx:/a"), Err(libc::ENODEV));
    }
}

#[test]
fn a_full_table_takes_no_more() {
    let mut list = [&SDMC.0 as *const Devoptab; STD_MAX];
    // SAFETY: every device is a static.
    assert_eq!(unsafe { add(&mut list, &ROMFS.0) }, None);
}
