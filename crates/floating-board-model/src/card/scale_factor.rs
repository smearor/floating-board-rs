use crate::ScaleBounds;
use smearor_commons_animation::Interpolate;
use smearor_commons_geometry::Fraction;
use smearor_commons_geometry::ScaleFactor as GeometryScaleFactor;
use std::ops::Div;

/// Scale factor of a card (`1.0` = natural size).
///
/// The factor is always strictly positive; clamping against per-card limits
/// happens via [`ScaleBounds`]. Wraps the technical
/// [`GeometryScaleFactor`] primitive with card-domain validation.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct ScaleFactor(GeometryScaleFactor);

/// Smallest positive scale to avoid degenerate zero-sized cards.
const MIN_SCALE: f64 = 0.01;

impl ScaleFactor {
    /// Creates a scale factor, clamped to a strictly positive value.
    pub fn new(value: f64) -> Self {
        if value.is_finite() {
            Self(GeometryScaleFactor::new(value.max(MIN_SCALE)))
        } else {
            Self::default()
        }
    }

    /// Returns the raw factor (`1.0` = natural size).
    pub fn value(&self) -> f64 {
        self.0.as_f64()
    }

    /// Returns the factor clamped into the given bounds.
    pub fn clamped(&self, bounds: &ScaleBounds) -> Self {
        Self::new(bounds.clamp(self.value()))
    }
}

/// Linear interpolation of the scale factor - part of the
/// component-wise [`CardGeometry`](crate::CardGeometry)
/// animation.
impl Interpolate for ScaleFactor {
    fn interpolate(self, target: Self, t: Fraction) -> Self {
        Self(self.0.interpolate(target.0, t))
    }
}

impl Default for ScaleFactor {
    fn default() -> Self {
        Self(GeometryScaleFactor::ONE)
    }
}

impl Div for ScaleFactor {
    type Output = Fraction;

    /// The dimensionless ratio of two card scales.
    fn div(self, other: ScaleFactor) -> Fraction {
        self.0 / other.0
    }
}

impl From<f64> for ScaleFactor {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<ScaleFactor> for f64 {
    fn from(value: ScaleFactor) -> Self {
        value.0.as_f64()
    }
}

/// Wraps a geometry scale factor; the card-domain minimum is applied
/// via [`ScaleFactor::new`].
impl From<GeometryScaleFactor> for ScaleFactor {
    fn from(value: GeometryScaleFactor) -> Self {
        Self::new(value.as_f64())
    }
}

/// Unwraps the technical geometry factor - valid by construction, as
/// card scales are clamped when a [`ScaleFactor`] is created.
impl From<ScaleFactor> for GeometryScaleFactor {
    fn from(value: ScaleFactor) -> Self {
        value.0
    }
}

#[cfg(feature = "async-graphql")]
async_graphql::scalar!(ScaleFactor);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_factor_defaults_to_one() {
        assert_eq!(ScaleFactor::default().value(), 1.0);
    }

    #[test]
    fn scale_factor_never_zero_or_negative() {
        assert!(ScaleFactor::new(0.0).value() > 0.0);
        assert!(ScaleFactor::new(-2.0).value() > 0.0);
        assert_eq!(ScaleFactor::new(f64::NAN).value(), 1.0);
    }

    #[test]
    fn scale_factor_clamped_to_bounds() {
        let bounds = ScaleBounds::new(0.5, 2.0);
        assert_eq!(ScaleFactor::new(4.0).clamped(&bounds).value(), 2.0);
        assert_eq!(ScaleFactor::new(0.1).clamped(&bounds).value(), 0.5);
    }
}
