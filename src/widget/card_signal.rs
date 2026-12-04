use crate::Card;
use glib::SignalHandlerId;
use glib::closure_local;
use glib::object::ObjectExt;
use glib::subclass::Signal;

/// The signals `Card` emits, as a type-safe alternative to stringly-typed
/// signal names. Used by `signals()` in the widget implementation and by
/// every `emit_by_name` call site so each name lives in exactly one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardSignal {
    /// Emitted after a drag or quad transform changed the position.
    Moved,
    /// Emitted on every rotation change (gesture or programmatic).
    Rotated,
    /// Emitted after a transform or `set_scale` changed the scale.
    Scaled,
    /// Emitted when the card is raised to the top.
    Raised,
    /// Emitted when the fold state toggles.
    Folded,
    /// Emitted when the seat assignment changes (explicit
    /// `set_card_seat` or a pass to the next user).
    SeatChanged,
    /// Emitted once per `ContactKind::Began` the sim reports on the
    /// card's body - the bump event for highlight/sound feedback.
    Bumped,
    /// Emitted once when the card's body flips to resting - the
    /// persistence trigger (`rested()` edge, not every tick).
    Settled,
    /// Emitted after `FloatingBoard::couple` linked a slot of this card -
    /// fired on both endpoints.
    Coupled,
    /// Emitted after `decouple`/`remove_card` released a link on this
    /// card - fired on both endpoints (once per released link).
    Decoupled,
}

/// Every signal of the card, for `ObjectImpl::signals()`.
pub(crate) const CARD_SIGNALS: &[CardSignal] = &[
    CardSignal::Moved,
    CardSignal::Rotated,
    CardSignal::Scaled,
    CardSignal::Raised,
    CardSignal::Folded,
    CardSignal::SeatChanged,
    CardSignal::Bumped,
    CardSignal::Settled,
    CardSignal::Coupled,
    CardSignal::Decoupled,
];

impl CardSignal {
    /// The static GTK signal name (`"card-moved"`).
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Moved => "card-moved",
            Self::Rotated => "card-rotated",
            Self::Scaled => "card-scaled",
            Self::Raised => "card-raised",
            Self::Folded => "card-folded",
            Self::SeatChanged => "card-seat-changed",
            Self::Bumped => "card-bumped",
            Self::Settled => "card-settled",
            Self::Coupled => "card-coupled",
            Self::Decoupled => "card-decoupled",
        }
    }

    /// Builds the parameterless GTK signal declaration.
    pub(crate) fn signal(self) -> Signal {
        Signal::builder(self.name()).build()
    }
}

impl Card {
    /// Subscribes `f` to one of the card's own signals.
    fn connect_signal(&self, signal: CardSignal, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_closure(signal.name(), false, closure_local!(move |this: Card| f(&this)))
    }

    /// Emitted after a drag or quad transform changed the position.
    pub fn connect_card_moved(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Moved, f)
    }

    /// Emitted on every rotation change (gesture or programmatic).
    pub fn connect_card_rotated(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Rotated, f)
    }

    /// Emitted after a transform or `set_scale` changed the scale.
    pub fn connect_card_scaled(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Scaled, f)
    }

    /// Emitted when the card is raised to the top.
    pub fn connect_card_raised(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Raised, f)
    }

    /// Emitted when the fold state toggles.
    pub fn connect_card_folded(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Folded, f)
    }

    /// Emitted when the seat assignment changes.
    pub fn connect_card_seat_changed(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::SeatChanged, f)
    }

    /// Emitted once per `ContactKind::Began` the sim reports on the
    /// card's body.
    pub fn connect_card_bumped(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Bumped, f)
    }

    /// Emitted once when the card's body flips to resting.
    pub fn connect_card_settled(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Settled, f)
    }

    /// Emitted after `FloatingBoard::couple` linked a slot of this card.
    pub fn connect_card_coupled(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Coupled, f)
    }

    /// Emitted after `decouple`/`remove_card` released a link on this card.
    pub fn connect_card_decoupled(&self, f: impl Fn(&Card) + 'static) -> SignalHandlerId {
        self.connect_signal(CardSignal::Decoupled, f)
    }
}
