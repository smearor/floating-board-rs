use crate::LinkKind;
use crate::SlotPlacement;
use crate::SlotPolarity;

/// One couplable anchor a card offers, configured via
/// [`CardConfig::slots`](crate::widget::CardConfig::slots).
///
/// A slot is occupied once it takes part in a [`Link`](crate::Link);
/// a second link on the same slot is rejected.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::SimpleObject, async_graphql::InputObject))]
#[cfg_attr(feature = "async-graphql", graphql(input_name = "SlotConfigInput"))]
pub struct SlotConfig {
    /// Where the slot sits on the card's silhouette.
    pub placement: SlotPlacement,
    /// Matching rule against the partner slot; `Neutral` accepts everything.
    #[serde(default)]
    pub polarity: SlotPolarity,
    /// The [`LinkKind`](crate::LinkKind) a coupling on this slot
    /// forms. Snap commits take the kind only when *both* slots declare
    /// the same one - a mismatch falls back to `Rigid`.
    #[serde(default)]
    pub kind: LinkKind,
}

impl SlotConfig {
    /// Creates a neutral slot at `placement`.
    pub fn new(placement: SlotPlacement) -> Self {
        Self {
            placement,
            polarity: SlotPolarity::Neutral,
            kind: LinkKind::Rigid,
        }
    }

    /// Returns the slot with the given polarity gate.
    pub fn with_polarity(self, polarity: SlotPolarity) -> Self {
        Self { polarity, ..self }
    }

    /// Returns the slot declaring the given link kind.
    pub fn with_kind(self, kind: LinkKind) -> Self {
        Self { kind, ..self }
    }
}
