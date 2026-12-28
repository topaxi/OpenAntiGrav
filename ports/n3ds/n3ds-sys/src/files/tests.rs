use core::ffi::{CStr, c_char, c_int, c_void};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use super::*;
use crate::abi::{DirIter, Handle};
use crate::device::NULL_NAME;

/// What the made-up device keeps, reached through `deviceData` as `libctru`'s devices reach
/// theirs.
#[derive(Default)]
pub struct Disk {
    pub files: Mutex<BTreeMap<String, Vec<u8>>>,
    pub closed: Mutex<Vec<String>>,
    pub cwd: Mutex<String>,
    /// Sent when a read starts, and awaited before it ends.
    pub gate: Mutex<Option<(Sender<()>, Receiver<()>)>>,
    /// The entries a listing still has to give, and the error it ends with.
    pub listing: Mutex<Vec<(String, u32)>>,
    pub list_end: Mutex<c_int>,
}

#[repr(C)]
struct Open {
    name: *mut String,
    at: u64,
}

unsafe fn disk<'a>(r: *mut Reent) -> &'a Disk {
    // SAFETY: the layer sets `deviceData` to the device's before every call.
    unsafe { &*(*r).device_data().cast::<Disk>() }
}

unsafe fn fail(r: *mut Reent, errno: c_int) -> c_int {
    // SAFETY: the calling state.
    unsafe { (*r).set_errno(errno) };
    -1
}

unsafe fn name_in(disk: &Disk, path: *const c_char) -> String {
    // SAFETY: the layer passes its caller's string on.
    let path = unsafe { CStr::from_ptr(path) }.to_str().unwrap();
    let rest = path.split_once(':').map_or(path, |(_, rest)| rest);
    if rest.starts_with('/') {
        rest.to_string()
    } else {
        format!("{}/{rest}", disk.cwd.lock().unwrap().trim_end_matches('/'))
    }
}

unsafe extern "C" fn open(
    r: *mut Reent,
    file: *mut c_void,
    path: *const c_char,
    flags: c_int,
    _: c_int,
) -> c_int {
    // SAFETY: the layer gives the device's own `fileStruct`, zeroed.
    unsafe {
        let disk = disk(r);
        let name = name_in(disk, path);
        let mut files = disk.files.lock().unwrap();
        if !files.contains_key(&name) {
            if flags & libc::O_CREAT == 0 {
                return fail(r, libc::ENOENT);
            }
            files.insert(name.clone(), Vec::new());
        }
        file.cast::<Open>().write(Open {
            name: Box::into_raw(Box::new(name)),
            at: 0,
        });
        0
    }
}

unsafe extern "C" fn close(r: *mut Reent, file: *mut c_void) -> c_int {
    // SAFETY: an open file of this device.
    unsafe {
        let name = Box::from_raw((*file.cast::<Open>()).name);
        disk(r).closed.lock().unwrap().push(*name);
    }
    0
}

unsafe extern "C" fn write(
    r: *mut Reent,
    file: *mut c_void,
    data: *const c_char,
    len: usize,
) -> isize {
    // SAFETY: an open file and `len` readable bytes.
    unsafe {
        let file = &mut *file.cast::<Open>();
        let mut files = disk(r).files.lock().unwrap();
        let bytes = files.get_mut(&*file.name).unwrap();
        bytes.resize((file.at as usize).max(bytes.len()), 0);
        bytes.splice(
            file.at as usize..(file.at as usize + len).min(bytes.len()),
            core::slice::from_raw_parts(data.cast::<u8>(), len)
                .iter()
                .copied(),
        );
        file.at += len as u64;
    }
    len as isize
}

unsafe extern "C" fn read(
    r: *mut Reent,
    file: *mut c_void,
    data: *mut c_char,
    len: usize,
) -> isize {
    // SAFETY: an open file and `len` writable bytes.
    unsafe {
        let disk = disk(r);
        let gate = disk.gate.lock().unwrap().take();
        if let Some((started, finish)) = gate {
            started.send(()).unwrap();
            finish.recv().unwrap();
        }
        let file = &mut *file.cast::<Open>();
        let files = disk.files.lock().unwrap();
        let bytes = &files[&*file.name];
        let n = len.min(bytes.len().saturating_sub(file.at as usize));
        core::ptr::copy_nonoverlapping(bytes[file.at as usize..].as_ptr(), data.cast(), n);
        file.at += n as u64;
        n as isize
    }
}

