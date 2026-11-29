//! The mouse and the touchscreen, between winit's events and one tick's
//! [`oag_ui::pointer::Pointer`].
//!
//! The same shape `oag_input::Keyboard` is to a key: events arrive on the
//! window's own schedule and are latched here, and the tick loop takes one
//! [`Pointer`] per tick through [`Window::take`]. A click that lands between
//! two ticks is therefore delivered on the next one rather than lost, which
//! is finding U5's argument for the keyboard's latch applied to a button
//! that has no repeat rate at all.
//!
//! Positions stay in **physical window pixels** here. The tick loop maps
//! them into whichever grid the stage on screen is drawn in
//! (`crate::render::to_grid`), because the grid is the stage's - a PSP
//! title's 480x272, HD's 1920x1080 - and this module does not know which
//! stage is up.
//!
//! A click or a tap is reported **where it was pressed**, not where the mouse
//! or the finger had got to by the tick or the lift that delivers it, so it
//! acts on what was under the pointer at the press.
//!
//! # A finger is a pointer that is only there while it is down
//!
//! A finger has no hover, so a tap on a row has to select and activate it
//! together, which is exactly what the models do with a `moved` and a
//! `clicked` in the same tick. Since a finger can also *drag* a list, the
//! tap is decided on **lift**, not on touch-down: `Started` only remembers
//! where the finger landed, and `Ended` reports that landing spot, a move and a
//! click in one tick if the finger never left the landing spot's
//! [`DRAG_THRESHOLD`]. Past it the finger is a drag for good: its travel
//! goes out as [`Pointer::drag`], and it reports no position and no click,
//! so a scroll never selects a row. A lifted finger is nowhere, and leaving
//! it "hovering" over the last row would highlight a row nobody is
//! touching. Only one finger is followed; a second is ignored until the
//! first lifts.
//!
//! Touch-down and lift are reported as edges of their own,
//! [`Pointer::pressed`] and [`Pointer::released`], with no `at` (the landing
//! point rides [`Pointer::press_at`] on the press tick alone): they
//! are what `oag_ui::kinetic` needs to catch a moving scroll and to let one
//! coast, and a scroll is the only thing that reads them. A cancelled touch
//! and a focus loss with a finger down lift it too, so no scroll is left
//! held by a finger that is gone.
//!
//! **Only a mouse draws a cursor.** The drawn pointer (`crate::cursor`)
//! exists so a mouse can be seen. Under a finger it would sit beneath the
//! fingertip, showing nothing the finger does not already show and
//! covering the row it is on; beside a pad or a keyboard it would be an
//! arrow parked over a row the player is not using, saying that row is
//! pointed at when nothing is. So [`Window::cursor_at`] answers `None` for
//! as long as the last device to speak was anything but the mouse -
//! [`Window::other_device`] is how the keyboard and the pad say so - and
//! the arrow comes back the moment the mouse moves again, the way every
//! desktop game hides and shows one.

use oag_ui::pointer::Pointer;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase};
use winit::keyboard::ModifiersState;

/// How many pixels of a smooth scroll count as one detent.
///
/// `MouseScrollDelta::PixelDelta` is what a trackpad and some mice report,
/// with no notion of a line; this is the same figure the platforms
/// themselves round to when they have to invent one.
const PIXELS_PER_DETENT: f64 = 40.0;

/// How far a finger may wander from where it landed, in physical pixels,
/// and still be a tap. **Chosen, not measured**: about a fingertip's
/// width on a phone screen; a mouse is never subject to it.
const DRAG_THRESHOLD: f32 = 12.0;

/// How far a mouse button may travel from where it went down, in physical
/// pixels, and still be a click: about the jitter of a real hand on a
/// button, and small enough that a deliberate drag is never mistaken for a
/// click.
const MOUSE_DRAG_THRESHOLD: f32 = 4.0;

