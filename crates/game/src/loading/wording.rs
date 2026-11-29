//! What the loading screen *says* about a wait: the heading, the counts, the
//! percentage, the bar's fraction and the step line.
//!
//! Split out of `loading.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. It is a real
//! seam rather than a cut at a line number: everything here is a pure function
//! of `(Phase, &Progress)` returning a string or a number, with no state and no
//! atlas, and `Screen::draw_list` is the only caller. The layout - where those
//! strings go and what colour they are - stays in the parent.

use oag_ui::language::StringTable;

use super::{Phase, Progress};

/// Looks `id` up in `table`, substituting any `{name}` placeholders in
/// `subs` into whichever string was found - the table's own translation if
/// it has one, `literal` otherwise.
///
/// The fallback is exactly `resolve()`'s in `oag_ui::menu::definition`: a row
/// with no override keeps the text this project invented, untouched. The
/// placeholder substitution is the one thing every string here needed that
/// a menu row never did - every string composed on this screen carries at
/// least one dynamic number - so it is `String::replace` after the lookup
/// rather than `format!`, which cannot take a runtime template. A
/// translation is free to move `{done}`/`{total}`/`{verb}` anywhere in its
/// own text; only the literal names have to match.
fn resolved(table: &StringTable, id: &str, literal: &str, subs: &[(&str, &str)]) -> String {
    let mut out = table.get_or_fallback(id, literal).to_string();
    for (name, value) in subs {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// What the current load is doing, under the entry name it is doing it to.
///
/// `None` draws nothing: a phase with no step to report has no line, rather than
/// a line saying it has nothing to report.
pub(super) fn step_line(phase: Phase, strings: &StringTable) -> Option<String> {
    let Phase::Media(step) = phase else {
        return None;
    };
    Some(match step? {
        crate::movie::Step::Decoding => {
            resolved(strings, "OAG_LOADING_STEP_DECODING", "decoding", &[])
        }
    })
}

/// What the screen calls what it is doing.
pub(super) fn heading(phase: Phase, progress: &Progress, strings: &StringTable) -> String {
    if progress.planning {
        return resolved(
            strings,
            "OAG_LOADING_READING_ARCHIVES",
            "READING THE ARCHIVES",
            &[],
        );
    }
    if !counted(progress) {
        // Nothing to count: a boot whose title names no movie at all, which is
        // the one case the media phase has no work in. See [`counted`].
        return resolved(strings, "OAG_LOADING_GENERIC", "LOADING", &[]);
    }
    if progress.finished {
        return resolved(strings, "OAG_LOADING_READY", "READY", &[]);
    }
    match phase {
        Phase::Media(_) => resolved(strings, "OAG_LOADING_LOADING_MOVIES", "LOADING MOVIES", &[]),
        Phase::Prefetch => resolved(
            strings,
            "OAG_LOADING_CONVERTING_ASSETS",
            "CONVERTING ASSETS",
            &[],
        ),
        // Unreachable in practice - a race load reports no total, so `counted`
        // has already returned "LOADING" above - and answered rather than
        // panicked, because a caller that did hand this a counted race would
        // get a true heading instead of a crash.
        Phase::Race => resolved(strings, "OAG_LOADING_GENERIC", "LOADING", &[]),
    }
}

/// Whether there is a conversion being counted, and so whether the bar, the
/// done/total pair and the percentage have anything to say.
///
/// **`false` is now the rare case, and it is the honest one.** Both of the
/// screen's waits count what they are doing - the media phase from
/// [`crate::boot::worker::MediaPlan::loads`], the prefetch worker from its own planning
/// pass - so a total of zero means there is genuinely nothing to count: a title
/// whose chain names no movie, on a run with no `--prefetch`. Drawing the row
/// anyway gave `0 / 0` beside a full bar reading `100%`, which describes nothing
/// and looks like a bug in the counter rather than an absence of one.
///
/// The three are one row and go together. An earlier build hid all three on
/// every ordinary boot, because the media phase reported no counts at all and so
/// looked like that empty case; the bar is back because the counts behind it are
/// real, not because the gate was loosened.
///
/// `planning` counts as counted: a worker that has not finished its walk has a
/// total of zero and is certainly converting something.
pub(super) fn counted(progress: &Progress) -> bool {
    progress.planning || progress.total > 0
}

/// How full the bar is, from `0.0` to `1.0`.
///
/// **Each load owns one slice of the bar.** A movie load that has opened its
/// decoder ([`Decoding`](crate::movie::Step::Decoding)) has done the whole of
/// its work, so its slice is full; one that has reported nothing has not
/// started. The sound loads report no step and hold their slices at the
/// boundary until they finish.
pub(super) fn fraction(phase: Phase, progress: &Progress) -> f32 {
    let base = progress.fraction().clamp(0.0, 1.0);
    if progress.total == 0 {
        return base;
    }
    let Phase::Media(Some(step)) = phase else {
        return base;
    };
    let within = match step {
        crate::movie::Step::Decoding => 1.0,
    };
    (base + within / progress.total as f32).clamp(0.0, 1.0)
}

/// The done/total pair, and the two counts that only matter when they are not
/// zero.
///
/// `cached` is worth showing because it is most of the number on any run after
/// the first, and a screen reporting `0 of 4` on a disc with 115 assets looks
/// broken without it. `failed` is worth showing for the opposite reason: it is
/// normally zero, and a run where it is not should say so while it is still on
/// screen rather than only in the summary line at the end.
pub(super) fn counts(phase: Phase, progress: &Progress, strings: &StringTable) -> String {
    if progress.planning {
        return resolved(
            strings,
            "OAG_LOADING_COUNTING",
            "counting what needs converting",
            &[],
        );
    }
    // `cached` and `failed` below are always zero in the media phase - nothing
    // there is skipped for being cached, and a reel that will not load is a
    // report line rather than a failure the screen counts - so the two branches
    // differ only in the verb. The verb is baked into its own template rather
    // than substituted into a shared one: a translation may need a different
    // word order for "loaded" than for "converted", not just a different word.
    let (id, literal) = match phase {
        Phase::Media(_) => ("OAG_LOADING_COUNTS_LOADED", "{done} / {total} loaded"),
        Phase::Prefetch => ("OAG_LOADING_COUNTS_CONVERTED", "{done} / {total} converted"),
        // See the heading above: a race load counts nothing, so this is the
        // honest verb for a caller that counted one anyway.
        Phase::Race => ("OAG_LOADING_COUNTS_LOADED", "{done} / {total} loaded"),
    };
    let subs = [
        ("done", progress.done.to_string()),
        ("total", progress.total.to_string()),
    ];
    let subs: Vec<(&str, &str)> = subs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut out = resolved(strings, id, literal, &subs);
    if progress.cached > 0 {
        out.push_str(&resolved(
            strings,
            "OAG_LOADING_COUNTS_CACHED_SUFFIX",
            ", {cached} already cached",
            &[("cached", &progress.cached.to_string())],
        ));
    }
    if progress.failed > 0 {
        out.push_str(&resolved(
            strings,
            "OAG_LOADING_COUNTS_FAILED_SUFFIX",
            ", {failed} failed",
            &[("failed", &progress.failed.to_string())],
        ));
    }
    out
}

/// The bar's own fill as a whole percentage.
///
/// **The same [`fraction`] the bar is drawn from, deliberately.** They sit on one
/// row saying the same thing, and a figure that disagreed with the width beside
/// it would make both look wrong - which is exactly what reading the plain
/// `done / total` here would do now that the bar sub-fills its current slice.
///
/// Blank while planning: [`Progress::fraction`] is `1.0` before anything has
/// been counted, which is the honest answer to "how much of nothing is left"
/// and reads as `100%` on a screen that has only just opened.
pub(super) fn percentage(phase: Phase, progress: &Progress) -> String {
    if progress.planning {
        return String::new();
    }
    format!("{}%", (fraction(phase, progress) * 100.0).round())
}

/// How long [`estimated_fraction`] takes to reach two thirds of the bar: four
/// seconds at 60 Hz.
///
/// **Chosen, not measured.** A race load counts nothing - `race::load` and the
/// scene build behind it report no progress - so this is a guess at the wait,
/// not a reading of it. Four seconds puts the bar at 86 % after the eight a
/// release build takes to build a Pulse or HD scene on a desktop (see
/// `docs/architecture/race-load-transition.md`), and still moving after the
/// longer wait a Steam Deck will have.
pub(super) const ESTIMATE_TICKS: f32 = 240.0;

/// A time-based fill for a race load's bar: `1 - e^(-ticks / ESTIMATE_TICKS)`,
/// which always moves and never arrives, and the whole bar once the wait is
/// over.
///
/// **A stand-in, asked for.** The original fills this bar from its own
/// loader, which this build does not reproduce; an empty trough read as a
/// stuck screen. The curve slows rather than stops so a long load never looks
/// finished early, and `finished` is the one real fact it carries.
pub(super) fn estimated_fraction(ticks: u32, finished: bool) -> f32 {
    if finished {
        return 1.0;
    }
    1.0 - (-(ticks as f32) / ESTIMATE_TICKS).exp()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn counted_progress() -> Progress {
        Progress {
            total: 1,
            finished: true,
            ..Progress::default()
        }
    }

    #[test]
    fn an_id_with_an_override_resolves_to_it() {
        let mut table = StringTable::default();
        table.merge(HashMap::from([(
            "OAG_LOADING_READY".to_string(),
            "PRET".to_string(),
        )]));
        assert_eq!(
            heading(Phase::default(), &counted_progress(), &table),
            "PRET"
        );
    }

    #[test]
    fn an_id_with_no_override_falls_back_to_the_current_literal() {
        let table = StringTable::default();
        assert_eq!(
            heading(Phase::default(), &counted_progress(), &table),
            "READY"
        );
    }

    /// A translation is free to move `{done}`/`{total}` anywhere in its own
    /// text - proved by putting them in the opposite order from the English
    /// literal.
    #[test]
    fn a_translation_may_reorder_a_templates_placeholders() {
        let mut table = StringTable::default();
        table.merge(HashMap::from([(
            "OAG_LOADING_COUNTS_CONVERTED".to_string(),
            "{total} sur {done}".to_string(),
        )]));
        let progress = Progress {
            done: 3,
            total: 10,
            ..Progress::default()
        };
        assert_eq!(counts(Phase::Prefetch, &progress, &table), "10 sur 3");
    }

    /// The cached/failed suffixes override independently of the main
    /// `done / total <verb>` template and of each other.
    #[test]
    fn counts_suffixes_override_independently_of_the_main_line() {
        let mut table = StringTable::default();
        table.merge(HashMap::from([(
            "OAG_LOADING_COUNTS_CACHED_SUFFIX".to_string(),
            ", {cached} deja en cache".to_string(),
        )]));
        let progress = Progress {
            done: 4,
            total: 10,
            cached: 2,
            ..Progress::default()
        };
        assert_eq!(
            counts(Phase::Prefetch, &progress, &table),
            "4 / 10 converted, 2 deja en cache"
        );
    }

    #[test]
    fn counts_falls_back_to_the_literal_when_nothing_overrides_it() {
        let table = StringTable::default();
        let progress = Progress {
            done: 4,
            total: 10,
            failed: 1,
            ..Progress::default()
        };
        assert_eq!(
            counts(Phase::Media(None), &progress, &table),
            "4 / 10 loaded, 1 failed"
        );
    }

    /// One [`StringTable`] answers every call it is handed, rather than being
    /// rebuilt per line - the same table a caller like `Screen::new` builds
    /// once and holds. A stray "build a fresh table per call" regression
    /// would still pass the tests above, since a fresh empty table falls back
    /// to the same literals; what this pins is that a *populated* table's
    /// answer is stable across repeated calls against the one instance, which
    /// is the only thing "shared" is observable proof of here.
    #[test]
    fn one_table_answers_every_call_it_is_passed_to() {
        let mut table = StringTable::default();
        table.merge(HashMap::from([(
            "OAG_LOADING_READY".to_string(),
            "PRET".to_string(),
        )]));
        for _ in 0..3 {
            assert_eq!(
                heading(Phase::default(), &counted_progress(), &table),
                "PRET"
            );
        }
    }
}
