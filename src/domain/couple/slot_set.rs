use crate::domain::CardShape;
use crate::domain::SlotConfig;

/// How a card's couple slots are configured
/// ([`CardConfig::slots`](crate::CardConfig)).
///
/// `None` - the default - offers no couple slots at all; a plain card
/// never participates in coupling. `ShapeDefaults` is the one-flag
/// opt-in: the card mounts its shape's canonical set
/// ([`CardShape::default_slots`]). `Custom` defines the slots
/// explicitly, down to per-slot [`SlotConfig`]s with placement and
/// polarity.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "kebab-case"))]
pub enum SlotSet {
    /// No couple slots - the default. `Custom(vec![])` resolves to
    /// the same empty set.
    #[default]
    None,
    /// The shape's canonical slot set
    /// ([`CardShape::default_slots`]) - the flag-style opt-in.
    ShapeDefaults,
    /// An explicit slot list - full control over placements and
    /// polarities.
    Custom(Vec<SlotConfig>),
}

impl From<Vec<SlotConfig>> for SlotSet {
    fn from(slots: Vec<SlotConfig>) -> Self {
        Self::Custom(slots)
    }
}

impl SlotSet {
    /// The slot list this set resolves to on `shape`.
    pub fn resolve(&self, shape: CardShape) -> Vec<SlotConfig> {
        match self {
            Self::None => Vec::new(),
            Self::ShapeDefaults => shape.default_slots(),
            Self::Custom(slots) => slots.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SlotSet;
    use crate::domain::CardShape;
    use crate::domain::SlotConfig;
    use crate::domain::SlotPlacement;

    #[test]
    fn none_resolves_empty() {
        for shape in [CardShape::Rectangle, CardShape::Circle] {
            assert!(SlotSet::None.resolve(shape).is_empty());
        }
    }

    #[test]
    fn shape_defaults_match_shape_table() {
        assert_eq!(SlotSet::ShapeDefaults.resolve(CardShape::Hexagon).len(), 6);
        assert_eq!(SlotSet::ShapeDefaults.resolve(CardShape::Circle).len(), 6);
    }

    #[test]
    fn custom_resolves_verbatim() {
        let slots = vec![SlotConfig::new(SlotPlacement::Edge(0))];
        let resolved = SlotSet::from(slots.clone()).resolve(CardShape::Rectangle);
        assert_eq!(resolved, slots);
        assert!(SlotSet::Custom(Vec::new()).resolve(CardShape::Rectangle).is_empty());
    }
}
