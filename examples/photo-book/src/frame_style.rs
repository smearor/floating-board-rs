use floating_board::CardShape;
use smearor_commons_color::Color;
use smearor_commons_drawing::CairoTarget;
use smearor_commons_drawing::DrawPrimitiveOps;
use smearor_commons_drawing::StrokeCircle;
use smearor_commons_drawing::StrokePolygon;
use smearor_commons_drawing::StrokeRect;
use smearor_commons_geometry::Circle;
use smearor_commons_geometry::Hexagon;
use smearor_commons_geometry::Octagon;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Polygon;
use smearor_commons_geometry::PolygonOrientation;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::Semicircle;
use smearor_commons_geometry::Vec2;

/// A picture-frame look for a photo card, painted as strokes along
/// the card's silhouette - a hexagon card gets a hexagon frame, a
/// circle card a round one. Every spawned card draws a random style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameStyle {
    /// A hairline black frame.
    Thin,
    /// A wide white Polaroid mat with a faint inner hairline.
    Polaroid,
    /// A warm wooden frame with a dark inner edge.
    Wood,
    /// A slim dark frame around a wide ivory museum mat.
    Museum,
    /// A gilded frame with a light inner lip.
    Gold,
    /// A dark slate frame with a subtle inner line.
    Slate,
}

impl FrameStyle {
    /// Every style - the spawn draw's pool.
    pub const ALL: &'static [Self] = &[Self::Thin, Self::Polaroid, Self::Wood, Self::Museum, Self::Gold, Self::Slate];

    /// A random frame style.
    pub fn random() -> Self {
        Self::ALL[gtk4::glib::random_int_range(0, Self::ALL.len() as i32) as usize]
    }

    /// The frame's stroke bands in paint order, each `(outer, inner,
    /// color)` - the distances in px measured inward from the
    /// silhouette edge; a band paints the ring between them. A band
    /// at `(0, w)` sits flush on the outline; deeper bands layer the
    /// mat/lip looks inside it.
    fn bands(self) -> &'static [(f64, f64, Color<f64>)] {
        const BLACK: Color<f64> = Color::<f64>::new(0.08, 0.08, 0.08);
        const WHITE: Color<f64> = Color::<f64>::new(0.99, 0.99, 0.97);
        const HAIRLINE: Color<f64> = Color::<f64>::new(0.72, 0.71, 0.66);
        const WOOD: Color<f64> = Color::<f64>::new(0.42, 0.29, 0.18);
        const WOOD_DARK: Color<f64> = Color::<f64>::new(0.31, 0.20, 0.13);
        const FRAME_DARK: Color<f64> = Color::<f64>::new(0.13, 0.14, 0.16);
        const IVORY: Color<f64> = Color::<f64>::new(0.95, 0.94, 0.90);
        const GOLD: Color<f64> = Color::<f64>::new(0.78, 0.64, 0.24);
        const GOLD_DARK: Color<f64> = Color::<f64>::new(0.54, 0.43, 0.11);
        const GOLD_LIGHT: Color<f64> = Color::<f64>::new(0.94, 0.85, 0.55);
        const SLATE: Color<f64> = Color::<f64>::new(0.18, 0.20, 0.25);
        const SLATE_LIGHT: Color<f64> = Color::<f64>::new(0.30, 0.34, 0.42);
        match self {
            Self::Thin => &[(0.0, 4.0, BLACK)],
            Self::Polaroid => &[(0.0, 14.0, WHITE), (14.0, 16.0, HAIRLINE)],
            Self::Wood => &[(0.0, 18.0, WOOD), (18.0, 21.0, WOOD_DARK)],
            Self::Museum => &[(0.0, 6.0, FRAME_DARK), (6.0, 26.0, IVORY), (26.0, 28.0, FRAME_DARK)],
            Self::Gold => &[(0.0, 10.0, GOLD), (10.0, 13.0, GOLD_DARK), (4.0, 6.0, GOLD_LIGHT)],
            Self::Slate => &[(0.0, 12.0, SLATE), (12.0, 15.0, SLATE_LIGHT)],
        }
    }

    /// Paints the frame into `target` along `shape`'s silhouette.
    /// Called from the frame overlay's draw callback - the content
    /// clip bounds the strokes at the silhouette on its own.
    pub fn draw(self, target: &mut CairoTarget, shape: CardShape) {
        let bounds = Rect::<Pixels>::from_size(target.size().to_f64().with_unit::<Pixels>());
        for &(outer, inner, color) in self.bands() {
            stroke_band(target, shape, bounds, outer, inner, color);
        }
    }
}

