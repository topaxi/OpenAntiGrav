//! What the desktop does with the front end's faces once they are read
//! ([`oag_ui_screens::shell::fonts`] reads them): the texture pack that may
//! replace them, and the renderer's glyph slots.

use oag_ui_screens::shell::fonts::LabelFace;

/// Makes the texture pack that is on and names this disc the active one before the faces are
/// built, unless this title's faces take a runtime palette
/// ([`oag_title::FrontEnd::runtime_palette_faces`]): the faces and the sheet are then built
/// with no pack and the report says why ([`engage_pack_after_art`] engages it).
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
        oag_texture::replacer::install(None);
        return;
    }
    oag_raceplay::texture_pack::engage(
        options.find_texture_packs.as_ref(),
        title,
        archives,
        report,
    )
    .keep();
}

/// [`engage_pack`]'s second half for a title whose faces take a runtime palette: the models
/// the menus read draw the pack.
pub(super) fn engage_pack_after_art(
    front_end: &oag_title::FrontEnd,
    title: &oag_title::Title,
    options: &super::Options,
    archives: &oag_assets::Archives,
    report: &mut Vec<String>,
) {
    if front_end.runtime_palette_faces {
        oag_raceplay::texture_pack::engage(
            options.find_texture_packs.as_ref(),
            title,
            archives,
            report,
        )
        .keep();
    }
}

/// The atlas and role name [`crate::render::Renderer::set_face_atlas`]
/// should load into the menu stage's secondary slot, given this title's
/// [`oag_title::MenuSkin`] and its own `Default`-role atlas and
/// already-resolved `Title`-role one.
///
/// **A title whose chrome names a `Title` role (Wipeout HD, Pure) keeps
/// exactly what it always loaded there** - `title_font` unchanged,
/// `Some("Title")` (or whichever string the skin names). **Every other
/// title - Pulse on both PSP pressings and the PS2 port, 2048, Omega - gets
/// its own `Default`-role atlas in the slot instead.** On Pulse that atlas
/// is the one Pulse face with real lowercase glyph art: `Pulse_20.fnt` (the
/// `menu` role primary this never touches) and `Pulse_14.fnt`
/// (`Small`/`Title`) both give every lowercase codepoint the *identical*
/// `(u0, v0, width, height)` box as its uppercase twin - measured off both
/// pressings, not a code fallback - while `pulse_text.fnt` (`Default`) does
/// not. See `docs/ui/menus-original.md`'s "Two faces, not one swapped for
/// the other" section.
///
/// **A no-op everywhere but Pulse today.** 2048 and Omega both use Wipeout
/// HD's own `Title`-role chrome (`oag_hd::frontend::MENU_SKIN` carried
/// forward), so they never reach the `None` arm at all; Pure now joins them
/// (`oag_pure::frontend::MENU_SKIN::title_font` is `Some("Title")`),
/// and its `Title` role happens to resolve to the same `.fnt` its `Default`
/// role already does, so the slot's *contents* do not change for it either -
/// only the `None` arm swaps in a genuinely different atlas.
/// Pure's own campaign-free menus never construct a `Draw::FacedText { role:
/// "Default", .. }`, so relabelling its slot `"Title"` collides with
/// nothing. Loading the atlas anyway costs one clone of an already-decoded
/// `Atlas` and is not gated on a title, on purpose - a future title's own
/// `Default`-labelled draw finds the slot already filled rather than needing
/// this function taught about it.
///
/// The `Title`/`Default` pair shares one slot except where a title names a
/// [`oag_title::MenuSkin::body_font`] (both Pulse pressings, which carry the
/// title in the third slot); `oag_hd`'s and `oag_pure`'s skins are
/// `Some("Title")` with none, and 2048/Omega carry HD's. That is what lets one
/// slot serve either without a title ever needing both in the same frame. A title that grows a second,
/// genuinely simultaneous role will need a second slot, not a change here.
#[must_use]
pub fn face_atlas_slot(
    skin: &oag_title::MenuSkin,
    font: &oag_ui::font::Atlas,
    title_font: Option<oag_ui::font::Atlas>,
) -> (Option<oag_ui::font::Atlas>, Option<&'static str>) {
    match (skin.title_font, skin.body_font) {
        // A title that draws its screen title in one role and everything
        // else in another (Pulse's PSP pressings) keeps the body face here
        // and sends the title to [`third_atlas_slot`].
        (Some(_), Some(body)) => (Some(font.clone()), Some(body)),
        (Some(role), None) => (title_font, Some(role)),
        (None, _) => (Some(font.clone()), Some(oag_ui::language::roles::DEFAULT)),
    }
}

/// Whether [`face_atlas_slot`] puts the `Default`-role atlas in the renderer:
/// every title whose screen title is not drawn in that slot, and Pulse's PSP
/// pressings, which keep both.
#[must_use]
pub fn default_in_own_slot(skin: &oag_title::MenuSkin) -> bool {
    skin.title_font.is_none() || skin.body_font.is_some()
}

/// What the renderer's third glyph slot carries: the screen title's face on a
/// title whose body face has the second slot ([`oag_title::MenuSkin::body_font`]),
/// the PlayStation button glyphs on every other.
///
/// The two never compete: only HD and Omega declare a `Buttons` role, and
/// neither names a `body_font`. One slot, one role at a time, rather than a
/// fourth texture in the shader.
#[must_use]
pub fn third_atlas_slot(
    skin: &oag_title::MenuSkin,
    title_font: Option<oag_ui::font::Atlas>,
    buttons_font: Option<oag_ui::font::Atlas>,
) -> (Option<oag_ui::font::Atlas>, &'static str) {
    match (skin.title_font, skin.body_font) {
        (Some(role), Some(_)) => (title_font, role),
        _ => (
            buttons_font,
            skin.stats_font.unwrap_or(oag_ui::language::roles::BUTTONS),
        ),
    }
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
    let (face, face_role) = face_atlas_slot(skin, font, title_font.clone());
    renderer.set_face_atlas(device, queue, face, face_role);
    let (third, third_role) = third_atlas_slot(skin, title_font, buttons_font);
    renderer.set_buttons_atlas(device, queue, third, third_role);
    renderer.set_snapped_pens(skin.snapped_pens);
    renderer.set_bearing_pens(skin.bearing_pens);
}

/// Puts the menu face into the second glyph slot of a boot-sequence renderer, for a title whose
/// sequence draws `font="menu"` texts in it ([`oag_title::MenuSkin::menu_face_in_boot`]).
///
/// The sequence's primary atlas is `Default`, so the second slot's `Default` copy
/// ([`face_atlas_slot`]) adds nothing there and the menu face takes its place, under the role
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
