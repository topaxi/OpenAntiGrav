//! The system's own file window, and the folder window: what ADD A GAME and OPEN GAMES FOLDER
//! ask of the desktop. Both block, so both are called from a worker.

use std::path::{Path, PathBuf};

/// How a file window ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Picked {
    /// The player chose these files.
    Files(Vec<PathBuf>),
    /// The player chose these documents, named by links to them (the phone's picker): to be
    /// copied, never moved.
    Documents(Vec<PathBuf>),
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
    let links = picked_links();
    if documents::begin_pick().is_err() {
        return Picked::Unavailable;
    }
    let picked = await_documents(
        documents::take_picked,
        |uri| documents::open(uri, &links).map(|(_, link)| link),
        || std::thread::sleep(std::time::Duration::from_millis(100)),
    );
    if !matches!(picked, Picked::Documents(_)) {
        documents::release(&links);
    }
    picked
}

#[cfg(any(target_os = "ios", target_arch = "wasm32"))]
#[must_use]
pub fn pick_files(_title: &str) -> Picked {
    Picked::Unavailable
}

/// Where the picked documents' links live: never in the games folder.
#[must_use]
pub fn picked_links() -> PathBuf {
    oag_mobile::documents::link_dir(
        &dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("cache"))
            .join("oag")
            .join("picked"),
    )
}

/// Waits for the phone's picker and opens what it returns: `poll` says `None` while the picker is
/// open, `open` makes one document readable as a path. A document that will not open stops the lot.
pub fn await_documents(
    mut poll: impl FnMut() -> Result<Option<Vec<String>>, oag_mobile::export::Error>,
    open: impl Fn(&str) -> Result<PathBuf, oag_mobile::export::Error>,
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
    let mut links = Vec::new();
    for uri in &uris {
        match open(uri) {
            Ok(link) => links.push(link),
            Err(error) => return Picked::Failed(error.to_string()),
        }
    }
    Picked::Documents(links)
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

    #[test]
    fn the_picker_is_waited_for_and_each_document_opened() {
        let mut answers = vec![
            Ok(None),
            Ok(None),
            Ok(Some(vec!["u1".to_string(), "u2".to_string()])),
        ]
        .into_iter();
        let mut waits = 0;
        let picked = await_documents(
            || answers.next().expect("polled once per answer"),
            |uri| Ok(PathBuf::from(format!("links/{uri}"))),
            || waits += 1,
        );
        assert_eq!(waits, 2);
        assert_eq!(
            picked,
            Picked::Documents(vec![PathBuf::from("links/u1"), PathBuf::from("links/u2")])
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
                    Err(Error::System("the document cannot be opened".into()))
                } else {
                    Ok(PathBuf::from(uri))
                }
            },
            || {},
        );
        assert!(matches!(picked, Picked::Failed(why) if why.contains("cannot be opened")));
    }
}
