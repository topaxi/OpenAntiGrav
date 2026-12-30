//! The fade a changed `FRONT END STYLE` is hidden behind: the page sinks into its own ground,
//! the ground takes the new style's colour, and the page comes back in it.
//!
//! HD's original repaints in the frame the value changes
//! (`docs/formats/hd-frontend.md`, "The FE Style switch is live"). The fade is **ours**.

use oag_ui::frontend::Draw;

use super::MenuStage;

/// Ticks each of the three steps takes.
const STEP: u8 = 9;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// The old page going. Its ground is the only thing left at the end.
    Out,
    /// Covered, until the new style has been read.
    Held,
    /// The ground going from the old colour to the new one.
    Turn,
    /// The new page coming.
    In,
}

/// One change of style on its way.
#[derive(Debug, Clone)]
pub(crate) struct Restyle {
    phase: Phase,
    ticks: u8,
    from: [f32; 4],
    to: [f32; 4],
}

impl Restyle {
    /// A change starting on a page over `ground`. `before` is the one still running, whose
    /// cover it goes on from.
    pub(crate) fn begin(before: Option<&Self>, ground: [f32; 4]) -> Self {
        let (ticks, from) = before.map_or((0, ground), |before| {
            ((before.cover() * f32::from(STEP)) as u8, before.colour())
        });
        Self {
            phase: Phase::Out,
            ticks,
            from,
            to: from,
        }
    }

    /// Whether nothing of the page shows, so it may be swapped.
    pub(crate) fn covered(&self) -> bool {
        matches!(self.phase, Phase::Held | Phase::Turn)
    }

    /// The new page is in place, over `ground`; or the old one stays, over its own.
    pub(crate) fn landed(&mut self, ground: [f32; 4]) {
        self.from = self.colour();
        self.to = ground;
        self.ticks = 0;
        self.phase = if self.from == self.to {
            Phase::In
        } else {
            Phase::Turn
        };
    }

    /// One tick on. `false` once the page is back.
    pub(crate) fn tick(&mut self) -> bool {
        if self.phase == Phase::Held {
            return true;
        }
        self.ticks += 1;
        if self.ticks >= STEP {
            self.ticks = 0;
            self.phase = match self.phase {
                Phase::Out | Phase::Held => Phase::Held,
                Phase::Turn => Phase::In,
                Phase::In => return false,
            };
        }
        true
    }

    fn along(&self) -> f32 {
        f32::from(self.ticks) / f32::from(STEP)
    }

    /// How much of the page is covered, `0..=1`.
    pub(crate) fn cover(&self) -> f32 {
        match self.phase {
            Phase::Out => self.along(),
            Phase::Held | Phase::Turn => 1.0,
            Phase::In => 1.0 - self.along(),
        }
    }

    fn colour(&self) -> [f32; 4] {
        match self.phase {
            Phase::Out | Phase::Held => self.from,
            Phase::Turn => {
                let t = self.along();
                std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * t)
            }
            Phase::In => self.to,
        }
    }

    /// `list` under the cover. Over a paused race the page's own draws, everything from
    /// `page_from` on, thin out instead, so the race stays in sight.
    pub(crate) fn over(
        &self,
        mut list: Vec<Draw>,
        page_from: usize,
        covering: [f32; 4],
        over_race: bool,
    ) -> Vec<Draw> {
        let cover = self.cover();
        if over_race {
            list.iter_mut()
                .skip(page_from)
                .for_each(|draw| draw.fade(1.0 - cover));
        } else {
            let [r, g, b, _] = self.colour();
            list.push(Draw::Fill {
                rect: covering,
                color: [r, g, b, cover],
            });
        }
        list
    }
}

impl MenuStage {
    /// `list` with its ground out to the edges of the window, and a change of style on its way
    /// drawn over it. `backdrop_draws` is how many of
    /// its first draws are not the page's.
    pub(super) fn restyled(
        &self,
        mut list: Vec<Draw>,
        backdrop_draws: usize,
        over_race: bool,
        viewport: (f32, f32, f32, f32),
    ) -> Vec<Draw> {
        let covering = (self.skin.space()).covering((viewport.2 as u32, viewport.3 as u32));
        // The page's ground is authored for its own grid; the window's edges take it too, or a
        // white page has black lines there. The other titles' pages keep their bars.
        if self.skin.strip().is_some()
            && let Some(Draw::Fill { rect: own, .. }) = &self.frame.clear
            && let Some(Draw::Fill { rect, .. }) = list.first_mut()
            && rect == own
        {
            *rect = covering;
        }
        let Some(fade) = &self.restyle else {
            return list;
        };
        fade.over(list, backdrop_draws, covering, over_race)
    }
}

/// What a page over `frame` lies on.
pub(crate) fn ground(frame: &oag_ui::menu::Frame) -> [f32; 4] {
    match frame.clear {
        Some(Draw::Fill { color, .. }) => color,
        _ => [0.0, 0.0, 0.0, 1.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
    const WHITE: [f32; 4] = [1.0; 4];

    fn run(fade: &mut Restyle, ticks: u8) {
        for _ in 0..ticks {
            fade.tick();
        }
    }

    #[test]
    fn the_page_is_swapped_only_while_nothing_of_it_shows() {
        let mut fade = Restyle::begin(None, BLACK);
        assert_eq!(fade.cover(), 0.0, "it starts from the page as it stands");
        run(&mut fade, STEP - 1);
        assert!(!fade.covered());
        run(&mut fade, 1);
        assert!(fade.covered());
        run(&mut fade, 200);
        assert_eq!(fade.cover(), 1.0, "a slow read stays covered");
        assert_eq!(fade.colour(), BLACK);
        fade.landed(WHITE);
        assert_eq!(fade.colour(), BLACK, "the ground turns, it does not jump");
        run(&mut fade, STEP);
        assert_eq!((fade.cover(), fade.colour()), (1.0, WHITE));
        run(&mut fade, STEP - 1);
        assert!(!fade.tick(), "and it ends");
    }

    #[test]
    fn a_second_change_goes_on_from_where_the_first_stands() {
        let mut fade = Restyle::begin(None, BLACK);
        run(&mut fade, STEP);
        fade.landed(WHITE);
        run(&mut fade, STEP + 3);
        let again = Restyle::begin(Some(&fade), WHITE);
        assert!((again.cover() - fade.cover()).abs() < 0.12);
        assert_eq!(again.colour(), fade.colour());
    }

    #[test]
    fn over_a_paused_race_the_page_thins_and_the_race_stays() {
        let fill = Draw::Fill {
            rect: [0.0; 4],
            color: WHITE,
        };
        let mut fade = Restyle::begin(None, BLACK);
        run(&mut fade, STEP);
        let alpha = |draw: &Draw| match draw {
            Draw::Fill { color, .. } => color[3],
            _ => unreachable!(),
        };
        let paused = fade.over(vec![fill.clone(), fill.clone()], 1, [0.0; 4], true);
        assert_eq!(paused.iter().map(alpha).collect::<Vec<_>>(), [1.0, 0.0]);
        let menus = fade.over(vec![fill.clone(), fill], 1, [0.0; 4], false);
        assert_eq!(menus.len(), 3, "the ground goes over the whole page");
        assert_eq!(alpha(&menus[2]), 1.0);
    }
}
