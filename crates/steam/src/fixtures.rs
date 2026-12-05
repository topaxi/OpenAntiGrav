//! Byte-built `shortcuts.vdf` files in the two spellings Steam has written.
//!
//! Laid out as the documented format (type byte, key, payload). None was
//! exported from a live Steam client.

pub(crate) fn text(out: &mut Vec<u8>, key: &str, value: &str) {
    out.push(0x01);
    out.extend(key.as_bytes());
    out.push(0);
    out.extend(value.as_bytes());
    out.push(0);
}

pub(crate) fn int(out: &mut Vec<u8>, key: &str, value: u32) {
    out.push(0x02);
    out.extend(key.as_bytes());
    out.push(0);
    out.extend(value.to_le_bytes());
}

/// One entry. `modern` spells keys as current Steam does (`AppName`), else as
/// 2018 Steam did (`appname`, no `FlatpakAppID`).
pub(crate) fn entry(
    index: usize,
    appid: u32,
    name: &str,
    exe: &str,
    options: &str,
    modern: bool,
) -> Vec<u8> {
    let mut b = vec![0x00];
    b.extend(index.to_string().as_bytes());
    b.push(0);
    let k = |modern_key: &'static str, old: &'static str| if modern { modern_key } else { old };
    int(&mut b, "appid", appid);
    text(&mut b, k("AppName", "appname"), name);
    text(&mut b, k("Exe", "exe"), exe);
    text(&mut b, k("StartDir", "StartDir"), "\"/home/deck\"");
    text(&mut b, "icon", "");
    text(&mut b, "ShortcutPath", "");
    text(&mut b, "LaunchOptions", options);
    int(&mut b, "IsHidden", 0);
    int(&mut b, "AllowDesktopConfig", 1);
    int(&mut b, "AllowOverlay", 1);
    int(&mut b, "OpenVR", 0);
    int(&mut b, "Devkit", 0);
    text(&mut b, "DevkitGameID", "");
    int(&mut b, "LastPlayTime", 1_700_000_000);
    if modern {
        text(&mut b, "FlatpakAppID", "");
    }
    b.push(0x00);
    b.extend(b"tags\0");
    text(&mut b, "0", "favorite");
    b.push(0x08);
    b.push(0x08);
    b
}

pub(crate) fn file(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0x00];
    b.extend(b"shortcuts\0");
    for e in entries {
        b.extend(e);
    }
    b.extend([0x08, 0x08]);
    b
}

/// Someone else's two shortcuts, one in each spelling.
pub(crate) fn unrelated() -> Vec<Vec<u8>> {
    vec![
        entry(0, 0x8123_4567, "Celeste", "\"/games/celeste\"", "", false),
        entry(
            1,
            0xC0FF_EE01,
            "Emulator",
            "\"/usr/bin/emu\"",
            "--fullscreen",
            true,
        ),
    ]
}