/// The middle of the part of a window of `size` that is on its monitor, in
/// window pixels: where [`Window::recentre`] can send a confined cursor.
/// The server clamps a move to somewhere off the screen, so its event would
/// never arrive where it was asked for. `window_at` is the window's content
/// and `monitor` the monitor's position and size, both on the desktop; the
/// plain middle where either is unknown or they do not overlap.
pub(crate) fn visible_middle(
    size: (u32, u32),
    window_at: Option<(i32, i32)>,
    monitor: Option<((i32, i32), (u32, u32))>,
) -> (f32, f32) {
    let middle = |at: i32, length: u32, from: i32, span: u32| {
        let start = i64::from(at).max(i64::from(from));
        let end = (i64::from(at) + i64::from(length)).min(i64::from(from) + i64::from(span));
        (end > start).then(|| (start + end) / 2 - i64::from(at))
    };
    let seen = window_at.zip(monitor).and_then(|(at, (from, span))| {
        middle(at.0, size.0, from.0, span.0).zip(middle(at.1, size.1, from.1, span.1))
    });
    match seen {
        Some((x, y)) => (x as f32, y as f32),
        None => ((size.0 / 2) as f32, (size.1 / 2) as f32),
    }
}

/// The window's pointer state, accumulated between ticks.
#[derive(Debug, Default)]
pub(crate) struct Window {
    /// Where the pointer is, in physical pixels, or `None` when it is not
    /// over the window.
    at: Option<(f32, f32)>,
    moved: bool,
    clicked: bool,
    /// Where the click or reset not yet taken was pressed.
    click_at: Option<(f32, f32)>,
    back: bool,
    reset: bool,
    /// Wheel detents since the last take, with the fractional remainder of
    /// a smooth scroll carried forward so it is not thrown away.
    scroll: f64,
    /// Ctrl + wheel detents since the last take, same carry as `scroll`.
    zoom: f64,
    /// Shift + wheel detents since the last take, same carry as `scroll`.
    roll: f64,
    /// The modifiers winit last reported, for `wheel`'s Ctrl and Shift.
    mods: ModifiersState,
    /// A held left button pans the screen rather than clicking at once: the
    /// screen on show asked for it ([`Self::set_mouse_pans`]).
    mouse_pans: bool,
    /// Where the mouse was when the held button last moved.
    touch_last_mouse: (f32, f32),
    /// The finger being followed, if one is down.
    finger: Option<u64>,
    /// Where the followed finger landed.
    touch_origin: (f32, f32),
    /// Where it was when its travel was last turned into a drag.
    touch_last: (f32, f32),
    /// Whether it has travelled past [`DRAG_THRESHOLD`] and so is no tap.
    dragging: bool,
    /// Drag travel since the last take, in physical pixels.
    drag: (f32, f32),
    /// Middle-button drag travel since the last take, in physical pixels.
    pan: (f32, f32),
    /// The mouse buttons' drag state while `free_look` is on: left, right,
    /// middle.
    mouse_btn: [MouseHeld; 3],
    /// The screen on show asked for free look: left and right drags are
    /// `drag`, the middle is `pan`, clicks land on release, and Ctrl and
    /// Shift + wheel are `zoom` and `roll` ([`Self::set_free_look`]).
    free_look: bool,
    /// Where the mouse drag under way began, in physical pixels.
    drag_at: Option<(f32, f32)>,
    /// Where the cursor was at the last position event, for drag deltas.
    last: Option<(f32, f32)>,
    /// The OS has the pointer locked for a drag: raw motion feeds it, and
    /// position events carry nothing usable ([`Self::set_locked`]).
    locked: bool,
    /// Where the cursor was last re-centred to, until that move's own
    /// position event arrives ([`Self::recentre`]).
    warp: Option<(f32, f32)>,
    /// A tap was just reported: the position is dropped after this tick.
    lifted: bool,
    /// The followed finger touched down since the last take.
    pressed: bool,
    /// The followed finger lifted, or was cancelled, since the last take.
    released: bool,
    /// Touch events that arrived after a lift not yet taken, replayed on
    /// the next take: a lift and a new touch-down in one tick would lose
    /// their order, and a tap on a list still coasting from the lift would
    /// then read as a tap on a list at rest. A frame stall (a preview
    /// loading) is all it takes to put both in one tick.
    queued: Vec<Touch>,
    /// Whether the last device to speak was the mouse - see
    /// [`Self::cursor_at`]. `false` until it has said anything, so a fresh
    /// window shows no arrow until the mouse moves.
    mouse_spoke_last: bool,
    /// Whether the last device to speak was a finger - the front end draws
    /// its taller touch rows while this holds. Cleared by the mouse, a key or
    /// the pad, the same events that set [`Self::mouse_spoke_last`].
    touch_spoke_last: bool,
}

/// The id the held left mouse button is followed under, beside real fingers.
const MOUSE_FINGER: u64 = u64::MAX;

