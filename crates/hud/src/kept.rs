//! The draws of a HUD kept from one picture to the next.
//!
//! Most widgets of a HUD show the same for seconds on end, while the speed and the clocks change
//! on every tick. A list laid out once is therefore kept with the readout it was laid out from.
//! While the next readout is the same but for its [`Live`](super::live::Live) values, only the
//! widgets that read one that changed are laid out again; any other readout is laid out whole.
//!
//! Nothing says of a widget what it depends on. A live value notes its own reads, and everything
//! else is compared; what a list is laid out from besides its readout is in [`KeptAssets`],
//! which forgets the list as soon as anybody can write there.

use std::cell::RefCell;
use std::ops::{Deref, DerefMut};

use oag_ui::frontend::Draw;

use super::draw::{Context, Frame, recorded_list};
use super::live::Fields;
use super::widgets::{self, LabelRules, Marks, Pass};
use super::{Assets, Readout};

/// A widget by its place in the layout, or what is laid out alone like one.
#[derive(Clone, Copy)]
pub(super) enum Widget {
    Sprite(usize),
    Label(usize),
    /// The gauge a title draws as models ([`super::bar_models`]).
    BarModels,
}

/// How long a frame's lists are: the sprites, the four faces' texts, the columns and the
/// absorb stamps.
type Lengths = [usize; 7];

fn lengths(frame: &Frame, marks: &Marks) -> Lengths {
    [
        frame.sprites.len(),
        frame.hud_text.len(),
        frame.small_text.len(),
        frame.default_text.len(),
        frame.skin_text.len(),
        frame.columns.len(),
        marks.absorbed.len(),
    ]
}

/// A widget that read live values, and where in the frame its draws are.
struct Part {
    widget: Widget,
    read: Fields,
    from: Lengths,
    count: Lengths,
}

/// What a list notes of itself while it is laid out. The default one notes nothing.
#[derive(Default)]
pub(super) struct Record {
    on: bool,
    parts: Vec<Part>,
    pub rules: Option<LabelRules>,
    /// Live values were read outside a widget that can be laid out alone.
    loose: bool,
    whole: bool,
}

impl Record {
    pub fn open(&mut self, readout: &Readout) {
        self.parts.clear();
        self.rules = None;
        self.loose = false;
        self.whole = false;
        readout.take_reads();
    }

    /// Call ahead of a widget.
    pub fn before(&mut self, readout: &Readout, frame: &Frame, marks: &Marks) -> Lengths {
        if !self.on {
            return Lengths::default();
        }
        self.loose |= readout.take_reads() != 0;
        lengths(frame, marks)
    }

    /// Call behind a widget, with what [`Self::before`] gave.
    pub fn widget(
        &mut self,
        readout: &Readout,
        widget: Widget,
        from: Lengths,
        frame: &Frame,
        marks: &Marks,
    ) {
        if !self.on {
            return;
        }
        let read = readout.take_reads();
        if read == 0 {
            return;
        }
        let now = lengths(frame, marks);
        let count: Lengths = std::array::from_fn(|i| now[i] - from[i]);
        // A stamp has gone into the frame's glow by the end of the list.
        self.loose |= count[6] != 0;
        self.parts.push(Part {
            widget,
            read,
            from,
            count,
        });
    }

    /// Call at the end of a list. One that was `smeared` has its draws elsewhere.
    pub fn close(&mut self, readout: &Readout, smeared: bool) {
        self.loose |= readout.take_reads() != 0;
        self.whole = self.on && !self.loose && !smeared;
    }
}

/// The last list, and what it was laid out from.
#[derive(Default)]
struct Kept {
    readout: Readout,
    frame: Frame,
    record: Record,
    /// Where a widget is laid out alone.
    spare: Frame,
    /// How many lists were kept.
    followed: u32,
}

