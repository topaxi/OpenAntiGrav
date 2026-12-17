//! The button stand-ins 2048's strings carry.
//!
//! None of its faces holds a button glyph (its front end is touch icons), so
//! `oag_ui` draws PromptFont's ([`Scope::Drawn`]). The codepoints are the ones
//! Pulse's family writes; 2048's own `FE_BACK_BUTTON` is `γ`, the circle
//! (`docs/ui/button-prompts.md`, "Other titles"). The other three are read by
//! that family, not off a 2048 string.

use oag_title::prompts::{Prompt, Prompts, Scope};

/// 2048's prompt table.
pub const PROMPTS: &Prompts = &Prompts {
    scope: Scope::Drawn,
    glyphs: &[
        ('ε', Prompt::Cross),
        ('γ', Prompt::Circle),
        ('δ', Prompt::Square),
        ('β', Prompt::Triangle),
    ],
};
