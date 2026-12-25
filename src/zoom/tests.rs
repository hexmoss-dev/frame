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