/// One mouse button's state while `free_look` is on: down, where it went
/// down, and whether its travel has become a drag.
#[derive(Debug, Default, Clone, Copy)]
struct MouseHeld {
    down: bool,
    /// Where it went down, `None` when the press landed outside the window.
    origin: Option<(f32, f32)>,
    dragging: bool,
}

impl Window {
    /// Whether the screen on show pans with a held left button (the 2048
    /// campaign map, the craft on HD's Ship Select). A press then waits for the release to be a click, as a
    /// finger's tap does, and a drag past [`DRAG_THRESHOLD`] is a pan.
    /// **Chosen, not measured.** Off, every other screen clicks on the press
    /// as before; turning it off lets go of a button held across the change.
    pub(crate) fn set_mouse_pans(&mut self, on: bool) {
        if !on && self.finger == Some(MOUSE_FINGER) {
            self.finger = None;
            self.dragging = false;
            self.released = true;
        }
        self.mouse_pans = on;
    }

    pub(crate) fn cursor_moved(&mut self, x: f64, y: f64) {
        let pos = (x as f32, y as f32);
        if self.warp == Some(pos) {
            // Our own re-centring, not the hand: no travel, and not the
            // mouse speaking.
            self.warp = None;
            self.last = Some(pos);
            return;
        }
        self.touch_spoke_last = false;
        self.mouse_spoke_last = true;
        if self.locked {
            // A locked cursor reports no usable position: raw motion owns
            // the drag, and `last` must not move or the unlock's first
            // position event would read as one huge delta.
            return;
        }
        let prev = self.last;
        self.last = Some(pos);
        if self.finger == Some(MOUSE_FINGER) {
            // Held: the travel is a pan, and the position stays where it
            // went down so nothing under the drag is hovered.
            self.touch_last_mouse = pos;
            self.finger_event(MOUSE_FINGER, TouchPhase::Moved, pos);
            return;
        }
        if self.free_look {
            self.free_look_moved(pos, prev);
            return;
        }
        self.place(pos);
    }

    /// A cursor position while `free_look` is on: held buttons cross
    /// [`MOUSE_DRAG_THRESHOLD`] into drags, an active drag's travel goes to
    /// `drag` or `pan`, and the position stays where the drag began. `prev`
    /// is where the cursor was at the last position event.
    fn free_look_moved(&mut self, pos: (f32, f32), prev: Option<(f32, f32)>) {
        for held in &mut self.mouse_btn {
            if held.down
                && !held.dragging
                && held.origin.is_some_and(|origin| {
                    (pos.0 - origin.0).hypot(pos.1 - origin.1) >= MOUSE_DRAG_THRESHOLD
                })
            {
                held.dragging = true;
            }
        }
        if self.drag_lock() {
            if self.drag_at.is_none() {
                self.drag_at = self
                    .mouse_btn
                    .iter()
                    .find_map(|held| held.dragging.then_some(held.origin).flatten());
            }
            // The position reports where the drag began, so a release
            // without further travel still clicks there.
            self.at = self.drag_at;
            if let Some(prev) = prev {
                self.accumulate((pos.0 - prev.0, pos.1 - prev.1));
            }
            return;
        }
        self.place(pos);
    }

    /// Where the mouse drag under way was pressed, in window pixels.
    pub(crate) fn drag_origin(&self) -> Option<(f32, f32)> {
        self.drag_at
    }

    /// Whether a mouse drag is under way and the screen asked for it.
    pub(crate) fn drag_lock(&self) -> bool {
        self.free_look && self.mouse_btn.iter().any(|held| held.dragging)
    }

    /// Adds `delta` of drag travel to `drag` (left or right button) or `pan`
    /// (middle). A look button wins when several are held: one motion stream
    /// cannot feed two channels honestly.
    fn accumulate(&mut self, delta: (f32, f32)) {
        let look = self.mouse_btn[0].dragging || self.mouse_btn[1].dragging;
        let pan = self.mouse_btn[2].dragging && !look;
        if look {
            self.drag.0 += delta.0;
            self.drag.1 += delta.1;
        }
        if pan {
            self.pan.0 += delta.0;
            self.pan.1 += delta.1;
        }
    }

