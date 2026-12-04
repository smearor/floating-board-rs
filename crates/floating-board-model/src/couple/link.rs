use crate::CardId;
use crate::LinkId;
use crate::LinkKind;
use crate::SlotRef;

/// A coupling edge between two slots on different cards.
///
/// Undirected - `a` is the side that moved into the snap (or was passed
/// first), `b` the side that stayed put. A slot takes part in at most one
/// link.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::SimpleObject, async_graphql::InputObject))]
#[cfg_attr(feature = "async-graphql", graphql(input_name = "LinkInput"))]
pub struct Link {
    /// Stable link identifier.
    pub id: LinkId,
    /// The moving side of the couple.
    pub a: SlotRef,
    /// The anchored side of the couple.
    pub b: SlotRef,
    /// The constraint kind; currently always `Rigid`.
    pub kind: LinkKind,
}

impl Link {
    /// The endpoint opposite `card`, if `card` is an endpoint of this link.
    pub fn other(&self, card: &CardId) -> Option<&SlotRef> {
        if self.a.card == *card {
            Some(&self.b)
        } else if self.b.card == *card {
            Some(&self.a)
        } else {
            None
        }
    }

    /// Whether `card` is one of the two endpoints.
    pub fn involves(&self, card: &CardId) -> bool {
        self.a.card == *card || self.b.card == *card
    }
}
