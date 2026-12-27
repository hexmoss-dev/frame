use meridian_toolkit::{
    Drag, DragPhase, Phase, Pinch, Placed, ScrollDelta, TOOLBAR, WindowGeometry,
};

use crate::zoom::Zoom;

use super::{DropState, Frame, REST, WindowMode};

/// How far a whole picture is dragged aside to go on to the one beside it.
const TURN: f32 = 80.0;
/// How much a notch of the wheel zooms, and a touchpad's pixel with Ctrl
/// held.
const NOTCH_ZOOM: f32 = 1.2;
const PIXEL_ZOOM: f32 = 1.01;

impl Frame {
    /// `(x, y)` on the window, from the middle of the picture's room.
    fn in_room(&self, (x, y): (f32, f32)) -> (f32, f32) {
        self.place.map_or((0.0, 0.0), |place| {
            (
                x - (place.x + place.width / 2.0),
                y - (place.y + place.height / 2.0),
            )
        })
    }

    fn zoom_to(&mut self, zoom: Zoom) {
        self.zoom = zoom;
        self.read_larger();
    }

    pub(super) fn handle_scroll(&mut self, scroll: ScrollDelta) -> bool {
        let before = (self.zoom, self.following);
        self.scrolled(scroll);
        (self.zoom, self.following) != before
    }

    fn scrolled(&mut self, scroll: ScrollDelta) {
        let Some(shown) = self.shown() else {
            return;
        };
        let at = self.in_room((scroll.x, scroll.y));
        if scroll.notches {
            self.following = false;
            self.zoom_to(shown.zoomed(self.zoom, NOTCH_ZOOM.powf(-scroll.dy), at));
        } else if scroll.keys.control {
            self.following = true;
            self.zoom_to(shown.zoomed(self.zoom, PIXEL_ZOOM.powf(-scroll.dy), at));
        } else if shown.zoomed_in(self.zoom) {
            self.following = true;
            self.zoom = shown.moved(self.zoom, (-scroll.dx, -scroll.dy));
        }
    }

    pub(super) fn handle_pinch(&mut self, pinch: Pinch) -> bool {
        let before = (self.zoom, self.following);
        self.pinched(pinch);
        (self.zoom, self.following) != before
    }

    fn pinched(&mut self, pinch: Pinch) {
        let Some(shown) = self.shown() else {
            return;
        };
        let at = self.in_room((pinch.x, pinch.y));
        match pinch.phase {
            Phase::Down => {
                self.following = true;
                self.pinch = Some((self.zoom, at));
            }
            Phase::Moved => {}
            Phase::Up | Phase::Canceled => {
                self.following = false;
                self.pinch = None;
                self.zoom_to(shown.held(self.zoom));
                return;
            }
        }
        if let Some((from, began)) = self.pinch {
            let zoomed = shown.zoomed(from, pinch.scale, began);
            self.zoom = shown.moved(zoomed, (at.0 - began.0, at.1 - began.1));
        }
    }

    pub(super) fn handle_drag(&mut self, drag: Drag) -> bool {
        let before = (self.zoom, self.swipe, self.following, self.at);
        self.dragged(drag);
        (self.zoom, self.swipe, self.following, self.at) != before
    }

    fn dragged(&mut self, drag: Drag) {
        let Some(shown) = self.shown() else {
            return;
        };
        match drag.phase {
            DragPhase::Began => {
                self.following = true;
                self.drag = Some(self.zoom);
            }
            DragPhase::Moved => {}
            DragPhase::Ended | DragPhase::Refused => {
                self.following = false;
                self.drag = None;
                let swiped = std::mem::take(&mut self.swipe);
                if swiped.abs() > TURN {
                    let to = if swiped < 0.0 {
                        Some(self.at + 1)
                    } else {
                        self.at.checked_sub(1)
                    };
                    if let Some(to) = to {
                        self.step(to);
                    }
                }
                self.read_larger();
                return;
            }
        }
        let Some(from) = self.drag else {
            return;
        };
        if shown.zoomed_in(from) {
            self.zoom = shown.moved(from, (drag.dx, drag.dy));
        } else {
            self.swipe = drag.dx;
        }
    }

