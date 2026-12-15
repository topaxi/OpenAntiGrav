//! Files the player picks in Android's own document picker (`docs/tools/android.md`, "Adding a
//! game").
//!
//! A picked document is a `content://` URI, not a file: the app has no path to it, and a
//! descriptor opened for it cannot be reopened by path (the shared storage refuses, measured on
//! the S21). The picker is the Storage Access Framework's `ACTION_OPEN_DOCUMENT`, which needs no
//! storage permission; its result reaches the app through the one Java class in the APK
//! (`OagActivity`), which this module polls. A document is read as a stream, a chunk at a time
//! through that class's `InputStream`, so a multi-gigabyte game is never in memory, and the add
//! flow treats it as any other `oag_install::Source`.
//!
//! The decisions (parsing what the activity reports) are pure and tested here; the calls into the
//! activity are `imp` and run on a phone only.

use std::io::{self, Read};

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

/// Why a picked document cannot be used, in the four ways a player can act on. The system's own
/// words go to the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// It would not open: gone, or no longer ours to read.
    Open,
    /// It opened, then stopped before its end.
    Read,
    /// The system would not say what it is.
    Describe,
    /// Its provider does not say how big it is.
    Size,
}

impl Trouble {
    /// The id of the sentence that tells the player.
    #[must_use]
    pub const fn string_id(self) -> &'static str {
        match self {
            Self::Open => "OAG_ADD_FILE_WONT_OPEN",
            Self::Read => "OAG_ADD_FILE_CUT_SHORT",
            Self::Describe => "OAG_ADD_FILE_UNREADABLE",
            Self::Size => "OAG_ADD_FILE_NO_SIZE",
        }
    }
}

/// Whether this build has a document picker: Android only.
#[must_use]
pub const fn available() -> bool {
    cfg!(target_os = "android")
}

/// What the activity reports for a document: `name`, a newline, `size` (`-1` when the provider
/// would not say, which makes the document unusable: a copy checks the length it wrote).
///
/// # Errors
///
/// [`Trouble::Describe`] for a report that is not that shape, [`Trouble::Size`] for no size.
pub fn parse_info(uri: &str, report: &str) -> Result<Document, Trouble> {
    let (name, size) = report.rsplit_once('\n').ok_or(Trouble::Describe)?;
    let len = size.trim().parse().map_err(|_| Trouble::Size)?;
    Ok(Document {
        uri: uri.to_string(),
        name: name.to_string(),
        len,
    })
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

/// What a picked document is: its name and size.
///
/// # Errors
///
/// The document is gone or unreadable, or the provider would not say its size.
pub fn describe(uri: &str) -> Result<Document, Trouble> {
    match imp::describe(uri) {
        Ok(report) => parse_info(uri, &report),
        Err(why) => {
            log::warn!("a picked document would not describe itself: {why}");
            Err(Trouble::Describe)
        }
    }
}

/// The most one read asks of the activity: a Java array is made for each.
const CHUNK: usize = 1 << 20;

/// An open document, read as a stream. Dropping it closes it.
#[derive(Debug)]
pub struct DocumentReader {
    id: i32,
}

/// Opens `uri` for reading.
///
/// # Errors
///
/// The document is gone, or the provider would not open it.
pub fn open_reader(uri: &str) -> Result<DocumentReader, Trouble> {
    imp::open(uri)
        .map(|id| DocumentReader { id })
        .map_err(|why| {
            log::warn!("a picked document would not open: {why}");
            Trouble::Open
        })
}

impl Read for DocumentReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let ask = buf.len().min(CHUNK);
        if ask == 0 {
            return Ok(0);
        }
        imp::read(self.id, &mut buf[..ask])
    }
}

impl Drop for DocumentReader {
    fn drop(&mut self) {
        imp::close(self.id);
    }
}

/// Closes every document still open: a safety net for the end of an add.
pub fn release() {
    imp::release();
}

/// Keeps the screen on while a long copy runs.
pub fn keep_awake(on: bool) {
    imp::keep_awake(on);
}

#[cfg(target_os = "android")]
mod imp {
    use super::Error;
    use jni::objects::{JByteArray, JObjectArray, JString, JValue};
    use jni::{jni_sig, jni_str};
    use std::io;

    fn sys(e: jni::errors::Error) -> Error {
        Error::System(e.to_string())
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

    pub(super) fn describe(uri: &str) -> Result<String, Error> {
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
            Ok(report.to_string())
        })
    }

    pub(super) fn open(uri: &str) -> Result<i32, Error> {
        crate::android::with_activity(|env, activity| {
            let text = env.new_string(uri).map_err(sys)?;
            let id = env
                .call_method(
                    activity,
                    jni_str!("openDocument"),
                    jni_sig!("(Ljava/lang/String;)I"),
                    &[JValue::from(&text)],
                )
                .and_then(|v| v.i())
                .map_err(sys)?;
            if id < 0 {
                return Err(Error::System("the document cannot be opened".into()));
            }
            Ok(id)
        })
    }

    pub(super) fn read(id: i32, buf: &mut [u8]) -> io::Result<usize> {
        let max = i32::try_from(buf.len()).unwrap_or(i32::MAX);
        let read = crate::android::with_activity(|env, activity| {
            let chunk = env
                .call_method(
                    activity,
                    jni_str!("readDocument"),
                    jni_sig!("(II)[B"),
                    &[JValue::Int(id), JValue::Int(max)],
                )
                .and_then(|v| v.l());
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(e) => return Err(sys(e)),
            };
            if chunk.is_null() {
                return Ok(0);
            }
            let array = env.cast_local::<JByteArray>(chunk).map_err(sys)?;
            let len = array.len(env).map_err(sys)?.min(buf.len());
            let mut bytes = vec![0i8; len];
            array.get_region(env, 0, &mut bytes).map_err(sys)?;
            for (to, from) in buf.iter_mut().zip(&bytes) {
                *to = from.cast_unsigned();
            }
            Ok(len)
        });
        read.map_err(io::Error::other)
    }

    pub(super) fn close(id: i32) {
        let _ = crate::android::with_activity(|env, activity| {
            env.call_method(
                activity,
                jni_str!("closeDocument"),
                jni_sig!("(I)V"),
                &[JValue::Int(id)],
            )
            .map(|_| ())
            .map_err(sys)
        });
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
    use super::Error;
    use std::io;

    const NO: Error = Error::Unsupported("the document picker is Android's");

    pub(super) fn begin_pick() -> Result<(), Error> {
        Err(NO)
    }
    pub(super) fn take_picked() -> Result<Option<Vec<String>>, Error> {
        Err(NO)
    }
    pub(super) fn describe(_: &str) -> Result<String, Error> {
        Err(NO)
    }
    pub(super) fn open(_: &str) -> Result<i32, Error> {
        Err(NO)
    }
    pub(super) fn read(_: i32, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the document picker is Android's"))
    }
    pub(super) fn close(_: i32) {}
    pub(super) fn release() {}
    pub(super) fn keep_awake(_: bool) {}
}

#[cfg(test)]
mod tests;
