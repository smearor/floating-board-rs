# Slots

A **slot** is one couplable anchor a card offers: a point on its
silhouette plus an outward normal. A slot is occupied once it takes
part in a link — slots are 1:1, a second link on the same slot is
rejected, not replaced.

## `SlotSet` — opting in

`CardConfig::slots` selects how a card's slots are defined:

| `SlotSet` | Effect |
|---|---|
| `None` (default) | no slots — the card never participates in coupling |
| `ShapeDefaults` | flag-style opt-in: mounts `CardShape::default_slots()` |
| `Custom(Vec<SlotConfig>)` | an explicit slot list — full control over placements, polarities and link kinds |

## Shape defaults

`ShapeDefaults` resolves to the silhouette's canonical set:

| `CardShape` | Default slots |
|---|---|
| `Rectangle` | 4 `Edge` slots — one per side |
| `Hexagon` | 6 `Edge` slots — tiling, Catan-style |
| `Octagon` | 8 `Edge` slots |
| `Circle` | 6 equidistant `Rim` slots (60° apart) |
| `Annulus` | 4 `Rim` slots at the cardinals |
| `Semicircle` | `Edge(0)` on the flat diameter plus `Rim` at 45°, 90°, 135° on the dome |

## `SlotPlacement`

A placement anchors the slot in the card's unscaled local frame
(origin = card center):

- **`Edge(u8)`** — the midpoint of the shape's n-th edge, counted
  clockwise from the top. `Rectangle` counts 4, `Hexagon` 6,
  `Octagon` 8; `Semicircle` exposes its flat diameter edge as
  `Edge(0)`. `Circle` and `Annulus` have no edges — an `Edge`
  placement there fails `couple` as `UnsupportedPlacement`.
- **`Rim(RotationRad)`** — a point on the silhouette's rim at the
  given angle, counter-clockwise from the +x axis in card space. On
  `Semicircle` the angle is measured from the dome's center and the
  lower half maps onto the flat chord.
- **`Explicit { offset, normal }`** — a free anchor: offset from the
  card center plus the outward normal direction, both in card
  coordinates.

## `SlotPolarity` — puzzle-connector matching

Each slot carries a matching rule against its link partner:

- `Neutral` (default) accepts every polarity,
- `Positive` accepts `Negative` and `Neutral`,
- `Negative` accepts `Positive` and `Neutral`,
- two equally polarized slots reject as
  `CoupleError::IncompatiblePolarity` — directed edges instead of
  arbitrary coupling.

## `SlotConfig` and link kinds

```rust,ignore
slots: SlotSet::Custom(vec![
    SlotConfig::new(SlotPlacement::Edge(0))
        .with_polarity(SlotPolarity::Positive)
        .with_kind(LinkKind::Hinge),
    SlotConfig::new(SlotPlacement::Edge(3)),
]),
```

`kind` declares the [`LinkKind`](groups.md#linkkind) a coupling on
this slot forms. A snap commit takes the declared kind only when
*both* slots agree — a mismatch falls back to `Rigid`. See
[Links & Groups](groups.md).

## Runtime changes

`board.set_card_slots(&id, slots)` replaces a card's registered slot
list — for consumers whose slot layout follows a dynamic count.
Links keep their slot indices: a replacement shorter than an index a
live link still addresses fails as `CoupleError::SlotListTruncated`
(drop the link first, then retry). Moved anchors apply freely —
linked partners keep a coincidence their slot no longer marks, which
rigid group operations tolerate.

`board.slot_anchor(&id, slot)` resolves a slot's world-space anchor —
the point on the silhouette plus its outward normal — the basis of
the rigid link transform and of slot visualizations.
