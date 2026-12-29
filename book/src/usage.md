# Usage

## Setup

```toml
[dependencies]
floating-board = "0.1"
```

Serde support (layout snapshots) is enabled by default. Disable it for a
leaner dependency tree — all widget functionality still works:

```toml
[dependencies]
floating-board = { version = "0.1", default-features = false }
```

## Creating a Board

`FloatingBoard::new` takes the widget that forms the bottom layer. Everything
the board renders floats above it; gestures on empty areas fall through.

```rust,ignore
use floating_board::FloatingBoard;

let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
// ... fill content ...
let board = FloatingBoard::new(&content);

board.set_content(&other_widget); // swap the bottom layer later
let overlay = board.overlay();    // internal GtkOverlay (edge cases)
```

## Adding Cards

Every card wraps an arbitrary consumer widget. `add_card` generates a
`card-N` id; `add_card_with_id` assigns a stable semantic key — preferred
whenever you persist layouts, because ids are the keys in `BoardLayout`.

```rust,ignore
use floating_board::CardAnchor;
use floating_board::CardConfig;
use floating_board::DragHandle;
use floating_board::ScaleBounds;

let controls_id = board.add_card_with_id(
    "controls",
    &controls_widget,
    CardConfig {
        title: Some("Controls".into()),
        position: CardAnchor::BottomCenter,
        draggable: true,
        rotatable: true,
        scalable: true,
        foldable: true,
        closable: true,
        drag_handle: DragHandle::Header,
        scale_limits: ScaleBounds::new(0.5, 2.0),
        ..Default::default()
    },
)?;
```

### `CardConfig` Reference

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `title` | `Option<String>` | `None` | Header text; a localized fallback is used when the header is shown without a title |
| `position` | `CardAnchor` | `Center` | Initial anchor (resolved at first allocation) or `Explicit(CardPosition)` |
| `draggable` | `bool` | `true` | Enable the drag gesture |
| `rotatable` | `bool` | `true` | Enable the two-finger rotate gesture |
| `scalable` | `bool` | `true` | Enable the pinch gesture |
| `resizable` | `bool` | `false` | Show a bottom-right resize grip that scales around the center |
| `rotate_grip` | `bool` | `false` | Show a bottom-left rotate grip that quarter-turns in the swipe direction |
| `foldable` | `bool` | `false` | Show a fold button; folds the card to its header |
| `closable` | `bool` | `false` | Show a close button (runtime-toggleable via `set_card_closable`) |
| `close_action` | `CardCloseAction` | `Remove` | `Remove` destroys the card; `Hide` collapses it in place (`card-visibility-changed`) |
| `headerless` | `bool` | `false` | Collapse the header to a slim grip |
| `drag_handle` | `DragHandle` | `Header` | `Header`, `WholeCard` or `Handle` (grip icon) |
| `shape` | `CardShape` | `Rectangle` | `Rectangle`, `Circle`, `Semicircle`, `Hexagon`, `Octagon`, `Annulus` — see [Shapes](cards/shapes.md) |
| `content` | `CardContent` | `Inscribed` | `Inscribed`, `Fill`, `Clipped`, `Cover` — how content fills the shape |
| `hole_ratio` | `Option<Fraction>` | `0.5` | `Annulus` inner radius as a fraction of the outer radius |
| `arc_span` / `arc_bottom_span` | `Option<Degrees>` | `90°` | Width of the top/bottom arc bands on curved cards |
| `chrome` | `Option<Vec<ChromeSlot>>` | legacy | Explicit `ChromeElement` + `ChromePlacement` list; `Some(vec![])` = chrome-free |
| `chrome_style` | `ChromeStyle` | `Builtin` | `Builtin` or `Adwaita` (feature `adwaita`) |
| `satellites` | `Option<CardSatellites>` | `None` | Floating chrome buttons around the card (`Radial`/`Sidebar`) |
| `header_start` / `header_end` | `Option<Widget>` | `None` | Consumer widgets mounted at the header strip's leading/trailing edge |
| `slots` | `SlotSet` | `None` | Couple slots: `None`, `ShapeDefaults` or `Custom` — see [Coupling](coupling.md) |
| `couple_ops` | `CoupleOps` | group = entity | Which operations act on a member and which on its group — see [Links & Groups](coupling/groups.md) |
| `scale_limits` | `ScaleBounds` | `0.5 – 2.0` | Inclusive pinch zoom limits |
| `min_visible` | `MinVisible` | `40.0` | Pixels that must stay inside the bounds (`Loose` mode) |
| `bounds_mode` | `BoundsMode` | `Loose` | `Loose` clamps on drag end; `Contained` keeps the whole footprint inside, live |
| `anchor_margin` | `Pixels` | `24.0` | Margin edge/corner anchors keep to the board edge |
| `anchor_offset` | `Vec2<Pixels>` | `(0, 0)` | Nudge applied to the resolved anchor position (also on `Explicit`) |
| `stack_gap` | `Option<Pixels>` | `None` | Line the card up behind cards mounted at the same anchor before it |
| `closes_with` | `Option<CardId>` | `None` | Owner card: removing or hiding it cascades to this card |
| `palette` | `Option<CardPalette>` | `None` | Per-card color scheme (`CardColor::Background`, `Foreground`, `Header`, `HeaderForeground`) |
| `content_padding` | `Pixels` | `10.0` | Space between the card border and the content widget |
| `max_width` / `max_height` | `Option<Pixels>` | `None` | Hard cap on the measured size — keeps the card stable when content changes size |
| `animation_speed_ms` | `u64` | `500` | Duration of rotation and layout animations |
| `seat` | `Option<Seat>` | `None` | Tabletop seat the card is assigned to — independent of its visual rotation |
| `sticky` | `bool` | `false` | Pin the card to the screen: it keeps position, rotation and zoom while the view moves |
| `folded_content` | `Option<Widget>` | `None` | Custom widget shown while folded instead of the header strip (round button, compact view) |
| `unfold_on_click` | `bool` | `false` | A click on the folded card unfolds it |
| `fold_animation` / `unfold_animation` | `CardFoldAnimation` / `Option<_>` | `Instant` / mirror | Fold morph — `Instant`, `Crossfade`, `Shrink`, `Spin` ([Animations](cards/animations.md)) |
| `fold_timing` / `unfold_timing` | `CardFoldTiming` / `Option<_>` | `Sequential` / `Overlap(0)` | Morph timing against the satellite close/reveal |
| `z_index` | `Option<i32>` | `None` | Initial stacking order; `None` appends on top |

