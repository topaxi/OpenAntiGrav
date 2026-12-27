//! A finished race's screen: the disc's results table and end menu, or the pages of a title
//! that ends a race with Wipeout Pure's chain.

use std::rc::Rc;

use n3ds_drive::Input;
use n3ds_drive::field::Field;
use n3ds_drive::pure_results::{Loaded, Pages};
use n3ds_drive::results::{Board, Chosen};
use n3ds_drive::shell::Shell;
use oag_raceplay::front::{Offer, Pick};
use oag_ui::frontend::Draw;
use oag_ui_screens::endrace::pure::next_circuit;

use crate::{machine, menu_gpu, ms, now};

pub enum Finished {
    Table(Board),
    Pure(Box<Pages>),
}

/// Pure's pages off the disc, read as the program starts its first race and kept, so that no
/// finish reads the card.
pub fn read_pages(
    offer: &Offer,
    shell: Option<&Shell>,
    say: &mut dyn FnMut(&str),
) -> Option<Rc<Loaded>> {
    let shell = shell?;
    let source = shell.pure_pages.as_ref()?;
    let at = now();
    match source.read("disc", offer.title(), &shell.strings) {
        Ok(loaded) => {
            say(&format!(
                "results pages read in {:.0} ms",
                ms((now() - at) as f64)
            ));
            for line in machine::memory() {
                say(&line);
            }
            Some(Rc::new(loaded))
        }
        Err(error) => {
            say(&format!("no results pages: {error}"));
            None
        }
    }
}

/// Whether a finished race has a screen of the disc's to stand on.
pub fn has(shell: Option<&Shell>, pages: Option<&Rc<Loaded>>) -> bool {
    pages.is_some() || shell.is_some_and(|shell| shell.end_race.is_some())
}

impl Finished {
    pub fn of(field: &Field, shell: &Shell, pages: Option<&Rc<Loaded>>) -> Self {
        match pages {
            Some(loaded) => Self::Pure(Box::new(Pages::of(field, loaded.clone(), &shell.strings))),
            None => Self::Table(Board::of(field)),
        }
    }

    /// One frame's presses. `start` is START's edge.
    pub fn press(
        &mut self,
        field: &Field,
        shell: &Shell,
        input: &mut Input,
        start: bool,
    ) -> Chosen {
        match self {
            Self::Table(board) => board.press(input, start),
            Self::Pure(pages) => {
                pages.refresh(field, &shell.strings);
                pages.press(input, start, field.race.core.sim.world.tick)
            }
        }
    }

    /// `seconds` passed with the screen up.
    pub fn advance(&mut self, seconds: f32) {
        if let Self::Table(board) = self {
            board.advance(seconds);
        }
    }

    pub fn list(&self, shell: &mut Shell) -> Option<Vec<Draw>> {
        match self {
            Self::Table(board) => menu_gpu::board_page(board, shell),
            Self::Pure(pages) => Some(pages.list(&shell.strings)),
        }
    }
}

/// `pick` on the circuit `Next Race` runs: the one after it in the folder, or the first.
pub fn next(offer: &Offer, pick: &Pick) -> Pick {
    let circuits: Vec<String> = offer
        .circuits
        .of(pick.mode())
        .iter()
        .map(|c| c.id.clone())
        .collect();
    let mut next = pick.clone();
    if let Some(circuit) = next_circuit(&circuits, Some(&pick.circuit)) {
        next.circuit = circuit.clone();
    }
    next
}
