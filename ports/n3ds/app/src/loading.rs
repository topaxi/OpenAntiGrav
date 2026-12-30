//! The screen of a race load, painted once before the load begins: what it shows is
//! `n3ds_drive::loading`'s. One flat picture, the same for both eyes.

use n3ds_drive::buttons::substitution;
use n3ds_drive::field::Choice;
use n3ds_drive::loading::{self, Ask, From};
use n3ds_drive::shell::{BODY, ROWS, Shell, TITLE};
use n3ds_drive::ui::Screen;
use oag_ui::quads::{Faces, HudStretch};
use oag_ui_screens::loading::tip_card::GameKind;

use crate::gpu;
use crate::menu_gpu::{self, Pages};

/// Paints the screen of a load of `choice` and leaves it on show, the GPU idle and nothing of
/// it held. `seed` picks the tip, and is the load's own, never the race's.
pub(crate) fn show(
    screen: &mut gpu::Gpu,
    shell: &Shell,
    choice: &Choice,
    seed: u64,
    slider: f32,
) -> Result<(), String> {
    let title = shell.title;
    let mut archives =
        oag_assets::Archives::open("disc", title).map_err(|e| format!("the folder: {e}"))?;
    let still = loading::screen(
        &mut archives,
        title,
        &From::Folder(std::path::Path::new(".")),
        &Ask {
            strings: &shell.strings,
            language: &shell.language,
            mode: choice.mode,
            game: if choice.cell.is_some() {
                GameKind::Campaign
            } else {
                GameKind::Racebox
            },
            class: &choice.class,
            seed,
            body: shell.atlases[BODY].as_ref(),
            title_face: shell.atlases[TITLE].as_ref(),
            globals: &shell.layout.globals,
            viewport: (400.0, 240.0),
        },
    )?;
    drop(archives);
    // Pulse's body text and words are in the `Default` face, which holds the second slot.
    let primary = if shell.atlases[BODY].is_some() {
        BODY
    } else {
        ROWS
    };
    let rows = shell.atlases[primary]
        .as_ref()
        .ok_or("the menu holds no face")?;
    let substitution = substitution(title.prompts, shell.glyph_swap);
    let faces = Faces {
        atlas: rows,
        face_atlas: shell.atlases[BODY].as_ref(),
        face_role: shell.body_role,
        buttons_atlas: shell.atlases[TITLE].as_ref(),
        buttons_role: shell.title_role,
        substitution: &substitution,
        hud: HudStretch::default(),
    };
    let mut laid = Screen::default();
    laid.set(&still.list, &faces, 0);
    let mut pages = Pages::of(
        &still.sheet,
        [primary, BODY, TITLE].map(|slot| shell.atlases[slot].as_ref()),
        1,
    )
    .ok_or("out of memory for the loading screen")?;
    pages.lay_screen(0, still.grid, &laid, 1.0);
    // A picture is shown as the one after it is handed over, so it is drawn twice.
    for _ in 0..2 {
        screen.begin_frame(true);
        menu_gpu::draw_alone(screen, Some(&mut pages), None, slider);
        screen.end_frame(true);
    }
    screen.settle();
    Ok(())
}
