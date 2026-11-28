//! What a build cannot do for a mod, and what the menus do about it.
//!
//! A build that holds one disc (the browser's: the page picks one image) does not offer a
//! mod whose `needs-titles` name another title's disc, or whose `needs-title-count` is more
//! than one: nothing could ever supply them. A build
//! with no `extensions` feature lists a mod that is only a simulation module (no track,
//! campaign or fallback entries of its own), dimmed, with the reason
//! (`docs/tools/web.md`, "Official mods").

use oag_ui::language::StringTable;

use super::{Listing, Mods, words};

/// What this build can do with a mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildLimits {
    /// Only the picked disc can be read.
    pub one_disc: bool,
    /// Mod WebAssembly modules run.
    pub extensions: bool,
}

impl BuildLimits {
    /// The limits of the build this code is compiled into.
    #[must_use]
    pub const fn of_this_build() -> Self {
        Self {
            one_disc: cfg!(target_arch = "wasm32"),
            extensions: cfg!(feature = "extensions"),
        }
    }
}

impl Mods {
    /// Judges the mods by `limits` rather than this build's own.
    #[must_use]
    pub fn with_limits(mut self, limits: BuildLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Whether `module` needs a disc other than `slug`'s, named (`needs-titles`) or counted
    /// (`needs-title-count`), in a build that can only ever read one.
    pub(super) fn needs_another_disc(&self, module: &oag_mod::Mod, slug: &str) -> bool {
        let manifest = &module.manifest;
        self.limits.one_disc
            && (manifest.needs_title_count.is_some_and(|count| count > 1)
                || manifest
                    .needs_titles
                    .iter()
                    .any(|needed| !needed.eq_ignore_ascii_case(slug)))
    }

    /// Leaves out every mod that is only a simulation module this build cannot run, listing
    /// each with the reason and naming the enabled ones in the load report. A mod with tracks,
    /// campaigns or fallback entries stays in: those work without the module.
    pub(super) fn leave_out_unrunnable(
        &self,
        strings: &StringTable,
        left_out: &mut Vec<String>,
        report: &mut Vec<String>,
        listed: &mut Vec<Listing>,
    ) {
        if self.limits.extensions {
            return;
        }
        let (id, english) = words::NO_EXTENSIONS;
        for module in &self.player {
            if !is_only_a_module(module) || left_out.contains(&module.manifest.id) {
                continue;
            }
            if !self.disabled.contains(&module.manifest.id) {
                report.push(unrunnable_line(&module.manifest.id));
            }
            listed.push(Listing::loaded(
                module,
                Vec::new(),
                false,
                false,
                Some(strings.get_or_fallback(id, english).to_string()),
            ));
            left_out.push(module.manifest.id.clone());
        }
    }
}

/// Whether `module` carries a rules module and nothing that works without it.
fn is_only_a_module(module: &oag_mod::Mod) -> bool {
    module
        .manifest
        .extension
        .as_ref()
        .is_some_and(|e| e.rules.is_some())
        && module.files_under("tracks", "toml").is_empty()
        && module.files_under("campaigns", "toml").is_empty()
        && !super::has_fallback_entries(module)
}

/// The load report's line for a simulation module this build does not run.
pub(super) fn unrunnable_line(id: &str) -> String {
    format!(
        "mod {id}: its simulation module does not run, this build has no `extensions` feature \
         (on by default; off on the web and iOS, or with `OAG_NO_EXTENSIONS`/\
         `--no-default-features`)"
    )
}
