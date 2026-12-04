/// The degrees of freedom a [`Link`](crate::Link) leaves between the
/// coupled cards.
///
/// `Rigid` is the only kind with a uniquely determined target pose - the
/// reason it is the default and the only kind the board's kinematic
/// (sim-off) follow path can express. `Hinge`, `Elastic` and `Slide`
/// are backed by [`smearor_commons_physics::Joint`] primitives and
/// degrade to compliant `Rigid` behaviour while the sim is off.
/// `Stack` remains a planned kind.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[non_exhaustive]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkKind {
    /// Slot positions coincide and normals stand antiparallel - the cards
    /// hold a fixed relative pose.
    #[default]
    Rigid,
    /// The slot anchors keep a `rest_length` gap along their connecting
    /// line, held by a spring-damper - the "wobbling" satellite coupling.
    Elastic(smearor_commons_physics::SpringConfig<smearor_commons_geometry::Pixels>),
    /// Slot anchors coincide, the relative angle is free - a pivot.
    Hinge,
    /// Slot anchors ride along the slot edge (free direction =
    /// perpendicular to the slot normal), fixed perpendicular to it - a
    /// rail.
    Slide,
}

impl LinkKind {
    /// The gap the link's anchors settle to - `0` for every kind but
    /// `Elastic`, where it is the spring's `rest_length`. The tear
    /// check measures stretch past this base gap.
    pub fn rest_gap(&self) -> smearor_commons_geometry::Distance<smearor_commons_geometry::Pixels> {
        match self {
            Self::Elastic(config) => config.rest_length,
            _ => smearor_commons_geometry::Distance::ZERO,
        }
    }

    /// A wobbling satellite spring at `rest_length` gap: underdamped
    /// (~30% of critical for a typical card mass) so the pair visibly
    /// oscillates before settling. `stiffness` stays below the explicit
    /// integration bound `k·dt/m_eff < 2` for sub-120Hz steps and card
    /// masses in the `10⁴ px²` range.
    pub fn elastic(rest_length: smearor_commons_geometry::Distance<smearor_commons_geometry::Pixels>) -> Self {
        use smearor_commons_geometry::Pixels;
        use smearor_commons_physics::Mass;
        use smearor_commons_physics::SpringConfig;
        use smearor_commons_physics::SpringDamping;
        use smearor_commons_physics::Stiffness;
        let stiffness = Stiffness::new(400_000.0);
        let critical = SpringConfig::<Pixels>::critically_damped(stiffness, Mass::new(30_000.0), smearor_commons_geometry::Distance::new(rest_length.as_f64()));
        Self::Elastic(SpringConfig::new(
            critical.stiffness,
            SpringDamping::new(critical.damping.as_f64() * 0.3),
            critical.rest_length,
        ))
    }
}

#[cfg(feature = "async-graphql")]
async_graphql::scalar!(LinkKind);
