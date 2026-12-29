use std::{fs, os::unix::fs::PermissionsExt as _, path::Path, time::Instant};

use meridian_toolkit::{
    annotate::{Brush, Size},
    testing::AppDriver,
};

use crate::{
    app::{
        Frame,
        edit_tests::wait_edit_loaded,
        tests::{opened_with, png},
    },
    app_about,
    edit::EditTool,
    tr,
};

struct ItemInfo {
    id: u32,
    enabled: bool,
    destructive: bool,
    toggle: String,
    accelerator: Option<String>,
}

fn menu_driver() -> AppDriver<Frame> {
    AppDriver::with_about(app_about(), 960.0, 680.0, |sender| Frame::new(sender, None))
}

fn opened(path: &Path) -> AppDriver<Frame> {
    opened_with(menu_driver(), path)
}

fn find_item(driver: &AppDriver<Frame>, menu_label: &str, item_label: &str) -> ItemInfo {
    let snapshot = driver.app_menu_snapshot().expect("global menu snapshot");
    let menu = snapshot
        .menus
        .iter()
        .find(|m| m.label == menu_label)
        .unwrap_or_else(|| panic!("menu {menu_label:?} missing"));
    let item = menu
        .items
        .iter()
        .find(|i| i.label == item_label)
        .unwrap_or_else(|| panic!("item {item_label:?} missing in {menu_label:?}"));
    ItemInfo {
        id: item.id,
        enabled: item.enabled,
        destructive: item.destructive,
        toggle: format!("{:?}", item.toggle),
        accelerator: item.accelerator.clone(),
    }
}

fn has_item(driver: &AppDriver<Frame>, menu_label: &str, item_label: &str) -> bool {
    let snapshot = driver.app_menu_snapshot().expect("global menu snapshot");
    snapshot
        .menus
        .iter()
        .find(|m| m.label == menu_label)
        .is_some_and(|m| m.items.iter().any(|i| i.label == item_label))
}

fn find_submenu_item(
    driver: &AppDriver<Frame>,
    menu_label: &str,
    submenu_label: &str,
    item_label: &str,
) -> ItemInfo {
    let snapshot = driver.app_menu_snapshot().expect("global menu snapshot");
    let menu = snapshot
        .menus
        .iter()
        .find(|m| m.label == menu_label)
        .unwrap_or_else(|| panic!("menu {menu_label:?} missing"));
    let submenu = menu
        .items
        .iter()
        .find(|i| i.label == submenu_label)
        .unwrap_or_else(|| panic!("submenu {submenu_label:?} missing in {menu_label:?}"));
    parse_debug_item(&format!("{:?}", submenu.kind), submenu_label, item_label)
}

fn parse_debug_item(debug: &str, submenu_label: &str, item_label: &str) -> ItemInfo {
    let needle = format!(", label: {item_label:?},");
    let pos = debug
        .find(&needle)
        .unwrap_or_else(|| panic!("item {item_label:?} missing in {submenu_label:?}: {debug}"));
    let before = &debug[..pos];
    let id_start = before.rfind("id: ").map_or_else(
        || panic!("missing id before {item_label:?} in {debug}"),
        |idx| idx + 4,
    );
    let id: u32 = before[id_start..]
        .parse()
        .unwrap_or_else(|err| panic!("invalid id in {debug}: {err}"));
    let after = &debug[pos..];
    let entry = after.split_once('}').map_or(after, |(item, _)| item);
    let toggle = entry
        .split_once("toggle: ")
        .and_then(|(_, rest)| rest.split_once(", icon:"))
        .map_or_else(
            || panic!("missing toggle for {item_label:?} in {debug}"),
            |(value, _)| value.to_owned(),
        );
    ItemInfo {
        id,
        enabled: entry.contains("enabled: true"),
        destructive: entry.contains("destructive: true"),
        toggle,
        accelerator: None,
    }
}

fn assert_menu_delta(before: &[String], after: &[String], labels: &[String], expected: usize) {
    for text in labels {
        let added = after.iter().filter(|t| *t == text).count()
            - before.iter().filter(|t| *t == text).count();
        assert_eq!(added, expected, "unexpected delta for {text:?} in menu");
    }
}

