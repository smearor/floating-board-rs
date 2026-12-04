use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;

/// The photo pool: the image files of the chosen folder, sorted for a
/// stable draw order, with the in-use set keeping every live card's
/// photo exclusive to it.
#[derive(Debug, Default)]
pub struct ImagePool {
    /// The folder the pool was loaded from, if any.
    pub folder: Option<PathBuf>,
    /// The sorted image file paths the pool draws from.
    pub images: Vec<PathBuf>,
    /// The paths live cards currently show - `take` skips them, a
    /// card's removal releases them back via `release`.
    in_use: HashSet<PathBuf>,
}

impl ImagePool {
    /// Repopulates the pool from `folder`, freeing every in-use mark.
    pub fn load(&mut self, folder: PathBuf) {
        self.images = image_files(&folder);
        self.in_use.clear();
        self.folder = Some(folder);
    }

    /// A random unused image path, marked in use - `None` while the
    /// pool is empty or every image is on a live card already.
    pub fn take(&mut self) -> Option<PathBuf> {
        let available: Vec<&PathBuf> = self.images.iter().filter(|path| !self.in_use.contains(*path)).collect();
        if available.is_empty() {
            return None;
        }
        let path = available.get(gtk4::glib::random_int_range(0, available.len() as i32) as usize)?;
        let path = (*path).clone();
        self.in_use.insert(path.clone());
        Some(path)
    }

    /// Returns `path` to the pool - the card showing it is gone.
    pub fn release(&mut self, path: &Path) {
        self.in_use.remove(path);
    }
}

/// Image files inside `folder` - a plain `read_dir` over the usual
/// raster/vector extensions, sorted for a stable pool. Ported from the
/// demo's `image_files`.
pub fn image_files(folder: &Path) -> Vec<PathBuf> {
    const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "svg", "ico"];
    let mut images: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| {
                    path.extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| EXTENSIONS.contains(&extension.to_lowercase().as_str()))
                })
                .collect()
        })
        .unwrap_or_default();
    images.sort();
    images
}
