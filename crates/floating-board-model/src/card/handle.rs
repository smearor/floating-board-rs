/// Which part of a card acts as the drag affordance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::Enum))]
pub enum DragHandle {
    /// Only the header strip moves the card; interactive content stays usable.
    #[default]
    Header,
    /// The whole card surface is the drag affordance (display-only cards).
    WholeCard,
    /// The whole card surface drags only while folded; while unfolded
    /// only the header strip drags, keeping interactive content usable.
    WholeCardFolded,
    /// The whole card surface drags only while unfolded; while folded
    /// only the header strip drags.
    WholeCardUnfolded,
    /// A dedicated handle widget inside the header (grip icon).
    Handle,
}

impl DragHandle {
    /// Whether the whole card surface is the drag affordance in the
    /// `folded` state: `WholeCardFolded`/`WholeCardUnfolded` drag the
    /// whole card in their named state and fall back to the header
    /// strip in the other, `Header`/`Handle` never drag the surface.
    pub fn drags_whole_card(&self, folded: bool) -> bool {
        match self {
            DragHandle::WholeCard => true,
            DragHandle::WholeCardFolded => folded,
            DragHandle::WholeCardUnfolded => !folded,
            DragHandle::Header | DragHandle::Handle => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_handle_default_is_header() {
        assert_eq!(DragHandle::default(), DragHandle::Header);
    }

    #[test]
    fn drags_whole_card_respects_fold_state() {
        for folded in [false, true] {
            assert!(DragHandle::WholeCard.drags_whole_card(folded));
            assert_eq!(DragHandle::WholeCardFolded.drags_whole_card(folded), folded);
            assert_eq!(DragHandle::WholeCardUnfolded.drags_whole_card(folded), !folded);
            assert!(!DragHandle::Header.drags_whole_card(folded));
            assert!(!DragHandle::Handle.drags_whole_card(folded));
        }
    }
}
