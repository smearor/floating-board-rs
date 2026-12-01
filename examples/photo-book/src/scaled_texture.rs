use gtk4::prelude::*;
use std::path::Path;

/// The image at `path` decoded just large enough to cover the
/// `(target_width, target_height)` pixel box - the async pixbuf
/// pipeline reads and scales off the UI thread, so a multi-MP source
/// lands as a box-size texture instead of a full-res one. `None` on
/// any probe or decode failure.
pub async fn scaled_cover_texture(path: &Path, target_width: i32, target_height: i32) -> Option<gtk4::gdk::Texture> {
    let size = imagesize::size(path).ok()?;
    let (natural_width, natural_height) = (size.width as i32, size.height as i32);
    if natural_width <= 0 || natural_height <= 0 {
        return None;
    }
    // Cover, not fit: scale until the photo blankets the box in both
    // dimensions, then decode exactly that - `preserve_aspect=false`
    // hits the target without distorting.
    let cover = (f64::from(target_width) / f64::from(natural_width)).max(f64::from(target_height) / f64::from(natural_height));
    let width = (f64::from(natural_width) * cover).ceil() as i32;
    let height = (f64::from(natural_height) * cover).ceil() as i32;
    let stream = gtk4::gio::File::for_path(path).read_future(gtk4::glib::Priority::LOW).await.ok()?;
    let pixbuf = gdk_pixbuf::Pixbuf::from_stream_at_scale_future(&stream, width, height, false).await.ok()?;
    // Pixbuf straight-alpha pixels into a `MemoryTexture` - the
    // pixbuf paintable constructors are deprecated since GTK 4.12.
    let format = if pixbuf.n_channels() == 4 {
        gtk4::gdk::MemoryFormat::R8g8b8a8
    } else {
        gtk4::gdk::MemoryFormat::R8g8b8
    };
    let texture = gtk4::gdk::MemoryTexture::new(pixbuf.width(), pixbuf.height(), format, &pixbuf.read_pixel_bytes(), pixbuf.rowstride() as usize);
    Some(texture.upcast())
}