impl Kept {
    fn list(&mut self, cx: &Context<'_>, readout: Readout) -> &Frame {
        if self.follow(cx, &readout) {
            self.followed += 1;
        } else {
            self.record.on = true;
            self.frame = recorded_list(cx, &readout, &mut self.record);
            self.readout = readout;
        }
        &self.frame
    }

    /// Puts the kept list on `now`. `false` where all of it has to be laid out.
    fn follow(&mut self, cx: &Context<'_>, now: &Readout) -> bool {
        let Some(rules) = self.record.rules.filter(|_| self.record.whole) else {
            return false;
        };
        let changed = self.readout.follow(now);
        if self.readout != *now {
            return false;
        }
        self.readout.take_reads();
        let pass = Pass {
            cx,
            readout: &self.readout,
            styles: self.readout.ext.styles(),
        };
        for part in &mut self.record.parts {
            if part.read & changed == 0 {
                continue;
            }
            let (new, mut marks) = (&mut self.spare, Marks::default());
            match part.widget {
                Widget::Sprite(at) => {
                    widgets::sprite(&pass, &cx.layout.sprites[at], new, &mut marks);
                }
                Widget::Label(at) => {
                    widgets::label(&pass, &rules, &cx.layout.labels[at], new);
                }
                Widget::BarModels => {
                    new.sprites
                        .extend(super::bar_models::bar_model_draws(cx, &self.readout));
                }
            }
            part.read = self.readout.take_reads();
            let fits = lengths(new, &marks) == part.count;
            let old = &mut self.frame;
            let lists: [(&mut Vec<Draw>, &mut Vec<Draw>); 5] = [
                (&mut new.sprites, &mut old.sprites),
                (&mut new.hud_text, &mut old.hud_text),
                (&mut new.small_text, &mut old.small_text),
                (&mut new.default_text, &mut old.default_text),
                (&mut new.skin_text, &mut old.skin_text),
            ];
            for (list, (new, old)) in lists.into_iter().enumerate() {
                put(new, &mut old[part.from[list]..], fits);
            }
            put(&mut new.columns, &mut old.columns[part.from[5]..], fits);
            if !fits {
                return false;
            }
        }
        true
    }
}

/// Moves `new` over the start of `old` where it `fits`, and leaves it empty in any case.
fn put<T>(new: &mut Vec<T>, old: &mut [T], fits: bool) {
    let new = new.drain(..);
    if fits {
        for (new, old) in new.zip(old) {
            *old = new;
        }
    }
}

/// A race's HUD assets with the last list drawn from them.
///
/// Reads as [`Assets`]. Taking them mutably forgets the list, so nothing it was laid out from
/// can change under it: the layout, the strings, the sheet, the fonts.
pub struct KeptAssets {
    assets: Assets,
    kept: RefCell<Kept>,
}

impl std::fmt::Debug for KeptAssets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.assets.fmt(f)
    }
}

impl KeptAssets {
    #[must_use]
    pub fn new(assets: Assets) -> Self {
        Self {
            assets,
            kept: RefCell::default(),
        }
    }

    /// How many lists were not laid out whole since the assets were last taken mutably.
    #[must_use]
    pub fn followed(&self) -> u32 {
        self.kept.borrow().followed
    }

    /// Gives `then` what [`super::draw_list`] makes of `readout`, laid out as far as it is not
    /// what it was. `None` without a layout.
    pub fn list<R>(
        &self,
        readout: Readout,
        then: impl FnOnce(&Context<'_>, &Frame) -> R,
    ) -> Option<R> {
        let cx = self.assets.context()?;
        Some(then(&cx, self.kept.borrow_mut().list(&cx, readout)))
    }
}

impl Deref for KeptAssets {
    type Target = Assets;

    fn deref(&self) -> &Assets {
        &self.assets
    }
}

impl DerefMut for KeptAssets {
    fn deref_mut(&mut self) -> &mut Assets {
        self.kept = RefCell::default();
        &mut self.assets
    }
}
