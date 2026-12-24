//! Which face a source's front end draws in, and what happens when it has none.
//!
//! What holds these together is one question asked once per role: **the language
//! plugin's `<Font>` slots name every face, and a role that resolves to nothing is a
//! finding rather than a cue to reach for a constant** (Pure resolves `Default` to
//! `FX300ANG.fnt` where Pulse resolves it to `pulse_text.fnt`). A role that resolves
//! to nothing is reported, never papered over: a silent fallback would make a
//! rendering bug indistinguishable from a loading one.

use oag_ui::language::Language;
use oag_ui::language::load::{role_border, role_font};

/// A text's measured width for a footer legend's flow ([`oag_ui_screens::campaign::footer::flow::Ink`]):
/// the `buttons` face's atlas for a `font="buttons"` widget, the body face's for every other.
pub fn legend_ink<'a>(
    font: &'a oag_ui::font::Atlas,
    buttons_font: Option<&'a oag_ui::font::Atlas>,
) -> impl Fn(&str, &str, f32, bool) -> f32 + 'a {
    move |face, text, scale, snap| {
        let atlas = if face.eq_ignore_ascii_case("buttons") {
            buttons_font.unwrap_or(font)
        } else {
            font
        };
        oag_ui::font::ink_width(atlas, text, scale, snap)
    }
}

/// How `skin`'s front end lays its text pens out: the one choice the renderer's draw and every measure
/// of it (`text_ink`, `description_ink`, `prompt_ink`) share.
#[must_use]
pub fn pens_of(skin: &oag_title::MenuSkin) -> oag_ui::font::Pens {
    oag_ui::font::Pens::of(skin.snapped_pens, skin.bearing_pens)
}

/// A text's width at scale 1 in `atlas`, on the pen the renderer draws it with: what a marquee, a
/// right-aligned value, a wrapped name and the footer ticker measure against.
pub fn text_ink(
    atlas: &oag_ui::font::Atlas,
    pens: oag_ui::font::Pens,
) -> impl Fn(&str) -> f32 + '_ {
    move |text| oag_ui::font::run_width(atlas, text, 1.0, pens)
}

/// A description line's measured width at a scale, for the wrap in
/// [`oag_ui_screens::campaign::footer::description_draws`]: the `Stats` face's atlas where the title
/// has one ([`oag_title::MenuSkin::stats_font`], held in the third glyph slot), the body face's
/// otherwise, laid out on the same pen the renderer draws it with ([`pens_of`]).
pub fn description_ink<'a>(
    font: &'a oag_ui::font::Atlas,
    stats_font: Option<&'a oag_ui::font::Atlas>,
    pens: oag_ui::font::Pens,
) -> impl Fn(&str, f32) -> f32 + 'a {
    move |text, scale| oag_ui::font::run_width(stats_font.unwrap_or(font), text, scale, pens)
}

/// A footer prompt's width at a scale, for the rectangles the reset prompt's tap target is laid
/// out from ([`oag_ui_screens::campaign::footer::NavigationLegend::reset_prompt`]): `font` is the
/// widget's own, the `Stats` face's atlas for a `scroll`/`stats` widget where the title has one,
/// the `small` face's atlas for a `small` widget where the title holds it in a glyph slot
/// ([`oag_title::MenuSkin::small_font`]), the body face's for every other, on the pen the renderer
/// draws it with (`pens`).
pub fn prompt_ink<'a>(
    font: &'a oag_ui::font::Atlas,
    stats_font: Option<&'a oag_ui::font::Atlas>,
    small_font: Option<&'a oag_ui::font::Atlas>,
    pens: oag_ui::font::Pens,
) -> impl Fn(&str, &str, f32) -> f32 + 'a {
    move |face, text, scale| {
        let atlas = if oag_ui::language::roles::names_stats(face) {
            stats_font.unwrap_or(font)
        } else if face.eq_ignore_ascii_case("small") {
            small_font.unwrap_or(font)
        } else {
            font
        };
        oag_ui::font::run_width(atlas, text, scale, pens)
    }
}