#[test]
fn empty_viewer_publishes_four_top_menus_and_disables_picture_actions() {
    let driver = menu_driver();
    let snapshot = driver.app_menu_snapshot().expect("global menu snapshot");

    let headers: Vec<(&str, Option<char>)> = snapshot
        .menus
        .iter()
        .map(|menu| (menu.label.as_str(), menu.mnemonic))
        .collect();
    let expected = [
        (tr!("app-title"), None),
        (tr!("menu-file"), Some('f')),
        (tr!("menu-edit"), Some('e')),
        (tr!("menu-view"), Some('v')),
        (tr!("menu-go"), Some('g')),
    ];
    let expected_refs: Vec<(&str, Option<char>)> = expected
        .iter()
        .map(|(label, mnemonic)| (label.as_str(), *mnemonic))
        .collect();
    assert_eq!(headers, expected_refs);

    let open = find_item(&driver, &tr!("menu-file"), &tr!("menu-open"));
    assert!(open.enabled && open.accelerator.as_deref() == Some("Ctrl+O"));
    assert!(!has_item(
        &driver,
        &tr!("menu-file"),
        &tr!("menu-open-with")
    ));

    let trash = find_item(&driver, &tr!("menu-file"), &tr!("action-move-to-trash"));
    assert!(!trash.enabled && trash.destructive && trash.accelerator.as_deref() == Some("Delete"));
    assert!(!find_item(&driver, &tr!("menu-edit"), &tr!("action-copy")).enabled);
    assert!(!find_item(&driver, &tr!("menu-edit"), &tr!("menu-quick-edit")).enabled);
    assert!(!find_item(&driver, &tr!("menu-edit"), &tr!("action-rotate-right")).enabled);
    assert!(!find_item(&driver, &tr!("menu-view"), &tr!("shortcut-zoom-in")).enabled);
    assert!(!find_item(&driver, &tr!("menu-view"), &tr!("menu-details")).enabled);
    assert!(!find_item(&driver, &tr!("menu-view"), &tr!("action-fullscreen")).enabled);
    assert!(!find_item(&driver, &tr!("menu-go"), &tr!("action-next-picture")).enabled);
}

#[test]
fn viewer_go_and_view_menus_dispatch_navigation_zoom_details_and_fullscreen() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["1.png", "2.png", "3.png"] {
        png(folder.path(), name, (2400, 1800));
    }
    let mut driver = opened(&folder.path().join("1.png"));
    let go = tr!("menu-go");
    let view = tr!("menu-view");

    assert!(!find_item(&driver, &go, &tr!("action-previous-picture")).enabled);
    assert!(!find_item(&driver, &go, &tr!("shortcut-first-picture")).enabled);
    let next = find_item(&driver, &go, &tr!("action-next-picture"));
    assert!(next.enabled && driver.activate_global_menu_item(next.id));
    assert!(driver.shows("2 of 3"));

    let last = find_item(&driver, &go, &tr!("shortcut-last-picture"));
    assert!(driver.activate_global_menu_item(last.id));
    assert!(driver.shows("3 of 3"));
    driver.run_until("third picture read", |f| f.with(Frame::is_readable));
    assert!(!find_item(&driver, &go, &tr!("action-next-picture")).enabled);

    let whole_scale = driver.with(|f| f.zoom.scale);
    let actual = find_item(&driver, &view, &tr!("shortcut-actual-size"));
    assert!(actual.enabled && driver.activate_global_menu_item(actual.id));
    assert!((driver.with(|f| f.zoom.scale) - 1.0).abs() < 1e-4);

    let whole = find_item(&driver, &view, &tr!("shortcut-whole-picture"));
    assert!(driver.activate_global_menu_item(whole.id));
    assert!((driver.with(|f| f.zoom.scale) - whole_scale).abs() < 1e-4);

    let details = find_item(&driver, &view, &tr!("menu-details"));
    assert!(details.toggle == "Checkbox(false)" && driver.activate_global_menu_item(details.id));
    assert!(driver.with(|f| f.details_open));
    assert_eq!(
        find_item(&driver, &view, &tr!("menu-details")).toggle,
        "Checkbox(true)"
    );

    let fullscreen = find_item(&driver, &view, &tr!("action-fullscreen"));
    assert!(fullscreen.enabled && driver.activate_global_menu_item(fullscreen.id));
    assert_eq!(driver.fullscreen_asked(), Some(true));
}