    pub(super) fn placed(&mut self, place: Placed) -> bool {
        if !place.width.is_finite()
            || !place.height.is_finite()
            || place.width <= 0.0
            || place.height <= 0.0
        {
            return false;
        }
        let resized = self
            .place
            .is_none_or(|was| (was.width, was.height) != (place.width, place.height));
        // Whether it was zoomed in is told by the room it was in.
        let zoomed_in = self.shown().is_some_and(|was| was.zoomed_in(self.zoom));
        self.place = Some(place);
        if resized && let Some(shown) = self.shown() {
            self.zoom = if zoomed_in {
                shown.held(self.zoom)
            } else {
                shown.fitted()
            };
            self.read_larger();
        }
        resized
    }

    pub(super) fn pointed(&mut self, at: Option<(f32, f32)>) -> bool {
        let was_resting = self.resting;
        self.pointer = at;
        if at.is_some() && (self.fullscreen.get() || self.resting) {
            self.wake();
        }
        self.resting != was_resting
    }

    pub(super) fn drop_hover(&mut self, at: Option<(f32, f32)>) -> bool {
        let next = if at.is_some() {
            DropState::Hovering
        } else {
            DropState::Idle
        };
        let was_hover = self.drop_state;
        let was_resting = self.resting;
        self.drop_state = next;
        self.pointer = at;
        if at.is_some() && (self.fullscreen.get() || self.resting) {
            self.wake();
        }
        self.drop_state != was_hover || self.resting != was_resting
    }

    pub(super) fn window_changed(&mut self, geometry: &WindowGeometry) -> bool {
        let was_suspended = self.suspended.replace(geometry.state.suspended);
        if geometry.state.suspended != was_suspended {
            if geometry.state.suspended {
                self.ticking = None;
            } else {
                self.tick();
            }
        }
        if geometry.scale.is_finite()
            && geometry.scale > 0.0
            && (geometry.scale - self.screen).abs() > f32::EPSILON
        {
            self.screen = geometry.scale;
            self.read_larger();
        }
        let next_mode = if geometry.state.fullscreen {
            WindowMode::Fullscreen
        } else {
            WindowMode::Windowed
        };
        let fullscreen_changed = next_mode != self.window_mode;
        if fullscreen_changed {
            self.window_mode = next_mode;
            self.fullscreen.set(geometry.state.fullscreen);
            if geometry.state.fullscreen {
                self.wake();
            } else {
                self.resting = false;
                self.rest = None;
                self.last_activity = None;
            }
        }
        fullscreen_changed
    }

    pub(super) fn toggle_zoom(&mut self) -> bool {
        let Some(shown) = self.shown() else {
            return false;
        };
        self.following = false;
        let at = self.pointer.map_or((0.0, 0.0), |at| self.in_room(at));
        self.zoom_to(shown.toggled(self.zoom, at));
        true
    }

    pub(super) fn zoom_by(&mut self, factor: f32) -> bool {
        let Some(shown) = self.shown() else {
            return false;
        };
        self.following = false;
        self.zoom_to(shown.zoomed(self.zoom, factor, (0.0, 0.0)));
        true
    }

    pub(super) fn zoom_actual(&mut self) -> bool {
        let Some(shown) = self.shown() else {
            return false;
        };
        self.following = false;
        let base = if self.zoom.scale.is_finite() && self.zoom.scale > 0.0 {
            self.zoom
        } else {
            shown.fitted()
        };
        let factor = shown.actual() / base.scale;
        self.zoom_to(shown.zoomed(base, factor, (0.0, 0.0)));
        true
    }

    pub(super) fn set_fullscreen(&mut self, fullscreen: bool) {
        self.sender.fullscreen(fullscreen);
        if fullscreen {
            self.wake();
        } else {
            self.resting = false;
            self.rest = None;
            self.last_activity = None;
        }
    }

    pub(super) fn rested(&mut self, moves: u64) -> bool {
        if moves != self.moves {
            return false;
        }
        self.rest = None;
        if !self.fullscreen.get() {
            let was_resting = self.resting;
            self.resting = false;
            return self.resting != was_resting;
        }
        if let Some(at) = self.last_activity {
            let elapsed = at.elapsed();
            if elapsed < REST {
                self.moves += 1;
                self.arm_rest(REST.saturating_sub(elapsed));
                return false;
            }
        }
        let was_resting = self.resting;
        let on_toolbar = self.pointer.is_some_and(|(_, y)| y < TOOLBAR);
        self.resting = !on_toolbar;
        self.resting != was_resting
    }

    pub(super) fn tapped(&mut self) -> bool {
        let was_resting = self.resting;
        if self.resting {
            self.wake();
        } else if self.fullscreen.get() {
            self.resting = true;
            self.rest = None;
        }
        self.resting != was_resting
    }
}
