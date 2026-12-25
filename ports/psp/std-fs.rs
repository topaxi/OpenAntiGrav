use crate::ffi::{CString, OsString};
use crate::fmt;
use crate::fs::TryLockError;
use crate::hash::{Hash, Hasher};
use crate::io::{self, BorrowedCursor, IoSlice, IoSliceMut, SeekFrom};
use crate::path::{Path, PathBuf};
pub use crate::sys::fs::common::{Dir, ExtraHomeDirs, ExtraMediaDirs};
use crate::sys::time::SystemTime;
use crate::sys::unsupported;
use crate::string::String;
use crate::vec::Vec;

/// The program supplies these: `std` cannot call the firmware itself.
unsafe extern "C" {
    fn oag_fs_open(path: *const u8) -> i32;
    fn oag_fs_read(file: i32, into: *mut u8, length: usize) -> i32;
    fn oag_fs_seek(file: i32, offset: i64, whence: i32) -> i64;
    fn oag_fs_close(file: i32);
    fn oag_fs_stat(path: *const u8, size: *mut u64, directory: *mut bool) -> i32;
    fn oag_fs_opendir(path: *const u8) -> i32;
    fn oag_fs_readdir(dir: i32, name: *mut u8, size: *mut u64, directory: *mut bool) -> i32;
    fn oag_fs_closedir(dir: i32);
}

fn native(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| io::ErrorKind::InvalidInput.into())
}

fn answer(code: i64) -> io::Result<u64> {
    if code < 0 { Err(io::ErrorKind::NotFound.into()) } else { Ok(code as u64) }
}

pub struct File(i32);

pub struct FileAttr {
    size: u64,
    directory: bool,
}

pub struct ReadDir {
    root: PathBuf,
    entries: crate::vec::IntoIter<(String, u64, bool)>,
}

pub struct DirEntry {
    root: PathBuf,
    name: String,
    size: u64,
    directory: bool,
}

#[derive(Clone, Debug)]
pub struct OpenOptions {}

#[derive(Copy, Clone, Debug, Default)]
pub struct FileTimes {}

pub struct FilePermissions(!);

pub struct FileType(bool);

#[derive(Debug)]
pub struct DirBuilder {}

impl FileAttr {
    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn perm(&self) -> FilePermissions {
        panic!("no permissions")
    }

    pub fn file_type(&self) -> FileType {
        FileType(self.directory)
    }

    pub fn modified(&self) -> io::Result<SystemTime> {
        unsupported()
    }

    pub fn accessed(&self) -> io::Result<SystemTime> {
        unsupported()
    }

    pub fn created(&self) -> io::Result<SystemTime> {
        unsupported()
    }
}

impl Clone for FileAttr {
    fn clone(&self) -> FileAttr {
        FileAttr { size: self.size, directory: self.directory }
    }
}

impl FilePermissions {
    pub fn readonly(&self) -> bool {
        self.0
    }

    pub fn set_readonly(&mut self, _readonly: bool) {
        self.0
    }
}

impl Clone for FilePermissions {
    fn clone(&self) -> FilePermissions {
        self.0
    }
}

impl PartialEq for FilePermissions {
    fn eq(&self, _other: &FilePermissions) -> bool {
        self.0
    }
}

impl Eq for FilePermissions {}

impl fmt::Debug for FilePermissions {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
    }
}

impl FileTimes {
    pub fn set_accessed(&mut self, _t: SystemTime) {}
    pub fn set_modified(&mut self, _t: SystemTime) {}
}

impl FileType {
    pub fn is_dir(&self) -> bool {
        self.0
    }

    pub fn is_file(&self) -> bool {
        !self.0
    }

    pub fn is_symlink(&self) -> bool {
        false
    }
}

impl Clone for FileType {
    fn clone(&self) -> FileType {
        *self
    }
}

impl Copy for FileType {}

impl PartialEq for FileType {
    fn eq(&self, other: &FileType) -> bool {
        self.0 == other.0
    }
}

impl Eq for FileType {}

impl Hash for FileType {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.hash(h)
    }
}

impl fmt::Debug for FileType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Debug for ReadDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.root.fmt(f)
    }
}

impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;

    fn next(&mut self) -> Option<io::Result<DirEntry>> {
        let (name, size, directory) = self.entries.next()?;
        Some(Ok(DirEntry { root: self.root.clone(), name, size, directory }))
    }
}

impl DirEntry {
    pub fn path(&self) -> PathBuf {
        self.root.join(&self.name)
    }

    pub fn file_name(&self) -> OsString {
        OsString::from(self.name.clone())
    }

    pub fn metadata(&self) -> io::Result<FileAttr> {
        Ok(FileAttr { size: self.size, directory: self.directory })
    }

    pub fn file_type(&self) -> io::Result<FileType> {
        Ok(FileType(self.directory))
    }
}

impl OpenOptions {
    pub fn new() -> OpenOptions {
        OpenOptions {}
    }

    pub fn read(&mut self, _read: bool) {}
    pub fn write(&mut self, _write: bool) {}
    pub fn append(&mut self, _append: bool) {}
    pub fn truncate(&mut self, _truncate: bool) {}
    pub fn create(&mut self, _create: bool) {}
    pub fn create_new(&mut self, _create_new: bool) {}
}

impl File {
    pub fn open(path: &Path, _opts: &OpenOptions) -> io::Result<File> {
        let path = native(path)?;
        // SAFETY: a terminated string that outlives the call.
        let file = unsafe { oag_fs_open(path.as_ptr().cast()) };
        answer(file.into()).map(|_| File(file))
    }

