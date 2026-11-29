//! Card coupling: slots, links and the card groups they form.
//!
//! The graph itself ([`CoupleGraph`]) is a pure domain structure; the board
//! supplies the geometry (rigid link transforms, slot world poses) and maps
//! [`GroupEvent`]s onto its `group-*` signals.

mod couple_ops;
mod couple_outcome;
mod decouple_outcome;
mod error;
mod graph;
mod group;
mod group_event;
mod group_id;
mod link;
mod link_id;
mod link_kind;
mod op_scope;
mod slot_config;
mod slot_index;
mod slot_placement;
mod slot_polarity;
mod slot_ref;
mod slot_set;
mod snap_config;
mod unregister_outcome;

pub use couple_ops::CoupleOps;
pub(crate) use couple_outcome::CoupleOutcome;
pub(crate) use decouple_outcome::DecoupleOutcome;
pub use error::CoupleError;
pub(crate) use graph::CoupleGraph;
pub use group::CardGroup;
pub use group_event::GroupEvent;
pub use group_id::CardGroupId;
pub use link::Link;
pub use link_id::LinkId;
pub use link_kind::LinkKind;
pub use op_scope::OpScope;
pub use slot_config::SlotConfig;
pub use slot_index::SlotIndex;
pub use slot_placement::SlotPlacement;
pub use slot_polarity::SlotPolarity;
pub use slot_ref::SlotRef;
pub use slot_set::SlotSet;
pub use snap_config::SnapConfig;
pub(crate) use unregister_outcome::UnregisterOutcome;
