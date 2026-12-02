//! The loading block of the `Dev` overlay: one row per thread that is doing load work now.
//!
//! Plain data in, [`Draw`]s out, like [`super::mods`]: the composition root maps
//! `oag_assets::load_trace::live::Row` into a [`Row`], so this crate knows no loader. Bottom
//! left, where nothing else of the overlay sits.
//!
//! Layout is chosen, not measured.

use oag_ui::frontend::{Align, Draw};

use super::{EDGE, LINE, Overlay, PAD, PANEL, TEXT};

/// The panel's width in grid units. Chosen.
pub const WIDTH: f32 = 478.0;
/// Where the stage name starts, from the panel's left edge.
const STAGE_X: f32 = 76.0;
/// The right edge of the elapsed time column.
const TIME_RIGHT: f32 = 400.0;
/// The right edge of the bytes column.
const BYTES_RIGHT: f32 = 470.0;
/// Longest stage name drawn, in glyphs; a longer one is cut.
const STAGE_GLYPHS: usize = 44;

/// One thread's innermost open stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The thread's name.
    pub thread: String,
    /// What it is doing.
    pub stage: String,
    /// How long that has been going on, in milliseconds.
    pub ms: f32,
    /// Bytes it has taken from the disc since the stage began; 0 where it has read none.
    pub stored: u64,
}

fn bytes(stored: u64) -> String {
    match stored {
        0 => String::new(),
        1..=1_048_575 => format!("{} KB", stored / 1024),
        _ => format!("{:.1} MB", stored as f32 / (1024.0 * 1024.0)),
    }
}

/// The block with its bottom-left corner at (`EDGE`, `bottom`). Nothing unless `mode` is
/// [`Overlay::Dev`] and some thread is loading.
#[must_use]
pub fn draw_list(mode: Overlay, rows: &[Row], bottom: f32) -> Vec<Draw> {
    if mode != Overlay::Dev || rows.is_empty() {
        return Vec::new();
    }
    let height = PAD * 2.0 + (rows.len() + 1) as f32 * LINE;
    let top = bottom - height;
    let mut out = vec![Draw::Fill {
        rect: [EDGE, top, WIDTH, height],
        color: PANEL,
    }];
    let mut text = |x: f32, row: usize, align: Align, text: String| {
        out.push(Draw::Text {
            x: EDGE + x,
            y: top + PAD + row as f32 * LINE,
            scale: 1.0,
            color: TEXT,
            border: None,
            align,
            text,
            wrap_width: None,
        });
    };
    text(PAD, 0, Align::Left, "LOADING".to_string());
    for (index, row) in rows.iter().enumerate() {
        let index = index + 1;
        text(PAD, index, Align::Left, row.thread.to_uppercase());
        let stage: String = row.stage.chars().take(STAGE_GLYPHS).collect();
        text(STAGE_X, index, Align::Left, stage.to_uppercase());
        text(TIME_RIGHT, index, Align::Right, format!("{:.0} MS", row.ms));
        text(BYTES_RIGHT, index, Align::Right, bytes(row.stored));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(thread: &str, stage: &str, ms: f32, stored: u64) -> Row {
        Row {
            thread: thread.to_string(),
            stage: stage.to_string(),
            ms,
            stored,
        }
    }

    fn texts(list: &[Draw]) -> Vec<String> {
        list.iter()
            .filter_map(|d| match d {
                Draw::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn dev_shows_a_row_per_thread_with_its_stage_time_and_bytes() {
        let rows = [
            row("race-load", "track model", 412.4, 3_355_443),
            row("race-build", "warm up", 20.0, 0),
        ];
        let list = draw_list(Overlay::Dev, &rows, 300.0);
        assert_eq!(
            texts(&list),
            [
                "LOADING",
                "RACE-LOAD",
                "TRACK MODEL",
                "412 MS",
                "3.2 MB",
                "RACE-BUILD",
                "WARM UP",
                "20 MS",
                ""
            ]
        );
    }

    #[test]
    fn the_block_rests_on_the_bottom_edge_it_is_given() {
        let rows = [row("race-load", "cameras", 1.0, 2048)];
        let list = draw_list(Overlay::Dev, &rows, 300.0);
        let Draw::Fill { rect, .. } = list[0] else {
            panic!("the panel's fill leads the list");
        };
        assert_eq!(rect[1] + rect[3], 300.0);
        assert_eq!(rect[0], EDGE);
    }

    #[test]
    fn no_other_mode_and_no_loading_thread_draw_anything() {
        let rows = [row("race-load", "cameras", 1.0, 0)];
        for mode in [Overlay::Off, Overlay::Fps, Overlay::Pacing] {
            assert!(draw_list(mode, &rows, 300.0).is_empty(), "{mode}");
        }
        assert!(draw_list(Overlay::Dev, &[], 300.0).is_empty());
    }

    #[test]
    fn a_long_stage_name_is_cut() {
        let rows = [row("t", &"x".repeat(80), 1.0, 0)];
        let list = draw_list(Overlay::Dev, &rows, 300.0);
        assert_eq!(texts(&list)[2].len(), STAGE_GLYPHS);
    }
}
