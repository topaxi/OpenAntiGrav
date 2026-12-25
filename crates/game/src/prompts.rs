//! What the button prompts draw for the controller the player holds: the front end's Back and
//! Help, the footer's reset prompt and the run state. The glyph of each control on each family
//! of pad is [`oag_ui::prompt::glyph_name`].

use oag_gameplay::input::Button;
use oag_input::prompt::PromptStyle;
use oag_title::prompts::{Prompt, PromptFamily, Prompts};
use oag_ui::prompt::Substitution;

/// The Back and Help buttons the front end reads on `title`'s `platform` pressing under `choice`,
/// for a screen whose own `Redirect` opens Help on `authored_help` (`Button::Triangle` where it
/// authors none). Every screen model that takes Back is handed this
/// (`oag_ui::roles::Roles`); `oag_title::Title::menu_buttons` decides it.
///
/// An `authored_help` that is neither face button (a screen whose Help opens on the square) is kept
/// as it is: Back does not displace it.
#[must_use]
pub fn roles(
    title: &oag_title::Title,
    platform: oag_disc::Platform,
    choice: oag_title::prompts::MenuBack,
    authored_help: Button,
) -> oag_ui::roles::Roles {
    let prompt = match authored_help {
        Button::Circle => Prompt::Circle,
        _ => Prompt::Triangle,
    };
    let buttons = title.menu_buttons(platform, choice, prompt);
    oag_ui::roles::Roles {
        back: oag_ui::hints::button_of(buttons.back),
        help: if matches!(authored_help, Button::Circle | Button::Triangle) {
            oag_ui::hints::button_of(buttons.help)
        } else {
            authored_help
        },
    }
}

/// The button that leaves the disc chooser's key prompt under `choice`.
///
/// The chooser runs before any title is known, so there is no pressing's own Back to follow: the
/// player's `circle` or `triangle` holds, and `original` takes the platform-neutral circle
/// (`docs/ui/back-and-help.md`, "What stays on the physical button").
#[must_use]
pub fn chooser_back(choice: oag_title::prompts::MenuBack) -> Button {
    match choice {
        oag_title::prompts::MenuBack::Triangle => Button::Triangle,
        oag_title::prompts::MenuBack::Original | oag_title::prompts::MenuBack::Circle => {
            Button::Circle
        }
    }
}

/// The substitution a title's prompts draw with on `family`, or none for the
/// disc's own glyphs (`family` `None`).
///
/// `bound_keys` answers which keys the keyboard currently binds to a button;
/// only the keyboard family reads it.
///
/// `exchange` draws the circle's and the triangle's glyphs the other way round
/// (`oag_title::prompts::MenuButtons::glyph_swap`): the disc authors a footer for its own Back
/// button and the player has chosen the other.
#[must_use]
pub fn substitution(
    prompts: &Prompts,
    family: Option<PromptFamily>,
    exchange: bool,
    bound_keys: &dyn Fn(Button) -> Vec<&'static str>,
) -> Substitution {
    let Some(family) = family else {
        return if exchange {
            Substitution::exchanging(prompts, Prompt::Circle, Prompt::Triangle)
        } else {
            Substitution::reading(prompts)
        };
    };
    let shown = |prompt| {
        if exchange {
            oag_title::prompts::exchanged(prompt)
        } else {
            prompt
        }
    };
    Substitution::of_family(prompts, family, &shown, bound_keys)
}

/// Whether `title`'s footers on `platform` draw the circle's and the triangle's glyphs
/// exchanged under `settings`: the chosen Back button is not the one the disc authored them for.
#[must_use]
pub fn glyphs_exchanged(
    title: &oag_title::Title,
    platform: oag_disc::Platform,
    settings: &crate::settings::Settings,
) -> bool {
    title
        .menu_buttons(
            platform,
            settings.controls.menu_back_value(),
            Prompt::Triangle,
        )
        .glyph_swap
}

/// Sets `renderer`'s substitution for a capture: no device to follow, so only
/// a family `settings` forces changes anything.
pub fn install(
    renderer: &mut crate::render::Renderer,
    title: &oag_title::Title,
    platform: oag_disc::Platform,
    settings: &crate::settings::Settings,
) {
    let exchange = glyphs_exchanged(title, platform, settings);
    let bindings = settings.controls.live_bindings();
    renderer.set_prompt_substitution(substitution(
        title.prompts,
        forced_family(settings.controls.prompt_style_value()),
        exchange,
        &|button| bindings.names_for(button),
    ));
}

/// The button prompts' run state: the `--prompt-style` override, which wins
/// over `[controls] prompt_style`, and the family last logged.
#[derive(Debug, Default)]
pub struct PromptState {
    /// `--prompt-style`.
    pub style_override: Option<PromptStyle>,
    /// The family last logged, so a change is one line and a steady state none.
    pub family_logged: Option<Option<PromptFamily>>,
}

/// The family a run with no device to watch draws: only a family forced by
/// `style` counts; `auto` has seen no input, so it is the disc's own.
#[must_use]
pub fn forced_family(style: PromptStyle) -> Option<PromptFamily> {
    match style {
        PromptStyle::Family(family) => Some(family),
        PromptStyle::Auto | PromptStyle::Original => None,
    }
}

#[cfg(test)]
mod tests;

/// The faces the front end's footer legend and reset prompt draw with: the menu face's ratios
/// and, on a title whose renderer holds the `small` face in a glyph slot
/// ([`oag_title::MenuSkin::small_font`]), that slot, so the button glyphs draw in it at its own size.
#[must_use]
pub fn footer_faces(skin: &oag_ui::menu::Skin) -> oag_ui_screens::picker::FaceScales {
    oag_ui_screens::picker::FaceScales {
        small_role: skin.small_font(),
        ..oag_ui_screens::picker::FaceScales::default()
    }
}

/// The footer's reset prompt (the title's `Square` glyph and `RESET TO DEFAULT`) while the
/// selected row is off its default, drawn the way `Confirm` is so the prompt system redraws
/// the glyph for the device in use, and the rect it occupies for a tap. `None` when there is
/// nothing to reset or the source's legend authors no `Confirm` to model it on. Shared by
/// the live menu stage and `--menu-page`.
///
/// A title whose glyphs are unread has no stand-in to redraw, so its prompt names the keys
/// bound to the button after the words instead (`bindings`, the same lookup the Controls page
/// reads) - the device-aware glyph waits on that title's `Prompts` table being measured.
#[must_use]
pub fn reset_prompt(
    menu: &oag_ui::menu::Menu,
    legend: Option<&oag_ui_screens::campaign::footer::NavigationLegend>,
    faces: &oag_ui_screens::picker::FaceScales,
    bindings: &dyn Fn(Button) -> Vec<&'static str>,
    measure: &dyn Fn(&str, &str, f32) -> f32,
    width: f32,
    blocked: &[[f32; 4]],
) -> Option<(Vec<oag_ui::frontend::Draw>, [f32; 4])> {
    let mut word = menu.reset_offered()?.to_string();
    let glyph = menu.reset_glyph();
    if glyph.is_none() {
        let keys = bindings(Button::Square).join(" / ");
        if !keys.is_empty() {
            word = format!("{word} ({keys})");
        }
    }
    legend?.reset_prompt(glyph, &word, faces, measure, width, blocked)
}
