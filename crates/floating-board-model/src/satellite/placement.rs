use crate::CardGeometry;
use crate::SatelliteId;

/// Resolved placement of one satellite in workspace coordinates -
/// the resolver's answer for [`crate::SatelliteItem`], applied
/// to the satellite's transform stack exactly like a card geometry.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::SimpleObject, async_graphql::InputObject))]
#[cfg_attr(feature = "async-graphql", graphql(input_name = "SatellitePlacementInput"))]
pub struct SatellitePlacement {
    /// Which satellite this placement answers.
    pub id: SatelliteId,
    /// Target transform - same unit as [`CardGeometry`]
    /// (position + rotation + scale).
    pub geometry: CardGeometry,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CardPosition;
    use smearor_commons_geometry::Pixels;
    use smearor_commons_geometry::Vec2;

    #[test]
    fn placement_carries_id_and_geometry() {
        let placement = SatellitePlacement {
            id: SatelliteId::new("fold"),
            geometry: CardGeometry {
                position: CardPosition::new(Vec2::<Pixels>::new(10.0, 20.0)),
                ..Default::default()
            },
        };
        assert_eq!(placement.id.as_str(), "fold");
    }
}