unsafe extern "C" fn seek(r: *mut Reent, file: *mut c_void, offset: i64, whence: c_int) -> i64 {
    // SAFETY: an open file.
    unsafe {
        let file = &mut *file.cast::<Open>();
        let end = disk(r).files.lock().unwrap()[&*file.name].len() as i64;
        let from = match whence {
            libc::SEEK_SET => 0,
            libc::SEEK_CUR => file.at as i64,
            _ => end,
        };
        if from + offset < 0 {
            return i64::from(fail(r, libc::EINVAL));
        }
        file.at = (from + offset) as u64;
        file.at as i64
    }
}

unsafe extern "C" fn stat(r: *mut Reent, path: *const c_char, st: *mut libc::stat) -> c_int {
    // SAFETY: the caller's buffer.
    unsafe {
        let disk = disk(r);
        let name = name_in(disk, path);
        let size = disk.files.lock().unwrap().get(&name).map(Vec::len);
        let dir = name == "/" || name.ends_with("/dir");
        if size.is_none() && !dir {
            return fail(r, libc::ENOENT);
        }
        (*st).st_size = size.unwrap_or(0) as _;
        (*st).st_mode = if dir { libc::S_IFDIR } else { libc::S_IFREG };
    }
    0
}

unsafe extern "C" fn unlink(r: *mut Reent, path: *const c_char) -> c_int {
    // SAFETY: the calling state.
    unsafe {
        let disk = disk(r);
        let name = name_in(disk, path);
        match disk.files.lock().unwrap().remove(&name) {
            Some(_) => 0,
            None => fail(r, libc::ENOENT),
        }
    }
}

unsafe extern "C" fn chdir(r: *mut Reent, path: *const c_char) -> c_int {
    // SAFETY: the calling state.
    unsafe {
        let disk = disk(r);
        let name = name_in(disk, path);
        if name != "/" && !name.ends_with("/dir") {
            return fail(r, libc::ENOTDIR);
        }
        *disk.cwd.lock().unwrap() = name;
    }
    0
}

unsafe extern "C" fn rename(r: *mut Reent, old: *const c_char, new: *const c_char) -> c_int {
    // SAFETY: the calling state.
    unsafe {
        let disk = disk(r);
        let (old, new) = (name_in(disk, old), name_in(disk, new));
        let mut files = disk.files.lock().unwrap();
        match files.remove(&old) {
            Some(bytes) => {
                files.insert(new, bytes);
                0
            }
            None => fail(r, libc::ENOENT),
        }
    }
}

unsafe extern "C" fn dir_open(_: *mut Reent, iter: *mut DirIter, _: *const c_char) -> *mut DirIter {
    iter
}

unsafe extern "C" fn dir_next(
    r: *mut Reent,
    iter: *mut DirIter,
    name: *mut c_char,
    st: *mut libc::stat,
) -> c_int {
    // SAFETY: the layer gives its own buffers, and the device's state after the `Dir`.
    unsafe {
        let disk = disk(r);
        let count = (*iter).dir_struct.cast::<u64>();
        let mut listing = disk.listing.lock().unwrap();
        if listing.is_empty() {
            return fail(r, *disk.list_end.lock().unwrap());
        }
        *count += 1;
        let (entry, mode) = listing.remove(0);
        core::ptr::copy_nonoverlapping(entry.as_ptr().cast(), name, entry.len());
        *name.add(entry.len()) = 0;
        (*st).st_mode = mode;
    }
    0
}

unsafe extern "C" fn dir_close(r: *mut Reent, _: *mut DirIter) -> c_int {
    // SAFETY: the calling state.
    unsafe { disk(r).closed.lock().unwrap().push("listing".to_string()) };
    0
}