`CardConfig::default()` yields a fully interactive card anchored at the board
center.

## Working with Cards

```rust,ignore
let card = board.card(&controls_id)?;   // Result<Card, BoardError>
let all = board.cards();                // Vec<Card>

// Geometry — the board is the single state owner.
let geometry = card.geometry();
card.set_position(CardPosition::new(480.0, 300.0));
card.set_scale(ScaleFactor::new(1.5));
card.set_rotation(Rotation::from_degrees(180.0));                // immediate
card.set_rotation_with_animation(Rotation::from_degrees(180.0)); // zoom-snap transition
card.rotate_to_next_snap(RotationDirection::Clockwise);          // one snap step (shape's symmetry)
card.rotate_to_zero();                                           // back to upright
card.set_geometry(&CardGeometry { position, rotation, scale });

// Ordering and chrome.
card.raise();
card.set_folded(true);   // or card.fold() to toggle
let folded = card.folded();
card.close();            // runs the configured close action (remove or hide)
```

`CardConfig::folded_content` replaces the whole card while folded,
header included: folding hides the chrome and shows that widget
instead (`.floating-card-collapsed` makes the card background
transparent). Wire the folded widget to `set_folded(false)` or
`fold()` - the card's own fold button hides with the header. A round
icon button or a compact mini toolbar both work:

```rust,ignore
let collapsed = Button::from_icon_name("open-menu-symbolic");
board.add_card(&body, CardConfig {
    foldable: true,
    folded_content: Some(collapsed.clone().upcast()),
    ..Default::default()
});
let card = board.card(&id)?;
collapsed.connect_clicked(move |_| card.set_folded(false));


// The rotated footprint in board coordinates — union of all footprints is
// the dynamic safe-area of the board.
let region: gtk4::cairo::Region = card.footprint();

// Lifecycle — close runs the configured CardCloseAction (vetoable via
// card-close-request), remove_card destroys unconditionally and
// cascades to owned cards (closes_with):
card.close();
board.close_card(&controls_id)?;
board.set_card_closable(&controls_id, false)?;   // hide the affordance at runtime
board.remove_card(&controls_id)?;
```

### Dialog cards