/// `font`'s atlas as the front end draws it: from the active texture pack's picture of the
/// face when the pack has one ([`oag_ui::font::Atlas::from_pack`]), else the disc's own, with the
/// role's halo `border` either way. `what` labels the report line.
fn face(
    archives: &mut oag_assets::Archives,
    name: &str,
    font: &oag_texture::fnt::Font,
    border: u32,
    what: &str,
    prompts: &oag_title::prompts::Prompts,
    report: &mut Vec<String>,
) -> oag_ui::font::Atlas {
    let (atlas, border) =
        oag_ui::font::Atlas::from_pack(archives, name, font, border, what, Some(prompts), report)
            .unwrap_or_else(|| (oag_ui::font::Atlas::from_font(font), border));
    atlas.with_border_extend(border)
}

/// Reads the front end's own font, falling back to the built-in glyphs.
///
/// A missing or undecodable font is not fatal: the menu still draws, in the 5x7
/// approximation, and the report says which one is on screen. That matters more
/// than it sounds - the two look very different, and a silent fallback would
/// make a rendering bug indistinguishable from a loading one. The PS2 spent a
/// while in exactly that state: its `.fnt` decodes as far as the metrics and
/// then stops, because the glyph sheet is a separate archive entry.
///
/// Which is why this goes through [`oag_assets::Archives::read_font`]
/// rather than [`read_front_end_first`] plus a parse: locating the atlas is the
/// archive's problem, not the front end's. The two archives hold byte-identical
/// copies of all five fonts on the PSP, checked, so reading the bulk one costs
/// nothing there.
/// **Which file that is comes from the disc**, through the same `<Font>` slots
/// [`load_menu_font`] already resolved its own role through. This used to name
/// `Data\FE\Fonts\pulse_text.fnt` outright, which is what Pulse's own `PI008`
/// resolves `Default` to - correct there, and the reason a Pure boot drew its
/// entire front end in 5x7: Pure resolves the same role to `FX300ANG.fnt` and
/// shares no font filename with Pulse at all. Asking the plugin is not a new
/// mechanism for a second title, it is the mechanism that was already there
/// being asked one role earlier. See [`oag_ui::language::roles`].
pub fn load_font(
    archives: &mut oag_assets::Archives,
    languages: &[Language],
    preferred: Option<&Language>,
    prompts: &oag_title::prompts::Prompts,
    report: &mut Vec<String>,
) -> oag_ui::font::Atlas {
    let role = oag_ui::language::roles::DEFAULT;
    let Some(name) = role_font(languages, preferred, role) else {
        // Reported rather than fallen back to a remembered filename: a source
        // whose plugins name no body face is a finding about that source, and a
        // constant here would hide it behind another title's answer.
        report.push(format!(
            "no language plugin names a {role:?} font on this source; drawing with 5x7"
        ));
        return oag_ui::font::Atlas::build();
    };
    match archives.read_font(&name).map_err(|e| e.to_string()) {
        Ok(font) => {
            let atlas = face(
                archives,
                &name,
                &font,
                role_border(languages, preferred, role),
                "font",
                prompts,
                report,
            );
            report.push(format!(
                "font {name} (role {role:?}): {}x{} atlas, {} glyphs, line height {}",
                font.width,
                font.height,
                font.glyphs.len(),
                font.line_height
            ));
            atlas
        }
        Err(why) => {
            report.push(format!("font {name} unavailable ({why}); drawing with 5x7"));
            oag_ui::font::Atlas::build()
        }
    }
}

/// Reads the face this title draws menu *rows* in, when it names one.
///
/// Separate from [`load_font`] rather than replacing it: the default face is
/// what the language picker, the loading tips and the HUD are drawn with, and
/// the picker's layout is measured against it at confidence 95. Only the menus
/// move to the bigger face.
///
/// The role comes from the title's own `MenuSkin` and the file it resolves to
/// comes from the language plugin's `<Font>` slots, so neither the role list nor
/// the filenames are hard-coded here. `None` whenever any link in that chain is
/// missing - a title whose menus name no role of their own, a plugin with no
/// such slot, an unreadable `.fnt` - and the menus then draw in the default
/// face, which is Pure's measured case as much as it is an absence of evidence.
/// See [`oag_title::MenuSkin::menu_font`].
pub fn load_menu_font(
    archives: &mut oag_assets::Archives,
    languages: &[Language],
    preferred: Option<&Language>,
    skin: &oag_title::MenuSkin,
    prompts: &oag_title::prompts::Prompts,
    report: &mut Vec<String>,
) -> Option<oag_ui::font::Atlas> {
    let role = skin.menu_font?;
    let name = role_font(languages, preferred, role)?;
    match archives.read_font(&name) {
        Ok(font) => {
            report.push(format!(
                "menu font {name} (role {role:?}): line height {}",
                font.line_height
            ));
            Some(face(
                archives,
                &name,
                &font,
                role_border(languages, preferred, role),
                "menu font",
                prompts,
                report,
            ))
        }
        Err(why) => {
            report.push(format!(
                "menu font {name} (role {role:?}) unavailable ({why}); menus draw in the default face"
            ));
            None
        }
    }
}