    /// The cursor moved by a delta from where it last was, for a drive's
    /// `mouse-rel` step: a drag in progress is observed mid-way, which an
    /// absolute `mouse` step cannot do without knowing the press point.
    pub(crate) fn cursor_moved_by(&mut self, dx: f64, dy: f64) {
        if let Some((x, y)) = self.last.or(self.at) {
            self.cursor_moved(f64::from(x) + dx, f64::from(y) + dy);
        }
    }

    pub(crate) fn cursor_left(&mut self) {
        self.touch_spoke_last = false;
        self.mouse_spoke_last = true;
        self.at = None;
        self.moved = true;
    }

    pub(crate) fn button(&mut self, button: MouseButton, state: ElementState) {
        self.touch_spoke_last = false;
        self.mouse_spoke_last = true;
        if self.free_look {
            self.free_look_button(button, state);
            return;
        }
        if button == MouseButton::Left && self.mouse_pans {
            match (state, self.at) {
                (ElementState::Pressed, Some(at)) if self.finger.is_none() => {
                    self.touch_last_mouse = at;
                    self.finger_event(MOUSE_FINGER, TouchPhase::Started, at);
                    return;
                }
                (ElementState::Released, _) if self.finger == Some(MOUSE_FINGER) => {
                    let at = self.touch_last_mouse;
                    self.finger_event(MOUSE_FINGER, TouchPhase::Ended, at);
                    self.at = Some(at);
                    // A mouse is still over the spot it clicked.
                    self.lifted = false;
                    return;
                }
                _ => {}
            }
        }
        if state != ElementState::Pressed {
            return;
        }
        match button {
            MouseButton::Left => {
                self.clicked = true;
                self.click_at = self.at;
            }
            MouseButton::Right => self.back = true,
            MouseButton::Middle => {
                self.reset = true;
                self.click_at = self.at;
            }
            _ => {}
        }
    }

    /// A mouse button while `free_look` is on: the press only remembers
    /// where it landed, and the release reports the click there - unless
    /// the travel between them became a drag, which reports nothing.
    fn free_look_button(&mut self, button: MouseButton, state: ElementState) {
        let index = match button {
            MouseButton::Left => 0,
            MouseButton::Right => 1,
            MouseButton::Middle => 2,
            _ => return,
        };
        match state {
            ElementState::Pressed => {
                // A button pressed while a drag is under way is part of it:
                // its release is no click, and a locked pointer reports no
                // position that could tell it moved.
                let dragging = self.drag_lock();
                self.mouse_btn[index] = MouseHeld {
                    down: true,
                    origin: self.at,
                    dragging,
                };
            }
            ElementState::Released => {
                let held = &mut self.mouse_btn[index];
                if !held.down {
                    return;
                }
                held.down = false;
                let (origin, dragging) = (held.origin, held.dragging);
                held.dragging = false;
                if !dragging {
                    match index {
                        0 => {
                            self.clicked = true;
                            self.click_at = origin;
                        }
                        1 => self.back = true,
                        _ => {
                            self.reset = true;
                            self.click_at = origin;
                        }
                    }
                }
            }
        }
        if !self.mouse_btn.iter().any(|held| held.dragging) {
            self.drag_at = None;
            self.warp = None;
        }
    }

    /// The screen on show asks for free look (photo mode, the replay
    /// viewer's free lens): mouse drags become `drag` and `pan`, clicks
    /// land on release, and the wheel's modifiers pick `zoom` and `roll`.
    /// Turning it off lets go of every held button, as `set_mouse_pans`
    /// does for its own.
    pub(crate) fn set_free_look(&mut self, on: bool) {
        self.free_look = on;
        if !on {
            self.cancel_drag();
        }
    }

    /// Lets go of the held mouse buttons: a drag under way ends, and the
    /// releases still to come are no clicks. For a screen or a window that
    /// is going away under the drag.
    pub(crate) fn cancel_drag(&mut self) {
        self.mouse_btn = Default::default();
        self.drag_at = None;
        self.warp = None;
        self.pan = (0.0, 0.0);
    }

    /// The modifiers winit last reported, so `wheel` can tell Ctrl and
    /// Shift + wheel from a plain scroll.
    pub(crate) fn modifiers(&mut self, state: ModifiersState) {
        self.mods = state;
    }

    /// The OS locked the pointer for a drag: position events stop meaning
    /// anything and `DeviceEvent::MouseMotion` feeds the drag instead. See
    /// `Session::sync_pointer_lock`.
    pub(crate) fn set_locked(&mut self, locked: bool) {
        if self.locked != locked {
            self.locked = locked;
            self.last = None;
        }
    }

