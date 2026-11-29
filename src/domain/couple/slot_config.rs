use crate::domain::SlotPlacement;
use crate::domain::SlotPolarity;

/// One couplable anchor a card offers, configured via
/// [`CardConfig::slots`](crate::widget::CardConfig::slots).
///
/// A slot is occupied once it takes part in a [`Link`](crate::domain::Link);
/// a second link on the same slot is rejected.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SlotConfig {
    /// Where the slot sits on the card's silhouette.
    pub placement: SlotPlacement,
    /// Matching rule against the partner slot; `Neutral` accepts everything.
    #[cfg_attr(feature = "serde", serde(default))]
    pub polarity: SlotPolarity,
}

impl SlotConfig {
    /// Creates a neutral slot at `placement`.
    pub fn new(placement: SlotPlacement) -> Self {
        Self {
            placement,
            polarity: SlotPolarity::Neutral,
        }
    }

    /// Returns the slot with the given polarity gate.
    pub fn with_polarity(self, polarity: SlotPolarity) -> Self {
        Self { polarity, ..self }
    }
}
