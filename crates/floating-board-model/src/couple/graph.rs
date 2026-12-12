use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::VecDeque;

use crate::CardGroup;
use crate::CardGroupId;
use crate::CardId;
use crate::CoupleError;
use crate::CoupleOutcome;
use crate::DecoupleOutcome;
use crate::GroupEvent;
use crate::Link;
use crate::LinkId;
use crate::LinkKind;
use crate::SlotConfig;
use crate::SlotIndex;
use crate::SlotRef;
use crate::UnregisterOutcome;

/// The coupling graph: cards' slots, the links between them and the
/// connected components they form - [`CardGroup`]s.
///
/// Pure domain structure: the board owns the geometry (rigid transform,
/// slot world poses) and the signal emission; the graph owns occupancy,
/// polarity, component and group bookkeeping.
#[derive(Debug)]
pub struct CoupleGraph {
    /// Slot list per registered card, mirroring `CardConfig::slots`.
    cards: BTreeMap<CardId, Vec<SlotConfig>>,
    /// All links by id.
    links: BTreeMap<LinkId, Link>,
    /// Adjacency: card id -> ids of its links.
    card_links: BTreeMap<CardId, BTreeSet<LinkId>>,
    /// Connected components of two or more cards.
    groups: BTreeMap<CardGroupId, CardGroup>,
    /// Running `LinkId` counter - the last id handed out.
    next_link: LinkId,
    /// Running `CardGroupId` counter - the last id handed out.
    next_group: CardGroupId,
}

impl Default for CoupleGraph {
    fn default() -> Self {
        Self {
            cards: BTreeMap::new(),
            links: BTreeMap::new(),
            card_links: BTreeMap::new(),
            groups: BTreeMap::new(),
            next_link: LinkId::new(0),
            next_group: CardGroupId::new(0),
        }
    }
}

impl CoupleGraph {
    /// Registers a card with its slot list. Called from `add_card`.
    pub fn register_card(&mut self, card: CardId, slots: Vec<SlotConfig>) {
        self.card_links.entry(card.clone()).or_default();
        self.cards.insert(card, slots);
    }

    /// Replaces a card's registered slot list - e.g. when a consumer's
    /// slot layout follows a dynamic count. Links keep their slot
    /// indices, so a replacement that shrinks the list below an index a
    /// live link still addresses is refused as
    /// [`CoupleError::SlotListTruncated`]; dropping that link first
    /// unblocks the swap. Replacements that only move or add anchors
    /// apply freely - linked cards then keep a coincidence their moved
    /// slot no longer marks, which rigid group ops tolerate (the
    /// formation transforms as a whole regardless).
    pub fn set_slots(&mut self, card: &CardId, slots: Vec<SlotConfig>) -> Result<(), CoupleError> {
        if !self.cards.contains_key(card) {
            return Err(CoupleError::UnknownCard(card.clone()));
        }
        let empty = BTreeSet::new();
        let link_ids = self.card_links.get(card).unwrap_or(&empty);
        for link_id in link_ids {
            let Some(link) = self.links.get(link_id) else { continue };
            let slot = if link.a.card == *card { link.a.slot } else { link.b.slot };
            if slot.get() >= slots.len() {
                return Err(CoupleError::SlotListTruncated {
                    card: card.clone(),
                    slot,
                });
            }
        }
        self.cards.insert(card.clone(), slots);
        Ok(())
    }

    /// Removes a card and every incident link, recomputing the affected
    /// components. Called from `remove_card`.
    pub fn unregister_card(&mut self, card: &CardId) -> UnregisterOutcome {
        let old_group = self.group_of(card).cloned();
        let removed_links = self
            .card_links
            .get(card)
            .map(|ids| ids.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|link_id| self.remove_link(link_id))
            .collect::<Vec<_>>();
        self.cards.remove(card);
        self.card_links.remove(card);
        let affected: BTreeSet<CardId> = match &old_group {
            Some(group) => group.members.iter().filter(|member| *member != card).cloned().collect(),
            None => removed_links.iter().filter_map(|link| link.other(card)).map(|peer| peer.card.clone()).collect(),
        };
        let events = self.rebuild_components(affected, old_group);
        UnregisterOutcome { links: removed_links, events }
    }