    /// Keeps a drag whose grab only confines the cursor off the window's
    /// edges: `warp` moves the OS cursor to `centre` and says whether the
    /// platform took it. Travel is still measured from the last position
    /// event, so motion already queued from before the move counts as it
    /// is, and the move's own event restarts the measure at `centre` with no
    /// travel (`docs/ui/photo-mode.md`, "The mouse's grab"). Asks nothing
    /// without a drag, under a lock, while a move is unanswered, or with the
    /// cursor already there, which reports no event to answer it.
    pub(crate) fn recentre(&mut self, centre: (f32, f32), warp: impl FnOnce((f32, f32)) -> bool) {
        if !self.drag_lock()
            || self.locked
            || self.warp.is_some()
            || self.last.is_none_or(|last| last == centre)
        {
            return;
        }
        if warp(centre) {
            self.warp = Some(centre);
        }
    }

    /// Raw mouse motion in physical pixels, for a locked pointer whose
    /// position events report nothing. Ignored unless the OS lock is on and
    /// a drag is under way: under `Confined` or no grab the position events
    /// still feed the drag, and X11 reports each raw motion twice while the
    /// window holds a grab.
    pub(crate) fn raw_motion(&mut self, dx: f64, dy: f64) {
        if self.locked && self.drag_lock() {
            self.mouse_spoke_last = true;
            self.accumulate((dx as f32, dy as f32));
        }
    }

    /// A wheel or trackpad scroll. Positive winit `y` is *away* from the
    /// player, which every desktop reads as scrolling *up*; the models want
    /// "rows the cursor moves down by", so the sign flips here. While
    /// `free_look` is on, Ctrl picks `zoom` and Shift picks `roll` instead.
    pub(crate) fn wheel(&mut self, delta: MouseScrollDelta) {
        self.touch_spoke_last = false;
        self.mouse_spoke_last = true;
        let detents = match delta {
            MouseScrollDelta::LineDelta(_, lines) => f64::from(lines),
            MouseScrollDelta::PixelDelta(position) => position.y / PIXELS_PER_DETENT,
        };
        if self.free_look && self.mods.control_key() {
            self.zoom -= detents;
        } else if self.free_look && self.mods.shift_key() {
            self.roll -= detents;
        } else {
            self.scroll -= detents;
        }
    }

    pub(crate) fn touch(&mut self, touch: Touch) {
        if self.released || !self.queued.is_empty() {
            self.queued.push(touch);
            return;
        }
        self.mouse_spoke_last = false;
        self.touch_spoke_last = true;
        self.finger_event(
            touch.id,
            touch.phase,
            (touch.location.x as f32, touch.location.y as f32),
        );
    }

    /// One phase of the followed finger, which a held mouse button also is
    /// while the screen pans with it ([`Self::set_mouse_pans`]).
    fn finger_event(&mut self, id: u64, phase: TouchPhase, at: (f32, f32)) {
        match phase {
            TouchPhase::Started => {
                if self.finger.is_some() {
                    return;
                }
                self.finger = Some(id);
                self.touch_origin = at;
                self.touch_last = at;
                self.dragging = false;
                self.pressed = true;
            }
            TouchPhase::Moved => {
                if self.finger != Some(id) {
                    return;
                }
                let (dx, dy) = (at.0 - self.touch_origin.0, at.1 - self.touch_origin.1);
                if self.dragging || dx.hypot(dy) > DRAG_THRESHOLD {
                    self.dragging = true;
                    self.drag.0 += at.0 - self.touch_last.0;
                    self.drag.1 += at.1 - self.touch_last.1;
                    self.touch_last = at;
                }
            }
            TouchPhase::Ended => {
                if self.finger == Some(id) {
                    self.finger = None;
                    self.released = true;
                    if self.dragging {
                        // The travel between the last move and the lift.
                        self.drag.0 += at.0 - self.touch_last.0;
                        self.drag.1 += at.1 - self.touch_last.1;
                    } else {
                        self.moved = true;
                        self.at = Some(at);
                        self.clicked = true;
                        self.click_at = Some(self.touch_origin);
                        self.lifted = true;
                    }
                    self.dragging = false;
                }
            }
            TouchPhase::Cancelled => {
                if self.finger == Some(id) {
                    self.finger = None;
                    self.dragging = false;
                    self.released = true;
                }
            }
        }
    }

