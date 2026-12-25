use std::path::Path;

use meridian_desktop::{apps, defaults::Associations, mime::Database};

use super::Catalog;

#[test]
fn a_picture_opens_in_the_apps_for_its_type_those_added_first_and_never_this_one() {
    let folder = tempfile::tempdir().unwrap();
    let types = folder.path().join("mime");
    std::fs::create_dir(&types).unwrap();
    std::fs::write(types.join("globs2"), "50:image/png:*.png\n").unwrap();
    let applications = folder.path().join("applications");
    std::fs::create_dir(&applications).unwrap();
    for (id, name) in [
        ("org.example.Editor", "Editor"),
        ("org.example.Paint", "Paint"),
        ("org.hexmoss.Frame", "Frame"),
    ] {
        std::fs::write(
            applications.join(format!("{id}.desktop")),
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec={id} %f\nMimeType=image/png;\n"
            ),
        )
        .unwrap();
    }
    let list = folder.path().join("mimeapps.list");
    std::fs::write(
        &list,
        "[Added Associations]\nimage/png=org.example.Paint.desktop;\n",
    )
    .unwrap();
    let catalog = Catalog {
        types: Database::load_from(&[types]),
        apps: apps::all_in(&[applications]),
        associations: Associations::load_from(&[list]),
    };
    let names = |path: &str| -> Vec<String> {
        (catalog
            .openers(Path::new(path), "org.hexmoss.Frame")
            .into_iter())
        .map(|opener| opener.name)
        .collect()
    };
    assert_eq!(names("/pictures/cat.png"), ["Paint", "Editor"]);
    assert_eq!(names("/notes.txt"), [] as [&str; 0]);
}