    /// Inserts a link after validating self-link, unknown cards/slots,
    /// occupancy and polarity - geometry checks (cycle consistency, merge
    /// overlap) belong to the board.
    pub fn couple(&mut self, a: &CardId, slot_a: SlotIndex, b: &CardId, slot_b: SlotIndex, kind: LinkKind) -> Result<CoupleOutcome, CoupleError> {
        if a == b {
            return Err(CoupleError::SelfLink(a.clone()));
        }
        let polarity_a = self.slot_config(a, slot_a).map(|slot| slot.polarity)?;
        let polarity_b = self.slot_config(b, slot_b).map(|slot| slot.polarity)?;
        if self.slot_occupied(a, slot_a) {
            return Err(CoupleError::SlotOccupied { card: a.clone(), slot: slot_a });
        }
        if self.slot_occupied(b, slot_b) {
            return Err(CoupleError::SlotOccupied { card: b.clone(), slot: slot_b });
        }
        if !polarity_a.accepts(polarity_b) {
            return Err(CoupleError::IncompatiblePolarity {
                card_a: a.clone(),
                slot_a,
                card_b: b.clone(),
                slot_b,
            });
        }

        let link_id = self.alloc_link_id();
        let link = Link {
            id: link_id,
            a: SlotRef { card: a.clone(), slot: slot_a },
            b: SlotRef { card: b.clone(), slot: slot_b },
            kind,
        };
        self.links.insert(link_id, link);
        self.card_links.entry(a.clone()).or_default().insert(link_id);
        self.card_links.entry(b.clone()).or_default().insert(link_id);

        let group_a = self.group_id_of(a);
        let group_b = self.group_id_of(b);
        let events = match (group_a, group_b) {
            (None, None) => {
                let group_id = self.alloc_group_id();
                self.groups.insert(
                    group_id,
                    CardGroup {
                        id: group_id,
                        master: b.clone(),
                        members: BTreeSet::from([a.clone(), b.clone()]),
                        locked: false,
                    },
                );
                vec![GroupEvent::Formed(group_id)]
            }
            (Some(group_id), None) => {
                if let Some(group) = self.groups.get_mut(&group_id) {
                    group.members.insert(b.clone());
                }
                Vec::new()
            }
            (None, Some(group_id)) => {
                if let Some(group) = self.groups.get_mut(&group_id) {
                    group.members.insert(a.clone());
                }
                Vec::new()
            }
            (Some(group_a), Some(group_b)) if group_a == group_b => Vec::new(),
            (Some(moved), Some(surviving)) => {
                // The anchored side keeps its group and its master.
                let (moved_members, moved_locked) = self.groups.remove(&moved).map(|group| (group.members, group.locked)).unwrap_or_default();
                if let Some(group) = self.groups.get_mut(&surviving) {
                    group.members.extend(moved_members);
                    // Either side's lock survives the merge.
                    group.locked |= moved_locked;
                }
                vec![GroupEvent::Merged(surviving)]
            }
        };
        Ok(CoupleOutcome { link: link_id, events })
    }

    /// Removes a link and splits its component when the endpoints
    /// disconnected.
    pub fn decouple(&mut self, link_id: LinkId) -> Result<DecoupleOutcome, CoupleError> {
        let link = self.remove_link(link_id).ok_or(CoupleError::UnknownLink(link_id))?;
        let (a, b) = (link.a.card.clone(), link.b.card.clone());
        let events = match self.component_of(&a).contains(&b) {
            true => Vec::new(),
            false => {
                let old_group = self.group_of(&a).cloned();
                let affected: BTreeSet<CardId> = old_group
                    .as_ref()
                    .map(|group| group.members.clone())
                    .unwrap_or_else(|| BTreeSet::from([a.clone(), b.clone()]));
                self.rebuild_components(affected, old_group)
            }
        };
        Ok(DecoupleOutcome { link, events })
    }

    /// Every card reachable from `start` through links, `start` included.
    pub fn component_of(&self, start: &CardId) -> BTreeSet<CardId> {
        let mut component = BTreeSet::from([start.clone()]);
        let mut queue = VecDeque::from([start.clone()]);
        while let Some(card) = queue.pop_front() {
            let Some(link_ids) = self.card_links.get(&card) else {
                continue;
            };
            for link_id in link_ids {
                let Some(peer) = self.links.get(link_id).and_then(|link| link.other(&card)) else {
                    continue;
                };
                if component.insert(peer.card.clone()) {
                    queue.push_back(peer.card.clone());
                }
            }
        }
        component
    }

