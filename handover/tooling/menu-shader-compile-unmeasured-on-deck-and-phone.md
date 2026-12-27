---
status: ready-to-wire
titles: [all]
updated: 2026-12-27
summary: "HD needs 4+ compile threads to start under 6 s on a Deck; HD menu hitch and the phone open"
size: S (60)
difficulty: easy (70)
---

# The menus compile a race's shaders; a Deck and a phone are unmeasured

What landed: `docs/architecture/load-time.md`, "A race's shaders compile while the player is in the
menus".

## Open

The Deck is measured: `docs/architecture/load-time.md`, "A first race on a Steam Deck, with the menus
compiling ahead" and "The uncovered settings, the countdown and the thread count".

- **A first HD race after 20 s of menus is still about 14 s on the Deck.** Under 6 s needs four compile
  threads, which slows twice as many menu seconds as the two in use.
- **HD's main menu has one second of p99 over 30 ms** in some launches as the pass starts. The second slow
  frame is not identified.
- **The HUD overlay (about 0.4 s cold on Pulse) compiles outside the pass.**
- **2048's warm load is 3 to 7 % slower than 2026-12-02** on the Deck; not investigated.
- **The four titles are not re-timed on the Deck** with the settings variants and the countdown in the
  lists, default and with water enhanced plus scenery depth.
- **Omega cold start on the Deck** is unmeasured.
- **Galaxy S21 with an empty driver cache.** Unmeasured. Ask the lead for the device first.

## Next Steps

1. Weigh fewer pipelines in HD's set against more threads; the list is the fixed cost.
2. Time the menu-open second with a frame-interval trace to name the second slow frame.
3. The phone, once the lead hands it over.
