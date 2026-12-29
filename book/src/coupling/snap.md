# Snap & Tear-off

Coupling is primarily a gesture, not an API call: dragging a card
with free slots past another card's free slots engages the **magnet**.
The board draws slot markers on every coupleable card during the
drag plus a ghost silhouette at the landing pose; releasing inside
the radius commits the link.

```mermaid
sequenceDiagram
    actor U as User
    participant B as FloatingBoard
    participant G as CoupleGraph
    U->>B: drag card past free slots
    B->>B: best slot pair inside SnapConfig::radius
    B-->>U: slot markers + ghost pose (overlay)
    Note over B: inside orientation_radius:<br/>rotation eases into dock alignment
    U->>B: release inside radius
    B->>G: couple(slot_a, slot_b, kind)
    G-->>U: card-coupled · group-formed/-merged
```

## `SnapConfig`

`CoupleOps::snap` tunes the magnet per card:

| Field | Default | Effect |
|---|---|---|
| `radius` | `48 px` | workspace distance between two free slots within which the magnet grabs |
| `preview` | `true` | render the ghost pose of the snap candidate while dragging inside the radius |
| `orientation_radius` | `16 px` | distance inside `radius` where the orientation snap engages |

The two-stage pull is deliberate: the magnet first attracts
translation only, and the rotation eases into dock alignment once
the slots are closer than `orientation_radius` — a cluster that
snapped its angle from afar would read as startling, not magnetic.

## What the dragged side does

The dragged card *and its whole group* pose rigidly into the snap —
a pulled hexagon cluster turns and translates as one into the dock,
which is the strong moment of the interaction. The snap commit takes
the `LinkKind` only when both slots declare the same one (mismatch
falls back to `Rigid`), refuses occupied slots and overlapping
merges, and rejects polarity mismatches exactly like `couple` does.

With `snap_align_target` (default on) the *target* card may also
ease into dock orientation — with the sim on, a spring servo pulls
it in and even rotates it toward alignment; `false` makes the card
an immovable anchor: only the dragged side aligns. A released
pull-in gets a grace window to finish seating physically — a pair
that never seats (obstacle between the slots, the card flung away on
release) is dropped unlinked.

## The overlay

While a snap drag is in flight the board paints a `Widget` overlay
above the card layer — never a pick target:

- **slot markers** on every coupleable card,
- the **ghost pose** — the dragged card's silhouette at its landing
  pose,
- the **group hull**: a dashed convex hull around each coupled
  group's member outlines, so a cluster reads as one entity while
  dragging. Toggle it with `board.set_group_overlay(bool)` (default
  on).

The accent color comes from `.floating-board-slots`'s `color` — a
theme recolors markers and ghost in one place.

## Tear-off

The counterpart gesture: dragging a *coupled* card hard enough rips
it free instead of moving its group. With `tear_off` on (default),
pointer travel past `tear_off_radius` (128 px) past the grab point
releases the card's links — measured as stretch over the link's seat
gap, so an `Elastic` link tears when stretched beyond `rest_length +
radius` and a `Slide` link only tears perpendicular to its rail.

Three subtleties:

- The tear radius is momentum-adaptive — it grows with how fast the
  formation actually travels, so a pull worked up to pace survives
  jitter that would rip a resting group.
- The tear window closes `TEAR_LOCK_AFTER` (1 s) into the drag —
  ripping is decided at the start; a formation underway long enough
  is committed.
- A `locked` group never tears — `set_group_locked` refuses the
  release while it holds.

`tear_off: false` makes the group rigid: the dragged member stays
pinned to its links and the whole formation tracks the pointer.

Try it: `cargo run -p floating-board --example demo` — the shape spawner mounts couple
slots per edge, the sim toggles show the group hull and collider
outlines, and groups patrol as a whole.
