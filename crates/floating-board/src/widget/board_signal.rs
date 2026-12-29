use crate::widget::board::FloatingBoard;
use crate::widget::card::Card;
use glib::SignalHandlerId;
use glib::closure_local;
use glib::object::ObjectExt;
use glib::prelude::ToValue;
use glib::subclass::Signal;
use glib::types::StaticType;
use std::ops::ControlFlow;

/// The signals `FloatingBoard` emits, as a type-safe alternative to
/// stringly-typed signal names. Used by `signals()` in the widget
/// implementation and by every `emit_by_name` call site so each name lives
/// in exactly one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoardSignal {
    /// Emitted with the `Card` after a card was added to the board.
    CardAdded,
    /// Emitted with the `Card` before its close action runs - a
    /// handler returning `true` vetoes the close.
    CardCloseRequest,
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
    /// Emitted when the camera or the view-gesture flag changed -
    /// `set_view`/`pan_view`/`zoom_view`/`rotate_view`/`reset_view`,
    /// the `goto_card` flight ticks and `set_view_gestures` all funnel
    /// through it. `geometry-changed` fires alongside it; this one is
    /// the narrower watch point for view-only consumers.
    ViewChanged,
}

/// Every signal of the board, for `ObjectImpl::signals()`.
pub(crate) const BOARD_SIGNALS: &[BoardSignal] = &[
    BoardSignal::CardAdded,
    BoardSignal::CardCloseRequest,
    BoardSignal::CardRemoved,
    BoardSignal::CardVisibilityChanged,
    BoardSignal::GeometryChanged,
    BoardSignal::GroupFormed,
    BoardSignal::GroupMerged,
    BoardSignal::GroupLockChanged,
    BoardSignal::GroupSplit,
    BoardSignal::ViewChanged,
];

impl BoardSignal {
    /// The static GTK signal name (`"card-added"`).
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::CardAdded => "card-added",
            Self::CardCloseRequest => "card-close-request",
            Self::CardRemoved => "card-removed",
            Self::CardVisibilityChanged => "card-visibility-changed",
            Self::GeometryChanged => "geometry-changed",
            Self::GroupFormed => "group-formed",
            Self::GroupMerged => "group-merged",
            Self::GroupLockChanged => "group-lock-changed",
            Self::GroupSplit => "group-split",
            Self::ViewChanged => "view-changed",
        }
    }

    /// Builds the GTK signal declaration with its parameter types - the
    /// card lifecycle signals carry the affected `Card`.
    pub(crate) fn signal(self) -> Signal {
        match self {
            Self::GeometryChanged | Self::ViewChanged => Signal::builder(self.name()).build(),
            // The veto signal: handlers return `true` to refuse the
            // close. The accumulator folds every handler's answer
            // with OR - any veto stops emission and the close.
            Self::CardCloseRequest => Signal::builder(self.name())
                .param_types([Card::static_type()])
                .return_type::<bool>()
                .accumulator(|_hint, acc, value| {
                    let vetoed = acc.get::<bool>().unwrap_or_default() || value.get::<bool>().unwrap_or_default();
                    if vetoed {
                        ControlFlow::Break(true.to_value())
                    } else {
                        ControlFlow::Continue(false.to_value())
                    }
                })
                .build(),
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

impl FloatingBoard {
    /// Subscribes `f` to a `Card`-carrying board signal - every card
    /// lifecycle and group signal passes the affected `Card`.
    fn connect_with_card(&self, signal: BoardSignal, f: impl Fn(&FloatingBoard, &Card) + 'static) -> SignalHandlerId {
        self.connect_closure(signal.name(), false, closure_local!(move |this: FloatingBoard, card: Card| f(&this, &card)))
    }

    /// Emitted with the `Card` after a card was added to the board.
    pub fn connect_card_added(&self, f: impl Fn(&FloatingBoard, &Card) + 'static) -> SignalHandlerId {
        self.connect_with_card(BoardSignal::CardAdded, f)
    }

    /// Emitted with the `Card` before its close action runs - the
    /// header close button, `Card::close` and `close_card` all route
    /// through it. A handler returning `true` vetoes the close:
    /// nothing happens and the card stays exactly as it is. Direct
    /// `remove_card`/`set_card_visible` calls and cascaded owned
    /// cards (`CardConfig::closes_with`) bypass the veto.
    pub fn connect_card_close_request(&self, f: impl Fn(&FloatingBoard, &Card) -> bool + 'static) -> SignalHandlerId {
        self.connect_closure(
            BoardSignal::CardCloseRequest.name(),
            false,
            closure_local!(move |this: FloatingBoard, card: Card| f(&this, &card)),
        )
    }

    /// Emitted with the `Card` after a card was removed from the board.
    pub fn connect_card_removed(&self, f: impl Fn(&FloatingBoard, &Card) + 'static) -> SignalHandlerId {
        self.connect_with_card(BoardSignal::CardRemoved, f)
    }

    /// Emitted with the `Card` when `set_card_visible` toggles visibility.
    pub fn connect_card_visibility_changed(&self, f: impl Fn(&FloatingBoard, &Card) + 'static) -> SignalHandlerId {
        self.connect_with_card(BoardSignal::CardVisibilityChanged, f)
    }

    /// Emitted with the group's master `Card` when `couple` created a group.
    pub fn connect_group_formed(&self, f: impl Fn(&FloatingBoard, &Card) + 'static) -> SignalHandlerId {
        self.connect_with_card(BoardSignal::GroupFormed, f)
    }

    /// Emitted with the surviving group's master `Card` when `couple`
    /// merged two groups.
    pub fn connect_group_merged(&self, f: impl Fn(&FloatingBoard, &Card) + 'static) -> SignalHandlerId {
        self.connect_with_card(BoardSignal::GroupMerged, f)
    }

    /// Emitted once per member `Card` when `set_group_locked` toggled
    /// a group's lock - locked groups never tear.
    pub fn connect_group_lock_changed(&self, f: impl Fn(&FloatingBoard, &Card) + 'static) -> SignalHandlerId {
        self.connect_with_card(BoardSignal::GroupLockChanged, f)
    }

    /// Emitted once per resulting component when `decouple`/`remove_card`
    /// partitioned a group - with that component's master `Card`.
    pub fn connect_group_split(&self, f: impl Fn(&FloatingBoard, &Card) + 'static) -> SignalHandlerId {
        self.connect_with_card(BoardSignal::GroupSplit, f)
    }

    /// Emitted when any card's position, rotation, scale or z-order changed.
    pub fn connect_geometry_changed(&self, f: impl Fn(&FloatingBoard) + 'static) -> SignalHandlerId {
        self.connect_closure(BoardSignal::GeometryChanged.name(), false, closure_local!(move |this: FloatingBoard| f(&this)))
    }

    /// Emitted when the camera or the view-gesture flag changed -
    /// the narrower watch point for view-only consumers (every
    /// emission pairs with `geometry-changed`, not vice versa).
    pub fn connect_view_changed(&self, f: impl Fn(&FloatingBoard) + 'static) -> SignalHandlerId {
        self.connect_closure(BoardSignal::ViewChanged.name(), false, closure_local!(move |this: FloatingBoard| f(&this)))
    }
}
