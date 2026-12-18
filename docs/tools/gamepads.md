# Gamepads

How `oag-input` reads a controller, and what to send when one misbehaves.

## Diagnosing a pad

`oag-game --probe-pad --no-audio` opens no window. It prints a `present` line
for every joystick (name, vendor and product id, how gilrs mapped it, whether
the game counts it as a pad, and each axis, `no data` where the pad has
reported nothing yet), then every button press and every axis that moves by 0.1
or comes to zero, until Ctrl-C.

A pad gets its `present` line when it is first seen: at start where the OS lists
it then (Linux), or on its connection event where pads arrive after start
(Windows). It gets a second one, marked `(after 1s)`, a second later, once the
axis reports that follow a connection have come in. An axis held off centre sends
no movement events, so those two lines are the only place a stuck axis shows.

The game's own log has one line per pad when it is first read, and one warning
for a channel it has held back for three seconds on end, each once per connection (a Bluetooth pad that slept
is logged again when it wakes):

```
gamepad: Xbox 360 Controller (vendor 045e, product 028e, mapping SdlMappings, slot 0)
gamepad Xbox 360 Controller: left stick X reads +0.98 and has not been at rest yet; ignored until it has (--probe-pad shows what the pad reports)
```

## An axis that rests off centre

A stick axis or analog trigger counts only once one of its reports has been near
its rest: within 0.5 of centre for a stick, 0.25 of released for a trigger. Both
are chosen, not measured (`STICK_REST`, `TRIGGER_REST` in
`crates/input/src/pad/rest.rs`). Until then it reads as zero, per pad, so a bad
pad does not spoil a good one merged into the same slot. A pad that disconnects
starts over. A player holding a stick while the game starts loses nothing once it
is let go. Digital triggers are not held back.

This is hardening against menus that scroll by themselves
([issue 43](https://github.com/topaxi/OpenAntiGrav/issues/43), reported
with a Sega Saturn 3D pad on a wired adapter and a Wii U Pro Controller over
Bluetooth). Nobody has reproduced that report, so it is not known to fix it.

What gilrs reports, measured on Linux with a uinput pad (2026-12-17):

- A pad present at start reads `no data` on every axis, a stuck one included.
  It scrolls only once it reports, and the first report is then the stuck value.
- A stick pushed in one step from that state looks the same as a stuck axis.

So a channel whose very first report is already past the threshold is held until
it has been let go, once per connection. A stick that travels reports values on
the way, and counts on the same tick. These lose their first push or pull:

- **Triggers in the web build.** gilrs's web backend reports every trigger as an
  axis, digital ones included, so a first pull that reports full at once is held
  until released. The same holds on a desktop for a trigger that is an axis
  reporting only 0 or full. Under the thrust/brake trigger mode R2 is thrust, so
  a player holding it through the countdown gets none until they pull again.
- An arcade lever mapped as a stick.
- A flick faster than the pad's, or the browser's, report rate.

Not covered:

- A d-pad stuck off centre (a hat, or a d-pad mapped onto an axis). Its first
  report cannot be told from a first press. Guarding it only on a pad that
  already had a stick axis held back would spare healthy pads. gilrs's mapping
  database maps the d-pad onto the stick axes for some Saturn-shaped USB pads
  (`dpdown:+a1`). On Linux a hat that sits off centre and never changes reports
  nothing at all (measured with a uinput pad, 2026-12-17), so it presses nothing.
- Android, whose events do not go through gilrs
  (`crates/input/src/android.rs`).
- A pad that rests within the threshold but outside the deadzone still drifts.

A lead on the Wii U Pro Controller, read through a search summary only and not
checked in the source: Linux's `hid-wiimote` takes its stick calibration from
the first report (kernel commit 08072dde), so a stick moved while connecting
would rest off centre until the pad reconnects.

## Windows

Windows Gaming Input sorts a controller into one of two kinds. A `Gamepad` is the
XInput kind: Xbox pads, pads in XInput mode, and Steam Input's virtual pads. A
`RawGameController` is everything else. gilrs gives a `Gamepad` a nil UUID, so
no SDL mapping matches it, and its mapping source is `Driver`
(`gilrs-core` 0.6.8, `windows_wgi/gamepad.rs`, `Gamepad::new`).

gilrs holds no state for a button until it first moves, so an untouched pad has
no face buttons or stick axes for `oag_input::prompt::is_gamepad` to count. A
`Gamepad` therefore counts as mapped from the start (`mapped` in
`crates/input/src/pad.rs`). Before that rule, such a pad was logged as
`not a gamepad, ignored` and was read only once enough of its buttons had been
pressed. On a Steam launch, every pad goes through Steam Input's virtual pads,
so it felt like no input at all until buttons were mashed (issue #43). A
`RawGameController` with a nil UUID does not exist, so a flight stick or an
unmapped adapter still has to show its buttons first.

## Steam Input on Linux

Steam Input sends a game's controller configuration to its virtual pad only
while it sees the game's window focused, and it cannot see a native Wayland
window. Launched from Steam on a Wayland desktop, the virtual pad
(`Steam Virtual Gamepad`, vendor `28de`, product `11ff`) is found but reports
nothing, and the physical pad cannot be opened because Steam holds it
(`Failed to open "/dev/input/eventN"`). Through XWayland it works (measured
2026-12-18 with an 8BitDo Ultimate).

So a game Steam started (`SteamAppId` or `SteamGameId` set) on a session with
both `WAYLAND_DISPLAY` and `DISPLAY` draws through X11
(`oag_steam::running::x11_for_steam_input`), and logs
`window system: X11 for Steam Input` at debug. Gamescope (Steam Deck game mode,
`GAMESCOPE_WAYLAND_DISPLAY` set) has its own focus and keeps winit's default;
the Deck's desktop mode is a Wayland desktop like any other. Set
`OAG_WAYLAND=1` in the launch options (`OAG_WAYLAND=1 %command%`) to keep
Wayland, for example once Steam sees Wayland focus. What X11 costs here: no idle
inhibition (`docs/tools/oag-game.md`, "Idle inhibition", has only a Wayland
backend), and a fractional desktop scale comes through XWayland's scaling.