`add_dialog_card` / `add_dialog_card_with_id` host in-window dialogs —
the smearor-dialog pickers — as ordinary, non-modal cards: a
`show-header` property on the widget is switched off, `activated`/
`cancelled` signals close the card through the regular
`card-close-request` veto. See [Dialog Cards](cards/dialogs.md).

## Layouts and Seats

`smearor-commons-layout` provides the generic machinery — the board only
adapts card state to and from it.

### Applying a layout strategy

```rust,ignore
use smearor_commons_layout::FlowLayout;

// Line up all visible cards without overlap, gliding them animatedly:
board.apply_layout(&FlowLayout::default(), None, true)?;

// Or only a selection of cards:
board.apply_layout(&FlowLayout::default(), Some(&[id_a, id_b]), false)?;

// Any `LayoutStrategy<Pixels>` works - `SeatLayout`, or your own:
board.apply_layout(&SeatLayout::default(), None, true)?;
```

`apply_layout` maps each card to a `LayoutItem` (displayed footprint,
live rotation, `seat`), calls `arrange` against the board bounds and
applies every `Placement` through the regular geometry path — clamping,
scale limits and `geometry-changed` behave like manual manipulation.
`Placement::size` is the target footprint; cards keep their configured
scale. A `BoardError::Layout(DoesNotFit)` leaves the board untouched.

### Seats

A `Seat` is a `TableSide` plus an optional `Fraction` offset along the
edge. It models *which user a card belongs to* — deliberately decoupled
from the card's rotation, because the board may be rotated and users
may move:

```rust,ignore
let config = CardConfig {
    seat: Some(Seat::new(TableSide::Bottom)),            // assigned, strategy distributes along the edge
    // seat: Some(Seat::at(TableSide::Top, Fraction::new(0.25))), // pinned position
    // seat: Some(Seat::center(TableSide::Left)),                // centered on an edge
    ..Default::default()
};

let seat = card.seat();            // Option<Seat>
card.set_seat(Some(Seat::center(TableSide::Right)));  // emits card-seat-changed
board.set_card_seat(&id, None)?;   // clear via the board
```

Seats are part of `layout_snapshot()`/`restore_layout()` via
`CardPlacement::seat`.

### Passing a card to the next user

```rust,ignore
// Step one table side (Bottom -> Left -> Top -> Right), gliding to the
// edge and rotating into that side's reading orientation:
board.rotate_to_next_user(&id, TurnDirection::Clockwise, true)?;

// Or hop between *occupied* seats of a roster — empty sides are
// skipped, several seats on one side are visited in order:
let roster = [Seat::new(TableSide::Bottom), Seat::center(TableSide::Top)];
board.rotate_to_next_occupied_seat(&id, &roster, TurnDirection::Clockwise, true)?;
```

`move_to_edge` (usually `true`) slides the card in front of the target
edge at `anchor_margin`; `false` rotates in place.
`rotate_to_next_occupied_seat` assigns the reached roster seat to the
card (`card-seat-changed`) — being passed to a user makes it belong to
their seat, which is what lets repeated passes keep hopping the roster.
`rotate_to_next_user` only advances an explicitly assigned seat;
unassigned cards derive their starting side from their rotation each
time. A passed card slips into the free spot nearest its seat: it
fills gaps left by removed cards along the edge, sits beside occupied
cards without overlap, and may take the lane behind the edge row when
the queue there reaches farther from the seat than a second row would
— the edge lane is preferred.
`BoardError::NoNextSeat` is returned when the roster holds no seat
other than the card's current one.

## Coupling

Cards dock onto each other: a card declares **slots** on its
silhouette (`CardConfig::slots`), two slots form a **link**, and
linked cards build **groups** that move, rotate and pass as one.
Dragging a card with free slots past another card's free slots
engages the magnetic snap; dragging a coupled card hard enough tears
it free again.

```rust,ignore
board.add_card(&tile, CardConfig {
    shape: CardShape::Hexagon,
    slots: SlotSet::ShapeDefaults,    // the shape's canonical slots
    ..Default::default()
});

let link = board.couple(&a, SlotIndex::new(1), &b, SlotIndex::new(4))?;
let group = board.card_group(&a);     // Option<CardGroupId>
board.decouple(link)?;
```

`CoupleOps` (`CardConfig::couple_ops`) decides which operations act
on the member and which on the group; `SlotCondition` gates chrome
and satellites on group state. The full model — placements,
polarities, `LinkKind`s, master/lock, snap tuning — lives in
[Coupling](coupling.md).

