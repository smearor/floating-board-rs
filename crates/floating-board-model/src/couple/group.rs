use std::collections::BTreeSet;

use crate::CardGroupId;
use crate::CardId;

/// A connected component of the link graph: two or more cards held together
/// by [`Link`](crate::Link)s.
///
/// Groups come into existence with the first link between two cards, grow
/// and merge through further links and can split on `decouple`. The
/// `master` card is the group's identity anchor - the fixed side of the
/// first link (or the surviving group's master after a merge).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::SimpleObject, async_graphql::InputObject))]
#[cfg_attr(feature = "async-graphql", graphql(input_name = "CardGroupInput"))]
pub struct CardGroup {
    /// Stable group identifier.
    pub id: CardGroupId,
    /// The card anchoring the group's identity.
    pub master: CardId,
    /// Member card ids of the component (always two or more).
    pub members: BTreeSet<CardId>,
    /// A locked group can never tear: no pull, however hard, releases
    /// any of its links. Merges propagate the flag (either side keeps
    /// it), splits inherit it to every resulting component.
    #[serde(default)]
    pub locked: bool,
}

impl CardGroup {
    /// Whether `card` is a member of this group.
    pub fn contains(&self, card: &CardId) -> bool {
        self.members.contains(card)
    }

    /// Whether `card` is the group's master.
    pub fn is_master(&self, card: &CardId) -> bool {
        self.master == *card
    }
}