    /// All links the card takes part in, ordered by link id.
    /// Every link in the graph - passes over the whole link set
    /// (the per-tick constraint solver) take this view.
    pub fn links(&self) -> impl Iterator<Item = &Link> {
        self.links.values()
    }

    pub fn links_of(&self, card: &CardId) -> Vec<Link> {
        self.card_links
            .get(card)
            .map(|ids| ids.iter().filter_map(|id| self.links.get(id)).cloned().collect())
            .unwrap_or_default()
    }

    /// Every group in the graph, ordered by group id (layout
    /// snapshots take this view).
    pub fn groups(&self) -> impl Iterator<Item = &CardGroup> {
        self.groups.values()
    }

    /// The group `card` belongs to.
    pub fn group_of(&self, card: &CardId) -> Option<&CardGroup> {
        self.groups.values().find(|group| group.contains(card))
    }

    /// The group with the given id.
    pub fn group(&self, id: CardGroupId) -> Option<&CardGroup> {
        self.groups.get(&id)
    }

    /// Locks or unlocks a group: a locked component can never tear -
    /// no pull releases its links, however hard.
    pub fn set_locked(&mut self, group: CardGroupId, locked: bool) -> Result<(), CoupleError> {
        self.groups.get_mut(&group).ok_or(CoupleError::UnknownGroup(group))?.locked = locked;
        Ok(())
    }

    /// Whether the card's component group is locked (`false` without
    /// a group).
    pub fn group_locked(&self, card: &CardId) -> bool {
        self.group_of(card).is_some_and(|group| group.locked)
    }

    /// Reassigns a group's master to one of its members.
    pub fn set_master(&mut self, group: CardGroupId, member: &CardId) -> Result<(), CoupleError> {
        let group_ref = self.groups.get_mut(&group).ok_or(CoupleError::UnknownGroup(group))?;
        if !group_ref.members.contains(member) {
            return Err(CoupleError::NotGroupMember { card: member.clone(), group });
        }
        group_ref.master = member.clone();
        Ok(())
    }

