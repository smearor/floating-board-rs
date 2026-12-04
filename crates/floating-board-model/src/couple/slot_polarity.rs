/// The matching rule a [`SlotConfig`](crate::SlotConfig) applies to a
/// link partner.
///
/// `Neutral` slots accept every polarity; `Positive` accepts `Negative` and
/// `Neutral`; `Negative` accepts `Positive` and `Neutral`. Two equally
/// polarized slots reject each other - the puzzle-connector semantics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "async-graphql", derive(async_graphql::Enum))]
pub enum SlotPolarity {
    /// Accepts every polarity - the default.
    #[default]
    Neutral,
    /// Accepts `Negative` and `Neutral` partners only.
    Positive,
    /// Accepts `Positive` and `Neutral` partners only.
    Negative,
}

impl SlotPolarity {
    /// Whether a slot with this polarity accepts a partner slot of `other`.
    pub fn accepts(self, other: Self) -> bool {
        !matches!((self, other), (Self::Positive, Self::Positive) | (Self::Negative, Self::Negative))
    }
}

#[cfg(test)]
mod tests {
    use super::SlotPolarity;

    #[test]
    fn neutral_accepts_everything() {
        for polarity in [SlotPolarity::Neutral, SlotPolarity::Positive, SlotPolarity::Negative] {
            assert!(SlotPolarity::Neutral.accepts(polarity));
            assert!(polarity.accepts(SlotPolarity::Neutral));
        }
    }

    #[test]
    fn complementary_poles_match() {
        assert!(SlotPolarity::Positive.accepts(SlotPolarity::Negative));
        assert!(SlotPolarity::Negative.accepts(SlotPolarity::Positive));
    }

    #[test]
    fn equal_poles_reject() {
        assert!(!SlotPolarity::Positive.accepts(SlotPolarity::Positive));
        assert!(!SlotPolarity::Negative.accepts(SlotPolarity::Negative));
    }
}
