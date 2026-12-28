# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `FloatingBoard::add_dialog_card`: hosts dialog content as a
  non-modal card - the board-side counterpart to in-overlay dialogs.
  The contract is probed dynamically: a `show-header` property (as on
  the smearor-dialog pickers) is switched off so the card's title bar
  replaces the picker's, and `activated`/`cancelled` signals close the
  card via `close_card` (veto-capable through `card-close-request`,
  honoring `CardConfig::close_action`).
- `FloatingBoard::add_dialog_card_with_id`: the `add_card_with_id`
  counterpart - same dialog-card contract under a caller-chosen
  semantic id, so consumers can reopen a known dialog or refer to it
  in persisted layouts.
- `CardConfig::folded_content`: folding a card can now swap the whole
  card (header included) for a consumer-supplied widget - a round icon
  button, a compact mini view, etc. The `floating-card-collapsed` class
  strips the chrome while folded; wire the widget to `set_folded(false)`
  to unfold. `None` keeps the existing header-strip fold.
- Sticky cards: `CardConfig::sticky` / `FloatingBoard::set_card_sticky` /
  `Card::set_sticky` pin a card to the screen - it keeps its on-screen
  position, rotation and zoom while the view pans, zooms or rotates.
  Toggling converts the stored geometry between workspace and widget
  coordinates without moving the card; sticky cards skip
  `apply_layout`, clamp against the widget rect, persist via
  `CardPlacement::sticky`, and passing one to a seat releases the pin.

