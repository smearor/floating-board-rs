use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::Vec2;

/// Where a [`SlotConfig`](crate::SlotConfig) anchors on its card's
/// silhouette, in the card's unscaled local frame (origin = card center).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SlotPlacement {
    /// Midpoint of the shape's `n`-th edge. `Rectangle` counts 4 edges
    /// clockwise starting at the top, `Hexagon` 6, `Octagon` 8 and
    /// `Semicircle` exposes its flat diameter edge as `Edge(0)`. `Circle`
    /// and `Annulus` have no edges.
    Edge(u8),
    /// Point on the silhouette's rim at `angle` (counter-clockwise from
    /// the +x axis in card space). On `Semicircle` the angle is measured
    /// from the dome's center; the lower half maps onto the flat chord.
    Rim(RotationRad),
    /// Explicit anchor: offset from the card center plus the outward
    /// normal direction, both in card coordinates.
    Explicit {
        /// Offset from the card center in unscaled card pixels.
        offset: Vec2<Pixels>,
        /// Outward normal direction of the slot.
        normal: RotationRad,
    },
}

#[cfg(feature = "async-graphql")]
async_graphql::scalar!(SlotPlacement);
