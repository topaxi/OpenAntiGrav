# ADR-0104: Menu screens are entries on the activity stack

## Status

Accepted (2026-11-29). Supersedes decision 6 of
[ADR-0099](0099-a-run-context-and-an-activity-stack-own-navigation.md) ("the menu screens stay
inside `MenuStage` for now") and the matching bullet of its "What this does not cover". The
rest of ADR-0099 stands.

## Context

ADR-0099 put the window on an activity stack (`Session::stack`, four exits: push, pop,
replace, unwind to a kind) and left the full-screen flows drawn over the menus where they
were: one `Option` field each on `MenuStage` (`picker` and `partner`, `campaign`,
`pure_chain`, `join`, `lan`, `layout`, `assign`). More than one could be `Some`, and the only
order among them was the order `Session::escape` tested them in, an `if` chain of eight arms;
`Session::frame`'s tick repeated the same chain in its own order, and `MenuStage::render` a
third time. ADR-0099's own Consequences named the cost: two navigation mechanisms.

The maintainer (2026-11-28): "The goal of the refactor was to fix debt and having two
mechanisms seems like more debt."

Two facts shape where the screens go:

1. **A screen draws with the menus.** Every one of them is drawn on the frame the menu page
   behind it carries (the renderer, skin, frame, footer ticker and backdrop movie of
   `MenuStage`), and the menus' backdrop keeps running under it.
2. **Some screens follow one another.** The window layout screen owned the join screen it came
   from, and the seat assignment owned the layout, so that BACK could put the previous one
   back. JOIN GAME's Ship Select is opened while the LAN screen is kept.

## Decision

1. **A screen is a `Stage::Screen` entry on `Session::stack`, pushed over the `Stage::Menu`
   entry** (`crates/game/src/app/screen_stage.rs`: `Screen::Picker`, `Campaign`, `PureChain`,
   `Join`, `Lan`, `WindowLayout`, `SeatAssign`). It belongs to the menus' run. `MenuStage`
   holds no screen.
2. **A screen is drawn and ticked with the menu entry under it.**
   `ActivityStack::screen_and_menus_mut` borrows the two together; `MenuStage::render` and
   `MenuStage::tick` take the screen on top. Code that reads the menus whatever is over them
   (the footer hints, the pause tint, music, the safe-area inset) reads
   `ActivityStack::menus`, which looks through the screens on top.
3. **BACK on a screen is the screen's own Back event, and at its first step that is a pop.**
   `Session::escape` dispatches to the screen on top (`Session::screen_back`) and has no
   ordered test of screens. Steps inside one screen stay inside it (Cell Selection back to
   Grid Selection, a later seat's Ship Select back to the seat before).
4. **A screen that follows another is pushed over it.** The window layout is pushed over the
   join screen, the seat assignment over the layout; their BACK is a pop, and the seated
   lobby is read off the join screen below (`Session::seated_lobby`). LOCAL MULTIPLAYER's
   START pops the flow's screens before the RACE page.
5. **The modal prompt stays on `MenuStage`.** A prompt is an overlay over whatever is on
   screen, not a screen, like `backdrop`, `change`, `pause_view` and `ticker`. Over the two
   screens that open one (the campaign editor's keyboards, LAN's typed address) it takes the
   input and BACK first (`Screen::yields_to_prompt`).
6. **Behaviour is kept, not redesigned.** Track Select's confirm still takes its own place
   with Ship Select, and Ship Select's BACK still reopens Track Select (or the campaign it was
   launched from); a screen opened again while it is on top starts over in place
   (`Session::open_screen`). Removing the LAN screen from under JOIN GAME's Ship Select pops
   what is over it, pops it and pushes the rest back (`Session::close_lan_screen`).

## Alternatives considered

- **A second `ActivityStack<Screen>` inside `MenuStage`.** Far less churn: the screens keep
  their renderer at hand. Rejected because it is still two navigations (two stacks, two sets
  of exits), which is the debt this ADR exists to remove.
- **One `Stage` variant per screen.** Seven more arms in every `match` on the stack for no
  gain over one `Stage::Screen` and an enum inside it.
- **Give each screen its own renderer.** Each would then own a copy of the menus' frame,
  footer and backdrop, or stop sharing the movie loop the player sees continue under it.

## Consequences

- One mechanism: what is on screen is the top of `Session::stack`, and BACK is a pop or a
  step inside the top entry. `escape`'s eight-arm chain, and the frame tick's and the
  render's copies of it, are gone.
- A `Stage::Menu` match on the top entry no longer means "the menus are on screen". Sites
  that mean that use `ActivityStack::menus`; a site that means "the menu tree itself takes
  input" uses `ActivityStack::menu_tree_on_top`. A new site that matches the top for
  `Stage::Menu` alone silently stops firing while a screen is open; that is the trap this
  leaves.
- `paused_race` still finds a race under the menus through screens over them
  (`find_under(Race, Menu)`); `take_paused_race` pops the screens and pushes them back.
- A screen draws only on top. The window layout under a seat assignment is not drawn, which
  is what the original single-slot fields did too.
- The LAN screen can be removed from under another screen, which is three exits in a row
  rather than one.