/// Paints the band `outer..inner` px inward of `shape`'s silhouette
/// inside `bounds` as one stroke: the path is the silhouette shrunk
/// by the band's centerline, stroked `inner - outer` wide. On an
/// `Annulus` the band mirrors onto both rims (outer edge and hole).
fn stroke_band(target: &mut CairoTarget, shape: CardShape, bounds: Rect<Pixels>, outer: f64, inner: f64, color: Color<f64>) {
    if inner <= outer {
        return;
    }
    let width = Pixels::<f32>::new((inner - outer) as f32);
    let depth = (outer + inner) / 2.0;
    let inset = bounds.inset(Pixels::new(depth));
    if inset.size.x <= 0.0 || inset.size.y <= 0.0 {
        return;
    }
    match shape {
        CardShape::Rectangle => {
            let _ = target.stroke_rect(StrokeRect::new(inset, color, width, 1.0));
        }
        CardShape::Circle => {
            let radius = inset.size.x.min(inset.size.y) / 2.0;
            if radius > 0.0 {
                let _ = target.stroke_circle(StrokeCircle::new(Circle::new(inset.center(), radius), color, width, 1.0));
            }
        }
        CardShape::Annulus => {
            let radius = bounds.size.x.min(bounds.size.y) / 2.0;
            // The card's hole sits at `hole_ratio` (default 0.5) of the
            // outer radius; the band frames the hole's rim mirrored.
            let hole = radius * 0.5;
            if radius - depth > 0.0 {
                let _ = target.stroke_circle(StrokeCircle::new(Circle::new(bounds.center(), radius - depth), color, width, 1.0));
            }
            let _ = target.stroke_circle(StrokeCircle::new(Circle::new(bounds.center(), hole + depth), color, width, 1.0));
        }
        CardShape::Semicircle => {
            let dome = Semicircle::inscribed_in(&inset);
            let polygon = Polygon::new(
                (0..=12)
                    .map(|segment| {
                        dome.center + Vec2::from_polar(dome.radius, RotationRad::new(std::f64::consts::PI + segment as f64 * std::f64::consts::PI / 12.0))
                    })
                    .collect(),
            );
            let _ = target.stroke_polygon(StrokePolygon::new(polygon, color, width, 1.0));
        }
        CardShape::Hexagon => {
            let polygon = Hexagon::inscribed_in(&inset, PolygonOrientation::FlatTop).to_polygon();
            let _ = target.stroke_polygon(StrokePolygon::new(polygon, color, width, 1.0));
        }
        CardShape::Octagon => {
            let polygon = Octagon::inscribed_in(&inset, PolygonOrientation::FlatTop).to_polygon();
            let _ = target.stroke_polygon(StrokePolygon::new(polygon, color, width, 1.0));
        }
    }
}

/// The example's stylesheet: the translucent satellite chrome, the
/// pinned satellite highlight and the folded round button of the
/// controls card.
pub const CSS: &str = "
.pb-satellite { opacity: 0.35; }
.pb-satellite:hover { opacity: 1.0; }
.pb-satellite.pb-pinned { opacity: 0.9; background: #f6d32d; color: #1a1a1a; }
.pb-round { border-radius: 50%; min-width: 46px; min-height: 46px; padding: 0; }
window.pb-transparent { background-color: transparent; }
";
