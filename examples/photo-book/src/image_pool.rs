use std::path::Path;
use std::path::PathBuf;

/// The photo pool: the image files of the chosen folder, sorted for a
/// stable draw order.
#[derive(Debug, Default)]
pub struct ImagePool {
    /// The folder the pool was loaded from, if any.
    pub folder: Option<PathBuf>,
    /// The sorted image file paths the pool draws from.
    pub images: Vec<PathBuf>,
}

impl ImagePool {
    /// Repopulates the pool from `folder`.
    pub fn load(&mut self, folder: PathBuf) {
        self.images = image_files(&folder);
        self.folder = Some(folder);
    }

    /// A random image path - `None` while the pool is empty.
    pub fn pick(&self) -> Option<&Path> {
        if self.images.is_empty() {
            return None;
        }
        self.images
            .get(gtk4::glib::random_int_range(0, self.images.len() as i32) as usize)
            .map(PathBuf::as_path)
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
