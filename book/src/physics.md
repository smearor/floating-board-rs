# Physics

The board can run an impulse simulation underneath card motion —
`smearor-commons-physics`' `World<Pixels>`, one `Body` per card plus a
static wall ring along the clamp bounds. Dragged cards push each other,
released cards glide off with the pointer's momentum, and collisions
report back as events.

The sim is **advisory, not authoritative**: poses still live in
`entry.position`/`entry.rotation`/`entry.scale`, gestures, glides and
layout placements write through the regular geometry path, and the sim
reconciles its bodies against them every tick. Disabling it returns the
board to purely consumer-driven poses — nothing else changes.

```rust,ignore
board.set_sim_enabled(true);

// Finer control: one call replaces the whole config, applied live.
let mut config = board.sim_config();
config.walls = false;
config.card_material.damping = smearor_commons_physics::Damping::new(4.0);
board.set_sim_config(&config);
```

## What's inside

- **[Simulation](physics/simulation.md)**: the tick loop, the
  reconcile/write-back contract, mobility policies per card state
  (`Static`/`Kinematic`/`Dynamic`), the drag→throw loop and
  `SimConfig`'s tuning knobs.
- **[Colliders](physics/colliders.md)**: the shape→collider mapping per
  `CardShape`, collider swaps on fold and scale, and the wall ring
  that `BoundsMode` produces.
- **[Signals](physics/signals.md)**: `card-bumped` and `card-settled` —
  the contact and rest events consumers use for feedback and
  persistence.

## What is not in the sim

Physics moves *free* cards. Everything with a pose owner stays
consumer-driven and merely asserts its pose into a `Kinematic` body:

- Seats and passes (`set_seat`, `pass`) write poses directly
- Fold/unfold morphs are tweens, not dynamics
- Satellite placement is resolver geometry
- Layout glides keep their frame-clock tween — a gliding card drives
  its `Kinematic` body and pushes others on the way
