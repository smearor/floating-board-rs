# Cards

A **card** is the unit of content on the board: an arbitrary consumer
widget wrapped in movable, rotatable, scalable chrome. Cards are views —
they own no geometry. The `FloatingBoard` is the single state owner, and
every `Card` delegates reads and writes to it through a weak backlink
established at `add_card`.

```mermaid
flowchart LR
    subgraph board["FloatingBoard · gtk4::Box"]
        ov["gtk4::Overlay"]
        cl["card layer · gtk4::Fixed"]
        content["consumer content widget"]
    end
    subgraph stack["transform stack · per card"]
        sc["ScalingWidget"]
        ro["RotationWidget"]
        ca["Card · gtk4::Box"]
    end
    ov --> content
    ov --> cl
    cl --> sc
    sc --> ro
    ro --> ca
```

## What's inside

- **[Anatomy](cards/anatomy.md)**: what a card is made of — header
  strip, drag handle, title, fold and close buttons, content area,
  resize and rotate grips, and the folded states.
- **[Chrome](cards/chrome.md)**: configuring the frame —
  `DragHandle` variants, `headerless`, fold modes including
  `folded_content`, `CardCloseAction`, per-card `CardPalette`,
  `content_padding`, size caps and `z_index`.
- **[Shapes](cards/shapes.md)**: non-rectangular cards — the six
  `CardShape` silhouettes (including the click-through `Annulus`
  ring), the four `CardContent` allocation modes, `ShapeClip`, and
  the arc/bar bands that chrome rides on curved and polygon cards.
- **[Satellites](cards/satellites.md)**: chrome elements and custom
  widgets floating outside the card — radial orbits and sidebar
  strips, anchor angles, rotation and collision modes, and the
  open/close menu pattern.
- **[Animations](cards/animations.md)**: the shared `animation_speed_ms`
  budget — fold/unfold morphs (`Instant`/`Crossfade`/`Shrink`/`Spin`),
  `CardFoldTiming` against satellite transitions, and one-shot FX.
- **[Dialog Cards](cards/dialogs.md)**: the host contract for
  in-window dialogs — `show-header` suppression, `activated`/
  `cancelled` closing and non-modal placement.
- **[Coupling](coupling.md)**: slots, links and groups — cards
  that dock edge to edge and move as one.

## The card API at a glance

| Group | Methods |
|---|---|
| Identity | `id()`, `title()`, `board()` |
| Geometry | `geometry()`, `set_geometry()`, `position()`, `set_position()`, `rotation()`, `set_rotation()`, `scale()`, `set_scale()` |
| Animation | `set_rotation_with_animation()`, `rotate_to_next_snap()`, `rotate_to_zero()`, `glide_to()` |
| Chrome | `fold()`, `set_folded()`, `folded()`, `close()`, `closable()`, `set_closable()`, `raise()`, `reset()`, `set_palette()` |
| Tabletop | `seat()`, `set_seat()`, `sticky()`, `set_sticky()`, `pass_to_next_user()` |
| Coupling | `in_group()`, `is_group_master()`, `is_group_locked()`, `group()` |
| Satellites | `set_satellite_rotation_mode()` |
| Simulation | `set_velocity()` |
| Diagnostics | `rendered_bounds()`, `placed_position()`, `ancestor_chain()`, `footprint()`, `content()`, `set_render_transform()`, `set_masked_content()` |

Signals: `card-moved`, `card-rotated`, `card-scaled`, `card-raised`,
`card-folded`, `card-seat-changed`, plus the sim-driven `card-bumped`
and `card-settled` and the coupling pair `card-coupled`/`card-decoupled`.
See [Usage](usage.md#signals) for the full table,
[Gestures](gestures.md) for how user input turns into geometry,
[Physics](physics.md) for the collision/rest events and
[Coupling](coupling.md) for docking cards into groups.
