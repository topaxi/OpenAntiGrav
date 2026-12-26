//! Games read where they are, without a copy: the installed release's (in a
//! nightly), documents the player chose to use in place, and the files of a
//! folder they added (`docs/tools/android.md`, "Playing a game where it is").
//!
//! The list and the descriptors come from the activity (`OagActivity`); this
//! module reads its answers. The descriptors are handed to whoever registers
//! them; nothing here knows a game.

use std::io;

use crate::export::Error;

/// Where a shared game comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The installed release, offered to this nightly.
    Release,
    /// A file or folder of the player's, used without copying.
    Document,
}

/// One game read in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    pub origin: Origin,
    /// Files with one group belong together (a game and its patch).
    pub group: String,
    /// The file's name.
    pub name: String,
    /// Its size; `None` when it can no longer be read.
    pub len: Option<u64>,
    /// When it last changed, in milliseconds since the epoch, or 0.
    pub modified_ms: u64,
    /// What [`open`] and [`forget`] know it by.
    pub key: String,
}

/// One entry of the activity's list: `origin`, `group`, `name`, `size` (`-1`
/// when it cannot be read), `modified` and `key`, one a line. The key may hold
/// any character; the name may not hold a newline.
#[must_use]
pub fn parse(entry: &str) -> Option<Shared> {
    let mut lines = entry.splitn(6, '\n');
    let origin = match lines.next()? {
        "release" => Origin::Release,
        "doc" => Origin::Document,
        _ => return None,
    };
    let group = lines.next()?;
    let name = lines.next()?;
    let len = lines.next()?;
    let modified_ms = lines.next()?.parse().unwrap_or(0);
    let key = lines.next()?;
    // A name is one path component: it becomes the end of a path.
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || group.is_empty() {
        return None;
    }
    Some(Shared {
        origin,
        group: group.to_string(),
        name: name.to_string(),
        len: len.parse().ok(),
        modified_ms,
        key: key.to_string(),
    })
}

/// Every game read in place. Asks other apps: not for the frame thread once
/// the game runs.
///
/// # Errors
///
/// [`Error::Unsupported`] off Android.
pub fn list() -> Result<Vec<Shared>, Error> {
    Ok(imp::list()?.iter().filter_map(|e| parse(e)).collect())
}

/// Opens a shared game for reading at any offset.
///
/// # Errors
///
/// It is gone, no longer ours to read, or its provider cannot be read at an
/// offset.
pub fn open(key: &str) -> io::Result<std::fs::File> {
    imp::open(key)
}

/// Uses the picked documents (`uris`, with their `names`) where they are.
///
/// # Errors
///
/// The system would not give the right to read them after a restart.
pub fn use_in_place(uris: &[String], names: &[String]) -> Result<(), Error> {
    imp::use_in_place(uris, names)
}

/// Opens the system's folder picker. Its answer comes from
/// [`crate::documents::take_picked`]: empty when nothing was chosen, else the
/// folder, which is already kept.
///
/// # Errors
///
/// [`Error::Unsupported`] off Android.
pub fn begin_pick_folder() -> Result<(), Error> {
    imp::begin_pick_folder()
}

/// Takes a game off the list; its file is not touched.
///
/// # Errors
///
/// [`Error::Unsupported`] off Android.
pub fn forget(key: &str) -> Result<(), Error> {
    imp::forget(key)
}

#[cfg(target_os = "android")]
mod imp {
    use super::Error;
    use jni::objects::{JObjectArray, JString, JValue};
    use jni::{jni_sig, jni_str};
    use std::io;
    use std::os::fd::{FromRawFd, OwnedFd};

    fn sys(e: jni::errors::Error) -> Error {
        Error::System(e.to_string())
    }

    pub(super) fn list() -> Result<Vec<String>, Error> {
        crate::android::with_activity(|env, activity| {
            let answer = env
                .call_method(
                    activity,
                    jni_str!("sharedGames"),
                    jni_sig!("()[Ljava/lang/String;"),
                    &[],
                )
                .and_then(|v| v.l())
                .map_err(sys)?;
            let array = env
                .cast_local::<JObjectArray<JString>>(answer)
                .map_err(sys)?;
            let mut out = Vec::new();
            for i in 0..array.len(env).map_err(sys)? {
                let item = array.get_element(env, i).map_err(sys)?;
                out.push(item.to_string());
            }
            Ok(out)
        })
    }