## Territories

Empty space belongs to a card too: the board partitions the
workspace into a Voronoi diagram over the live card positions.
`card_territory(point)` routes empty-space input (context menus,
drops) to the responsible card, `card_zone(&id)` returns a card's
cell polygon and `adjacent_cards(&id)` the bordering cards — see
[Territories](geometry/territory.md).

## Workspace and View

Card geometry — position, rotation and scale — is stored in *workspace
coordinates* on a virtual surface. A `View` camera decides which part of
the workspace maps onto the widget, so panning, zooming or rotating the
table never touches card state. The defaults make the widget a window
exactly covering the workspace — pre-workspace behavior.

### Workspace extent

```rust,ignore
use smearor_commons_layout::WorkspaceSize;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Vec2;

board.set_workspace_size(WorkspaceSize::FollowWidget);                     // default: mirrors the allocation
board.set_workspace_size(WorkspaceSize::Fixed(Vec2::<Pixels>::new(2000.0, 1600.0))); // a table bigger than the widget
board.set_workspace_size(WorkspaceSize::Infinite);                          // unbounded
```

- `FollowWidget` (default): the workspace extent tracks the widget
  allocation — identical behavior to pre-workspace versions.
- `Fixed(size)`: a fixed workspace extent in pixels, origin at (0,0).
- `Infinite`: no extent; clamping falls back to the shown view region
  (so cards cannot be dragged off-screen and lost).

### The camera

```rust,ignore
let view = board.view();                 // effective View { region, rotation }
board.set_view(view);                    // pin an explicit view
board.reset_view();                      // back to the default covering the extent

board.pan_view(Vec2::<Pixels>::new(100.0, 0.0));                // shift by workspace pixels
board.zoom_view(anchor, ScaleFactor::new(1.25));                // zoom in around a workspace point
board.rotate_view(pivot, RotationRad::from_degrees(90.0));      // turn the table around a point
```

The default view covers the workspace extent and follows the widget.
`set_view`, `pan_view`, `zoom_view` and `rotate_view` pin an explicit
view — resizes no longer change zoom or center until `reset_view`
releases the pin. `View` itself (`smearor_commons_layout`) offers
`to_widget`/`to_workspace` for coordinate mapping and `shown_region`
for the aspect-expanded region actually on screen.

### User control

Both controls are opt-in (default off) because they share the touch
surface with card gestures:

- `board.set_view_gestures(true)` — drag on empty space pans, a pinch
  zooms around the gesture center and a two-finger twist rotates the
  table. Card gestures keep precedence: they claim sequences first,
  and touches starting on a card are denied up front.
- `board.set_view_buttons(true)` — overlaid corner controls (zoom in,
  zoom out, reset) styled via `.floating-board-view-controls`.

### `goto_card`

```rust,ignore
use floating_board::GotoRotation;
use floating_board::GotoTransition;

// Fly the camera onto a card, turning it readable for the viewer:
board.goto_card(&id, GotoTransition::Glide, GotoRotation::Upright)?;

// Prezi-style: pull back to an overview of both regions first,
// then glide down onto the card:
board.goto_card(&id, GotoTransition::Transit, GotoRotation::Upright)?;

// Or just bring it on screen without turning the table:
board.goto_card(&id, GotoTransition::Snap, GotoRotation::Keep)?;
```

The target view centers the card's workspace footprint with a padding
margin. `GotoTransition` picks the flight (`Snap`, `Glide`, `Transit`),
`GotoRotation` the destination rotation (`Upright` rotates so the card
reads upright, `Keep` pans/zooms only). Flights run on the frame clock
over the card's `animation_speed_ms`; a new `goto_card` supersedes a
running one and any programmatic or gesture view change cancels it.
The destination pins like `set_view` — `reset_view` releases it.
A `sticky` target is pinned to the glass itself, so the camera moves
to the workspace region behind it and `rotation` is ignored.

### Sticky cards

`CardConfig::sticky` (or `card.set_sticky(true)`) pins a card to the
screen instead of the workspace. A sticky card keeps its on-screen
position, rotation and zoom no matter how the view pans, zooms or
rotates — like chrome glued to the glass rather than a sheet on the
table. It still clamps against the widget rect, and its gestures work
in screen coordinates.

