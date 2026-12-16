//! Where the caches this project derives from a player's own files live.

use std::path::Path;

/// The default decoded-audio directory: `data/cache/audio` in a repository
/// checkout, and `<cache dir>/oag/audio` anywhere else - see [`cache_dir_named`]
/// for how the two are told apart. Holds PCM decoded out of ATRAC3+; deleting it
/// is always safe. See `docs/architecture/adr/0019-atrac3plus-out-of-process.md`.
#[must_use]
pub fn default_audio_cache_dir() -> std::path::PathBuf {
    cache_dir_named("audio")
}

/// The default custom-track survey directory: `data/cache/custom-tracks` in a
/// repository checkout, and `<cache dir>/oag/custom-tracks` anywhere else. Holds
/// what reading each track file said, keyed by path and modification time;
/// deleting it only costs the next survey a re-read.
#[must_use]
pub fn default_custom_tracks_cache_dir() -> std::path::PathBuf {
    cache_dir_named("custom-tracks")
}

/// The default directory of mods received from LAN hosts: `data/cache/received-mods` in a
/// repository checkout, and `<cache dir>/oag/received-mods` anywhere else. No mod search
/// reads it; deleting it only costs the next join another transfer.
#[must_use]
pub fn default_received_mods_cache_dir() -> std::path::PathBuf {
    cache_dir_named("received-mods")
}

/// The default unpacked-DLC directory: `data/cache/dlc` in a repository
/// checkout, and `<cache dir>/oag/dlc` anywhere else.
///
/// A sibling rather than the same directory: what lands here
/// is `PACKn.edat` copied out of a downloaded zip, which is derived from a file
/// the player already has and is therefore always safe to delete. Keeping it
/// out of the audio directory means clearing one cache never costs
/// the others - and, unlike the audio, nothing here is decoded, so a stale
/// entry is cheap to spot: it is a byte copy or it is wrong.
///
/// See `crate::dlc_cache`.
#[must_use]
pub fn default_dlc_cache_dir() -> std::path::PathBuf {
    cache_dir_named("dlc")
}

/// The default ASTC texture directory: `data/cache/textures` in a repository
/// checkout, and `<cache dir>/oag/textures` anywhere else. Holds the opt-in ASTC
/// re-encode of a disc's BC textures (`oag_mesh::mesh_render::astc`), one file
/// per texture keyed by its content and the encoder settings; deleting it only
/// costs the encodes again.
#[must_use]
pub fn default_texture_cache_dir() -> std::path::PathBuf {
    cache_dir_named("textures")
}

/// The default driver pipeline cache directory: `data/cache/pipelines` in a repository
/// checkout, and `<cache dir>/oag/pipelines` anywhere else. One file per adapter
/// (`oag_gpu::driver_cache`); deleting it only costs the next race its compiles.
#[must_use]
pub fn default_pipeline_cache_dir() -> std::path::PathBuf {
    cache_dir_named("pipelines")
}

/// The default `.vpk` seek index directory: `data/cache/vpk` in a repository
/// checkout, and `<cache dir>/oag/vpk` anywhere else. Holds the seek indexes of
/// compressed `.vpk` files (`oag_disc::vpk`), tens of megabytes; deleting it only
/// costs the next start the indexing again.
#[must_use]
pub fn default_vpk_cache_dir() -> std::path::PathBuf {
    cache_dir_named("vpk")
}

/// `data/cache/<what>` in a checkout, `<cache dir>/oag/<what>` anywhere else.
///
/// A checkout is a folder with a `justfile` and a `data/` directory, or one
/// where `data/cache` already exists (a cache an earlier version put there is
/// kept, not orphaned). A player who only made `data/images/` to drop a disc
/// in is not a checkout: their cache goes to the user cache directory rather
/// than beside their own folders, which a read-only mount would also refuse.
fn cache_dir_named(what: &str) -> std::path::PathBuf {
    let checkout = Path::new("data/cache").join(what);
    if is_checkout(
        Path::new("data/cache").is_dir(),
        Path::new("data").is_dir(),
        Path::new("justfile").is_file(),
    ) {
        return checkout;
    }
    dirs::cache_dir().map_or_else(|| checkout, |cache| cache.join("oag").join(what))
}

fn is_checkout(has_cache: bool, has_data: bool, has_justfile: bool) -> bool {
    has_cache || (has_data && has_justfile)
}

#[cfg(test)]
mod tests {
    use super::is_checkout;

    #[test]
    fn a_players_data_images_folder_alone_is_not_a_checkout() {
        assert!(!is_checkout(false, true, false));
    }

    #[test]
    fn a_repository_with_data_and_an_old_cache_are_checkouts() {
        assert!(is_checkout(false, true, true));
        assert!(is_checkout(true, true, false));
    }
}
