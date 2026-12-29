# Coupling

Cards can dock onto each other. A card declares **slots** — oriented
anchor points on its silhouette — and two slots on different cards
form a **link**: slot anchors coincide, outward normals stand
antiparallel. Linked cards build **groups**, the connected components
of the link graph, that move, rotate and pass around the table as one
entity.

The graph itself (`CoupleGraph`) is pure domain state; the board
supplies the geometry — the rigid link transform, slot world poses —
and maps group mutations onto its `group-*` signals. Coupling is
opt-in per card: `CardConfig::slots` defaults to `SlotSet::None`, so
a plain card never participates.

<figure class="diagram">
  <img src="img/coupling.svg" alt="Left: a hexagon card dragged toward another card — slot markers on the rims, a magnet radius circle, and a dashed ghost outline showing the snap landing pose. Right: three hexagon cards linked edge to edge inside a dashed convex hull, marked as one group with a master card.">
  <figcaption>a snap in flight and a formed group — the ghost previews the landing pose, the hull marks the component</figcaption>
</figure>

```rust,ignore
// Two hex tiles that dock edge to edge:
let a = board.add_card(&tile_a, CardConfig {
    shape: CardShape::Hexagon,
    slots: SlotSet::ShapeDefaults,          // the shape's canonical slots
    ..Default::default()
});
let b = board.add_card(&tile_b, CardConfig {
    shape: CardShape::Hexagon,
    slots: SlotSet::ShapeDefaults,
    ..Default::default()
});

// Dock edge 1 of `a` against edge 4 of `b` - `a` (and its whole
// group) moves so the slot anchors coincide:
let link = board.couple(&a, SlotIndex::new(1), &b, SlotIndex::new(4))?;
board.decouple(link)?;
```

## What's inside

- **[Slots](coupling/slots.md)**: `SlotSet` and `SlotConfig` — edge,
  rim and explicit placements, per-shape defaults, polarity matching
  and replacing a card's slot list at runtime.
- **[Links & Groups](coupling/groups.md)**: `couple`/`decouple`, the
  `LinkKind` constraints (`Rigid`, `Elastic`, `Hinge`, `Slide`),
  group lifecycle (form, merge, split, master, lock) and the
  `CoupleOps` scopes deciding which operations act on a member and
  which on its group.
- **[Snap & Tear-off](coupling/snap.md)**: the magnetic
  snap-on-drag — slot markers, ghost preview, two-stage alignment —
  and the force threshold that rips a card free again.

## The coupling API at a glance

| Method | Purpose |
|---|---|
| `board.couple(a, slot_a, b, slot_b)` | rigid link between two slots |
| `board.couple_kind(a, slot_a, b, slot_b, kind)` | link with an explicit `LinkKind` |
| `board.decouple(link)` | release a link |
| `board.links(&id)` | all links a card takes part in |
| `board.card_group(&id)` / `board.group(id)` | group lookup |
| `board.set_group_master(g, &id)` | reassign the group anchor |
| `board.set_group_locked(g, locked)` | make a group untearable |
| `board.slot_anchor(&id, slot)` | a slot's world-space point + normal |
| `board.set_card_slots(&id, slots)` | replace a card's slot list |

Signals: `card-coupled` / `card-decoupled` on the card endpoints,
`group-formed` / `group-merged` / `group-split` /
`group-lock-changed` on the board — see
[Links & Groups](coupling/groups.md#signals) and
[Usage](usage.md#signals).