- `FloatingBoard` composite widget: internal `GtkOverlay` stacking a transparent `GtkFixed` card layer over the consumer's content widget; gestures on empty areas fall through to the content.
- `Card` widgets (`ScalingWidget` > `RotationWidget` > `Card` transform stack) that can be moved, rotated and scaled independently, designed for table-top multitouch surfaces.
- Interaction gestures: header/handle/whole-card drag (mapped into board coordinates through the rotate/scale transform stack), two-finger rotation via `smearor-wrot-rotation`, pinch zoom via `GestureZoom`, click/drag-end z-order raise.
- Boundary clamping: cards keep at least `CardConfig::min_visible` pixels of their rotated footprint inside the board bounds (drag end, rotation and scale changes, board resize).
- Strict gtk-free domain model in `domain/`: `CardId`, `CardPosition` (card center), `ScaleFactor`, `ScaleBounds`, `MinVisible`, `CardAnchor` (9 anchors + explicit), `DragHandle`, `CardGeometry`, `CardPlacement`, `BoardLayout`, `BoardError`, plus pure anchor resolution, clamping and rotated-footprint math.
- Serializable layout snapshots: `layout_snapshot()`/`restore_layout()` produce a versioned `BoardLayout` (TOML/JSON via the default `serde` feature); persistence remains consumer-side.
- `CardConfig` per-card interaction flags: `title`, `position`, `draggable`, `rotatable`, `scalable`, `resizable`, `rotate_grip`, `foldable`, `closable`, `close_action`, `headerless`, `drag_handle`, `anchor_margin`, `scale_limits`, `min_visible`, `bounds_mode`, `palette`, `content_padding`, `z_index`, `max_width`, `max_height`, `animation_speed_ms`.
- Per-card color schemes: `CardPalette` (a `smearor-commons-color` `Palette` keyed by the `CardColor` slots `background`, `foreground`, `header`) is turned into scoped CSS at card build time; unfilled slots keep the themed colors.
- Signals: `card-moved`, `card-rotated`, `card-scaled`, `card-raised`, `card-folded` on `Card`; `card-added`, `card-removed`, `geometry-changed` on `FloatingBoard`.
- Foldable and closable cards, localized crate strings via Fluent (`i18n/{en,de}/main.ftl`).
- Default card stylesheet (`.floating-card` and related classes, registered with fallback priority).
- Layout strategies via `smearor-commons-layout`: `FloatingBoard::apply_layout(&dyn LayoutStrategy<Pixels>, ids, animated)` arranges selected or all visible cards — `FlowLayout` (non-overlapping rows), `SeatLayout` (seats around the table edge) or consumer strategies. Results apply through the regular clamp/signal path; `BoardError::Layout` reports `DoesNotFit` without touching the board. `animated` glides each card on the frame clock (`TimedAnimation<Span<CardGeometry>>`, `EaseInOut`, `animation_speed_ms`); a superseding call stops stale frame callbacks via a per-card generation counter.
- Tabletop seats: `CardConfig::seat: Option<Seat>` assigns a card to a user position (`TableSide` + optional `Fraction` offset along the edge) — decoupled from the card's rotation, so board rotation or free spinning never changes ownership. `card_seat`/`set_card_seat` on the board, `seat`/`set_seat` on `Card`, `card-seat-changed` signal, and `CardPlacement.seat` carrying seats through `layout_snapshot`/`restore_layout`.
- Passing cards to users: `rotate_to_next_user(id, direction, move_to_edge)` steps one table side, rotating into its reading orientation and gliding in front of its edge (`anchor_margin`); `move_to_edge = false` rotates in place. `rotate_to_next_occupied_seat(id, seats, direction, move_to_edge)` hops between the occupied seats of a roster (empty sides skipped, multiple seats per side in order) and reports `BoardError::NoNextSeat` when there is nowhere to go. `TurnDirection` is a new public domain enum.
- Passed cards never stack: `Seat::fanned_placement` (in `smearor-commons-layout`) slips the card into the nearest free spot around its seat — reusing gaps freed by removed cards, checking clearance against every card physically occupying the lane, and falling back to the lane behind the edge row when the queue there reaches farther from the seat.
- `examples/demo.rs`: runnable demo (`cargo run --example demo`) with background content, four cards, dynamic card creation, snapshot/restore and live signal status. The toolbar and status line sit outside the card layer; four seat markers visualize demo users, cards show live seat badges, a "Seats" switch toggles roster vs. side passing, and markers are draggable along the table edge in seat mode.
- Virtual workspace between board widget and cards (`View`/`WorkspaceSize` from `smearor-commons-layout`): card geometry (`position`, rotation, scale, `CardPlacement`, `CardAnchor`, seats, layout strategies, clamping) lives in workspace coordinates while the `View` camera maps them onto the widget — pan/zoom/rotate of the whole table without touching card state. Board API: `workspace_size()`/`set_workspace_size` (`FollowWidget` default, `Fixed`, `Infinite`), `view()`/`set_view`/`reset_view` (explicit views pin through resizes, the default view covers the workspace extent), `workspace_bounds()`. `Infinite` workspaces clamp card operations against the shown view region (view changes never re-clamp, so panning cannot drag cards along). `BoardLayout` persists `workspace`/`view` with `serde(default)` — pre-workspace snapshots read the defaults.
- View control, opt-in per flag: `set_view_gestures` enables empty-space pan drag, pinch zoom-to-point and two-finger view rotation (card gestures keep precedence — they claim first, and touches starting on a card are denied up front); `set_view_buttons` overlays corner controls (zoom in/out around the widget center, `⟲` resets the view) styled via the `floating-board-view-controls` CSS class with localized tooltips. Programmatic wrappers `pan_view`, `zoom_view` and `rotate_view` move the camera in workspace coordinates and pin an explicit view. The demo gained live "View gestures"/"View buttons" toggles.
- `SeatAnchor` (`FloatingBoard::set_seat_anchor`, persisted in `BoardLayout` with `serde(default)`): pass-to-seat operations anchor seat edges at the shown view region (`View`, default — passes land at the screen edge where users sit, consistent after panning/rotating and across workspace modes) or at the workspace extent (`Workspace` — fixed positions on the virtual table). Under `View` the full placement (edge, fan-out lane, margin, target rotation) runs in widget space and maps back through the inverse view transform; `Seat::nearest` for unassigned cards derives from the rendered rotation.
- `FloatingBoard::goto_card(id, transition, rotation)` flies the camera onto a card: the target view centers the card's footprint (grown by a padding factor) and `GotoRotation` picks the destination rotation (`Upright` turns the card readable for the viewer, `Keep` pans/zooms only). `GotoTransition` selects the flight - `Snap` applies instantly, `Glide` eases straight there on the frame clock (`TimedAnimation` over `View`, eased `animation_speed_ms`), `Transit` pulls back to a region covering both the current and target views first (Prezi-style, a single `ThreePhaseSpan` waypoint flight). A new flight supersedes a running one and any programmatic or gesture view change cancels it (a `view_flight` generation counter); the destination pins like `set_view`. The demo gained a "Goto card" button, per-card Goto buttons and "Prezi goto"/"Goto upright" toggles.