struct Shared(Devoptab);
// SAFETY: only read.
unsafe impl Sync for Shared {}

static NOTHING: Shared = Shared(Devoptab::empty(NULL_NAME.as_ptr()));

fn device(name: &'static CStr, disk: &Arc<Disk>) -> *const Devoptab {
    let mut ops = Devoptab::empty(name.as_ptr());
    ops.struct_size = size_of::<Open>();
    ops.open_r = Some(open);
    ops.close_r = Some(close);
    ops.write_r = Some(write);
    ops.read_r = Some(read);
    ops.seek_r = Some(seek);
    ops.stat_r = Some(stat);
    ops.unlink_r = Some(unlink);
    ops.chdir_r = Some(chdir);
    ops.rename_r = Some(rename);
    ops.dir_state_size = 8;
    ops.diropen_r = Some(dir_open);
    ops.dirnext_r = Some(dir_next);
    ops.dirclose_r = Some(dir_close);
    ops.device_data = Arc::into_raw(Arc::clone(disk)).cast_mut().cast();
    Box::leak(Box::new(ops))
}

pub struct World {
    pub files: Arc<Files>,
    pub list: *mut List,
    pub disk: Arc<Disk>,
}

/// One device named `fake`, the default, and no others.
pub fn world() -> World {
    let list: *mut List = Box::leak(Box::new([&NOTHING.0 as *const Devoptab; STD_MAX]));
    let standard = [0, 1, 2].map(|device| {
        Box::into_raw(Box::new(Handle {
            device,
            refcount: 1,
            file_struct: core::ptr::null_mut(),
        }))
    });
    let files = Arc::new(Files::new(list, standard));
    let disk = Arc::new(Disk::default());
    // SAFETY: the device is leaked.
    let at = unsafe { files.add_device(device(c"fake", &disk)) }.unwrap();
    files.set_default_device(at);
    World { files, list, disk }
}

// SAFETY: the layer is what a program's threads share.
unsafe impl Send for Files {}
// SAFETY: as above.
unsafe impl Sync for Files {}

impl World {
    pub fn open(&self, path: &CStr, flags: c_int) -> Result<c_int, c_int> {
        let mut r = Reent::blank();
        // SAFETY: a state of this thread's own.
        unsafe { self.files.open(&mut r, path.as_ptr(), flags, 0o666) }
    }

    pub fn write(&self, fd: c_int, data: &[u8]) -> Result<isize, c_int> {
        let mut r = Reent::blank();
        // SAFETY: as above.
        unsafe {
            self.files
                .write(&mut r, fd, data.as_ptr().cast(), data.len())
        }
    }

    pub fn read(&self, fd: c_int, len: usize) -> Result<Vec<u8>, c_int> {
        read_from(&self.files, fd, len)
    }

    pub fn close(&self, fd: c_int) -> Result<(), c_int> {
        let mut r = Reent::blank();
        // SAFETY: as above.
        unsafe { self.files.close(&mut r, fd) }
    }

    pub fn seek(&self, fd: c_int, offset: i64, whence: c_int) -> Result<i64, c_int> {
        let mut r = Reent::blank();
        // SAFETY: as above.
        unsafe { self.files.seek(&mut r, fd, offset, whence) }
    }

    pub fn closed(&self) -> Vec<String> {
        self.disk.closed.lock().unwrap().clone()
    }

    pub fn create(&self, path: &str, bytes: &[u8]) {
        self.disk
            .files
            .lock()
            .unwrap()
            .insert(path.to_string(), bytes.to_vec());
    }
}

fn read_from(files: &Files, fd: c_int, len: usize) -> Result<Vec<u8>, c_int> {
    let mut r = Reent::blank();
    let mut data = vec![0u8; len];
    // SAFETY: a state of this thread's own.
    let n = unsafe { files.read(&mut r, fd, data.as_mut_ptr().cast(), len) }?;
    data.truncate(n as usize);
    Ok(data)
}

const CREATE: c_int = libc::O_WRONLY | libc::O_CREAT;

