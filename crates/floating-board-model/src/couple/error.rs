use thiserror::Error;

use crate::CardGroupId;
use crate::CardId;
use crate::LinkId;
use crate::SlotIndex;

/// Why a `couple`/`decouple` call was rejected.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum CoupleError {
    /// The given card id does not exist on the board.
    #[error("Unknown card: {0}")]
    UnknownCard(CardId),
    /// The card has no slot at the given index.
    #[error("Unknown slot {slot} on card {card}")]
    UnknownSlot {
        /// The card id.
        card: CardId,
        /// The requested slot index.
        slot: SlotIndex,
    },
    /// The placement cannot be resolved on the card's shape (for example
    /// `Edge` on `Circle` or `Annulus`).
    #[error("Slot {slot} on card {card} cannot be resolved on its shape")]
    UnsupportedPlacement {
        /// The card id.
        card: CardId,
        /// The requested slot index.
        slot: SlotIndex,
    },
    /// Coupling a card to itself is rejected.
    #[error("Cannot couple card {0} to itself")]
    SelfLink(CardId),
    /// The slot already takes part in a link - slots are 1:1.
    #[error("Slot {slot} on card {card} is already occupied")]
    SlotOccupied {
        /// The card id.
        card: CardId,
        /// The occupied slot index.
        slot: SlotIndex,
    },
    /// Both slots carry the same non-neutral polarity.
    #[error("Incompatible polarity between slot {slot_a} on {card_a} and slot {slot_b} on {card_b}")]
    IncompatiblePolarity {
        /// First card id.
        card_a: CardId,
        /// First slot index.
        slot_a: SlotIndex,
        /// Second card id.
        card_b: CardId,
        /// Second slot index.
        slot_b: SlotIndex,
    },
    /// Both cards are already connected and the demanded transform does not
    /// match their existing pose.
    #[error("Link between {0} and {1} would close an inconsistent cycle")]
    CycleConflict(CardId, CardId),
    /// The rigid transform would overlap members of the two groups.
    #[error("Coupling {0} into {1} would overlap group members")]
    MergeOverlap(CardId, CardId),
    /// One card is sticky (widget-space) and the other is not
    /// (workspace-space) - their poses live in different coordinate spaces.
    #[error("Cannot couple cards across sticky/workspace spaces: {0} vs {1}")]
    MixedSticky(CardId, CardId),
    /// The given link id does not exist.
    #[error("Unknown link: {0}")]
    UnknownLink(LinkId),
    /// The given group id does not exist.
    #[error("Unknown group: {0}")]
    UnknownGroup(CardGroupId),
    /// The card is not a member of the group.
    #[error("Card {card} is not a member of group {group}")]
    NotGroupMember {
        /// The card id.
        card: CardId,
        /// The group id.
        group: CardGroupId,
    },
    /// Replacing the card's slot list would orphan a link: the link
    /// still addresses the given slot index, which does not exist in
    /// the new list. Drop the link first, or keep the list long
    /// enough to cover it.
    #[error("Slot list on {card} cannot shrink below linked slot {slot}")]
    SlotListTruncated {
        /// The card id.
        card: CardId,
        /// The orphaned linked slot index.
        slot: SlotIndex,
    },
}
