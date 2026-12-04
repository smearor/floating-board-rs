use gtk4::prelude::*;
use std::path::Path;

/// Cover-scaled texture for `path` at the target pixel size - the
/// background picture shows it stretched over the board. Decode,
/// resize and crop run on the blocking pool (native `image` crate,
/// rayon-parallel filters): gdk-pixbuf's "async" loaders chunk their
/// decode on the main context, which stutters the scene at startup
/// and on every crossfade.
pub async fn scaled_cover_texture(path: &Path, target_width: i32, target_height: i32) -> Option<gtk4::gdk::Texture> {
    let size = imagesize::size(path).ok()?;
    let (natural_width, natural_height) = (size.width as i32, size.height as i32);
    if natural_width <= 0 || natural_height <= 0 {
        return None;
    }
    // Cover, not fit: scale until the photo blankets the box in both
    // dimensions, then crop the overlap away.
    let cover = (f64::from(target_width) / f64::from(natural_width)).max(f64::from(target_height) / f64::from(natural_height));
    let width = (f64::from(natural_width) * cover).ceil() as u32;
    let height = (f64::from(natural_height) * cover).ceil() as u32;
    let path = path.to_path_buf();
    let rgba = gtk4::gio::spawn_blocking(move || {
        let decoded = image::ImageReader::open(&path).ok()?.with_guessed_format().ok()?.decode().ok()?;
        Some(decoded.resize_to_fill(width, height, image::imageops::FilterType::Lanczos3).into_rgba8())
    })
    .await
    .ok()??;
    let (width, height) = (rgba.width() as i32, rgba.height() as i32);
    let bytes = gtk4::glib::Bytes::from(&rgba.into_raw());
    Some(gtk4::gdk::MemoryTexture::new(width, height, gtk4::gdk::MemoryFormat::R8g8b8a8, &bytes, (width * 4) as usize).upcast())
}