    pub fn file_attr(&self) -> io::Result<FileAttr> {
        let at = self.tell()?;
        let size = self.seek(SeekFrom::End(0))?;
        self.seek(SeekFrom::Start(at))?;
        Ok(FileAttr { size, directory: false })
    }

    pub fn fsync(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn datasync(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn lock(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn lock_shared(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn try_lock(&self) -> Result<(), TryLockError> {
        panic!("no locks")
    }

    pub fn try_lock_shared(&self) -> Result<(), TryLockError> {
        panic!("no locks")
    }

    pub fn unlock(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn truncate(&self, _size: u64) -> io::Result<()> {
        unsupported()
    }

    pub fn read(&self, _buf: &mut [u8]) -> io::Result<usize> {
        // SAFETY: the buffer is `_buf`, of its own length.
        answer(unsafe { oag_fs_read(self.0, _buf.as_mut_ptr(), _buf.len()) }.into()).map(|n| n as usize)
    }

    pub fn read_vectored(&self, _bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        crate::io::default_read_vectored(|b| self.read(b), _bufs)
    }

    pub fn is_read_vectored(&self) -> bool {
        false
    }

    pub fn read_buf(&self, _cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        crate::io::default_read_buf(|b| self.read(b), _cursor)
    }

    pub fn write(&self, _buf: &[u8]) -> io::Result<usize> {
        unsupported()
    }

    pub fn write_vectored(&self, _bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        unsupported()
    }

    pub fn is_write_vectored(&self) -> bool {
        false
    }

    pub fn flush(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn seek(&self, _pos: SeekFrom) -> io::Result<u64> {
        let (offset, whence) = match _pos {
            SeekFrom::Start(at) => (at as i64, 0),
            SeekFrom::Current(by) => (by, 1),
            SeekFrom::End(by) => (by, 2),
        };
        // SAFETY: plain values.
        answer(unsafe { oag_fs_seek(self.0, offset, whence) })
    }

    pub fn size(&self) -> Option<io::Result<u64>> {
        Some(self.file_attr().map(|attr| attr.size))
    }

    pub fn tell(&self) -> io::Result<u64> {
        self.seek(SeekFrom::Current(0))
    }

    pub fn duplicate(&self) -> io::Result<File> {
        unsupported()
    }

    pub fn set_permissions(&self, _perm: FilePermissions) -> io::Result<()> {
        unsupported()
    }

    pub fn set_times(&self, _times: FileTimes) -> io::Result<()> {
        unsupported()
    }
}

impl DirBuilder {
    pub fn new() -> DirBuilder {
        DirBuilder {}
    }

    pub fn mkdir(&self, _p: &Path) -> io::Result<()> {
        unsupported()
    }
}

impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: opened by `open`, closed once.
        unsafe { oag_fs_close(self.0) }
    }
}

pub fn readdir(p: &Path) -> io::Result<ReadDir> {
    let path = native(p)?;
    // SAFETY: a terminated string that outlives the call.
    let dir = unsafe { oag_fs_opendir(path.as_ptr().cast()) };
    answer(dir.into())?;
    let mut entries = Vec::new();
    loop {
        let (mut name, mut size, mut directory) = ([0u8; 256], 0, false);
        // SAFETY: an open directory and room for a name.
        if unsafe { oag_fs_readdir(dir, name.as_mut_ptr(), &mut size, &mut directory) } <= 0 {
            break;
        }
        let length = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        let name = String::from_utf8_lossy(&name[..length]).into_owned();
        if name != "." && name != ".." {
            entries.push((name, size, directory));
        }
    }
    // SAFETY: opened above.
    unsafe { oag_fs_closedir(dir) };
    Ok(ReadDir { root: p.into(), entries: entries.into_iter() })
}

pub fn unlink(_p: &Path) -> io::Result<()> {
    unsupported()
}

pub fn rename(_old: &Path, _new: &Path) -> io::Result<()> {
    unsupported()
}

pub fn set_perm(_p: &Path, perm: FilePermissions) -> io::Result<()> {
    match perm.0 {}
}

pub fn set_perm_nofollow(_p: &Path, perm: FilePermissions) -> io::Result<()> {
    match perm.0 {}
}

pub fn set_times(_p: &Path, _times: FileTimes) -> io::Result<()> {
    unsupported()
}

pub fn set_times_nofollow(_p: &Path, _times: FileTimes) -> io::Result<()> {
    unsupported()
}

pub fn rmdir(_p: &Path) -> io::Result<()> {
    unsupported()
}

pub fn remove_dir_all(_path: &Path) -> io::Result<()> {
    unsupported()
}

pub fn exists(path: &Path) -> io::Result<bool> {
    Ok(stat(path).is_ok())
}

pub fn readlink(_p: &Path) -> io::Result<PathBuf> {
    unsupported()
}

pub fn symlink(_original: &Path, _link: &Path) -> io::Result<()> {
    unsupported()
}

pub fn link(_src: &Path, _dst: &Path) -> io::Result<()> {
    unsupported()
}

pub fn stat(p: &Path) -> io::Result<FileAttr> {
    let path = native(p)?;
    let (mut size, mut directory) = (0, false);
    // SAFETY: a terminated string and two places to write.
    let found = unsafe { oag_fs_stat(path.as_ptr().cast(), &mut size, &mut directory) };
    answer(found.into()).map(|_| FileAttr { size, directory })
}

pub fn lstat(p: &Path) -> io::Result<FileAttr> {
    stat(p)
}

pub fn canonicalize(p: &Path) -> io::Result<PathBuf> {
    stat(p).map(|_| p.into())
}

pub fn copy(_from: &Path, _to: &Path) -> io::Result<u64> {
    unsupported()
}
