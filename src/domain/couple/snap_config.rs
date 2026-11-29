use smearor_commons_geometry::Pixels;

/// Magnetic snap-on-drag behavior for [`CoupleOps::snap`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SnapConfig {
    /// Workspace distance between two free slots within which the magnet
    /// grabs during a drag.
    pub radius: Pixels,
    /// Whether a ghost preview of the snap candidate renders while
    /// dragging inside the magnet radius.
    pub preview: bool,
    /// Distance inside `radius` at which the orientation snap engages -
    /// the magnet first pulls translation only and aligns rotation once
    /// the slots are closer than this.
    pub orientation_radius: Pixels,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            radius: Pixels::new(48.0),
            preview: true,
            orientation_radius: Pixels::new(16.0),
        }
    }
}
