use crate::domain::GroupContext;

/// A gate on a [`ChromeSlot`](crate::domain::ChromeSlot) or
/// [`SatelliteConfig`](crate::SatelliteConfig): the slot shows only
/// while the card's [`GroupContext`] satisfies every `Some` field;
/// `None` fields don't constrain. All-`None` is satisfied always.
///
/// The widgets mount unconditionally at build and toggle `visible` as
/// the context changes - a `Close` conditioned on `in_group` simply
/// disappears when the card decouples instead of needing a chrome
/// rebuild.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SlotCondition {
    /// Required `in_group` flag; `None` = don't care.
    #[cfg_attr(feature = "serde", serde(default))]
    pub in_group: Option<bool>,
    /// Required `group_master` flag; `None` = don't care.
    #[cfg_attr(feature = "serde", serde(default))]
    pub group_master: Option<bool>,
    /// Required `group_locked` flag; `None` = don't care.
    #[cfg_attr(feature = "serde", serde(default))]
    pub group_locked: Option<bool>,
}

impl SlotCondition {
    /// The slot shows while the card belongs to a group.
    pub fn in_group() -> Self {
        Self {
            in_group: Some(true),
            ..Default::default()
        }
    }

    /// The slot shows while the card is its group's master.
    pub fn group_master() -> Self {
        Self {
            group_master: Some(true),
            ..Default::default()
        }
    }

    /// The slot shows while the card's group is tear-locked.
    pub fn group_locked() -> Self {
        Self {
            group_locked: Some(true),
            ..Default::default()
        }
    }

    /// Whether `ctx` satisfies every constrained field.
    pub fn satisfied_by(&self, ctx: &GroupContext) -> bool {
        self.in_group.is_none_or(|value| value == ctx.in_group)
            && self.group_master.is_none_or(|value| value == ctx.group_master)
            && self.group_locked.is_none_or(|value| value == ctx.group_locked)
    }
}

#[cfg(test)]
mod tests {
    use super::GroupContext;
    use super::SlotCondition;

    #[test]
    fn unconstrained_is_always_satisfied() {
        let ctx = GroupContext::default();
        assert!(SlotCondition::default().satisfied_by(&ctx));
    }

    #[test]
    fn in_group_requires_membership() {
        let condition = SlotCondition::in_group();
        assert!(!condition.satisfied_by(&GroupContext::default()));
        assert!(condition.satisfied_by(&GroupContext {
            in_group: true,
            ..Default::default()
        }));
    }

    #[test]
    fn master_and_locked_combine() {
        let condition = SlotCondition::group_master();
        let ctx = GroupContext {
            in_group: true,
            group_master: true,
            group_locked: false,
        };
        assert!(condition.satisfied_by(&ctx));
        assert!(!SlotCondition::group_locked().satisfied_by(&ctx));
        let combined = SlotCondition {
            in_group: Some(true),
            group_master: Some(true),
            group_locked: Some(false),
        };
        assert!(combined.satisfied_by(&ctx));
        assert!(!combined.satisfied_by(&GroupContext { group_master: false, ..ctx }));
    }
}