    /// The card's registered slot list (`CardConfig::effective_slots`
    /// at registration).
    pub fn slots(&self, card: &CardId) -> &[SlotConfig] {
        self.cards.get(card).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Whether `slot` on `card` already takes part in a link.
    pub fn slot_occupied(&self, card: &CardId, slot: SlotIndex) -> bool {
        self.card_links
            .get(card)
            .map(|ids| {
                ids.iter().any(|id| {
                    self.links
                        .get(id)
                        .is_some_and(|link| (link.a.card == *card && link.a.slot == slot) || (link.b.card == *card && link.b.slot == slot))
                })
            })
            .unwrap_or(false)
    }

    /// The slot config at `index`, `UnknownCard`/`UnknownSlot` on lookup misses.
    fn slot_config(&self, card: &CardId, index: SlotIndex) -> Result<SlotConfig, CoupleError> {
        let slots = self.cards.get(card).ok_or_else(|| CoupleError::UnknownCard(card.clone()))?;
        slots.get(index.get()).copied().ok_or_else(|| CoupleError::UnknownSlot {
            card: card.clone(),
            slot: index,
        })
    }

    /// The id of the group containing `card`.
    fn group_id_of(&self, card: &CardId) -> Option<CardGroupId> {
        self.groups.values().find(|group| group.contains(card)).map(|group| group.id)
    }

    /// Removes a link from `links` and both endpoints' adjacency sets.
    fn remove_link(&mut self, link_id: LinkId) -> Option<Link> {
        let link = self.links.remove(&link_id)?;
        for card in [link.a.card.clone(), link.b.card.clone()] {
            if let Some(ids) = self.card_links.get_mut(&card) {
                ids.remove(&link_id);
            }
        }
        Some(link)
    }

    /// Repartitions `affected` into components after an edge/node removal:
    /// the component holding the old master keeps the group id, other
    /// components of two or more cards get fresh groups, singletons get
    /// none. Yields one `Split` event per resulting component.
    fn rebuild_components(&mut self, mut affected: BTreeSet<CardId>, old_group: Option<CardGroup>) -> Vec<GroupEvent> {
        let old = match &old_group {
            Some(group) => {
                self.groups.remove(&group.id);
                Some(group)
            }
            None => None,
        };
        let mut events = Vec::new();
        while let Some(start) = affected.iter().next().cloned() {
            let component = self.component_of(&start);
            for member in &component {
                affected.remove(member);
            }
            let (group, master) = match component.len() >= 2 {
                false => (None, start.clone()),
                true => {
                    let keeps_old = old.is_some_and(|group| component.contains(&group.master));
                    let group_id = match keeps_old {
                        true => old.map(|group| group.id).unwrap_or_else(|| self.alloc_group_id()),
                        false => self.alloc_group_id(),
                    };
                    let master = match keeps_old {
                        true => old.map(|group| group.master.clone()).unwrap_or_else(|| start.clone()),
                        false => start.clone(),
                    };
                    self.groups.insert(
                        group_id,
                        CardGroup {
                            id: group_id,
                            master: master.clone(),
                            members: component.clone(),
                            // A split locked group's fragments stay locked.
                            locked: old.as_ref().map(|group| group.locked).unwrap_or(false),
                        },
                    );
                    (Some(group_id), master)
                }
            };
            events.push(GroupEvent::Split { master, group });
        }
        events
    }

    /// Hands out the next link id.
    fn alloc_link_id(&mut self) -> LinkId {
        self.next_link = self.next_link.incremented();
        self.next_link
    }

    /// Hands out the next group id.
    fn alloc_group_id(&mut self) -> CardGroupId {
        self.next_group = self.next_group.incremented();
        self.next_group
    }
}

#[cfg(test)]
mod tests {
    use super::CoupleGraph;
    use crate::CardId;
    use crate::CoupleError;
    use crate::GroupEvent;
    use crate::LinkKind;
    use crate::SlotConfig;
    use crate::SlotPlacement;
    use crate::SlotPolarity;
    use smearor_commons_geometry::RotationRad;

    fn slot() -> SlotConfig {
        SlotConfig::new(SlotPlacement::Rim(RotationRad::ZERO))
    }

    fn graph_with(cards: &[(&str, usize)]) -> CoupleGraph {
        let mut graph = CoupleGraph::default();
        for (card, slots) in cards {
            graph.register_card(CardId::new(*card), (0..*slots).map(|_| slot()).collect());
        }
        graph
    }

    fn couple(graph: &mut CoupleGraph, a: &str, slot_a: usize, b: &str, slot_b: usize) -> Result<u64, CoupleError> {
        graph
            .couple(&CardId::new(a), slot_a.into(), &CardId::new(b), slot_b.into(), LinkKind::Rigid)
            .map(|outcome| outcome.link.0)
    }

    #[test]
    fn couple_forms_group_with_fixed_side_master() {
        let mut graph = graph_with(&[("a", 1), ("b", 1)]);
        let link = couple(&mut graph, "a", 0, "b", 0).unwrap();
        assert_eq!(link, 1);
        let group = graph.group_of(&CardId::new("a")).unwrap();
        assert!(group.is_master(&CardId::new("b")));
        assert_eq!(group.members.len(), 2);
    }

    #[test]
    fn occupied_slot_rejects_second_link() {
        let mut graph = graph_with(&[("a", 1), ("b", 1), ("c", 1)]);
        couple(&mut graph, "a", 0, "b", 0).unwrap();
        let error = couple(&mut graph, "c", 0, "b", 0).unwrap_err();
        assert!(matches!(error, CoupleError::SlotOccupied { .. }));
    }

    #[test]
    fn self_link_is_rejected() {
        let mut graph = graph_with(&[("a", 2)]);
        assert_eq!(couple(&mut graph, "a", 0, "a", 1), Err(CoupleError::SelfLink(CardId::new("a"))));
    }

    #[test]
    fn unknown_slot_is_rejected() {
        let mut graph = graph_with(&[("a", 1), ("b", 0)]);
        assert!(matches!(couple(&mut graph, "a", 0, "b", 0), Err(CoupleError::UnknownSlot { .. })));
    }

