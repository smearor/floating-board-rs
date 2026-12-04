//! CPU-side silhouette masking for pre-rendered card content.
//!
//! [`mask_silhouette`] is the companion to
//! [`Card::set_masked_content`](crate::widget::Card::set_masked_content):
//! it applies the shape's silhouette as an alpha cut to a consumer's
//! pixels, off the snapshot path. A card whose content went through it
//! no longer needs the per-frame silhouette clip - the masking cost
//! is paid once per content change, not once per damaged frame.
//! Being pure CPU work on an image surface it is safe to run inside
//! `gio::spawn_blocking`.

use crate::domain::CardOutline;
use crate::domain::CardShape;
use gtk4::cairo::Context;
use gtk4::cairo::FillRule;
use gtk4::cairo::ImageSurface;
use gtk4::cairo::Operator;
use smearor_commons_geometry::Fraction;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Vec2;
use std::f64::consts::TAU;

/// `surface` masked to the `shape` silhouette (`hole_ratio` cuts the
/// `Annulus` hole): a new `ARgb32` surface with the source composited
/// under a destination-in fill of the outline. `Rectangle` has no
/// silhouette - its box is the shape - and returns `surface` itself.
/// `None` on degenerate sizes or surface failures.
///
/// The surface is consumed so the result stays the only reference:
/// `ImageSurface::data` refuses non-exclusive access, and callers
/// typically read the pixels right back out.
///
/// The surface is masked at its own pixel size; pair it with content
/// allocated at that size so mask and silhouette coincide.
pub fn mask_silhouette(shape: CardShape, hole_ratio: Fraction, surface: ImageSurface) -> Option<ImageSurface> {
    let (width, height) = (surface.width(), surface.height());
    if width <= 0 || height <= 0 {
        return None;
    }
    let bounds = Rect::<()>::from_size(Vec2::new(f64::from(width), f64::from(height)));
    // `Rectangle` has no outline - its bounding box is the shape.
    let Some(outline) = shape.outline(&bounds, hole_ratio) else {
        return Some(surface);
    };
    let masked = ImageSurface::create(gtk4::cairo::Format::ARgb32, width, height).ok()?;
    let context = Context::new(&masked).ok()?;
    context.set_source_surface(&surface, 0.0, 0.0).ok()?;
    context.paint().ok()?;
    context.set_operator(Operator::DestIn);
    match outline {
        CardOutline::Circle(circle) => {
            context.arc(circle.center.x, circle.center.y, circle.radius, 0.0, TAU);
        }
        // The dome is the circle centered on the flat bottom edge -
        // the surface bounds cut it back to the upper half, same as
        // the widget bounds cut the snapshot clip.
        CardOutline::Semicircle(dome) => {
            context.arc(dome.center.x, dome.center.y, dome.radius, 0.0, TAU);
        }
        CardOutline::Hexagon(hexagon) => polygon_path(&context, &hexagon.vertices()),
        CardOutline::Octagon(octagon) => polygon_path(&context, &octagon.vertices()),
        // Even-odd leaves the hole circle unfilled - the ring's
        // see-through middle, matching the reversed-path hole in the
        // widget clip.
        CardOutline::Annulus(annulus) => {
            context.set_fill_rule(FillRule::EvenOdd);
            context.arc(annulus.center.x, annulus.center.y, annulus.outer, 0.0, TAU);
            context.new_sub_path();
            context.arc(annulus.center.x, annulus.center.y, annulus.inner, 0.0, TAU);
        }
    }
    context.fill().ok()?;
    drop(context);
    masked.flush();
    Some(masked)
}

/// Traces a closed polygon path through `vertices` on `context` -
/// the cairo twin of the `PathBuilder` walk in `CardImpl::silhouette_path`.
fn polygon_path(context: &Context, vertices: &[Vec2<()>]) {
    context.move_to(vertices[0].x, vertices[0].y);
    for vertex in &vertices[1..] {
        context.line_to(vertex.x, vertex.y);
    }
    context.close_path();
}
