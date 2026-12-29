# Simulation

`set_sim_enabled(true)` (or `SimConfig::enabled`) starts a tick loop on
the widget frame clock. Each tick:

1. **Reconcile** — every card's body is reconciled against its pose
   owner: insert on first sight, flip mobility on state changes,
   teleport on externally written poses, refresh the collider on scale
   or fold changes.
2. **Step** — `sim.step(dt)` with the frame delta, clamped to
   `max_frame_dt` (50 ms) so a stall never tunnel-cards through walls.
3. **Write back** — `Dynamic` bodies write pose and velocity back into
   `entry.position`/`entry.rotation`; the board applies them through
   the regular transform path (clamping, `geometry-changed` included).

## Mobility per card state

| Card state | `Mobility` | Effect |
|---|---|---|
| `sticky` | `Static` | immovable — everything else bounces off it |
| pose-owned (drag, glide, quad, layout animation) | `Kinematic` | asserts the owner's pose each tick plus the measured pointer velocity — it pushes `Dynamic` bodies on the way |
| free | `Dynamic` | fully simulated — glides, collides, rests |

<figure class="diagram">
  <img src="img/simulation.svg" alt="Top: three mobility states - Static for sticky cards, Kinematic for pose-owned cards, Dynamic for free cards - with transitions: sticky toggles into Static, release flips Kinematic to Dynamic keeping velocity, a pose owner takes a Dynamic card back to Kinematic. Bottom: a throw timeline - velocity sampled during drag, the release flip keeps it, the glide decays under damping, a contact marker emits card-bumped, and rest emits card-settled.">
  <figcaption>Mobility follows pose ownership; the release flip turns measured pointer momentum into a throw</figcaption>
</figure>

Pose ownership is the board's existing notion (drag in flight, inertial
glide target, quad transform): the sim never fights a tween.

## The drag → throw loop

While a drag owns a card, each pointer update feeds a velocity sample
into the body's `Kinematic` state — raw board-space delta, smoothed by
an EMA (`pointer_smoothing`, single event bursts spike hard) and capped
at `max_pointer_velocity`. Because the kinematic body moves *with*
velocity, it physically shoves free cards aside mid-drag, not just
visually.

On release the body flips `Kinematic → Dynamic`. The flip tick is
special: the entry pose may already be newer than the body's last
synced pose (the release point), so the reconcile adopts the entry pose
**without** the usual teleport penalty — velocity survives. Below
`throw_min_speed` (200 px/s) or with `throw` off, the velocity is zeroed
and the card stays put — micro-flicks while setting a card down do not
fling it.

A `Dynamic` card then glides under material damping, collides, and
freezes once it drops under the world rest threshold — `card-settled`
fires exactly on that edge.

`board.set_card_velocity(&id, velocity, spin)` feeds a velocity into
the channel without a drag — unlike position writes, which teleport
the body and zero its velocity. Pass `None` to release a channel;
both release independently. The card must stay `Dynamic` for the
channel to take effect: while a pose owner holds the card the stored
velocity is dormant and resumes once the owner lets go. Without the
sim enabled the value is stored but never consumed.

## Links as joints

Non-`Rigid` [couple links](../coupling/groups.md#linkkind) hand their
constraint to the sim: `Elastic` becomes a spring `Joint`, `Hinge` a
pivot, `Slide` a rail along the slot normal — synced per tick and
retuned on scale drift. `Rigid` stays a velocity servo so the link
keeps its follow budget and tear semantics. With the sim off,
non-`Rigid` links degrade to compliant `Rigid` behavior — the spring
feel needs the solver.

## `SimConfig`

`board.sim_config()` / `set_sim_config(&config)` replaces the whole
configuration, applied live: unchanged configs are a no-op, `enabled`
tears bodies up or down, material/flag changes sync existing bodies,
and the wall ring rebuilds next tick.

| Field | Type | Default | Effect |
|---|---|---|---|
| `enabled` | `bool` | `false` | master switch; off = no bodies at all |
| `walls` | `bool` | `true` | static wall ring along the non-sticky clamp bounds |
| `throw` | `bool` | `true` | release momentum below `throw_min_speed` zeroes instead |
| `throw_min_speed` | `Speed` | 200 px/s | drop vs. throw threshold |
| `max_pointer_velocity` | `Speed` | 6000 px/s | velocity cap fed into the kinematic state |
| `pointer_smoothing` | `Fraction` | 0.4 | EMA factor per pointer sample |
| `card_material` | `Material` | — | restitution = bounce, friction = tangential loss, damping = glide distance |
| `wall_material` | `Material` | — | wall surface feel; raise restitution for livelier bounces |
| `wall_thickness` | `Distance<Pixels>` | 400 px | wall body depth outside the bounds |
| `max_frame_dt` | `Duration` | 50 ms | per-tick step budget |

Glide distance scales roughly with `v₀ / damping`: damping 2.5 reads
like air hockey, 4–6 like paper on felt.
