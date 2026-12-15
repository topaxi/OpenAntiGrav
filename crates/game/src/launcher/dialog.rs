//! The system's own file window, and the folder window: what ADD A GAME and OPEN GAMES FOLDER
//! ask of the desktop. Both block, so both are called from a worker.

use std::path::{Path, PathBuf};

use oag_mobile::documents::Document;

/// How a file window ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Picked {
    /// The player chose these files.
    Files(Vec<PathBuf>),
    /// The player chose these documents (the phone's picker): to be read as streams and
    /// copied, never moved.
    Documents(Vec<Document>),
    /// The documents chosen could not be opened, in words.
    Failed(String),
    /// The player closed it.
    Nothing,
    /// There is no file window on this system.
    Unavailable,
}

/// The file window, asking for game files. Several may be chosen: Omega is two.
///
/// On Linux a closed window and a missing desktop portal both return nothing; one that returns
/// within [`TOO_FAST`] was never shown, and says so.
#[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
#[must_use]
pub fn pick_files(title: &str) -> Picked {
    let started = std::time::Instant::now();
    let chosen = pollster::block_on(
        rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter("Game files", &["chd", "iso", "vpk", "zip", "pkg"])
            .pick_files(),
    );
    match chosen {
        Some(files) if !files.is_empty() => {
            Picked::Files(files.iter().map(|f| f.path().to_path_buf()).collect())
        }
        _ if cfg!(target_os = "linux") && started.elapsed() < TOO_FAST => Picked::Unavailable,
        _ => Picked::Nothing,
    }
}

/// No hand closes a window this fast.
#[cfg(not(any(target_os = "android", target_os = "ios", target_arch = "wasm32")))]
const TOO_FAST: std::time::Duration = std::time::Duration::from_millis(200);

#[cfg(target_os = "android")]
#[must_use]
pub fn pick_files(_title: &str) -> Picked {
    use oag_mobile::documents;
    if documents::begin_pick().is_err() {
        return Picked::Unavailable;
    }
    await_documents(documents::take_picked, documents::describe, || {
        std::thread::sleep(std::time::Duration::from_millis(100))
    })
}

#[cfg(any(target_os = "ios", target_arch = "wasm32"))]
#[must_use]
pub fn pick_files(_title: &str) -> Picked {
    Picked::Unavailable
}

/// Waits for the phone's picker and asks what each chosen document is: `poll` says `None` while
/// the picker is open. A document the system will not describe (gone, or with no size) stops the
/// lot.
pub fn await_documents(
    mut poll: impl FnMut() -> Result<Option<Vec<String>>, oag_mobile::export::Error>,
    describe: impl Fn(&str) -> Result<Document, oag_mobile::export::Error>,
    mut wait: impl FnMut(),
) -> Picked {
    let uris = loop {
        match poll() {
            Ok(Some(uris)) => break uris,
            Ok(None) => wait(),
            Err(_) => return Picked::Unavailable,
        }
    };
    if uris.is_empty() {
        return Picked::Nothing;
    }
    let mut documents = Vec::new();
    for uri in &uris {
        match describe(uri) {
            Ok(document) => documents.push(document),
            Err(error) => return Picked::Failed(oag_mobile::documents::reason(&error)),
        }
    }
    Picked::Documents(documents)
}

/// Makes `folder` and shows it in the system's file manager. `false` when it could not.
#[must_use]
pub fn open_folder(folder: &Path) -> bool {
    if std::fs::create_dir_all(folder).is_err() {
        return false;
    }
    let opener = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(folder)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|mut child| {
            // Reaped on a thread of its own: an opener may stay up for a while.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_mobile::export::Error;

    fn document(uri: &str) -> Document {
        Document {
            uri: uri.to_string(),
            name: format!("{uri}.chd"),
            len: 10,
        }
    }

    #[test]
    fn the_picker_is_waited_for_and_each_document_described() {
        let mut answers = vec![
            Ok(None),
            Ok(None),
            Ok(Some(vec!["u1".to_string(), "u2".to_string()])),
        ]
        .into_iter();
        let mut waits = 0;
        let picked = await_documents(
            || answers.next().expect("polled once per answer"),
            |uri| Ok(document(uri)),
            || waits += 1,
        );
        assert_eq!(waits, 2);
        assert_eq!(
            picked,
            Picked::Documents(vec![document("u1"), document("u2")])
        );
    }

    #[test]
    fn a_closed_picker_is_nothing_and_a_missing_one_is_unavailable() {
        assert_eq!(
            await_documents(|| Ok(Some(Vec::new())), |_| unreachable!(), || {}),
            Picked::Nothing
        );
        assert_eq!(
            await_documents(
                || Err(Error::Unsupported("no picker")),
                |_| unreachable!(),
                || {}
            ),
            Picked::Unavailable
        );
    }

    #[test]
    fn one_document_that_is_gone_fails_the_pick() {
        let picked = await_documents(
            || Ok(Some(vec!["a".to_string(), "gone".to_string()])),
            |uri| {
                if uri == "gone" {
                    Err(Error::System("the document cannot be read".into()))
                } else {
                    Ok(document(uri))
                }
            },
            || {},
        );
        assert!(matches!(picked, Picked::Failed(why) if why.contains("cannot be read")));
    }
}