```rust,ignore
board.add_card_with_id("sticky-hud", &content, CardConfig {
    position: CardAnchor::Explicit(CardPosition::new(Vec2::<Pixels>::new(900.0, 60.0))),
    sticky: true,
    ..Default::default()
});

// Toggling never moves the card visually: the stored geometry
// converts between workspace and widget coordinates at the seam.
card.set_sticky(false); // release back onto the table
```

While pinned, the card's stored position is in widget pixels (also in
`Card::geometry()` and layout snapshots); all other cards use
workspace coordinates. Sticky cards are skipped by `apply_layout`,
count as obstacles for seat passes only under `SeatAnchor::View`, and
passing one to a seat releases the pin first — a card handed to
another user always lands on the table.

### Seats and the camera

`board.set_seat_anchor` chooses where pass-to-seat operations anchor
their table edges:

- `SeatAnchor::View` (default): seats sit at the *screen* edge — a
  passed card lands where the user actually sits, however the camera
  is panned, zoomed or rotated.
- `SeatAnchor::Workspace`: seats are fixed positions on the virtual
  table — they stay where the workspace puts them.

### Persistence and clamping

`BoardLayout` persists `workspace` and `view` (via `serde(default)` —
snapshots from before the workspace read the defaults). Cards stored
out of bounds are clamped on restore as usual. `Infinite` workspaces
clamp card *operations* against the shown view region but never
re-clamp on view changes, so panning cannot drag cards along.

## Persistence

Snapshots are value objects; file location and format belong to the consumer.

```rust,ignore
// Capture
let layout: BoardLayout = board.layout_snapshot();
let toml = toml::to_string_pretty(&layout)?;

// Restore (e.g. on startup or --reset-gui-layout)
let layout: BoardLayout = toml::from_str(&file_contents)?;
board.restore_layout(&layout);
```

**Restore semantics:**

- Unknown `CardId`s are skipped with a `warn!` log — profiles may reference
  cards that no longer exist; this is not an error.
- Geometry is clamped to the current bounds, so nothing restores off-screen.
- Cards missing from the layout keep their current geometry.

Example `gui-cards.toml`:

```toml
version = 1

[[cards]]
id = "controls"
position = [480.0, 660.0]
rotation = 180.0
scale = 1.0
folded = false
sticky = false
seat = { side = "bottom" }
```