#[test]
fn viewer_menus_scope_actions_for_unreadable_and_non_turnable_files() {
    let folder = tempfile::tempdir().unwrap();
    let file = tr!("menu-file");
    let edit = tr!("menu-edit");
    let view = tr!("menu-view");

    let broken = folder.path().join("broken.png");
    fs::write(&broken, b"not an image").unwrap();
    let unreadable = opened(&broken);
    assert!(find_item(&unreadable, &file, &tr!("action-move-to-trash")).enabled);
    assert!(!find_item(&unreadable, &file, &tr!("action-set-wallpaper")).enabled);
    assert!(!find_item(&unreadable, &edit, &tr!("menu-quick-edit")).enabled);
    assert!(!find_item(&unreadable, &view, &tr!("shortcut-zoom-in")).enabled);

    let gif_path = folder.path().join("still.gif");
    image::RgbaImage::from_pixel(40, 30, image::Rgba([20, 200, 40, 255]))
        .save(&gif_path)
        .unwrap();
    let gif_driver = opened(&gif_path);
    assert!(find_item(&gif_driver, &edit, &tr!("menu-quick-edit")).enabled);
    assert!(!find_item(&gif_driver, &edit, &tr!("action-rotate-left")).enabled);
    assert!(!find_item(&gif_driver, &edit, &tr!("action-rotate-right")).enabled);
    assert!(!find_item(&gif_driver, &edit, &tr!("action-flip-horizontally")).enabled);
    assert!(!find_item(&gif_driver, &edit, &tr!("action-flip-vertically")).enabled);
}

#[test]
fn quick_edit_tools_menu_switches_tool_color_and_size_radios() {
    let dir = tempfile::tempdir().unwrap();
    let mut driver = opened(&png(dir.path(), "sketch.png", (160, 100)));

    let quick_edit = find_item(&driver, &tr!("menu-edit"), &tr!("menu-quick-edit"));
    assert!(driver.activate_global_menu_item(quick_edit.id));
    wait_edit_loaded(&mut driver);

    let snapshot = driver.app_menu_snapshot().expect("quick edit snapshot");
    let headers: Vec<(&str, Option<char>)> = snapshot
        .menus
        .iter()
        .map(|menu| (menu.label.as_str(), menu.mnemonic))
        .collect();
    let expected = [
        (tr!("app-title"), None),
        (tr!("menu-file"), Some('f')),
        (tr!("menu-edit"), Some('e')),
        (tr!("menu-tools"), Some('t')),
        (tr!("menu-view"), Some('v')),
    ];
    let expected_refs: Vec<(&str, Option<char>)> = expected
        .iter()
        .map(|(label, mnemonic)| (label.as_str(), *mnemonic))
        .collect();
    assert_eq!(headers, expected_refs);

    let tools = tr!("menu-tools");
    assert_eq!(
        find_item(&driver, &tools, &tr!("edit-tool-pen")).toggle,
        "Radio(true)"
    );
    let step = find_item(&driver, &tools, &tr!("edit-tool-step"));
    assert!(driver.activate_global_menu_item(step.id));
    assert_eq!(
        driver.with(|app| app.edit.as_ref().and_then(|e| e.tool)),
        Some(EditTool::Brush(Brush::Step))
    );

    let blue = find_submenu_item(&driver, &tools, &tr!("menu-color"), &tr!("edit-color-blue"));
    assert!(blue.toggle == "Radio(false)" && driver.activate_global_menu_item(blue.id));
    assert_eq!(
        find_submenu_item(&driver, &tools, &tr!("menu-color"), &tr!("edit-color-blue")).toggle,
        "Radio(true)"
    );

    let thick = find_submenu_item(&driver, &tools, &tr!("menu-size"), &tr!("edit-size-large"));
    assert!(driver.activate_global_menu_item(thick.id));
    assert_eq!(
        driver.with(|app| app.edit.as_ref().map(|e| e.size)),
        Some(Size::Large)
    );
}

