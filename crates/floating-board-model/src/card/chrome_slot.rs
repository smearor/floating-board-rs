use crate::ChromeElement;
use crate::ChromePlacement;
use crate::SlotCondition;

/// One slot of a card's chrome: which [`ChromeElement`] renders and
/// at which [`ChromePlacement`].
///
/// `CardConfig::chrome` holds the ordered slot list; `None` derives it
/// from the legacy boolean flags (see `CardConfig::chrome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::SimpleObject, async_graphql::InputObject))]
#[cfg_attr(feature = "async-graphql", graphql(input_name = "ChromeSlotInput"))]
pub struct ChromeSlot {
    /// The chrome element occupying this slot.
    pub element: ChromeElement,
    /// Where the element is mounted.
    pub placement: ChromePlacement,
    /// Group-context gate ([`SlotCondition`]): the mounted widget
    /// toggles `visible` as the card's group state changes - a
    /// decouple affordance conditioned on `in_group` hides itself
    /// when the card stands alone. `None` = always shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<SlotCondition>,
}

impl ChromeSlot {
    /// The element mounted inline.
    pub const fn inline(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::Inline,
        }
    }

    /// The element mounted inline at the header's leading (`start`) end.
    pub const fn inline_start(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::InlineStart,
        }
    }

    /// The element mounted inline at the header's trailing (`end`) end.
    pub const fn inline_end(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::InlineEnd,
        }
    }

    /// The element mounted in the center of a circle card's top arc
    /// band.
    pub const fn arc_top(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::ArcTop,
        }
    }

    /// The element mounted at the leading end of a circle card's top
    /// arc band.
    pub const fn arc_top_start(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::ArcTopStart,
        }
    }

    /// The element mounted at the trailing end of a circle card's top
    /// arc band.
    pub const fn arc_top_end(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::ArcTopEnd,
        }
    }

    /// The element mounted in the center of a curved card's bottom
    /// bar - an arc band on `Circle`, a straight strip on
    /// `Semicircle`.
    pub const fn bar(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::Bar,
        }
    }

    /// The element mounted at the leading end of a curved card's
    /// bottom bar - the mirrored start (screen-right, the user's
    /// left when facing the card's bottom edge).
    pub const fn bar_start(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::BarStart,
        }
    }

    /// The element mounted at the trailing end of a curved card's
    /// bottom bar - the mirrored end.
    pub const fn bar_end(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::BarEnd,
        }
    }

    /// The element mounted as a satellite.
    pub const fn satellite(element: ChromeElement) -> Self {
        Self {
            element,
            condition: None,
            placement: ChromePlacement::Satellite,
        }
    }

    /// The slot gated by `condition` ([`SlotCondition`]).
    pub const fn with_condition(self, condition: SlotCondition) -> Self {
        Self {
            condition: Some(condition),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors() {
        assert_eq!(ChromeSlot::inline(ChromeElement::Close).placement, ChromePlacement::Inline);
        assert_eq!(ChromeSlot::inline_start(ChromeElement::Close).placement, ChromePlacement::InlineStart);
        assert_eq!(ChromeSlot::inline_end(ChromeElement::Close).placement, ChromePlacement::InlineEnd);
        assert_eq!(ChromeSlot::satellite(ChromeElement::Close).placement, ChromePlacement::Satellite);
    }
}
