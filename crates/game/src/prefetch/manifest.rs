//! Which cache files belong to which source.
//!
//! The audio cache is keyed by content and shared across every disc, so the
//! directory alone cannot say what a given image needs. A prefetch knows: it
//! walked the source. This is what it leaves behind, one text file per source
//! under `<cache root>/manifests/`, so `scripts/push-game-data.sh` can copy
//! exactly one image's sounds to a phone or a Deck.
//!
//! The format is one cache-root-relative path per line (`audio/<file>`),
//! sorted, after a comment line naming the source. Only files that exist are
//! listed, so a manifest never promises what a failed conversion did not write.

use std::path::{Path, PathBuf};

/// What the walk found a source to own, whether or not it was already cached.
#[derive(Debug, Default)]
pub(super) struct Owned {
    /// Where each ATRAC3+ stream's PCM lives in the audio cache.
    pub sound_files: Vec<PathBuf>,
}

/// The manifest's own path: `<cache root>/manifests/<source file name>.txt`,
/// the cache root being the audio cache's parent.
pub(super) fn path(audio: &Path, source: &str) -> Option<PathBuf> {
    let image = source.split(':').next().unwrap_or(source);
    let name = Path::new(image).file_name()?.to_string_lossy().into_owned();
    Some(
        audio
            .parent()?
            .join("manifests")
            .join(format!("{name}.txt")),
    )
}

/// The lines a manifest holds, for the files that exist now.
pub(super) fn lines(owned: &Owned) -> Vec<String> {
    let mut lines: Vec<String> = owned
        .sound_files
        .iter()
        .filter(|file| file.is_file())
        .filter_map(|file| file.file_name())
        .map(|name| format!("audio/{}", name.to_string_lossy()))
        .collect();
    lines.sort();
    lines.dedup();
    lines
}

/// Writes the manifest, replacing any earlier one for the same source.
pub(super) fn write(audio: &Path, source: &str, owned: &Owned) -> std::io::Result<Option<PathBuf>> {
    let Some(path) = path(audio, source) else {
        return Ok(None);
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = format!("# oag cache manifest: {source}\n");
    for line in lines(owned) {
        text.push_str(&line);
        text.push('\n');
    }
    std::fs::write(&path, text)?;
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_lists_the_files_this_source_owns_and_no_others() {
        let root = oag_testdata::scratch::dir("manifest");
        let audio = root.join("audio");
        std::fs::create_dir_all(&audio).unwrap();
        std::fs::write(audio.join("k1-2ch-44100hz.s16le"), b"x").unwrap();
        std::fs::write(audio.join("other-2ch-44100hz.s16le"), b"x").unwrap();
        let owned = Owned {
            sound_files: vec![audio.join("k1-2ch-44100hz.s16le"), audio.join("gone.s16le")],
        };
        // `other` belongs to another source and `gone.s16le` was planned but
        // never written.
        assert_eq!(lines(&owned), ["audio/k1-2ch-44100hz.s16le"]);
        let written = write(&audio, "data/images/pulse-psp-eu.chd:PSP_GAME/x", &owned)
            .unwrap()
            .unwrap();
        assert!(written.ends_with("manifests/pulse-psp-eu.chd.txt"));
        let text = std::fs::read_to_string(&written).unwrap();
        assert!(text.contains("audio/k1-2ch-44100hz.s16le\n"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
