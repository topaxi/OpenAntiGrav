//! What the 3DS calls the original's buttons, and the glyphs it draws for them. A confirms where
//! the PSP has its cross, B stands where it has the circle, X where it has the triangle.

use oag_raceplay::front::options::Options;
use oag_title::prompts::{MenuButtons, Prompt, PromptFamily, Prompts};
use oag_ui::menu::Menu;
use oag_ui::prompt::Substitution;
use oag_ui_screens::prompt::hints::ButtonNames;

use crate::Button;

/// The 3DS's name for the button the menus read as `button`.
#[must_use]
pub fn name(button: Button) -> &'static str {
    match button {
        Button::Cross => "A",
        Button::Circle => "B",
        Button::Triangle => "X",
        Button::Square => "Y",
        Button::L => "L",
        Button::R => "R",
        Button::Start => "START",
        Button::Select => "SELECT",
        Button::Up | Button::Down | Button::Left | Button::Right => "+Control Pad",
        Button::Flip | Button::Any => "",
    }
}

/// The MENU BACK row's values in the 3DS's button names, on any tree that holds it.
pub fn relabel(menu: &mut Menu) {
    for (value, button) in [("circle", Button::Circle), ("triangle", Button::Triangle)] {
        menu.relabel_choice("controls.menu_back", value, name(button));
    }
}

/// What the MENU BACK row means on `title`, on the pressing the data was converted from.
#[must_use]
pub fn menu_buttons(options: &Options, title: &'static oag_title::Title) -> MenuButtons {
    options.menu_buttons(title, oag_title::Platform::Psp)
}

/// The name of the button that leaves a page.
#[must_use]
pub fn back_name(buttons: MenuButtons) -> &'static str {
    name(if buttons.back == Prompt::Triangle {
        Button::Triangle
    } else {
        Button::Circle
    })
}

/// The words the name and tag prompts put on the 3DS's buttons. Y deletes.
#[must_use]
pub fn button_names(buttons: MenuButtons) -> ButtonNames {
    ButtonNames {
        accept: name(Button::Cross),
        delete: name(Button::Square),
        back: back_name(buttons),
    }
}

/// The disc's button glyphs as the 3DS draws them: the cross as A and, where MENU BACK exchanges
/// them, the circle as X and the triangle as B.
#[must_use]
pub fn substitution(prompts: &Prompts, glyph_swap: bool) -> Substitution {
    let shown = move |prompt| {
        let prompt = match prompt {
            Prompt::Circle if glyph_swap => Prompt::Triangle,
            Prompt::Triangle if glyph_swap => Prompt::Circle,
            other => other,
        };
        match prompt {
            Prompt::Cross => Prompt::Circle,
            Prompt::Circle => Prompt::Cross,
            other => other,
        }
    };
    Substitution::of_family(prompts, PromptFamily::Nintendo, &shown, &|_| Vec::new())
}
