//! What the desktop does with the front end's faces once they are read
//! ([`oag_ui_screens::shell::fonts`] reads them): the texture pack that may
//! replace them, and the renderer's glyph slots.

use oag_ui_screens::shell::fonts::LabelFace;

/// Makes the texture pack that is on and names this disc the active one before the faces are
/// built, unless this title's faces take a runtime palette
/// ([`oag_title::FrontEnd::runtime_palette_faces`]): the faces are then built with no pack and
/// the report says why ([`engage_pack_after_faces`] engages it for everything else).
pub(super) fn engage_pack(
    front_end: &oag_title::FrontEnd,
    title: &oag_title::Title,
    options: &super::Options,
    archives: &oag_assets::Archives,
    report: &mut Vec<String>,
) {
    if front_end.runtime_palette_faces {
        report.push(
            "front-end faces: the disc's own (this title draws them through a palette it rewrites \
             at run time, which a texture pack's keys cannot follow)"
                .to_string(),
        );
        oag_texture::replacer::install(Vec::new());
        return;
    }
    keep_pack(title, options, archives, report);
}

/// [`engage_pack`]'s second half for a title whose faces take a runtime palette: called once
/// the faces are built and before the sheet, so the menus' pictures and models draw the pack
/// while the faces stay the disc's.
pub(super) fn engage_pack_after_faces(
    front_end: &oag_title::FrontEnd,
    title: &oag_title::Title,
    options: &super::Options,
    archives: &oag_assets::Archives,
    report: &mut Vec<String>,
) {
    if front_end.runtime_palette_faces {
        keep_pack(title, options, archives, report);
    }
}

fn keep_pack(
    title: &oag_title::Title,
    options: &super::Options,
    archives: &oag_assets::Archives,
    report: &mut Vec<String>,
) {
    oag_raceplay::texture_pack::engage(
        options.find_texture_packs.as_ref(),
        title,
        archives,
        report,
    )
    .keep();
}

/// Loads both glyph slots into `renderer` for `skin`: the one place the live
/// session, a language switch and a headless capture agree on which role
/// goes where.
pub fn install_faces(
    renderer: &mut crate::render::Renderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    skin: &oag_title::MenuSkin,
    font: &oag_ui::font::Atlas,
    title_font: Option<oag_ui::font::Atlas>,
    buttons_font: Option<oag_ui::font::Atlas>,
) {
    let (face, face_role) =
        oag_ui_screens::shell::fonts::face_atlas_slot(skin, font, title_font.clone());
    renderer.set_face_atlas(device, queue, face, face_role);
    let (third, third_role) =
        oag_ui_screens::shell::fonts::third_atlas_slot(skin, title_font, buttons_font);
    renderer.set_buttons_atlas(device, queue, third, third_role);
    let rules = oag_ui_screens::shell::fonts::text_rules(skin);
    renderer.set_snapped_pens(rules.snapped_pens);
    renderer.set_bearing_pens(rules.bearing_pens);
    renderer.set_one_pass_text(rules.one_pass);
}

/// Puts the menu face into the second glyph slot of a boot-sequence renderer, for a title whose
/// sequence draws `font="menu"` texts in it ([`oag_title::MenuSkin::menu_face_in_boot`]).
///
/// The sequence's primary atlas is `Default`, so the second slot's `Default` copy
/// ([`fonts::face_atlas_slot`]) adds nothing there and the menu face takes its place, under the role
/// the skin names. A menu stage keeps the other arrangement (menu primary, `Default` beside it).
/// A touch front end's tile label face (`label`) takes the slot where it has one; no title
/// has both. A no-op for a title that does not draw the sequence this way, or whose face did
/// not load.
pub fn install_boot_face(
    renderer: &mut crate::render::Renderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    skin: &oag_title::MenuSkin,
    menu_font: Option<&oag_ui::font::Atlas>,
    label: Option<&LabelFace>,
) {
    if let Some((atlas, role)) = label {
        renderer.set_face_atlas(device, queue, Some(atlas.clone()), Some(role));
    } else if let (true, Some(role), Some(face)) =
        (skin.menu_face_in_boot, skin.menu_font, menu_font)
    {
        renderer.set_face_atlas(device, queue, Some(face.clone()), Some(role));
    }
}
