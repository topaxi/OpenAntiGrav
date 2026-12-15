//! Files the player picks in Android's own document picker (`docs/tools/android.md`, "Adding a
//! game"), made readable as ordinary paths so the add flow needs no second code path.
//!
//! A picked document is a `content://` URI, not a file. The picker is the Storage Access
//! Framework's `ACTION_OPEN_DOCUMENT`, which needs no storage permission; its result reaches the
//! app through the one Java class in the APK (`OagActivity`), and this module polls it. A
//! document is opened as a descriptor the activity holds, and a symbolic link named after the
//! document points at that descriptor's `/proc/self/fd` entry: everything that reads a file by
//! path (the identity check, the copy) reads the document, streaming, never in memory. The link
//! is not a movable file: deleting it removes the name, never the document, so the add flow
//! offers a copy only for a picked document.
//!
//! The decisions (the link's name, parsing what the activity reports) are pure and tested here;
//! the calls into the activity are `android::documents` and run on a phone only.

use std::path::{Path, PathBuf};

use crate::export::Error;

/// A picked document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The system's address for it.
    pub uri: String,
    /// The name the player knows it by.
    pub name: String,
    /// Its size in bytes.
    pub len: u64,
}

/// Whether this build has a document picker: Android only.
#[must_use]
pub const fn available() -> bool {
    cfg!(target_os = "android")
}

/// Where the links to picked documents live: the app's internal storage, which takes symbolic
/// links (the shared storage the games folder is on does not), else `fallback`.
#[must_use]
pub fn link_dir(fallback: &Path) -> PathBuf {
    imp::internal_dir().map_or_else(|| fallback.to_path_buf(), |dir| dir.join("picked"))
}

/// A name safe to give a link in one folder: no separator or control character, never empty,
/// never `.` or `..`, never hidden.
#[must_use]
pub fn link_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.').to_string();
    if cleaned.is_empty() {
        "document".to_string()
    } else {
        cleaned
    }
}

/// What the activity reports for a document: `name`, a newline, `size` (`-1` when the provider
/// would not say, which makes the document unusable: a copy checks the length it wrote).
///
/// # Errors
///
/// [`Error::System`] for a report that is not that shape or has no size.
pub fn parse_info(uri: &str, report: &str) -> Result<Document, Error> {
    let (name, size) = report
        .rsplit_once('\n')
        .ok_or_else(|| Error::System(format!("unreadable report for {uri}")))?;
    let len: i64 = size
        .trim()
        .parse()
        .map_err(|_| Error::System(format!("no size for {uri}")))?;
    let len = u64::try_from(len).map_err(|_| Error::System(format!("no size for {uri}")))?;
    Ok(Document {
        uri: uri.to_string(),
        name: name.to_string(),
        len,
    })
}

/// A link in `dir` named after `name`, pointing at `target`. An earlier link of that name is
/// replaced, and a second document with the same name gets `name (2)` and so on, so two picks
/// never share a link.
///
/// # Errors
///
/// The folder or link could not be made.
#[cfg(unix)]
pub fn make_link(dir: &Path, name: &str, target: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let name = link_name(name);
    let (stem, ext) = name
        .rsplit_once('.')
        .map_or((name.as_str(), ""), |(s, e)| (s, e));
    let mut at = dir.join(&name);
    let mut n = 1;
    while std::fs::symlink_metadata(&at).is_ok() {
        n += 1;
        at = dir.join(if ext.is_empty() {
            format!("{stem} ({n})")
        } else {
            format!("{stem} ({n}).{ext}")
        });
    }
    std::os::unix::fs::symlink(target, &at)?;
    Ok(at)
}

/// Removes every link in `dir`, and the folder. Nothing it holds is a file of the player's: a
/// link only names a descriptor.
pub fn clear_links(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

/// The path a descriptor of this process has.
#[must_use]
pub fn fd_path(fd: i32) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{fd}"))
}

/// Opens the picker. The answer comes from [`take_picked`].
///
/// # Errors
///
/// [`Error::Unsupported`] off Android.
pub fn begin_pick() -> Result<(), Error> {
    imp::begin_pick()
}

/// The picker's answer: `None` while it is open, else the chosen documents' addresses (none when
/// it was closed without a choice).
///
/// # Errors
///
/// [`Error::System`] when the system would not open a picker.
pub fn take_picked() -> Result<Option<Vec<String>>, Error> {
    imp::take_picked()
}