/// The menu, title and button-glyph faces in one call, each read at
/// `texel_scale` (see `oag_display::space::Space::font_texel_scale`).
///
/// Three loads that were three statements in `boot::load`, each repeating the
/// same `.map(|atlas| atlas.with_texel_scale(..))`; the scale is applied here
/// once so a fourth face cannot forget it.
pub fn load_role_fonts(
    archives: &mut oag_assets::Archives,
    languages: &[Language],
    preferred: Option<&Language>,
    skin: &oag_title::MenuSkin,
    texel_scale: f32,
    prompts: &oag_title::prompts::Prompts,
    report: &mut Vec<String>,
) -> RoleFonts {
    let scaled = |atlas: Option<oag_ui::font::Atlas>| {
        atlas.map(|a| a.with_prompts(prompts).with_texel_scale(texel_scale))
    };
    (
        scaled(load_menu_font(
            archives, languages, preferred, skin, prompts, report,
        )),
        scaled(load_title_font(
            archives, languages, preferred, skin, prompts, report,
        )),
        scaled(load_buttons_font(
            archives, languages, preferred, skin, prompts, report,
        )),
    )
}

/// What [`load_role_fonts`] returns: menu, title, buttons.
pub type RoleFonts = (
    Option<oag_ui::font::Atlas>,
    Option<oag_ui::font::Atlas>,
    Option<oag_ui::font::Atlas>,
);

/// Reads the face the screen title draws in, when this title names one.
///
/// The mirror of [`load_menu_font`], one widget over: the role comes from
/// [`oag_title::MenuSkin::title_font`] rather than `menu_font`, and the file
/// it resolves to still comes from the language plugin's own `<Font>` slots.
/// `None` for a title whose chrome names no role of its own - Pulse, on both
/// its PSP pressings and the PS2 port, deliberately, see `title_font`'s own
/// doc - a plugin with no such slot, or an unreadable `.fnt`; the title then
/// draws in whichever face the frame is already bound to, which is this
/// build's original behaviour and not a fallback invented here.
pub fn load_title_font(
    archives: &mut oag_assets::Archives,
    languages: &[Language],
    preferred: Option<&Language>,
    skin: &oag_title::MenuSkin,
    prompts: &oag_title::prompts::Prompts,
    report: &mut Vec<String>,
) -> Option<oag_ui::font::Atlas> {
    let role = skin.title_font?;
    let name = role_font(languages, preferred, role)?;
    match archives.read_font(&name) {
        Ok(font) => {
            report.push(format!(
                "title font {name} (role {role:?}): line height {}",
                font.line_height
            ));
            Some(face(
                archives,
                &name,
                &font,
                role_border(languages, preferred, role),
                "title font",
                prompts,
                report,
            ))
        }
        Err(why) => {
            report.push(format!(
                "title font {name} (role {role:?}) unavailable ({why}); the title draws in the frame's own face"
            ));
            None
        }
    }
}

