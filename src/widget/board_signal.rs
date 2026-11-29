use crate::widget::card::Card;
use glib::subclass::Signal;
use glib::types::StaticType;

/// The signals `FloatingBoard` emits, as a type-safe alternative to
/// stringly-typed signal names. Used by `signals()` in the widget
/// implementation and by every `emit_by_name` call site so each name lives
/// in exactly one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoardSignal {
    /// Emitted with the `Card` after a card was added to the board.
    CardAdded,
    /// Emitted with the `Card` after a card was removed from the board.
    CardRemoved,
    /// Emitted with the `Card` when `set_card_visible` toggles visibility.
    CardVisibilityChanged,
    /// Emitted when any card's position, rotation, scale or z-order changed.
    GeometryChanged,
    /// Emitted with the group's master `Card` when `couple` created a group.
    GroupFormed,
    /// Emitted with the surviving group's master `Card` when `couple`
    /// merged two groups.
    GroupMerged,
    /// Emitted once per member `Card` when `set_group_locked` toggled a
    /// group's lock - locked groups never tear.
    GroupLockChanged,
    /// Emitted once per resulting component when `decouple`/`remove_card`
    /// partitioned a group - with that component's master `Card` (its
    /// group master, or the card itself for a singleton).
    GroupSplit,
}

/// Every signal of the board, for `ObjectImpl::signals()`.
pub(crate) const BOARD_SIGNALS: &[BoardSignal] = &[
    BoardSignal::CardAdded,
    BoardSignal::CardRemoved,
    BoardSignal::CardVisibilityChanged,
    BoardSignal::GeometryChanged,
    BoardSignal::GroupFormed,
    BoardSignal::GroupMerged,
    BoardSignal::GroupLockChanged,
    BoardSignal::GroupSplit,
];

impl BoardSignal {
    /// The static GTK signal name (`"card-added"`).
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::CardAdded => "card-added",
            Self::CardRemoved => "card-removed",
            Self::CardVisibilityChanged => "card-visibility-changed",
            Self::GeometryChanged => "geometry-changed",
            Self::GroupFormed => "group-formed",
            Self::GroupMerged => "group-merged",
            Self::GroupLockChanged => "group-lock-changed",
            Self::GroupSplit => "group-split",
        }
    }

    /// Builds the GTK signal declaration with its parameter types - the
    /// card lifecycle signals carry the affected `Card`.
    pub(crate) fn signal(self) -> Signal {
        match self {
            Self::GeometryChanged => Signal::builder(self.name()).build(),
            Self::CardAdded
            | Self::CardRemoved
            | Self::CardVisibilityChanged
            | Self::GroupFormed
            | Self::GroupMerged
            | Self::GroupLockChanged
            | Self::GroupSplit => Signal::builder(self.name()).param_types([Card::static_type()]).build(),
        }
    }
}
