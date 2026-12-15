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

    /// What a double press zooms to from `zoom` about `at`: back to whole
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
mod tests {
    use super::{Shown, Zoom};

    const PHOTO: Shown = Shown {
        own: (4000.0, 3000.0),
        room: (800.0, 500.0),
        screen: 2.0,
    };

    fn near(zoom: Zoom, scale: f32, x: f32, y: f32) -> bool {
        (zoom.scale - scale).abs() < 1e-4 && (zoom.x - x).abs() < 1e-2 && (zoom.y - y).abs() < 1e-2
    }

    #[test]
    fn a_picture_fits_its_room_and_a_small_one_is_never_enlarged() {
        assert!((PHOTO.fit() - 500.0 / 3000.0).abs() < 1e-6);
        let icon = Shown {
            own: (64.0, 32.0),
            ..PHOTO
        };
        assert!((icon.fit() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn what_is_under_the_point_zoomed_about_stays_there() {
        let fitted = PHOTO.fitted();
        let at = (100.0, -50.0);
        let zoomed = PHOTO.zoomed(fitted, 4.0, at);
        // The picture's point under `at` before and after.
        let before = (
            (at.0 - fitted.x) / fitted.scale,
            (at.1 - fitted.y) / fitted.scale,
        );
        let after = (
            (at.0 - zoomed.x) / zoomed.scale,
            (at.1 - zoomed.y) / zoomed.scale,
        );
        assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3);
    }

    #[test]
    fn a_picture_zooms_out_no_further_than_whole_and_in_to_sixteen_screen_pixels_a_pixel() {
        let fitted = PHOTO.fitted();
        assert_eq!(PHOTO.zoomed(fitted, 0.5, (0.0, 0.0)), fitted);
        let most = PHOTO.zoomed(fitted, 1000.0, (0.0, 0.0));
        assert!((most.scale - 8.0).abs() < 1e-4, "{most:?}");
    }

    #[test]
    fn a_zoomed_picture_moves_only_as_far_as_it_covers_its_room() {
        let zoomed = Zoom {
            scale: 0.5,
            x: 0.0,
            y: 0.0,
        };
        // 2000 by 1500 over 800 by 500: 600 and 500 to spare either way.
        assert!(near(
            PHOTO.moved(zoomed, (1000.0, -40.0)),
            0.5,
            600.0,
            -40.0
        ));
        assert!(near(PHOTO.moved(zoomed, (0.0, -900.0)), 0.5, 0.0, -500.0));
        let wide = Shown {
            own: (4000.0, 500.0),
            ..PHOTO
        };
        assert!(
            near(wide.moved(zoomed, (0.0, 90.0)), 0.5, 0.0, 0.0),
            "shorter than its room, it stays in the middle"
        );
    }

    #[test]
    fn a_double_press_zooms_to_actual_size_and_back_to_whole() {
        let fitted = PHOTO.fitted();
        let actual = PHOTO.toggled(fitted, (0.0, 0.0));
        assert!((actual.scale - 0.5).abs() < 1e-4);
        assert_eq!(PHOTO.toggled(actual, (30.0, 30.0)), fitted);
        let icon = Shown {
            own: (64.0, 32.0),
            ..PHOTO
        };
        let doubled = icon.toggled(icon.fitted(), (0.0, 0.0));
        assert!((doubled.scale - 2.0).abs() < 1e-4, "{doubled:?}");
    }

    #[test]
    fn hidpi_actual_size_reaches_one_to_one_and_toggles_back_to_fit() {
        let hidpi = Shown {
            own: (1200.0, 800.0),
            room: (960.0, 680.0),
            screen: 2.0,
        };
        let fitted = hidpi.fitted();
        assert!((fitted.scale - 0.8).abs() < 1e-4, "{fitted:?}");
        let actual = hidpi.zoomed(fitted, hidpi.actual() / fitted.scale, (0.0, 0.0));
        assert!((actual.scale - 0.5).abs() < 1e-4, "{actual:?}");
        assert_eq!(hidpi.toggled(actual, (0.0, 0.0)), fitted);
    }

    #[test]
    fn zero_room_and_non_finite_inputs_never_produce_nan() {
        let collapsed = Shown {
            own: (100.0, 100.0),
            room: (0.0, 0.0),
            screen: 1.0,
        };
        assert!(collapsed.fit().is_finite() && collapsed.fit() > 0.0);

        let fitted = PHOTO.fitted();
        for bad in [
            PHOTO.zoomed(fitted, f32::NAN, (0.0, 0.0)),
            PHOTO.zoomed(fitted, 0.0, (0.0, 0.0)),
            PHOTO.zoomed(fitted, -2.0, (f32::NAN, f32::INFINITY)),
            PHOTO.zoomed(
                Zoom {
                    scale: 0.0,
                    x: f32::NAN,
                    y: 0.0,
                },
                2.0,
                (0.0, 0.0),
            ),
            PHOTO.moved(fitted, (f32::NAN, f32::INFINITY)),
        ] {
            assert!(
                bad.scale.is_finite() && bad.scale > 0.0 && bad.x.is_finite() && bad.y.is_finite(),
                "{bad:?}"
            );
        }
    }
}
