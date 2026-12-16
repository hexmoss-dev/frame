//! The apps a picture can be opened in besides this one, as the session's
//! lists of apps and file types say.

use std::path::Path;

use meridian_desktop::{DesktopEntry, apps, defaults::Associations, mime::Database};

/// An app a picture opens in: its id and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opener {
    pub id: String,
    pub name: String,
}

/// The file types, the apps installed and the session's choices among
/// them, read once.
pub struct Catalog {
    types: Database,
    apps: Vec<DesktopEntry>,
    associations: Associations,
}

impl Catalog {
    /// Reads the types, the apps and the choices; it reads many files, so
    /// it is run off the loop.
    pub fn load() -> Self {
        Self {
            types: Database::load(),
            apps: apps::all(),
            associations: Associations::load(),
        }
    }

    /// The apps that open a picture named as the one at `path`, the
    /// session's choices first, except the app `own`. The type is told by
    /// the name alone, so that nothing is read for it.
    pub fn openers(&self, path: &Path, own: &str) -> Vec<Opener> {
        let name = path.file_name().map(|name| name.to_string_lossy());
        let kind = self.types.guess(name.as_deref(), None);
        (self.associations)
            .all_for(&kind, &self.apps, &self.types)
            .into_iter()
            .filter(|app| app.shows() && app.app_id() != own)
            .map(|app| Opener {
                id: app.id().to_owned(),
                name: app.name(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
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
            ("io.github.meridian_de.frame", "Frame"),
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
                .openers(Path::new(path), "io.github.meridian_de.frame")
                .into_iter())
            .map(|opener| opener.name)
            .collect()
        };
        assert_eq!(names("/pictures/cat.png"), ["Paint", "Editor"]);
        assert_eq!(names("/notes.txt"), [] as [&str; 0]);
    }
}