/// A face the boot sequence draws beside its `Default` primary, in the renderer's second slot.
pub type LabelFace = (oag_ui::font::Atlas, &'static str);

/// Reads the face a touch front end's tile labels draw in
/// ([`oag_title::TouchFrontEnd::label_face`]). `None` on a title that names none, or when it
/// does not read, which leaves the labels in the `Default` face scaled down.
pub fn load_label_face(
    archives: &mut oag_assets::Archives,
    languages: &[Language],
    preferred: Option<&Language>,
    role: Option<&'static str>,
    texel_scale: f32,
    prompts: &oag_title::prompts::Prompts,
    report: &mut Vec<String>,
) -> Option<LabelFace> {
    let role = role?;
    let name = role_font(languages, preferred, role)?;
    match archives.read_font(&name) {
        Ok(font) => {
            let atlas = face(
                archives,
                &name,
                &font,
                role_border(languages, preferred, role),
                "tile label font",
                prompts,
                report,
            );
            Some((
                atlas.with_prompts(prompts).with_texel_scale(texel_scale),
                role,
            ))
        }
        Err(why) => {
            report.push(format!(
                "tile label font {name} (role {role:?}) unavailable ({why}); labels draw in the \
                 default face"
            ));
            None
        }
    }
}

/// Reads the PlayStation button-glyph face
/// ([`oag_ui::language::roles::BUTTONS`]), when this source's language
/// plugins name one.
///
/// Mirrors [`load_menu_font`]/[`load_title_font`]'s shape one role over -
/// `None` whenever any link in the chain is missing (no plugin fills the
/// `Buttons` slot, or the named `.fnt` does not read), the same honest
/// absence the caller then draws nothing for
/// (`oag_ui_screens::campaign::footer::face_role`'s own doc names why a wrong
/// fallback would be worse). **Not gated by [`oag_title::MenuSkin`]** the
/// way [`load_menu_font`]/[`load_title_font`] are: unlike `Title`/`menu`,
/// nothing about which screen wants this role varies by title package, and
/// a title that never authors a `font="buttons"` widget simply never emits
/// a `Draw::FacedText` asking for it, so loading the face whenever the disc
/// names one costs nothing extra to gate.
///
/// **The renderer's third glyph slot holds one role per title**: the
/// button glyphs, or, on a title that names a [`oag_title::MenuSkin::stats_font`]
/// (Pure, which has no `Buttons` role), its `Stats` face. That role is what
/// is loaded here, and [`third_atlas_slot`] labels the slot with it.
pub fn load_buttons_font(
    archives: &mut oag_assets::Archives,
    languages: &[Language],
    preferred: Option<&Language>,
    skin: &oag_title::MenuSkin,
    prompts: &oag_title::prompts::Prompts,
    report: &mut Vec<String>,
) -> Option<oag_ui::font::Atlas> {
    let role = skin.stats_font.unwrap_or(oag_ui::language::roles::BUTTONS);
    let name = role_font(languages, preferred, role)?;
    match archives.read_font(&name) {
        Ok(font) => {
            report.push(format!(
                "third-slot font {name} (role {role:?}): {}x{} atlas, {} glyphs",
                font.width,
                font.height,
                font.glyphs.len()
            ));
            Some(face(
                archives,
                &name,
                &font,
                role_border(languages, preferred, role),
                "third-slot font",
                prompts,
                report,
            ))
        }
        Err(why) => {
            report.push(format!(
                "third-slot font {name} (role {role:?}) unavailable ({why}); \
                 the role's glyphs draw as nothing rather than a wrong codepoint"
            ));
            None
        }
    }
}

/// Every font role the chosen language declares, with its face's line height
/// as a ratio of the `Default` role's - what [`oag_ui::frontend::Frontend::set_face_scales`]
/// takes.
///
/// Read off each `.fnt`'s own header, so the number is the disc's; a face
/// that will not read is reported and left at `1.0`. The `Default` role
/// itself is the denominator and comes out as `1.0` by construction.
pub fn face_scales(
    archives: &mut oag_assets::Archives,
    language: Option<&Language>,
    default_line_height: f32,
    report: &mut Vec<String>,
) -> Vec<(String, f32)> {
    let Some(language) = language else {
        return Vec::new();
    };
    if default_line_height <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (role, name) in &language.fonts {
        if role.eq_ignore_ascii_case(oag_ui::language::roles::DEFAULT) {
            continue;
        }
        match archives.read_font(name) {
            Ok(font) => {
                let scale = font.line_height as f32 / default_line_height;
                report.push(format!(
                    "font role {role:?} is {name}, line height {} - {scale:.3} of Default",
                    font.line_height
                ));
                out.push((role.clone(), scale));
            }
            Err(why) => report.push(format!(
                "font role {role:?} is {name}, which did not read ({why}); drawn at Default's size"
            )),
        }
    }
    out
}