    #[allow(unsafe_code)] // taking ownership of a descriptor Java detached
    pub(super) fn open(key: &str) -> io::Result<std::fs::File> {
        let fd = crate::android::with_activity(|env, activity| {
            let text = env.new_string(key).map_err(sys)?;
            env.call_method(
                activity,
                jni_str!("openShared"),
                jni_sig!("(Ljava/lang/String;)I"),
                &[JValue::from(&text)],
            )
            .and_then(|v| v.i())
            .map_err(sys)
        })
        .map_err(io::Error::other)?;
        if fd < 0 {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "the shared game cannot be opened",
            ));
        }
        // SAFETY: `openShared` detached this descriptor for us, so nothing else
        // closes it.
        Ok(std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) }))
    }

    pub(super) fn use_in_place(uris: &[String], names: &[String]) -> Result<(), Error> {
        crate::android::with_activity(|env, activity| {
            let string = env.find_class(jni_str!("java/lang/String")).map_err(sys)?;
            let mut arrays = Vec::new();
            for list in [uris, names] {
                let len = i32::try_from(list.len()).map_err(|e| Error::System(e.to_string()))?;
                let empty = env.new_string("").map_err(sys)?;
                let array = env.new_object_array(len, &string, &empty).map_err(sys)?;
                for (i, text) in list.iter().enumerate() {
                    let text = env.new_string(text).map_err(sys)?;
                    array.set_element(env, i, &text).map_err(sys)?;
                }
                arrays.push(array);
            }
            let kept = env
                .call_method(
                    activity,
                    jni_str!("useInPlace"),
                    jni_sig!("([Ljava/lang/String;[Ljava/lang/String;)Z"),
                    &[JValue::from(&arrays[0]), JValue::from(&arrays[1])],
                )
                .and_then(|v| v.z())
                .map_err(sys)?;
            if kept {
                Ok(())
            } else {
                Err(Error::System("the system will not keep the right".into()))
            }
        })
    }

    pub(super) fn begin_pick_folder() -> Result<(), Error> {
        crate::android::with_activity(|env, activity| {
            env.call_method(activity, jni_str!("pickGamesFolder"), jni_sig!("()V"), &[])
                .map(|_| ())
                .map_err(sys)
        })
    }

    pub(super) fn forget(key: &str) -> Result<(), Error> {
        crate::android::with_activity(|env, activity| {
            let text = env.new_string(key).map_err(sys)?;
            env.call_method(
                activity,
                jni_str!("forgetShared"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::from(&text)],
            )
            .map(|_| ())
            .map_err(sys)
        })
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::Error;
    use std::io;

    const NO: Error = Error::Unsupported("shared games are Android's");

    pub(super) fn list() -> Result<Vec<String>, Error> {
        Err(NO)
    }
    pub(super) fn open(_: &str) -> io::Result<std::fs::File> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub(super) fn use_in_place(_: &[String], _: &[String]) -> Result<(), Error> {
        Err(NO)
    }
    pub(super) fn begin_pick_folder() -> Result<(), Error> {
        Err(NO)
    }
    pub(super) fn forget(_: &str) -> Result<(), Error> {
        Err(NO)
    }
}

#[cfg(test)]
mod tests {
    use super::{Origin, parse};

    #[test]
    fn an_entry_reads_back_and_a_gone_one_has_no_size() {
        let got = parse("release\nrelease\npulse.chd\n42\n7\nrelease:pulse.chd").unwrap();
        assert_eq!(got.origin, Origin::Release);
        assert_eq!((got.len, got.modified_ms), (Some(42), 7));
        assert_eq!(got.key, "release:pulse.chd");
        let gone = parse("doc\nab\ngame.iso\n-1\n0\ndoc:content://x/a%0Ab").unwrap();
        assert_eq!(gone.len, None);
        assert_eq!(gone.origin, Origin::Document);
    }

    #[test]
    fn a_name_that_is_not_one_path_component_is_dropped() {
        for name in ["..", ".", "", "a/b"] {
            assert_eq!(parse(&format!("doc\ng\n{name}\n1\n0\nk")), None, "{name:?}");
        }
        assert_eq!(parse("doc\n\nx.iso\n1\n0\nk"), None);
        assert_eq!(parse("other\ng\nx.iso\n1\n0\nk"), None);
        assert_eq!(parse("doc\ng\nx.iso"), None);
    }
}
