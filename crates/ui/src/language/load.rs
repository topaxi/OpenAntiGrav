//! Which languages a source offers, and the one a boot reads its text in.
//!
//! Read off the title's archives rather than off a boot, because a race needs
//! the string table too and does not go through the boot path.

use oag_pulse as pulse;

use super::{Language, StringTable};
use crate::strings::PROJECT_LANGUAGES;

use crate::xml::expand;

/// Every language plugin this source carries.
///
/// Public because a race needs the string table too, for the HUD's `idstring`
/// captions, and it does not go through the boot path that used to be the only
/// caller. See [`load_strings`].
pub fn load_languages(
    archives: &mut oag_assets::Archives,
    plugins: &[&str],
    disc_strings: Option<&'static str>,
    report: &mut Vec<String>,
) -> Vec<Language> {
    let mut out = Vec::new();
    for plugin in plugins {
        // **Pulse's path convention, applied to every title.** It is genuinely
        // shared today - HD's plugins resolve through it - but it lives in the
        // Pulse crate rather than on `oag_title`, so a title that keeps its
        // plugins elsewhere would load zero languages. That used to happen
        // *silently*, one `continue` per miss (finding G4 of the 2026-08-18
        // review); each miss now names the entry it asked for, so the shape of
        // the failure is legible from the load report rather than only from an
        // empty picker. Promoting the convention to an axis waits for the title
        // that disagrees, which is ADR-0022's rule and the same call S6 makes.
        let name = definition_entry(plugin);
        let Ok(blob) = archives.read_name(&name) else {
            report.push(format!(
                "language plugin {plugin}: no {name} in this source"
            ));
            continue;
        };
        let Ok(xml) = expand(&blob) else {
            report.push(format!(
                "language plugin {plugin}: {name} is not readable XML"
            ));
            continue;
        };
        match Language::from_definition(plugin, &xml) {
            Some(language) => out.push(Language {
                disc_strings,
                ..repair_native_name(archives, language, report)
            }),
            None => report.push(format!(
                "language plugin {plugin}: {name} declares no language"
            )),
        }
    }

    add_project_languages(&mut out, disc_strings);

    if out.is_empty() {
        report.push("no language plugins resolved; the picker will be empty".to_string());
    } else {
        report.push(format!(
            "{} language(s): {}",
            out.len(),
            out.iter()
                .map(|l| format!("{} ({}, {})", l.name, l.native_name, l.plugin))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out
}

/// Names the overlay plugins every language of a release loads over its strings
/// ([`oag_title::FrontEnd::language_overlays`]).
#[must_use]
pub fn with_overlays(mut languages: Vec<Language>, overlays: &[&str]) -> Vec<Language> {
    for language in &mut languages {
        language.overlays = overlays
            .iter()
            .map(|plugin| (*plugin).to_string())
            .collect();
    }
    languages
}

/// The archive entry of a language plugin's `definition.xml`.
fn definition_entry(plugin: &str) -> String {
    pulse::names::language_definition(plugin)
}

/// Every copy, in every archive that carries one, of the plugins' `definition.xml` that fills
/// the font slot `role`; the first-copy read [`load_languages`] does cannot see a slot only a
/// later copy declares.
///
/// HD ships each plugin's definition twice and only `DATA03`'s copy has the retro HUD skins'
/// `2097HUD` and `wo3HUD` slots (`docs/formats/hd-frontend.md`). Asked for one slot, so no
/// other font or string moves.
pub fn definition_copies_with_font(
    archives: &mut oag_assets::Archives,
    plugins: &[&str],
    role: &str,
) -> Vec<Language> {
    let mut copies = Vec::new();
    for plugin in plugins {
        for (_, blob) in archives.read_every_name(&definition_entry(plugin)) {
            let language = expand(&blob)
                .ok()
                .and_then(|xml| Language::from_definition(plugin, &xml));
            copies.extend(language.filter(|language| language.font(role).is_some()));
        }
    }
    copies
}

/// A native name a plugin's `Definition.xml` carries with its letters already
/// lost: a `?` where a character the file's author could not save stood.
///
/// **Measured, not a decoding fault**: HD's, Omega's and 2048's Russian plugins
/// hold the bytes `50 3f 3f 3f 3f 3f 3f` (`P` and six `?`) in the file itself.
/// No real language is spelled with a `?`, so the test is exact enough to leave
/// the other mis-labelled names (`Svenska` on Japanese) alone.
#[must_use]
pub fn is_lossy_name(name: &str) -> bool {
    name.contains('?') || name.contains('\u{fffd}')
}

/// Whether the definition wrote `name` as `own` with its accented letters
/// dropped: Wipeout Omega's Portuguese plugin spells itself `Portugus`.
fn lost_its_accents(name: &str, own: &str) -> bool {
    own != name && own.chars().filter(char::is_ascii).eq(name.chars())
}

/// Replaces a native name the plugin's definition lost with the one the same
/// plugin's own string table authors: `OPT_<ID>`, which the Russian
/// `entries.xml` spells `Русский` and the Portuguese one `Português`.
///
/// Lost is a name [`is_lossy_name`] says is, or one the table's spells with more
/// accented letters ([`lost_its_accents`]). A definition that states no name of
/// its own (Omega's `portuguesebr` names itself by its id) takes the
/// [`PROJECT_LANGUAGES`] one for that language.
fn repair_native_name(
    archives: &mut oag_assets::Archives,
    mut language: Language,
    report: &mut Vec<String>,
) -> Language {
    if language.native_name == language.name
        && let Some(project) = PROJECT_LANGUAGES
            .iter()
            .find(|project| project.name.eq_ignore_ascii_case(&language.name))
    {
        language.native_name = project.native_name.to_string();
        return language;
    }
    let lossy = is_lossy_name(&language.native_name);
    // A name holding a letter beyond ASCII has lost none, so nothing its table says could
    // replace it, and the table need not be read.
    if !lossy && !language.native_name.is_ascii() {
        return language;
    }
    let key = format!("OPT_{}", language.name.to_uppercase());
    let own = language
        .entries
        .as_deref()
        .and_then(|path| archives.read_name(path).ok())
        .and_then(|blob| entry_string(&blob, &key))
        .filter(|name| !name.is_empty() && !is_lossy_name(name));
    match own {
        Some(name) if lossy || lost_its_accents(&language.native_name, &name) => {
            report.push(format!(
                "language plugin {}: native name {:?} is lost in the file itself, \
                 drawn as {name:?} from its own table's {key}",
                language.plugin, language.native_name
            ));
            language.native_name = name;
        }
        None if lossy => report.push(format!(
            "language plugin {}: native name {:?} is lost in the file and its table has no {key}",
            language.plugin, language.native_name
        )),
        _ => {}
    }
    language
}

/// What a string table says for `key`, as [`StringTable::from_xml`] says it of the whole file.
///
/// Only the last element naming `key` is expanded, under the file's own dictionary: expanding
/// and parsing a whole table costs a console most of a second for one string. The whole file is
/// read where that element cannot stand for it.
#[must_use]
pub fn entry_string(blob: &[u8], key: &str) -> Option<String> {
    let of = |xml: &str| StringTable::from_xml(xml).get(key).map(str::to_string);
    let alone = entry_element(blob, key)
        .and_then(|element| expand(&element).ok())
        .and_then(|xml| of(&xml));
    alone.or_else(|| of(&expand(blob).ok()?))
}

/// The last tag of `blob` with `"key"` among its attributes, after the file's `<code>`
/// dictionary where it has one.
///
/// `None` where the tag could read otherwise on its own: in a file that is not UTF-8 throughout
/// (the whole of it is then read as Latin-1), or inside a comment.
fn entry_element(blob: &[u8], key: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(blob).ok()?;
    let at = text.rfind(&format!("\"{key}\""))?;
    let start = text[..at].rfind('<')?;
    let before = &text[..start];
    if before.rfind("<!--") > before.rfind("-->") {
        return None;
    }
    let mut in_quote = false;
    let end = text[start..].bytes().position(|b| {
        in_quote ^= b == b'"';
        b == b'>' && !in_quote
    })?;
    let dictionary = if oag_tables::fexml::is_fexml(blob) {
        &text[..text.find("</code>")? + "</code>".len()]
    } else {
        ""
    };
    Some(
        [dictionary, &text[start..=start + end]]
            .concat()
            .into_bytes(),
    )
}

/// The languages a picker drawn in `face` can show: those whose native name
/// every character of which `face` carries a glyph for, and which is not lossy.
///
/// **A face that lacks a glyph draws nothing for it**, so a row would read as a
/// gap in a word. HD's `Default` face is `helv.fnt` with no Cyrillic, and
/// Russian's name is Cyrillic, so on HD's picker Russian is left out and the
/// report says so; Russian's own `arialbd.fnt` carries the glyphs, but a row
/// cannot yet be drawn in a face other than the picker's. Never a substitute
/// glyph and never a substitute face.
#[must_use]
pub fn pickable(
    languages: &[Language],
    face: &crate::font::Atlas,
    report: &mut Vec<String>,
) -> Vec<Language> {
    languages
        .iter()
        .filter(|language| match undrawable(&language.native_name, face) {
            None => true,
            Some(ch) => {
                report.push(format!(
                    "language {} ({:?}) is not offered in the picker: its face has no glyph for {ch:?}",
                    language.name, language.native_name
                ));
                false
            }
        })
        .cloned()
        .collect()
}

/// The first character of `name` that `face` cannot draw, or a `?` a lost name
/// leaves behind.
#[must_use]
pub fn undrawable(name: &str, face: &crate::font::Atlas) -> Option<char> {
    name.chars()
        .find(|&ch| is_lossy_name(&ch.to_string()) || face.cell(ch).is_none())
}

/// Appends [`PROJECT_LANGUAGES`] after the disc's own, so a picker lists them
/// last and every caller of [`load_languages`] sees the same list.
///
/// A project language is the disc's English with this project's translation
/// laid over it, so it needs an English to stand on and borrows that
/// language's table source and font slots. A disc that already ships a language
/// of the same name (Omega's own `portuguesebr`) keeps its own plugin as the
/// base, and nothing is added. `disc_strings` is [`oag_title::FrontEnd::disc_strings`].
fn add_project_languages(out: &mut Vec<Language>, disc_strings: Option<&'static str>) {
    let Some(base) = english_base(out).cloned() else {
        return;
    };
    for project in PROJECT_LANGUAGES {
        if out
            .iter()
            .any(|l| l.name.eq_ignore_ascii_case(project.name))
        {
            continue;
        }
        out.push(Language {
            name: project.name.to_string(),
            native_name: project.native_name.to_string(),
            disc_strings,
            ..base.clone()
        });
    }
}

/// The language a project language stands on, and the one a boot falls back to:
/// the disc's `English`, else its `American`. A release whose executable reaches
/// only `American` (2048 USA offers American, French and Spanish) has no plain
/// English plugin to offer.
fn english_base(languages: &[Language]) -> Option<&Language> {
    ["English", "American"]
        .iter()
        .find_map(|name| languages.iter().find(|l| l.name == *name))
}

/// Which language a boot reads its text in.
///
/// The saved language first, then English (or American), then whatever comes first. The
/// fallback chain used to end at English with a note that there was nothing
/// saved to prefer; there is now. A saved name this source does not carry falls
/// through rather than failing - the same rule the picker's own preselection
/// follows, and for the same reason: a settings file written against the EU
/// disc must not stop the USA one booting.
///
/// Its own function so that [`load_strings`] and
/// `load_circuit_names` in `oag_game::boot` cannot answer it differently and put
/// half the front end in one language and the circuit list in another.
#[must_use]
pub fn chosen_language<'a>(
    languages: &'a [Language],
    preferred: Option<&str>,
) -> Option<&'a Language> {
    preferred
        .and_then(|name| languages.iter().find(|l| l.name.eq_ignore_ascii_case(name)))
        .or_else(|| english_base(languages))
        .or_else(|| languages.first())
}

/// The chosen language's string table.
///
/// Public for the same reason [`load_languages`] is: the HUD resolves its own
/// `idstring` keys through this (`IG_HUD_LAP` on Pulse, `HUD_Lap` on Pure),
/// and a race reaches it without booting the front end.
pub fn load_strings(
    archives: &mut oag_assets::Archives,
    languages: &[Language],
    preferred: Option<&str>,
    report: &mut Vec<String>,
) -> StringTable {
    let Some(language) = chosen_language(languages, preferred) else {
        return StringTable::default();
    };
    // No `Dynamic Entry File Source` does not always mean no strings: Pure's
    // `PI000` (English) states every string inline in `Definition.xml`
    // instead of naming a separate file - see `docs/formats/pure-status.md`.
    // Re-parsing the definition is safe for a plugin that really names
    // nothing too: `<Font>`/`<Values>` carry no `<Entry>` tag.
    let name = match language.entries.as_deref() {
        Some(entries) => entries.to_string(),
        None => pulse::names::language_definition(&language.plugin),
    };

    match archives
        .read_name(&name)
        .and_then(|blob| expand(&blob).map_err(|e| oag_assets::Error::BadSpec(e.to_string())))
    {
        Ok(xml) => {
            let mut table = StringTable::from_xml(&xml);
            fill_from_other_copies(archives, &name, &mut table, report);
            overlay_plugins(archives, language, &mut table, report);
            if let Some(namespace) = language.disc_strings {
                crate::strings::overlay_disc(&mut table, namespace, &language.name, report);
            }
            crate::strings::overlay(&mut table, &language.name, report);
            if table.is_empty() {
                report.push(format!("{} names no string table", language.name));
            } else {
                report.push(format!(
                    "{name}: {} strings for {}",
                    table.len(),
                    language.name
                ));
            }
            table
        }
        Err(e) => {
            report.push(format!("{name}: {e}"));
            StringTable::default()
        }
    }
}

/// Lays each of `language`'s overlay plugins over its table, in manifest order, taking only the
/// section that states the language's own name. A plugin the source does not hold is named in
/// `report` and skipped.
fn overlay_plugins(
    archives: &mut oag_assets::Archives,
    language: &Language,
    table: &mut StringTable,
    report: &mut Vec<String>,
) {
    for plugin in &language.overlays {
        let name = definition_entry(plugin);
        let Some(xml) = archives
            .read_name(&name)
            .ok()
            .and_then(|blob| expand(&blob).ok())
        else {
            report.push(format!("overlay plugin {plugin}: no readable {name}"));
            continue;
        };
        let section = StringTable::section(&xml, &language.name);
        report.push(format!(
            "{plugin}: {} overlay string(s) for {}",
            section.len(),
            language.name
        ));
        table.merge(section);
    }
}

/// Fills the ids the served copy of a language table lacks from the other archives' copies,
/// leaving every id it has as it is.
///
/// Wipeout HD/Fury ships the table five times over and only `DATA06`'s carries
/// `IG_HUD_BOOST`, `IG_HUD_ABSORB` (the Zone Battle bar's captions) and `FE_GUEST_JOIN`
/// (`docs/formats/hd-updates.md`, "Copies of a language table"). Copies are taken last first,
/// so a later archive wins, as the console's load order has it.
fn fill_from_other_copies(
    archives: &mut oag_assets::Archives,
    name: &str,
    table: &mut StringTable,
    report: &mut Vec<String>,
) {
    let before = table.len();
    for (_, blob) in archives.read_every_name(name).into_iter().skip(1).rev() {
        if let Ok(xml) = expand(&blob) {
            table.fill_absent(StringTable::from_xml(&xml));
        }
    }
    let filled = table.len() - before;
    if filled > 0 {
        report.push(format!(
            "{name}: {filled} string(s) the served copy lacks, filled from the other copies"
        ));
    }
}

/// The `.fnt` a role resolves to on this source, from its language plugins.
///
/// **`preferred`'s own slot first.** A role that plugin does not fill falls
/// through to a scan of every plugin in source order - not because two
/// plugins are known to name a shared role's file differently, but because a
/// role the chosen language leaves silent (Pure declares four slots to
/// Pulse's eight) still deserves the answer *some* plugin on this source
/// gives, rather than 5x7. `None` only when no plugin at all fills `role` -
/// an ordinary answer, not a failure.
///
/// **`preferred` used to not exist at all here** - every caller scanned
/// every plugin with no preference, so a face this asked for came off
/// whichever plugin happened to load first rather than the language the
/// player chose. See `oag_raceplay`'s `hud_font`'s own doc for the sibling
/// this mirrors and the bug both used to share.
pub fn role_font(
    languages: &[Language],
    preferred: Option<&Language>,
    role: &str,
) -> Option<String> {
    preferred
        .and_then(|language| language.font(role))
        .or_else(|| languages.iter().find_map(|language| language.font(role)))
        .map(str::to_string)
}

/// The `borderExtendPixels` a role authors on this source, resolved the same
/// way [`role_font`] resolves its file: the chosen language's slot first, then
/// the first plugin that authors one. `0` when none does.
#[must_use]
pub fn role_border(languages: &[Language], preferred: Option<&Language>, role: &str) -> u32 {
    preferred
        .map(|language| language.border_extend(role))
        .filter(|px| *px > 0)
        .or_else(|| {
            languages
                .iter()
                .map(|language| language.border_extend(role))
                .find(|px| *px > 0)
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one element gives what the whole table gives, however the table is spelled.
    #[test]
    fn one_key_reads_as_the_whole_table_does() {
        for table in [
            r#"<StringTable><Entry ID="OPT_X" String="a > b"/><Entry ID="Y" String="y"/></StringTable>"#,
            r#"<StringTable><Entry ID="OPT_X" String="one"/><Entry ID="OPT_X" String="two"/></StringTable>"#,
            r#"<StringTable><Entry ID="OPT_X" String="one"/><Entry ID="Z" String="OPT_X"/></StringTable>"#,
            r#"<StringTable><Entry ID="OPT_X" String="one"/><!-- <Entry ID="OPT_X" String="old"/> --></StringTable>"#,
            r#"<StringTable><Entry ID="OTHER" String="no"/></StringTable>"#,
            r#"<StringTable><Entry String="Español" ID="OPT_X"></Entry></StringTable>"#,
            r#"<code as="Entry" bs="ID" cs="String"></code><StringTable><a b="OPT_X" c="short"></a></StringTable>"#,
        ] {
            let xml = expand(table.as_bytes()).expect("reads");
            let whole = StringTable::from_xml(&xml).get("OPT_X").map(str::to_string);
            assert_eq!(entry_string(table.as_bytes(), "OPT_X"), whole, "{table}");
        }
    }
}
