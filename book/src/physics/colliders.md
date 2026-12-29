# Colliders

Each card body carries a convex collider derived from its shape,
natural size and live scale. Colliders are local-space, centered on the
card — the body pose anchors them in world space.

| `CardShape` | `Collider` | Notes |
|---|---|---|
| `Rectangle` | `Obb` | exact footprint, rotation from the body |
| `Circle` | `Circle` | exact disc |
| `Hexagon` | `Convex` | the six inscribed vertices — exact |
| `Octagon` | `Convex` | the eight inscribed vertices — exact |
| `Semicircle` | `Convex` | dome arc sampled by `SIM_DOME_ARC_SEGMENTS` — strictly convex |
| `Annulus` | `Convex` | outer ring hull via `SIM_RING_SEGMENTS` — **the hole is not modeled**, other bodies cannot rest inside it |

<figure class="diagram">
  <img src="img/colliders.svg" alt="Six card silhouettes with their collider outlines. Rectangle and Circle colliders equal the silhouette exactly. Hexagon and Octagon show their convex vertex hulls as dotted overlays. The Semicircle dome carries a sampled convex chord hull. The Annulus ring keeps its outer hull while its hole is marked as solid for the simulation.">
  <figcaption>Exact colliders where the shape is already convex; sampled hulls for dome and ring — the annulus hole stays solid for the sim</figcaption>
</figure>

## Scale and fold

The collider follows `entry.scale` (multiplied into the measured size)
and the *settled* presentation size on fold — when `folded` flips, the
next tick swaps collider and mass/inertia to the folded miniature's
footprint. The swap deliberately measures through the card's layout
manager rather than `Widget::measure`: during a fold morph the widget
answers a pinned `size_request`/stale value, which would leave the
collider one presentation state behind. The animation stays visual;
the physics footprint jumps straight to the target.

Mass tracks footprint area (bigger cards shove harder), inertia uses
the box or disk formula matching the collider family.

## Walls

With `walls` on and a finite `WorkspaceSize`, a static ring of four
thick wall bodies lines the **non-sticky clamp bounds** — thrown cards
bounce off the edge instead of being merely hard-clamped. Walls carry
`wall_material` (raise restitution for livelier rebounds) and extend
`wall_thickness` outward so fast cards cannot tunnel past.

The ring is global: `BoundsMode::Loose` cards lose the ability to rest
half outside the board while the sim runs — the wall bounces them back
into bounds. `WorkspaceSize::Infinite` has no bounds, hence no walls.

The ring rebuilds lazily whenever the bounds or `set_sim_config`
invalidates `sim_wall_bounds`.

## The debug overlay

`board.set_debug_colliders(true)` strokes every sim body's collider
outline over the card layer — the exact shape the solver tests,
repainted every tick, so a measure or position drift is visible
instead of guessed at.
