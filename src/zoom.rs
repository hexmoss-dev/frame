//! Where a picture is drawn in the room it is shown in: how large, and how
//! far its middle is moved from the room's.

/// The most a picture is zoomed in, in screen pixels to one of its own.
const MOST: f32 = 16.0;

/// A picture `own` pixels large shown in a room `room` logical pixels
/// large, on a screen of `screen` pixels to a logical one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub own: (f32, f32),
    pub room: (f32, f32),
    pub screen: f32,
}

/// How a picture is drawn: `scale` logical pixels to one of its own, its
/// middle `x` across and `y` down from the middle of its room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zoom {
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}

fn positive(value: f32) -> f32 {
    if value.is_finite() {
        value.max(1.0)
    } else {
        1.0
    }
}

impl Shown {
    /// The scale the picture is whole at in its room, never larger than a
    /// logical pixel to each of its own.
    pub fn fit(&self) -> f32 {
        let (width, height) = (positive(self.own.0), positive(self.own.1));
        let (room_w, room_h) = (positive(self.room.0), positive(self.room.1));
        (room_w / width).min(room_h / height).min(1.0)
    }

    /// The scale it shows at with one of its pixels to a pixel of the
    /// screen.
    pub fn actual(&self) -> f32 {
        1.0 / positive(self.screen)
    }

    /// It whole and in the middle of its room.
    pub fn fitted(&self) -> Zoom {
        Zoom {
            scale: self.fit(),
            x: 0.0,
            y: 0.0,
        }
    }

    fn least(&self) -> f32 {
        self.fit().min(self.actual())
    }

    fn most(&self) -> f32 {
        (MOST * self.actual()).max(self.fit())
    }

    /// `zoom` zoomed by `factor` about `at`, a point from the middle of the
    /// room, so that what is under it stays there, within how far it
    /// zooms out and in.
    pub fn zoomed(&self, zoom: Zoom, factor: f32, at: (f32, f32)) -> Zoom {
        let base = if zoom.scale.is_finite() && zoom.scale > 0.0 {
            zoom
        } else {
            self.fitted()
        };
        if !factor.is_finite() || factor <= 0.0 {
            return self.held(base);
        }
        let at = if at.0.is_finite() && at.1.is_finite() {
            at
        } else {
            (0.0, 0.0)
        };
        let scale = (base.scale * factor).clamp(self.least(), self.most());
        let grown = scale / base.scale;
        self.held(Zoom {
            scale,
            x: at.0 - (at.0 - base.x) * grown,
            y: at.1 - (at.1 - base.y) * grown,
        })
    }

    /// `zoom` moved by `dx` and `dy`, as far as the picture still covers
    /// the room.
    pub fn moved(&self, zoom: Zoom, (dx, dy): (f32, f32)) -> Zoom {
        if !dx.is_finite() || !dy.is_finite() {
            return self.held(zoom);
        }
        self.held(Zoom {
            x: zoom.x + dx,
            y: zoom.y + dy,
            ..zoom
        })
    }

    /// `zoom` with the picture kept over its room: covering it along a side
    /// it is longer than the room, in the middle along one it is shorter.
    pub fn held(&self, zoom: Zoom) -> Zoom {
        if !zoom.scale.is_finite() || zoom.scale <= 0.0 {
            return self.fitted();
        }
        let hold = |offset: f32, side: f32, room: f32| {
            let spare = (positive(side) * zoom.scale - positive(room)) / 2.0;
            if spare <= 0.0 || !offset.is_finite() {
                0.0
            } else {
                offset.clamp(-spare, spare)
            }
        };
        Zoom {
            scale: zoom.scale,
            x: hold(zoom.x, self.own.0, self.room.0),
            y: hold(zoom.y, self.own.1, self.room.1),
        }
    }

    /// Whether `zoom` shows it larger than whole.
    pub fn zoomed_in(&self, zoom: Zoom) -> bool {
        zoom.scale > self.fit() * 1.001
    }

    /// What a double tap zooms to from `zoom` about `at`: back to whole
    /// from zoomed in or out, else to its actual size, or twice as large as
    /// whole where that is no larger.
    pub fn toggled(&self, zoom: Zoom, at: (f32, f32)) -> Zoom {
        if !zoom.scale.is_finite() || zoom.scale <= 0.0 {
            return self.fitted();
        }
        if self.zoomed_in(zoom) || zoom.scale < self.fit() * 0.999 {
            return self.fitted();
        }
        let to = if self.actual() > self.fit() * 1.001 {
            self.actual()
        } else {
            self.fit() * 2.0
        };
        self.zoomed(zoom, to / zoom.scale, at)
    }

    /// How many screen pixels the picture's longest side takes at `zoom`.
    pub fn drawn_side(&self, zoom: Zoom) -> f32 {
        self.own.0.max(self.own.1) * zoom.scale * self.screen
    }
}

#[cfg(test)]
mod tests;
