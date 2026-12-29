# Links & Groups

A **link** is the coupling edge between two slots on different cards —
undirected, 1:1 per slot. Linked cards form a **`CardGroup`**: the
connected component of the link graph. Groups come into existence with
the first link between two cards, grow through further links, merge
when two groups couple, and can split on `decouple`.

```mermaid
flowchart LR
    subgraph link["Link — the edge"]
        sa["slot a<br/>moving side"]
        sb["slot b<br/>anchored side"]
        sa <-->|"anchors coincide<br/>normals antiparallel"| sb
    end
    subgraph group["CardGroup — the component"]
        m["master: CardId<br/>identity anchor"]
        mm["members ≥ 2"]
        lk["locked: bool"]
    end
    link --> group
```

## Coupling and decoupling

`board.couple(a, slot_a, b, slot_b)` moves card `a` — its whole
component, if it has one — so the slot anchors coincide and their
outward normals stand antiparallel; `b` is the fixed side and does
not move. `couple_kind` takes an explicit `LinkKind`. `decouple`
releases a link and repartitions the group when the endpoints
disconnect.

The first link between two cards forms a group whose **master** is
`b`, the anchored side; a merge keeps the anchored group's master.
`set_group_master` reassigns the role explicitly, `set_group_locked`
marks a group untearable — no pull, however hard, releases a locked
group's links (merges propagate the flag, splits inherit it).

## `LinkKind`

The kind is the degree of freedom the coupling leaves:

| `LinkKind` | Constraint | Feel |
|---|---|---|
| `Rigid` (default) | anchors coincident, normals antiparallel — the target pose is uniquely determined | tiles, toolbar segments |
| `Hinge` | anchors coincident, relative angle free | a pivot — fanned cards on a hinge point |
| `Elastic(SpringConfig)` | anchors keep the spring's `rest_length` gap | the "wobbling" coupling — `LinkKind::elastic(rest)` builds an underdamped spring |
| `Slide` | anchors ride along the slot edge (perpendicular to the normal is free) | a rail — slidable but not detachable |

`Rigid` is the only kind the board's kinematic (sim-off) follow path
can express. With the [simulation](../physics/simulation.md) on,
non-`Rigid` links hand their constraint to a physics `Joint` —
`Spring`, `Hinge`, `Slide{axis}` — and get real dynamics; without
the sim they degrade to compliant `Rigid` behavior.

## Cycle and merge rules

A link between already-connected cards closes a ring: it is accepted
only when the slots already satisfy the kind's constraint
(coincident anchors for `Rigid`/`Slide`/`Hinge`, the spring gap for
`Elastic`) — otherwise `CoupleError::CycleConflict`. A couple that
would overlap members of the two groups is rejected as
`MergeOverlap`, coupling a sticky card to a workspace card as
`MixedSticky` — their poses live in different coordinate spaces.

The full error surface: `UnknownCard`, `UnknownSlot`,
`UnsupportedPlacement` (e.g. `Edge` on `Circle`), `SelfLink`,
`SlotOccupied`, `IncompatiblePolarity`, `CycleConflict`,
`MergeOverlap`, `MixedSticky`, `UnknownLink`, `UnknownGroup`,
`NotGroupMember`, `SlotListTruncated` — all on `CoupleError`.

## `CoupleOps` — member vs. group

`CardConfig::couple_ops` decides which operations on a coupled card
act on the member alone and which on its whole group. The defaults
follow "group = entity":

| Field | Default | `OpScope::Group` means |
|---|---|---|
| `move_scope` | `Group` | dragging a member moves the group (with tear-off) |
| `rotate_scope` | `Group` | rotating a member turns the group around its centroid |
| `scale_scope` | `Member` | scaling stays per-card by default |
| `pass_scope` | `Group` | pass/goto sends the whole group to the next seat |
| `seat_scope` | `Group` | seat changes assign the whole group |
| `fold_scope` | `Member` | folding stays per-card by default |
| `raise_scope` | `Group` | raising lifts the group as a block, relative z-order kept |
| `tear_off` | `true` | a hard pull may rip the card free — see [Snap & Tear-off](snap.md) |
| `tear_off_radius` | `128 px` | pointer travel past the grab point before links release |
| `snap_align_target` | `true` | the target card may ease into dock orientation while the dragged card approaches |
| `snap` | `SnapConfig` | the magnet — see [Snap & Tear-off](snap.md) |

## `SlotCondition` — chrome that follows the group

`ChromeSlot::condition` and `SatelliteConfig::condition` take a
`SlotCondition` — `Option<bool>` gates on `in_group`, `group_master`
and `group_locked`. The widgets mount unconditionally and toggle
`visible` as the card's `GroupContext` changes: a decouple button
conditioned on `in_group` hides itself when the card stands alone,
master-only controls show on the group's anchor card.

## Signals

| Signal | Source | Fires on |
|---|---|---|
| `card-coupled` | `Card` | `couple` linked a slot on this card (both endpoints) |
| `card-decoupled` | `Card` | `decouple`, a tear or `remove_card` released a link on this card |
| `group-formed` | `FloatingBoard` | the first link created a group (carries the master's `Card`) |
| `group-merged` | `FloatingBoard` | a link merged two groups (carries the surviving master's `Card`) |
| `group-split` | `FloatingBoard` | a `decouple`/`remove_card` partitioned a group — once per resulting component (carries its master's `Card`) |
| `group-lock-changed` | `FloatingBoard` | `set_group_locked` toggled a group's lock — once per member (carries the `Card`) |

## Persistence

`BoardLayout` carries `links: Vec<Link>` and `groups: Vec<CardGroup>`
behind `serde(default)` — files written before coupling read back as
a plain board. `layout_snapshot` fills them from the graph;
`restore_layout` replays the links through `couple` — an occupied
slot, an unknown card or a polarity mismatch warns and skips, never
panics — then restores `master` and `locked` per group (matched by
master membership; group ids re-allocate).
