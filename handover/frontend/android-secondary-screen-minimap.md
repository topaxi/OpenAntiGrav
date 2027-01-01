---
status: blocked-hardware
titles: [all]
updated: 2027-01-01
summary: "Shared oag_hud::minimap and Android Presentation second-screen bridge are wired; real dual-screen hardware (AYN Thor, Retroid) is unverified"
categories: [frontend, rendering]
size: M (60)
difficulty: medium (50)
---

# Android secondary screen: shared minimap and standings

## Open

The CPU-rendered 320x240 race map and standings screen (`oag_hud::minimap`, lifted from the 3DS
port) and an Android `DisplayManager` + `Presentation` bridge (`crates/mobile`, wired from
`oag_game::app::race_stage::RaceStage`) are in place, reusing the exact same renderer on both the
3DS lower screen and secondary Android displays. Controlled by `DISPLAY -> WINDOW -> SECOND SCREEN`
(`display.second_screen`, default `on`, hidden off Android).

What remains unverified on real dual-screen Android hardware (AYN Thor, Retroid Dual Screen add-on,
LG Dual Screen, USB-C external display):

- **Display discovery:** `OagActivity` checks `DisplayManager.DISPLAY_CATEGORY_PRESENTATION` first
  and falls back to non-default, non-private displays. Verify how each device's firmware tags its
  second panel (and note that spanned/extended single-display modes expose one display with a hinge
  rather than two `Display`s).
- **Focus and input:** The `Presentation` window sets `WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE`
  so it should not steal gamepad or key focus from `NativeActivity`. Verify on hardware.
- **Hot-plug and lifecycle:** Verify `DisplayListener` add/remove callbacks when attaching/detaching
  a clip-on or USB-C display, and `Presentation` recreate/dismiss across `onPause`/`onResume`.
- **Visuals (optional follow-ups):**
  - Android currently uses `oag_hud::minimap::Style::plain()` (disc-themed Pulse/Pure styling lives
    in `ports/n3ds/drive/src/minimap.rs`). Add dedicated styles for **HD**, **HD/Fury**, and
    **2048**:
    - **2048** reuses the **HD** / **HD/Fury** style for its HD/Fury DLCs.
    - **Omega** selects **HD**, **Fury**, or **2048** depending on what is being run (e.g. by craft
      / event lineage).
  - Native-DPI scaling: `WIDTH`/`HEIGHT` (320x240) are scaled with `ImageView.ScaleType.FIT_CENTER`
    to the secondary panel; parameterizing layout metrics would allow sharper text on 720p/1080p
    panels.
  - A second desktop monitor/window could also consume `oag_hud::minimap` through the same API.

## Next Steps

1. Build and install an Android APK on a dual-screen handheld (AYN Thor / Retroid Dual Screen) or
   a phone connected to a USB-C display, start a race, and verify the map/standings appear without
   stealing input focus.
2. Test pause/resume, leaving a race, and hot-plugging/unplugging the secondary display.
3. Decide whether to expose a disc-themed `Style` builder outside `n3ds-drive` (including **HD**,
   **HD/Fury**, and **2048** styles, with **2048** reusing HD/Fury for its DLCs and **Omega**
   choosing HD/Fury/2048 by what is being run) and/or parameterize resolution for sharper Android
   output.
