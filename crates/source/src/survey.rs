//! What a folder of disc images holds, read as little as possible: which console and serial
//! each one is, and so which title. For a console port's launcher, which has no archive open
//! and no time to mount every image (`docs/ui/launcher.md`, "A port's own rows").

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use oag_disc::{DiscImage, Platform};
use oag_title::Title;

use crate::title::{by_serial, open_source};

/// One image and what it is.
#[derive(Debug, Clone)]
pub struct Found {
    /// The file.
    pub path: PathBuf,
    /// The console, [`Platform::Unknown`] where the image did not say.
    pub platform: Platform,
    /// The serial, where the image names one.
    pub serial: Option<String>,
    /// The title it is, else why it did not open.
    ///
    /// A title read off a listed serial has not been opened: a damaged image can still refuse
    /// to start, and the launcher says so on that row then.
    pub title: Result<&'static Title, String>,
}

/// A folder's images.
#[derive(Debug, Clone, Default)]
pub struct Survey {
    /// The disc images, by path.
    pub found: Vec<Found>,
    /// CSO images, which this engine does not read: counted so a caller can say so.
    pub compressed: usize,
}

/// What a file is, by its first bytes.
enum Kind {
    Image,
    Compressed,
    Other,
}

fn kind(path: &Path) -> io::Result<Kind> {
    let mut file = File::open(path)?;
    let mut head = [0; 8];
    let read = file.read(&mut head)?;
    if head[..read].starts_with(b"CISO") {
        return Ok(Kind::Compressed);
    }
    if head[..read].starts_with(b"MComprHD") {
        return Ok(Kind::Image);
    }
    // The first volume descriptor of an ISO 9660 image.
    let mut magic = [0; 5];
    file.seek(SeekFrom::Start(0x8001))?;
    if file.read_exact(&mut magic).is_ok() && &magic == b"CD001" {
        return Ok(Kind::Image);
    }
    Ok(Kind::Other)
}

/// The disc image at `path`: its volume's directory tree and identity file, then the title the
/// serial is listed for. Only an image with no listed serial has its archives opened.
#[must_use]
pub fn image(path: &Path) -> Found {
    let source = path.to_string_lossy().into_owned();
    let info = DiscImage::open(path).and_then(|mut disc| disc.identify());
    let (platform, serial) = match &info {
        Ok(info) => (info.platform, info.serial.clone()),
        Err(_) => (Platform::Unknown, None),
    };
    let title = match serial.as_deref().and_then(by_serial) {
        Some(title) => Ok(title),
        None => open_source(&source, Vec::new(), Vec::new())
            .map(|opened| opened.title)
            .map_err(|error| format!("{error:#}")),
    };
    Found {
        path: path.to_path_buf(),
        platform,
        serial,
        title,
    }
}

/// The disc images of `dir` and of the folders in it, hidden names skipped. Other files are
/// passed over, and a folder that will not list is empty.
#[must_use]
pub fn folder(dir: &Path) -> Survey {
    let mut files = Vec::new();
    list(dir, 1, &mut files);
    files.sort();
    let mut survey = Survey::default();
    for path in files {
        match kind(&path) {
            Ok(Kind::Image) => survey.found.push(image(&path)),
            Ok(Kind::Compressed) => survey.compressed += 1,
            Ok(Kind::Other) => {}
            Err(error) => log::warn!("{}: {error}", path.display()),
        }
    }
    survey
}

fn list(dir: &Path, deeper: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        // `is_dir` follows a link, which `file_type` does not.
        if path.is_dir() {
            if deeper > 0 {
                list(&path, deeper - 1, out);
            }
        } else {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compressed_image_is_counted_and_other_files_passed_over() {
        let dir = oag_testdata::scratch::dir("survey-kinds");
        std::fs::write(dir.path().join("game.cso"), b"CISO\0\0\0\0").expect("writes");
        std::fs::write(dir.path().join("notes.txt"), b"not an image").expect("writes");
        std::fs::write(dir.path().join(".hidden.cso"), b"CISO\0\0\0\0").expect("writes");
        std::fs::create_dir(dir.path().join("sub")).expect("a folder");
        std::fs::write(dir.path().join("sub/other.cso"), b"CISO").expect("writes");

        let survey = folder(dir.path());

        assert_eq!(survey.compressed, 2);
        assert!(survey.found.is_empty(), "{:?}", survey.found);
    }
}