    #[test]
    fn polarity_gates_matching() {
        let mut graph = CoupleGraph::default();
        for card in ["a", "b"] {
            graph.register_card(CardId::new(card), vec![slot().with_polarity(SlotPolarity::Positive)]);
        }
        assert!(matches!(couple(&mut graph, "a", 0, "b", 0), Err(CoupleError::IncompatiblePolarity { .. })));
        let mut graph = CoupleGraph::default();
        graph.register_card(CardId::new("a"), vec![slot().with_polarity(SlotPolarity::Positive)]);
        graph.register_card(CardId::new("b"), vec![slot().with_polarity(SlotPolarity::Negative)]);
        assert!(couple(&mut graph, "a", 0, "b", 0).is_ok());
    }

    #[test]
    fn linking_two_groups_merges_into_fixed_side() {
        let mut graph = graph_with(&[("a", 2), ("b", 1), ("c", 2), ("d", 1)]);
        couple(&mut graph, "a", 0, "b", 0).unwrap();
        couple(&mut graph, "c", 0, "d", 0).unwrap();
        let group_cd = graph.group_of(&CardId::new("c")).unwrap().id;
        let outcome = graph
            .couple(&CardId::new("a"), 1usize.into(), &CardId::new("c"), 1usize.into(), LinkKind::Rigid)
            .unwrap();
        assert_eq!(outcome.events.len(), 1);
        let GroupEvent::Merged(surviving) = outcome.events[0] else {
            panic!("expected merge");
        };
        // The anchored side keeps its group and its master.
        assert_eq!(surviving, group_cd);
        let group = graph.group(surviving).unwrap();
        assert_eq!(group.members.len(), 4);
        assert!(group.is_master(&CardId::new("d")));
    }

    #[test]
    fn decouple_splits_group_into_components() {
        let mut graph = graph_with(&[("a", 2), ("b", 2), ("c", 1)]);
        let link_ab = couple(&mut graph, "a", 0, "b", 0).unwrap();
        couple(&mut graph, "a", 1, "c", 0).unwrap();
        // Removing a-b leaves {a,c} and {b} - two components.
        let outcome = graph.decouple(crate::LinkId(link_ab)).unwrap();
        assert_eq!(outcome.events.len(), 2);
        assert!(graph.group_of(&CardId::new("a")).is_some());
        assert!(graph.group_of(&CardId::new("b")).is_none());
        // Group keeping master stays: a's component holds... b was master,
        // so the {a,c} component gets a fresh id and a's smallest-member master.
        let group = graph.group_of(&CardId::new("a")).unwrap();
        assert!(group.contains(&CardId::new("c")));
        assert!(group.is_master(&CardId::new("a")));
    }

    #[test]
    fn decouple_with_alternative_path_keeps_group() {
        let mut graph = graph_with(&[("a", 2), ("b", 2), ("c", 2)]);
        let link_ab = couple(&mut graph, "a", 0, "b", 0).unwrap();
        couple(&mut graph, "a", 1, "c", 0).unwrap();
        couple(&mut graph, "b", 1, "c", 1).unwrap();
        // a-b is redundant (a-c-b path) - the group survives intact.
        let outcome = graph.decouple(crate::LinkId(link_ab)).unwrap();
        assert!(outcome.events.is_empty());
        assert_eq!(graph.group_of(&CardId::new("a")).unwrap().members.len(), 3);
    }

    #[test]
    fn unregister_card_removes_links_and_repartitions() {
        let mut graph = graph_with(&[("a", 2), ("b", 1), ("c", 1)]);
        couple(&mut graph, "a", 0, "b", 0).unwrap();
        couple(&mut graph, "a", 1, "c", 0).unwrap();
        let outcome = graph.unregister_card(&CardId::new("a"));
        assert_eq!(outcome.links.len(), 2);
        assert_eq!(outcome.events.len(), 2); // two singletons
        assert!(graph.group_of(&CardId::new("b")).is_none());
        assert!(graph.group_of(&CardId::new("c")).is_none());
    }

    #[test]
    fn unknown_link_decouple_errors() {
        let mut graph = CoupleGraph::default();
        assert!(matches!(graph.decouple(crate::LinkId(7)), Err(CoupleError::UnknownLink(_))));
    }
}