#[test]
fn quick_edit_file_and_edit_menus_track_history_writability_and_modal_suppression() {
    let dir = tempfile::tempdir().unwrap();
    let mut driver = opened(&png(dir.path(), "sketch.png", (160, 100)));
    driver.shortcut("e");
    wait_edit_loaded(&mut driver);

    let file = tr!("menu-file");
    let edit = tr!("menu-edit");
    assert!(find_item(&driver, &file, &tr!("action-save")).enabled);
    assert!(!find_item(&driver, &edit, &tr!("action-undo")).enabled);
    assert!(!find_item(&driver, &edit, &tr!("action-redo")).enabled);

    driver.shortcut("n");
    let pt = driver.with(|app| {
        let place = app.place.expect("picture room placed");
        let local = app.edit.as_ref().expect("edit").image_to_room(
            (80.0, 50.0),
            (place.width, place.height),
            app.zoom,
        );
        (place.x + local.0, place.y + local.1)
    });
    let now = Instant::now();
    driver.touch_down(1, pt.0, pt.1, now);
    driver.touch_up(1, now);

    let undo = find_item(&driver, &edit, &tr!("action-undo"));
    assert!(undo.enabled && driver.activate_global_menu_item(undo.id));
    assert!(!find_item(&driver, &edit, &tr!("action-undo")).enabled);
    let redo = find_item(&driver, &edit, &tr!("action-redo"));
    assert!(redo.enabled && driver.activate_global_menu_item(redo.id));

    let cancel = find_item(&driver, &file, &tr!("action-cancel"));
    assert!(driver.activate_global_menu_item(cancel.id));
    assert!(driver.shows(&tr!("edit-unsaved-title")));
    assert!(!driver.activate_global_menu_item(find_item(&driver, &edit, &tr!("action-undo")).id));
    driver.press(&tr!("edit-discard"));
    assert!(driver.with(|app| app.edit.is_none()));

    let ro = png(dir.path(), "locked.png", (60, 40));
    let mut perms = fs::metadata(&ro).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&ro, perms).unwrap();
    let mut ro_driver = opened(&ro);
    ro_driver.shortcut("e");
    wait_edit_loaded(&mut ro_driver);
    assert!(!has_item(&ro_driver, &file, &tr!("action-save")));
    assert!(has_item(&ro_driver, &file, &tr!("action-save-copy")));
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o644)).unwrap();
}

#[test]
fn fallback_window_menu_folds_top_menus_and_hides_them_when_global_menu_active() {
    let dir = tempfile::tempdir().unwrap();
    let mut driver = opened(&png(dir.path(), "pic.png", (80, 60)));
    let top_menus = [
        tr!("menu-file"),
        tr!("menu-edit"),
        tr!("menu-view"),
        tr!("menu-go"),
    ];
    let quick = [
        tr!("menu-open"),
        tr!("action-set-wallpaper"),
        tr!("action-move-to-trash"),
    ];

    let before = driver.texts();
    driver.press("Window Menu");
    let after = driver.texts();
    assert_menu_delta(&before, &after, &quick, 1);
    assert_menu_delta(&before, &after, &top_menus, 1);
    assert_menu_delta(
        &before,
        &after,
        &[tr!("action-rotate-left"), tr!("action-flip-horizontally")],
        0,
    );
    driver.shortcut("Escape");

    driver.set_global_menu_active(true);
    let before_active = driver.texts();
    driver.press("Window Menu");
    let after_active = driver.texts();
    assert_menu_delta(&before_active, &after_active, &top_menus, 0);
    assert_menu_delta(&before_active, &after_active, &quick, 1);
}