#[test]
fn a_file_is_written_sought_and_read_back() {
    let w = world();
    let fd = w.open(c"fake:/a", CREATE).unwrap();
    assert_eq!(fd, 3);
    assert_eq!(w.write(fd, b"hello"), Ok(5));
    assert_eq!(w.seek(fd, 1, libc::SEEK_SET), Ok(1));
    assert_eq!(w.read(fd, 16).unwrap(), b"ello");
    assert_eq!(w.seek(fd, -9, libc::SEEK_SET), Err(libc::EINVAL));
    assert_eq!(w.close(fd), Ok(()));
    assert_eq!(w.closed(), ["/a"]);
    assert_eq!(w.read(fd, 1), Err(libc::EBADF));
    assert_eq!(w.close(fd), Err(libc::EBADF));
}

#[test]
fn errors_reach_the_caller() {
    let w = world();
    assert_eq!(w.open(c"fake:/none", libc::O_RDONLY), Err(libc::ENOENT));
    assert_eq!(w.open(c"gone:/a", CREATE), Err(libc::ENODEV));
    assert_eq!(w.open(c"", CREATE), Err(libc::ENOENT));
    let long = std::ffi::CString::new(vec![b'x'; PATH_MAX]).unwrap();
    assert_eq!(w.open(&long, CREATE), Err(libc::ENAMETOOLONG));
    let mut r = Reent::blank();
    // SAFETY: a state of this thread's own.
    let none = unsafe { w.files.mkdir(&mut r, c"fake:/a".as_ptr(), 0o777) };
    assert_eq!(none, Err(libc::ENOSYS));
    let fd = w.open(c"fake:/a", CREATE).unwrap();
    assert_eq!(fd, 3, "a failed open leaves no descriptor behind");
}

#[test]
fn a_program_may_hold_only_so_many_files() {
    let w = world();
    w.create("/a", b"");
    let mut held = Vec::new();
    let last = loop {
        match w.open(c"fake:/a", libc::O_RDONLY) {
            Ok(fd) => held.push(fd),
            Err(errno) => break errno,
        }
    };
    assert_eq!(last, libc::EMFILE);
    assert_eq!(held.len(), crate::handles::MAX_FDS - 3);
    assert_eq!(w.close(held[0]), Ok(()));
    assert!(w.open(c"fake:/a", libc::O_RDONLY).is_ok());
}

#[test]
fn a_removed_device_is_not_called_again() {
    let w = world();
    let fd = w.open(c"fake:/a", CREATE).unwrap();
    w.files.remove_device(b"fake:", &NOTHING.0).unwrap();
    assert_eq!(w.write(fd, b"x"), Err(libc::ENODEV));
    // A device of the same name in the same slot is not the one the file was opened on.
    let other = Arc::new(Disk::default());
    // SAFETY: the device is leaked.
    unsafe { w.files.add_device(device(c"fake", &other)) }.unwrap();
    assert_eq!(w.write(fd, b"x"), Err(libc::ENODEV));
    assert_eq!(w.close(fd), Ok(()));
    assert!(w.closed().is_empty());
    assert!(other.closed.lock().unwrap().is_empty());
}

#[test]
fn dup_shares_the_file_and_it_closes_once() {
    let w = world();
    let a = w.open(c"fake:/a", CREATE).unwrap();
    let b = w.files.dup(a).unwrap();
    assert_eq!(w.write(a, b"12"), Ok(2));
    assert_eq!(w.write(b, b"34"), Ok(2));
    assert_eq!(w.close(a), Ok(()));
    assert!(w.closed().is_empty());
    assert_eq!(w.close(b), Ok(()));
    assert_eq!(w.closed(), ["/a"]);
    assert_eq!(w.disk.files.lock().unwrap()["/a"], b"1234");
}

#[test]
fn dup2_closes_what_it_takes_over() {
    let w = world();
    let a = w.open(c"fake:/a", CREATE).unwrap();
    let b = w.open(c"fake:/b", CREATE).unwrap();
    let mut r = Reent::blank();
    // SAFETY: a state of this thread's own.
    assert_eq!(unsafe { w.files.dup2(&mut r, a, b) }, Ok(b));
    assert_eq!(w.closed(), ["/b"]);
}

