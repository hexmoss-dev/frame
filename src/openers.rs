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
mod tests;
