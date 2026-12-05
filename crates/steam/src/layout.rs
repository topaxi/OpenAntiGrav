//! Steam Input layouts: giving a shortcut native touchscreen support.
//!
//! Steam keeps a non-Steam shortcut's layout at
//! `steamapps/common/Steam Controller Configs/<account>/config/<key>/controller_neptune.vdf`,
//! where `<key>` is the shortcut's name in lowercase with its dots removed, and lists the key in
//! `configset_controller_neptune.vdf` as `"<key>" { "autosave" "1" }`. "Touchscreen Native
//! Support" is the controller action `ts_n` bound in that layout. All of this was read off a Steam
//! Deck where it had been set up by hand (`docs/tools/steam.md`). The layout is made from Valve's
//! own gamepad template, which every Steam install ships, by adding that one binding.

use std::fs;
use std::path::{Path, PathBuf};

/// The binding that is native touchscreen support.
pub const NATIVE_TOUCH: &str = "controller_action ts_n";

/// Marks a layout folder we made, so removing the shortcut removes only ours.
const MARKER: &str = "oag-layout";

const LAYOUT: &str = "controller_neptune.vdf";

/// Steam's own gamepad layout, relative to the install.
const TEMPLATE: &str = "controller_base/templates/controller_neptune_gamepad_joystick.vdf";
const CONFIGSET: &str = "configset_controller_neptune.vdf";

/// The folder name Steam files a shortcut's layout under.
#[must_use]
pub fn key(name: &str) -> String {
    name.to_lowercase().replace('.', "")
}

/// What [`install`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The layout was made from Steam's gamepad template.
    Generated,
    /// The shortcut already has a layout; it was left alone.
    Present,
    /// This Steam has no usable gamepad template.
    NoTemplate,
}

/// The `config` folder under `Steam Controller Configs`.
#[must_use]
pub fn config_dir(install_root: &Path, account: u32) -> PathBuf {
    install_root
        .join("steamapps/common/Steam Controller Configs")
        .join(account.to_string())
        .join("config")
}

/// Gives the shortcut named `name` a layout with native touch, made from Steam's gamepad template.
///
/// An existing layout for `name` is never replaced. Steam Input's folder for the account is made
/// when it is missing.
///
/// # Errors
/// A file cannot be read or written.
pub fn install(install_root: &Path, account: u32, name: &str) -> std::io::Result<Outcome> {
    let config = config_dir(install_root, account);
    let new = key(name);
    let dir = config.join(&new);
    if dir.join(LAYOUT).exists() {
        return Ok(Outcome::Present);
    }
    let Ok(template) = fs::read_to_string(install_root.join(TEMPLATE)) else {
        return Ok(Outcome::NoTemplate);
    };
    let url = dir.join(LAYOUT).display().to_string();
    let Some(text) = generate(&template, &new, &url) else {
        return Ok(Outcome::NoTemplate);
    };
    fs::create_dir_all(&dir)?;
    oag_io::write(dir.join(LAYOUT), text)?;
    fs::write(dir.join(MARKER), "")?;
    list_in_configset(&config.join(CONFIGSET), &new)?;
    Ok(Outcome::Generated)
}

/// Steam's gamepad template with native touch bound, as Steam's autosave names it.
///
/// The template's `switches` group gets an `always_on_action` input holding
/// [`NATIVE_TOUCH`], the way the hand-made layout has it, and the header names the layout as an
/// autosave of `key`. `None` when the template has no `switches` group to add it to.
#[must_use]
pub fn generate(template: &str, key: &str, url: &str) -> Option<String> {
    let text = template.trim_start_matches('\u{feff}');
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split(nl).collect();
    let mode = lines
        .iter()
        .position(|l| l.trim().starts_with("\"mode\"") && l.contains("\"switches\""))?;
    let inputs = lines[mode..]
        .iter()
        .position(|l| l.trim() == "\"inputs\"")?
        + mode;
    if lines.get(inputs + 1)?.trim() != "{" {
        return None;
    }
    let desc = lines
        .iter()
        .position(|l| l.trim().starts_with("\"description\""))?;
    let action = [
        "\"always_on_action\"",
        "{",
        "\t\"activators\"",
        "{",
        "\t\t\"Full_Press\"",
        "{",
        "\t\t\t\"bindings\"",
        "{",
        &format!("\t\t\t\t\"binding\"\t\t\"{NATIVE_TOUCH}, , \""),
        "}",
        "}",
        "}",
        "}",
    ];
    // The braces sit on their own lines at the depth of their key.
    let indent = |l: &str| {
        l.chars()
            .take_while(|c| c.is_whitespace())
            .collect::<String>()
    };
    let base = indent(lines[inputs + 1]);
    let depth = |k: usize| format!("{base}\t{}", "\t".repeat(k));
    let mut block = Vec::new();
    let mut level = 0;
    for piece in action {
        let piece = piece.trim_start_matches('\t').trim_start_matches('\t');
        if piece == "}" {
            level -= 1;
        }
        block.push(format!("{}{}", depth(level), piece.trim_start()));
        if piece == "{" {
            level += 1;
        }
    }
    let header = [
        format!("\t\"progenitor\"\t\t\"default://{key}\""),
        format!("\t\"url\"\t\t\"autosave://{url}\""),
        "\t\"export_type\"\t\t\"unknown\"".to_string(),
    ];
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 20);
    for (i, line) in lines.iter().enumerate() {
        out.push((*line).to_string());
        if i == desc {
            out.extend(header.iter().cloned());
        }
        if i == inputs + 1 {
            out.extend(block.iter().cloned());
        }
    }
    Some(out.join(nl))
}

/// Adds `"<key>" { "autosave" "1" }` to the config set unless it is listed.
fn list_in_configset(path: &Path, key: &str) -> std::io::Result<()> {
    let text =
        fs::read_to_string(path).unwrap_or_else(|_| "\"controller_config\"\n{\n}\n".to_string());
    let quoted = format!("\"{key}\"");
    if text.lines().any(|l| l.trim() == quoted) {
        return Ok(());
    }
    let Some(end) = text.rfind('}') else {
        return Ok(());
    };
    let backup = path.with_extension("vdf.oag-backup");
    if path.exists() && !backup.exists() {
        fs::copy(path, &backup)?;
    }
    let entry = format!("\t{quoted}\n\t{{\n\t\t\"autosave\"\t\t\"1\"\n\t}}\n");
    let mut out = String::with_capacity(text.len() + entry.len());
    out.push_str(&text[..end]);
    out.push_str(&entry);
    out.push_str(&text[end..]);
    oag_io::write(path, out)
}

/// Removes the layout folder of the shortcut named `name` if we made it.
pub fn remove(install_root: &Path, account: u32, name: &str) {
    let dir = config_dir(install_root, account).join(key(name));
    if dir.join(MARKER).exists() {
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests;