### Fixed

- Dragging a card followed the pointer at roughly half speed and jittered: the drag delta was mapped through `compute_point` under the live (drifting) transform. The delta is now derived from board-space pointer samples taken from event surface coordinates.
- Widgets outside the cards received no pointer input: `smearor-wrot-rotation`'s `RotationWidget` narrows the surface input region to each card's footprint on every allocation (designed for layer-shell surfaces). Cards now opt out via `input_region_enabled(false)` (`smearor-wrot-rotation` 0.2.1); the board keeps a full-region reset as fallback, skippable via `set_input_region_managed`.
- Folding a card shrank the header below the width of its own fold button: the card pins its unfolded natural width via `width-request` while folded.
- Rotating a card left its measured size stale, so a 90 degree turn did not swap content width/height: `notify::rotation` now calls `layout_changed` on the `RotatedLayout` to invalidate the measure chain.
- Replaced the fragile two-gesture pinch/rotate arbitration with a single N-point transform tracker: a raw `EventControllerLegacy` per card observes every touch sequence without claiming (a `GestureSingle` slots design was abandoned - singles lock onto the first sequence and cannot distribute touches across siblings). Centroid delta moves, the RMS point-cloud radius ratio scales uniformly (aspect ratio preserved), the Procrustes angle rotates via `RotationWidget::set_rotation`. Fingers joining/leaving re-snapshot the baseline, ~180° angle jumps re-baseline instead of applying, and touches claimed by other gestures or silent for 1.5 s are swept so lost `TouchEnd` events cannot linger as phantom points. `rotatable`/`scalable`/`draggable` gate transform degrees of freedom; smearor-wrot-rotation's own rotate gesture is disabled.
- Rotation animations (gesture snap and `set_rotation_with_animation`) run 500 ms via `CardConfig::animation_speed_ms`.
- Cards spawned at the widget corner and seat placements drifted: GTK4 never calls `size_allocate`/`measure` vfuncs on widgets carrying a layout manager, so the allocation-time healing (`on_board_allocated`, input-region reset) was dead code. A `FloatingBoardLayout` manager subclass now runs it on every layout pass, and `rendered_footprint` falls back to the raw workspace point while the widget is degenerate.
- `widget_bounds()` read the card layer's natural size - the bounding box of its children - so the viewport behind `to_widget`/`seat_bounds`/the default view moved with card positions: zoomed-out seat passes landed inside the board and stacked at the shrinking edges. It now reads the board's own allocation and the card layer expands to fill the board.
- Pass-to-seat under `SeatAnchor::View` re-clamped targets beyond the workspace extent back inside: `clamp_bounds` widens the clamp domain to the union of workspace extent and shown view region under `View` (edge seats may lie outside the extent) and keeps the extent under `Workspace`.
- Two cards passed in quick succession landed exactly on top of each other: seat fan-out read *live* positions while the first card was still gliding. `CardEntry::glide_target` records the destination (generation-tagged), fan-out treats an in-flight card as already arrived, and `restore_layout` retires stale targets together with superseded animations.