#[test]
fn a_close_waits_for_a_read_on_another_thread() {
    let w = world();
    w.create("/a", b"abc");
    let fd = w.open(c"fake:/a", libc::O_RDONLY).unwrap();
    let (started_tx, started) = channel();
    let (finish, finish_rx) = channel();
    *w.disk.gate.lock().unwrap() = Some((started_tx, finish_rx));
    let files = Arc::clone(&w.files);
    let reader = std::thread::spawn(move || read_from(&files, fd, 8));
    started.recv().unwrap();
    assert_eq!(w.close(fd), Ok(()));
    assert!(
        w.closed().is_empty(),
        "the device keeps the file while it reads"
    );
    finish.send(()).unwrap();
    assert_eq!(reader.join().unwrap().unwrap(), b"abc");
    assert_eq!(w.closed(), ["/a"]);
}

#[test]
fn threads_open_read_and_close_side_by_side() {
    let w = world();
    w.create("/a", b"abc");
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let files = Arc::clone(&w.files);
            std::thread::spawn(move || {
                let mut r = Reent::blank();
                for _ in 0..500 {
                    // SAFETY: a state of this thread's own.
                    let fd = unsafe { files.open(&mut r, c"fake:/a".as_ptr(), libc::O_RDONLY, 0) }
                        .unwrap();
                    assert_eq!(read_from(&files, fd, 8).unwrap(), b"abc");
                    // SAFETY: as above.
                    unsafe { files.close(&mut r, fd) }.unwrap();
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    assert_eq!(w.closed().len(), 2000);
}

/// A console's write, which reads no `fileStruct`.
unsafe extern "C" fn print(
    r: *mut Reent,
    _: *mut c_void,
    data: *const c_char,
    len: usize,
) -> isize {
    // SAFETY: `len` readable bytes.
    unsafe {
        let bytes = core::slice::from_raw_parts(data.cast::<u8>(), len);
        disk(r)
            .closed
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(bytes).into_owned());
    }
    len as isize
}

#[test]
fn the_standard_streams_follow_their_slots() {
    let w = world();
    let other = Arc::new(Disk::default());
    let mut console = Devoptab::empty(c"con".as_ptr());
    console.write_r = Some(print);
    console.device_data = Arc::into_raw(Arc::clone(&other)).cast_mut().cast();
    assert_eq!(
        w.write(1, b"early"),
        Err(libc::EBADF),
        "nothing listens yet"
    );
    // What `consoleInit` does: the slot is written, no handle is touched.
    // SAFETY: nothing else uses this list.
    unsafe { (*w.list)[1] = Box::leak(Box::new(console)) };
    assert_eq!(w.write(1, b"later"), Ok(5));
    assert_eq!(*other.closed.lock().unwrap(), ["later"]);
}

#[test]
fn rename_stays_on_one_device() {
    let w = world();
    w.create("/a", b"new");
    w.create("/b", b"old");
    let other = Arc::new(Disk::default());
    // SAFETY: the device is leaked.
    unsafe { w.files.add_device(device(c"other", &other)) }.unwrap();
    let mut r = Reent::blank();
    // SAFETY: a state of this thread's own.
    let across = unsafe {
        w.files
            .rename(&mut r, c"fake:/a".as_ptr(), c"other:/a".as_ptr())
    };
    assert_eq!(across, Err(libc::EXDEV));
    // SAFETY: as above.
    unsafe {
        w.files
            .rename(&mut r, c"fake:/a".as_ptr(), c"fake:/b".as_ptr())
    }
    .unwrap();
    let files = w.disk.files.lock().unwrap();
    assert_eq!(files.keys().collect::<Vec<_>>(), ["/b"]);
    assert_eq!(files["/b"], b"new");
}

fn text(path: &PathBuf) -> &str {
    core::str::from_utf8(path.as_bytes()).unwrap()
}

#[test]
fn the_working_directory_moves_with_chdir() {
    let w = world();
    let mut r = Reent::blank();
    assert_eq!(text(&w.files.cwd()), "fake:/");
    // SAFETY: a state of this thread's own.
    unsafe {
        w.files.chdir(&mut r, c"dir".as_ptr()).unwrap();
        assert_eq!(text(&w.files.cwd()), "fake:/dir");
        assert_eq!(*w.disk.cwd.lock().unwrap(), "/dir");
        assert_eq!(
            w.files.chdir(&mut r, c"fake:/file".as_ptr()),
            Err(libc::ENOTDIR)
        );
        assert_eq!(text(&w.files.cwd()), "fake:/dir");
        w.files.chdir(&mut r, c"..".as_ptr()).unwrap();
    }
    assert_eq!(text(&w.files.cwd()), "fake:/");
}

#[test]
fn chdir_takes_the_default_device_with_it() {
    let w = world();
    let other = Arc::new(Disk::default());
    // SAFETY: the device is leaked.
    unsafe { w.files.add_device(device(c"other", &other)) }.unwrap();
    let mut r = Reent::blank();
    // SAFETY: a state of this thread's own.
    unsafe { w.files.chdir(&mut r, c"other:/dir".as_ptr()) }.unwrap();
    assert_eq!(text(&w.files.cwd()), "other:/dir");
    w.open(c"new", CREATE).unwrap();
    assert!(other.files.lock().unwrap().contains_key("/dir/new"));
}

#[test]
fn realpath_is_absolute_and_needs_the_file() {
    let w = world();
    w.create("/x", b"");
    let mut r = Reent::blank();
    // SAFETY: a state of this thread's own.
    unsafe {
        assert_eq!(
            text(&w.files.realpath(&mut r, c"./x".as_ptr()).unwrap()),
            "fake:/x"
        );
        let none = w.files.realpath(&mut r, c"y".as_ptr());
        assert_eq!(none.map(|_| ()), Err(libc::ENOENT));
    }
}

fn entries(w: &World, end: c_int) -> (Vec<(String, u8)>, Result<(), c_int>, c_int) {
    *w.disk.listing.lock().unwrap() = vec![
        ("one".to_string(), libc::S_IFREG),
        ("two".to_string(), libc::S_IFDIR),
    ];
    *w.disk.list_end.lock().unwrap() = end;
    let mut r = Reent::blank();
    let mut seen = Vec::new();
    // SAFETY: a state of this thread's own, and the stream it opened.
    unsafe {
        let dir = w.files.open_dir(&mut r, c"fake:/".as_ptr()).unwrap();
        r.set_errno(77);
        let out = loop {
            match w.files.read_dir(&mut r, dir) {
                Ok(entry) if entry.is_null() => break Ok(()),
                Ok(entry) => {
                    let name = CStr::from_ptr((*entry).d_name.as_ptr());
                    seen.push((name.to_str().unwrap().to_string(), (*entry).d_type));
                }
                Err(errno) => break Err(errno),
            }
        };
        let errno = r.errno();
        w.files.close_dir(&mut r, dir).unwrap();
        (seen, out, errno)
    }
}

#[test]
fn a_call_that_succeeds_leaves_errno_alone() {
    let w = world();
    let mut r = Reent::blank();
    r.set_errno(77);
    // SAFETY: a state of this thread's own, and the stream it opened.
    unsafe {
        let dir = w.files.open_dir(&mut r, c"fake:/".as_ptr()).unwrap();
        w.files.close_dir(&mut r, dir).unwrap();
    }
    assert_eq!(r.errno(), 77);
}

#[test]
fn a_listing_gives_names_and_kinds_and_ends_without_an_error() {
    let w = world();
    let (seen, out, errno) = entries(&w, libc::ENOENT);
    assert_eq!(
        seen,
        [("one".to_string(), 8), ("two".to_string(), 4)],
        "DT_REG and DT_DIR"
    );
    assert_eq!(out, Ok(()));
    assert_eq!(errno, 77, "the end of a listing leaves errno alone");
    assert_eq!(w.closed(), ["listing"]);
}

#[test]
fn a_listing_that_fails_says_why() {
    let w = world();
    assert_eq!(entries(&w, libc::EIO).1, Err(libc::EIO));
}
