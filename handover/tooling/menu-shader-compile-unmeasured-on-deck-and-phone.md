---
status: ready-to-wire
titles: [all]
updated: 2026-12-27
summary: "Deck measured; three settings uncovered, HD pass needs 50 s, phone unmeasured"
size: S (70)
difficulty: easy (70)
---

# The menus compile a race's shaders; a Deck and a phone are unmeasured

What landed: `docs/architecture/load-time.md`, "A race's shaders compile while the player is in the
menus".

## Open

The Deck is measured: `docs/architecture/load-time.md`, "A first race on a Steam Deck, with the menus
compiling ahead".

- **Three settings are uncovered** (Pulse / Pure pipelines built in the load): `water = "enhanced"`
  40 / 29, `scenery_sort = "depth"` 8 / 17, `own_shield = true` 7 / 7.
- **HD's pass takes 50 s for 110 pipelines**, so after 20 s of menus a first HD race is still 12 to
  14 s (2.8 s after 60 s).
- **The HD ground truth races `03_Track`** and passed while Talon's Junction missed 32 pipelines. Add
  Talon's Junction.
- **`scene attachments` compiles outside the pass** (4.2 s of a cold Pure race, 1.6 s of Pulse).
- **HD's main menu has one second of p99 33 ms while the pass runs** (9 to 10 ms without).
- **2048's warm load is 3 to 7 % slower than 2026-12-02** on the Deck; not investigated.
- **Omega cold start on the Deck** is unmeasured.
- **Galaxy S21 with an empty driver cache.** Unmeasured. Ask the lead for the device first.

## Next Steps

1. Cover the three settings in the recording or in `recorded::Settings::apply`.
2. Have the HD ground truth race Talon's Junction, and order HD's list by what a race needs first.
3. The phone, once the lead hands it over.
