# Territories

Every card owns the empty space around it. The board partitions
`workspace_bounds()` into a **Voronoi diagram** over the live card
positions: each card's *territory* is the region of the workspace
closer to it than to any other card — so every workspace point maps
to exactly one card.

<figure class="diagram">
  <img src="img/territory.svg" alt="A workspace rectangle subdivided into four colored Voronoi cells, each containing one card at its site; shared cell borders mark the adjacency">
  <figcaption>the Voronoi partition — every point belongs to the nearest card</figcaption>
</figure>

The partition is recomputed from live positions on every call.
Sticky and hidden cards claim no territory — screen chrome and
parked cards do not own table space.

## Queries

```rust,ignore
// The card responsible for an empty-space point — e.g. to route a
// context menu or a drop to the spatially responsible card:
let owner = board.card_territory(point);          // Option<CardId>

// A card's cell polygon in workspace coordinates:
let zone = board.card_zone(&id)?;                 // Option<Polygon<Pixels>>

// The cards whose territories border a card's — Delaunay-adjacent,
// returned in sequence order:
let neighbors = board.adjacent_cards(&id)?;       // Vec<CardId>
```

`card_territory` returns `None` on an empty board or outside every
cell; `card_zone` returns `Ok(None)` for a card that claims no
territory (sticky, hidden, or parked outside the workspace edge);
`adjacent_cards` follows the same rules and is the natural peer set
for couple suggestions, grab-neighbors drags or adjacency-driven UI —
two cards are adjacent exactly when their territories share a ridge.