Couple links and groups persist too (`links`/`groups`,
serde-defaulted): restore replays each link through `couple` —
failures warn and skip — then restores `master`/`locked` per group.
See [Links & Groups](coupling/groups.md#persistence).

## Surface input region

For click-through surfaces (a translucent overlay window that passes
input to what is below except where cards sit), the board computes
the region itself:

```rust,ignore
// Pure computation — card footprints translated into surface space,
// unioned with the CSD titlebar and caller-provided extras:
let region = board.cards_input_region(&window, extra_widgets);

// Or apply it straight onto the surface:
board.sync_cards_input_region(&window, extra_widgets);
```

The board restores the full input region on every allocation
(defending against `RotationWidget`'s own region narrowing) — a
consumer computing custom regions must take over with
`board.set_input_region_managed(true)` so its region survives the
next layout pass.

With the `translucency-adapter` feature this is pre-wired:
`BoardSurfaceBackend::install(&translucency, &board, &window, extras)`
implements `smearor-translucency`'s `SurfaceBackend` — `ClickThrough`
narrows the input region to the card footprints plus chrome on every
frame, and `ChildBackground{Color,Opacity}` styles the card chrome
classes instead of a blanket descendant rule.

## Signals

Every signal has a typed `connect_*` helper — `connect_closure` with
a stringly-typed name works too, but the helpers keep the name in one
place:

```rust,ignore
// Aggregate channel — debounce your persistence here.
board.connect_geometry_changed(|board: &FloatingBoard| {
    save(board.layout_snapshot());
});

// Board-side card lifecycle — every Card-carrying signal passes the
// affected card.
board.connect_card_removed(|_, card| {
    println!("{} left the board", card.id());
});

// Per-card signals — the closure receives the card itself.
card.connect_card_moved(|card| {
    println!("{} moved", card.id());
});
```

The helper name is the signal name (`"card-moved"` →
`connect_card_moved`, `"geometry-changed"` → `connect_geometry_changed`);
all return a `glib::SignalHandlerId` for later disconnection.

| Signal | Source | Fires on |
|--------|--------|----------|
| `card-moved` | `Card` | drag end |
| `card-rotated` | `Card` | any rotation change (gesture or programmatic) |
| `card-scaled` | `Card` | transform end or `set_scale` |
| `card-raised` | `Card` | raise to top |
| `card-folded` | `Card` | fold state toggles |
| `card-seat-changed` | `Card` | seat assignment changes (`set_seat`, pass to user) |
| `card-bumped` | `Card` | sim reports a new contact on the card's body ([Physics](physics/signals.md)) |
| `card-settled` | `Card` | the card's sim body came to rest ([Physics](physics/signals.md)) |
| `card-coupled` | `Card` | `couple` linked a slot on this card (both endpoints) |
| `card-decoupled` | `Card` | `decouple`/`remove_card` released a link on this card |
| `card-added` / `card-removed` | `FloatingBoard` | card lifecycle (carries the `Card`) |
| `card-close-request` | `FloatingBoard` | a close is about to run — a handler returning `true` vetoes it (carries the `Card`) |
| `card-visibility-changed` | `FloatingBoard` | `set_card_visible` toggles or `CardCloseAction::Hide` hides the card (carries the `Card`) |
| `geometry-changed` | `FloatingBoard` | aggregate: any geometry mutation |
| `group-formed` | `FloatingBoard` | `couple` created a group (carries the master's `Card`) |
| `group-merged` | `FloatingBoard` | `couple` merged two groups (carries the surviving master's `Card`) |
| `group-lock-changed` | `FloatingBoard` | `set_group_locked` toggled a group's lock — once per member (carries the `Card`) |
| `group-split` | `FloatingBoard` | `decouple`/`remove_card` partitioned a group — once per resulting component (carries its master's `Card`) |

## Styling

The crate ships a default stylesheet registered with
`STYLE_PROVIDER_PRIORITY_FALLBACK` — every rule is overridable by your theme:

| Class | Element |
|-------|---------|
| `.floating-board` | the board itself |
| `.floating-card-layer` | the transparent card layer |
| `.floating-card` | every card |
| `.floating-card-header` | the header strip |
| `.floating-card-content` | the content area |
| `.floating-card-handle` | the grip icon (`DragHandle::Handle`) |
| `.floating-card-folded` | added while folded |
| `.floating-card-collapsed` | added while folded with `folded_content` (chrome stripped) |
| `.floating-card-folded-content` | wrapper around `folded_content` while folded |
| `.floating-card-headerless` | added for `headerless` cards |
| `.floating-card-bumped` | consumer-applied bump flash (`card-bumped`) — see [Signals](physics/signals.md) |
| `.floating-board-slots` | snap overlay — `color` is the slot-marker/ghost accent while a couple drag is in flight |

The few crate-owned strings (untitled fallback, fold/close tooltips) are
localized via Fluent through `smearor-commons-i18n`
(`i18n/{en,de}/main.ftl`, selected by `LANGUAGE`/`LANG`).
All card content is consumer-owned and unaffected.

## Demo

```bash
cargo run -p floating-board --example demo
```

Shows a full tabletop scene: a drawing area as board content plus a
set of cards exercising the whole API. Three sticky chrome cards —
"Session", "Layout" and "Settings" — fold into round burger buttons
and carry the demo's own controls in topic tabs: users and
snapshot/restore (Session), pass/goto/rotate/arrange/seat modes
(Layout), view gestures, view buttons, seat anchoring and the physics
toggles — sim enabled, walls, throw, group hull, collider overlay
(Settings). The interactive cards cover the interaction profiles:
"controls" (header drag, foldable/closable), "info" (handle drag,
snapped rotation, per-card palette), "display" (headerless,
whole-card drag), "parameters" (foldable, `max_width`) and "chrome"
(explicit `chrome` slots, custom satellites, interactive content).
A picker row opens smearor-dialog pickers as dialog cards; the shape
spawner adds cards of every `CardShape` — with couple slots mounted
and a per-shape link kind the Settings/Shapes tab edits, so cards
snap into groups that patrol as one.

Demo users sit at seats around the table edge — colored markers on
the background, a matching seat badge on each card; in seat mode the
markers themselves drag along the edge. Passes hop the occupied seats
(`rotate_to_next_occupied_seat`) or step table sides; "Arrange"
drives `FlowLayout`/`SeatLayout` variants including a Voronoi spread.
"View gestures"/"View buttons"/"Seats @ view" toggle the camera and
seat anchoring live; "Goto" flies the camera — "Prezi goto" selects
the transit flight, "Goto upright" turns the card readable.
A status line shows signals live.