    /// A key or a pad button or stick spoke: the mouse is no longer the
    /// device in use, so the arrow goes until it moves again. See the
    /// module doc. Called by `app.rs` off a raw key event and by the tick
    /// loop off the pad's own reading - never off a press this module
    /// synthesised for a click, which is the mouse speaking.
    pub(crate) fn other_device(&mut self) {
        self.mouse_spoke_last = false;
        self.touch_spoke_last = false;
    }

    /// Whether the mouse or a finger was the last device to speak: the pad
    /// and the keyboard are the device in use otherwise (also before anything
    /// has spoken).
    pub(crate) fn pointer_spoke_last(&self) -> bool {
        self.mouse_spoke_last || self.touch_spoke_last
    }

    /// Whether a finger was the last device to speak. See the field.
    pub(crate) fn touch_spoke_last(&self) -> bool {
        self.touch_spoke_last
    }

    /// Whether the mouse was the last device to speak: the photo screen
    /// words its mouse controls only then, beside the pad's.
    pub(crate) fn mouse_spoke_last(&self) -> bool {
        self.mouse_spoke_last
    }

    /// Whether the screen may change what it lays out for the device in use.
    /// Not while a finger is down or on the tick its tap is delivered: the
    /// taller touch rows would move the row under the finger before it acts.
    pub(crate) fn layout_may_change(&self, tick: &Pointer) -> bool {
        self.finger.is_none() && !tick.clicked
    }

    /// Drops every pending press. Call it on focus loss, for the reason
    /// `oag_input::Keyboard::release_all` gives: a click that happened just
    /// before the window lost focus was for whatever took it.
    pub(crate) fn release(&mut self) {
        self.clicked = false;
        self.click_at = None;
        self.back = false;
        self.reset = false;
        self.scroll = 0.0;
        self.zoom = 0.0;
        self.roll = 0.0;
        // A modifier let go while another window had the focus is never seen
        // to come up.
        self.mods = ModifiersState::empty();
        self.cancel_drag();
        self.locked = false;
        // A finger down when focus went is lifted, so nothing stays held.
        if self.finger.take().is_some() {
            self.released = true;
        }
        self.dragging = false;
        self.drag = (0.0, 0.0);
        self.queued.clear();
    }

    /// Where to draw the cursor right now, in window pixels: the latest
    /// position rather than the last tick's, so the arrow keeps up with the
    /// mouse between ticks - and `None` whenever the mouse was not the last
    /// device to speak, or a drag has the pointer locked and hidden. See
    /// the module doc.
    pub(crate) fn cursor_at(&self) -> Option<(f32, f32)> {
        if self.mouse_spoke_last && !self.drag_lock() {
            self.at
        } else {
            None
        }
    }

    fn place(&mut self, at: (f32, f32)) {
        if self.at != Some(at) {
            self.moved = true;
        }
        self.at = Some(at);
    }

    /// One tick's pointer, in window pixels, and clears the edges. The
    /// position persists; a still pointer is still somewhere.
    pub(crate) fn take(&mut self) -> Pointer {
        let whole = self.scroll.trunc();
        self.scroll -= whole;
        let zoom = self.zoom.trunc();
        self.zoom -= zoom;
        let roll = self.roll.trunc();
        self.roll -= roll;
        let pressed_at = self.click_at.take();
        let pointer = Pointer {
            at: pressed_at.or(self.at),
            moved: self.moved,
            clicked: self.clicked,
            back: self.back,
            reset: self.reset,
            scroll: whole as i32,
            zoom: zoom as i32,
            roll: roll as i32,
            drag: std::mem::take(&mut self.drag),
            pan: std::mem::take(&mut self.pan),
            drag_at: self.drag_at,
            press_at: self.pressed.then_some(self.touch_origin),
            pressed: std::mem::take(&mut self.pressed),
            released: std::mem::take(&mut self.released),
        };
        self.moved = false;
        self.clicked = false;
        self.back = false;
        self.reset = false;
        if std::mem::take(&mut self.lifted) {
            self.at = None;
            self.moved = true;
        } else if pressed_at.is_some_and(|pressed| self.at != Some(pressed)) {
            // The travel since the press is the next tick's move.
            self.moved = true;
        }
        for touch in std::mem::take(&mut self.queued) {
            self.touch(touch);
        }
        pointer
    }
}

#[cfg(test)]
mod tests;
