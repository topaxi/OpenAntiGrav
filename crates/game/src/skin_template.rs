//! `--skin-template`: a team's own hull textures written as the picture a player skin is
//! (`docs/gameplay/player-skins.md`, "A starting picture").

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use oag_mesh::mesh;

/// Writes `team`'s template to `out`, or `<team>-skin.png` in the working folder, and returns
/// where. The hull is read from `source` and its packs; the picture is the player's own disc's
/// paint and goes nowhere but their folder.
///
/// # Errors
///
/// The source will not open, its title takes no player skins, the team has no hull, or the file
/// cannot be written.
pub fn write(source: &str, dlc: &[PathBuf], team: &str, out: Option<&Path>) -> Result<PathBuf> {
    // Off the calling thread: it mounts the disc and builds a hull.
    oag_thread::on_big_stack("skin-template", || -> Result<PathBuf> {
        let scan =
            oag_source::dlc::packs_from_defaults(dlc, &oag_source::cache::default_dlc_cache_dir());
        for problem in scan.problems {
            log::warn!("{problem}");
        }
        let opened = oag_source::title::open_source(source, scan.pulse, scan.pure)?;
        let title = opened.title;
        let mut archives = opened.archives;
        let skins = title
            .race
            .player_skins
            .with_context(|| format!("{} takes no player skins", title.name))?;
        let entry = title.race.ships_for(team).hull_entry_name(team, None, None);
        let blob = archives
            .read_name(&entry)
            .with_context(|| format!("no hull for team {team} ({entry})"))?;
        let external = oag_livery::entry::ps2_texture_set(&mut archives, &entry);
        let hull = mesh::build_with_textures(&entry, &blob, external.as_ref())
            .with_context(|| format!("building {entry}"))?;
        let picture = oag_livery::user_skin::template(&hull, skins, team)
            .with_context(|| format!("{entry} has no textures a skin replaces"))?;
        let path = out.map_or_else(
            || PathBuf::from(format!("{team}-skin.png")),
            Path::to_path_buf,
        );
        let png = oag_texture::png::encode_rgba(picture.width, picture.height, &picture.rgba);
        oag_io::write(&path, &png).with_context(|| format!("writing {}", path.display()))?;
        // An example to fill in, never over one already written.
        let beside = oag_livery::user_skin::info_file(&path);
        if !beside.exists() {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let example = oag_livery::user_skin::info::example(&name, team);
            oag_io::write(&beside, example.as_bytes())
                .with_context(|| format!("writing {}", beside.display()))?;
        }
        Ok(path)
    })
    .context("starting the skin-template thread")?
}