/// Opens `uri` for reading, links it into `dir` under its own name and says what it is.
///
/// # Errors
///
/// The document is gone or unreadable, or the link could not be made.
pub fn open(uri: &str, dir: &Path) -> Result<(Document, PathBuf), Error> {
    let doc = imp::describe(uri)?;
    let fd = imp::open(uri)?;
    let link = make_link(dir, &doc.name, &fd_path(fd))
        .map_err(|e| Error::System(format!("cannot link the document: {e}")))?;
    // Reading the link is reading the document, or the add cannot start: say why, here.
    std::fs::File::open(&link)
        .map_err(|e| Error::System(format!("cannot read the document through its link: {e}")))?;
    Ok((doc, link))
}

/// Closes every document opened by [`open`] and removes their links in `dir`.
pub fn release(dir: &Path) {
    clear_links(dir);
    imp::release();
}

/// Keeps the screen on while a long copy runs.
pub fn keep_awake(on: bool) {
    imp::keep_awake(on);
}

#[cfg(target_os = "android")]
mod imp {
    use super::{Document, Error, parse_info};
    use jni::objects::{JObjectArray, JString, JValue};
    use jni::{jni_sig, jni_str};

    fn sys(e: jni::errors::Error) -> Error {
        Error::System(e.to_string())
    }

    pub(super) fn internal_dir() -> Option<std::path::PathBuf> {
        crate::android::internal_dir()
    }

    pub(super) fn begin_pick() -> Result<(), Error> {
        crate::android::with_activity(|env, activity| {
            env.call_method(activity, jni_str!("pickDocuments"), jni_sig!("()V"), &[])
                .map(|_| ())
                .map_err(sys)
        })
    }

    pub(super) fn take_picked() -> Result<Option<Vec<String>>, Error> {
        crate::android::with_activity(|env, activity| {
            let answer = env
                .call_method(
                    activity,
                    jni_str!("takePicked"),
                    jni_sig!("()[Ljava/lang/String;"),
                    &[],
                )
                .and_then(|v| v.l())
                .map_err(sys)?;
            if answer.is_null() {
                return Ok(None);
            }
            let array = env
                .cast_local::<JObjectArray<JString>>(answer)
                .map_err(sys)?;
            let mut out = Vec::new();
            for i in 0..array.len(env).map_err(sys)? {
                let item = array.get_element(env, i).map_err(sys)?;
                out.push(item.to_string());
            }
            if let [one] = out.as_slice()
                && let Some(why) = one.strip_prefix('!')
            {
                return Err(Error::System(why.to_string()));
            }
            Ok(Some(out))
        })
    }

    pub(super) fn describe(uri: &str) -> Result<Document, Error> {
        crate::android::with_activity(|env, activity| {
            let text = env.new_string(uri).map_err(sys)?;
            let report = env
                .call_method(
                    activity,
                    jni_str!("documentInfo"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                    &[JValue::from(&text)],
                )
                .and_then(|v| v.l())
                .map_err(sys)?;
            if report.is_null() {
                return Err(Error::System("the document cannot be read".into()));
            }
            let report = env.cast_local::<JString>(report).map_err(sys)?;
            parse_info(uri, &report.to_string())
        })
    }

    pub(super) fn open(uri: &str) -> Result<i32, Error> {
        crate::android::with_activity(|env, activity| {
            let text = env.new_string(uri).map_err(sys)?;
            let fd = env
                .call_method(
                    activity,
                    jni_str!("openDocument"),
                    jni_sig!("(Ljava/lang/String;)I"),
                    &[JValue::from(&text)],
                )
                .and_then(|v| v.i())
                .map_err(sys)?;
            if fd < 0 {
                return Err(Error::System("the document cannot be opened".into()));
            }
            Ok(fd)
        })
    }

    pub(super) fn release() {
        let _ = crate::android::with_activity(|env, activity| {
            env.call_method(activity, jni_str!("closeDocuments"), jni_sig!("()V"), &[])
                .map(|_| ())
                .map_err(sys)
        });
    }

    pub(super) fn keep_awake(on: bool) {
        let _ = crate::android::with_activity(|env, activity| {
            env.call_method(
                activity,
                jni_str!("keepAwake"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(on)],
            )
            .map(|_| ())
            .map_err(sys)
        });
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::{Document, Error};

    const NO: Error = Error::Unsupported("the document picker is Android's");

    pub(super) fn internal_dir() -> Option<std::path::PathBuf> {
        None
    }

    pub(super) fn begin_pick() -> Result<(), Error> {
        Err(NO)
    }
    pub(super) fn take_picked() -> Result<Option<Vec<String>>, Error> {
        Err(NO)
    }
    pub(super) fn describe(_: &str) -> Result<Document, Error> {
        Err(NO)
    }
    pub(super) fn open(_: &str) -> Result<i32, Error> {
        Err(NO)
    }
    pub(super) fn release() {}
    pub(super) fn keep_awake(_: bool) {}
}

#[cfg(test)]
mod tests;
