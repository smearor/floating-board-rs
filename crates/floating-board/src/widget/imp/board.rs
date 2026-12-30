use crate::SimConfig;
use crate::domain::CardId;
use crate::domain::CoupleGraph;
use crate::domain::FrameStamp;
use crate::domain::GenerationCounter;
use crate::domain::LinkId;
use crate::domain::SeatAnchor;
use crate::domain::SequenceNumber;
use crate::widget::board::FloatingBoard;
use crate::widget::board_signal::BOARD_SIGNALS;
use crate::widget::card_layer::CardLayer;
use crate::widget::css::CLASS_BOARD;
use crate::widget::css::CLASS_CARD_LAYER;
use crate::widget::css::CLASS_SLOT_OVERLAY;
use crate::widget::floating_board_layout::FloatingBoardLayout;
use crate::widget::imp::card_entry::CardEntry;
use crate::widget::imp::snap_drag::SnapDrag;
use glib::subclass::Signal;
use gtk4::Orientation;
use gtk4::glib;
use gtk4::prelude::BoxExt;
use gtk4::prelude::DrawingAreaExtManual;
use gtk4::prelude::OrientableExt;
use gtk4::prelude::WidgetExt;
use gtk4::subclass::prelude::BoxImpl;
use gtk4::subclass::prelude::ObjectImpl;
use gtk4::subclass::prelude::ObjectImplExt;
use gtk4::subclass::prelude::ObjectSubclass;
use gtk4::subclass::prelude::ObjectSubclassExt;
use gtk4::subclass::prelude::WidgetClassExt;
use gtk4::subclass::prelude::WidgetImpl;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::ScaleFactor;
use smearor_commons_geometry::Vec2;
use smearor_commons_layout::View;
use smearor_commons_layout::WorkspaceSize;
use smearor_commons_physics::BodyId;
use smearor_commons_physics::JointId;
use smearor_commons_physics::World;
use smearor_commons_timing::FrameLimiter;
use smearor_commons_timing::FrameRate;
use smearor_rotation_model::AllowedRotations;
use smearor_rotation_model::RotationMode;
use std::cell::Cell;
use std::cell::OnceCell;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Widget implementation for [`FloatingBoard`].
pub struct FloatingBoardImpl {
    /// Internal overlay stacking the card layer over the content.
    pub overlay: OnceCell<gtk4::Overlay>,
    /// Transparent card layer holding the card transform stacks.
    /// Empty areas have no pickable, so gestures fall through to the content.
    pub card_layer: OnceCell<CardLayer>,
    /// All cards keyed by id (sorted, for deterministic snapshots).
    pub(crate) cards: RefCell<BTreeMap<CardId, CardEntry>>,
    /// Counter for auto-generated `card-N` ids and insertion order.
    pub sequence: Cell<SequenceNumber>,
    /// When `true`, an external consumer manages the surface input region
    /// and `size_allocate` stops resetting it.
    pub input_region_managed: Cell<bool>,
    /// Extent mode of the virtual workspace the cards live on.
    pub workspace_size: Cell<WorkspaceSize<Pixels>>,
    /// The configured camera over the workspace; `None` resolves to the
    /// default view covering the workspace extent (identity for the
    /// `FollowWidget` default). An explicit `Some` is pinned and
    /// survives resizes; `reset_view` clears back to `None`.
    pub view: RefCell<Option<View<Pixels>>>,
    /// Generation of the running `goto_card` camera flight; a new
    /// flight or any programmatic/gesture view change bumps it so
    /// stale ticks stop themselves.
    pub view_flight: Cell<GenerationCounter>,
    /// Empty-space gestures drive the view camera (pan, pinch zoom,
    /// two-finger rotate) while set - default `false`, see
    /// `FloatingBoard::set_view_gestures`.
    pub view_gestures: Cell<bool>,
    /// The rotation positions the camera snaps to - arbitrary angles,
    /// not tied to any turn family (table sides, clock rasters, dial
    /// positions). Default empty (free rotation, the historical
    /// behavior), see `FloatingBoard::set_view_rotation_snap`.
    pub view_rotation_snap: RefCell<AllowedRotations>,
    /// Explicit `RotationMode` override - `None` derives the mode
    /// from `view_rotation_snap` (non-empty -> `steps`, empty ->
    /// `free`), see `FloatingBoard::set_view_rotation_mode`.
    pub view_rotation_mode: Cell<Option<RotationMode>>,
    /// `PreferredRotations` the backend reports - soft snap targets
    /// for free-rotation consumers, see
    /// `FloatingBoard::set_view_rotation_preferred`.
    pub view_rotation_preferred: RefCell<AllowedRotations>,
    /// The corner view-control button box is visible while set -
    /// default `false`, see `FloatingBoard::set_view_buttons`.
    pub view_buttons: Cell<bool>,
    /// Button box overlaid on the bottom-right corner (zoom in, zoom
    /// out, reset). Created in `constructed`; visibility follows
    /// `view_buttons`.
    pub view_controls: OnceCell<gtk4::Box>,
    /// Last cumulative offset reported by the view pan drag (layer
    /// pixels since drag begin) - the workspace delta is computed
    /// between consecutive offsets so the workspace point stays under
    /// the finger while the view pans.
    pub view_pan_offset: Cell<Vec2<Pixels>>,
    /// Last cumulative scale reported by the view zoom gesture.
    pub view_zoom_scale: Cell<ScaleFactor>,
    /// Last cumulative angle delta reported by the view rotate gesture.
    pub view_rotate_delta: Cell<RotationRad>,
    /// Where pass-to-seat operations anchor seat edges - default
    /// `SeatAnchor::View` (the screen edge where users sit).
    pub seat_anchor: Cell<SeatAnchor>,
    /// The advisory impulse simulation. Bodies propose poses; the
    /// board keeps pose authority (`apply_position`, clamps) and feeds
    /// the resolved pose back into the world - see
    /// `concepts/planned/PHYSICS_INTEGRATION.md`.
    pub sim: RefCell<World<Pixels>>,
    /// Whether the sim drives card poses - default `false`, see
    /// Impulse-sim tuning set via `FloatingBoard::set_sim_config` -
    /// `enabled` inside acts as the former `sim_enabled` switch.
    pub sim_config: Cell<SimConfig>,
    /// `frame_clock.frame_time()` of the last sim tick, used to derive
    /// the step `dt` - `0` until the first tick ran.
    pub sim_last_frame: Cell<FrameStamp>,
    /// `frame_clock.frame_time()` of the last tick *callback* - stepped
    /// or skipped. `sim_tick` reads the tick cadence from it to round
    /// `min_frame_dt` onto the tick grid instead of always flooring.
    pub sim_last_tick: Cell<FrameStamp>,
    /// The step-rate gate (`SimConfig::min_frame_dt`): `sim_tick`
    /// consults `acquire` once a cap is configured, and consumers'
    /// latency-sensitive assertions (`set_card_velocity`, `add_card`)
    /// call `invalidate` so a kick or a fresh body does not wait out
    /// the current slot.
    pub sim_limiter: FrameLimiter,
    /// Draw every sim body's collider outline on the slot overlay -
    /// collision debugging: the stroked path is the shape the solver
    /// sees, overlaid on the rendered card so drift is visible.
    pub debug_colliders: Cell<bool>,
    /// `Static` wall bodies ringing the non-sticky clamp bounds -
    /// dynamic cards bounce off the board edge (restitution) instead
    /// of being hard-clamped. Rebuilt when the bounds move.
    pub sim_walls: RefCell<Vec<BodyId>>,
    /// Bounds the current walls were built around - `None` while no
    /// walls exist (degenerate or `Infinite` workspace).
    pub sim_wall_bounds: Cell<Option<Rect<Pixels>>>,
    /// Physics `Joint`s mirroring the graph's non-`Rigid` links -
    /// `Elastic`/`Hinge`/`Slide` hand their constraint to the world,
    /// `Rigid` links stay with the velocity servo.
    pub sim_joints: RefCell<BTreeMap<LinkId, JointId>>,
    /// Whether the snap overlay strokes each group's convex-hull
    /// silhouette - `FloatingBoard::set_group_overlay`.
    pub group_overlay: Cell<bool>,
    /// The coupling graph: cards' slots, links and the groups they form.
    /// Pure data - the board owns the geometry and signals.
    pub(crate) couples: RefCell<CoupleGraph>,
    /// The in-flight magnetic snap drag (dragged card + candidate),
    /// `None` outside snap-capable drags.
    pub(crate) snap_drag: RefCell<Option<SnapDrag>>,
    /// Transparent overlay drawing free-slot markers and the ghost pose
    /// during a snap drag.
    pub(crate) slot_overlay: OnceCell<gtk4::DrawingArea>,
}

impl Default for FloatingBoardImpl {
    fn default() -> Self {
        Self {
            overlay: OnceCell::new(),
            card_layer: OnceCell::new(),
            cards: RefCell::new(BTreeMap::new()),
            sequence: Cell::new(SequenceNumber::default()),
            input_region_managed: Cell::new(false),
            workspace_size: Cell::new(WorkspaceSize::default()),
            view: RefCell::new(None),
            view_flight: Cell::new(GenerationCounter::default()),
            view_gestures: Cell::new(false),
            view_rotation_snap: RefCell::new(AllowedRotations::default()),
            view_rotation_mode: Cell::new(None),
            view_rotation_preferred: RefCell::new(AllowedRotations::default()),
            view_buttons: Cell::new(false),
            view_controls: OnceCell::new(),
            view_pan_offset: Cell::new(Vec2::ZERO),
            view_zoom_scale: Cell::new(ScaleFactor::ONE),
            view_rotate_delta: Cell::new(RotationRad::ZERO),
            seat_anchor: Cell::new(SeatAnchor::default()),
            sim: RefCell::new(World::default()),
            sim_config: Cell::new(SimConfig::default()),
            sim_last_frame: Cell::new(FrameStamp::ZERO),
            sim_last_tick: Cell::new(FrameStamp::ZERO),
            sim_limiter: FrameLimiter::new(FrameRate::new(60.0)),
            sim_walls: RefCell::new(Vec::new()),
            sim_wall_bounds: Cell::new(None),
            sim_joints: RefCell::new(BTreeMap::new()),
            group_overlay: Cell::new(true),
            debug_colliders: Cell::new(false),
            couples: RefCell::new(CoupleGraph::default()),
            snap_drag: RefCell::new(None),
            slot_overlay: OnceCell::new(),
        }
    }
}

#[glib::object_subclass]
impl ObjectSubclass for FloatingBoardImpl {
    const NAME: &'static str = "FloatingBoard";
    type Type = FloatingBoard;
    type ParentType = gtk4::Box;

    fn class_init(klass: &mut Self::Class) {
        // `GtkBox` installs a `GtkBoxLayout`, and for widgets with a
        // layout manager GTK4 calls `gtk_layout_manager_allocate`
        // directly - a `size_allocate` vfunc would never run. The
        // board therefore carries its own layout manager, whose
        // `allocate` drives the per-pass card reconciliation.
        klass.set_layout_manager_type::<FloatingBoardLayout>();
    }
}

impl ObjectImpl for FloatingBoardImpl {
    fn constructed(&self) {
        self.parent_constructed();
        let board = self.obj();
        board.set_orientation(Orientation::Vertical);
        board.add_css_class(CLASS_BOARD);

        let overlay = gtk4::Overlay::new();
        overlay.set_hexpand(true);
        overlay.set_vexpand(true);

        let card_layer = CardLayer::new();
        card_layer.add_css_class(CLASS_CARD_LAYER);
        // The layer must fill the board: a fixed-style container
        // otherwise measures at its children bounding box, shrinking
        // and shifting with card positions (picking and any geometry
        // derived from its allocation would follow the card cluster).
        card_layer.set_hexpand(true);
        card_layer.set_vexpand(true);
        overlay.add_overlay(&card_layer);

        // Snap overlay: transparent layer drawing free-slot markers and
        // the ghost pose during a magnetic snap drag. Never a pick
        // target - it must not steal input from the cards below. Starts
        // hidden: `queue_slot_overlay` only unhides it while a snap
        // drag or a debug/group overlay actually has content to draw -
        // a permanently visible empty `DrawingArea` would still record
        // and rasterize a board-sized cairo node every frame.
        let slot_overlay = gtk4::DrawingArea::new();
        slot_overlay.add_css_class(CLASS_SLOT_OVERLAY);
        slot_overlay.set_can_target(false);
        slot_overlay.set_visible(false);
        slot_overlay.set_hexpand(true);
        slot_overlay.set_vexpand(true);
        {
            let board_weak = board.downgrade();
            slot_overlay.set_draw_func(move |_, context, _, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.draw_slot_overlay(context);
                }
            });
        }
        overlay.add_overlay(&slot_overlay);

        board.append(&overlay);
        let _ = self.card_layer.set(card_layer);
        let _ = self.slot_overlay.set(slot_overlay);
        let _ = self.overlay.set(overlay);

        board.wire_view_gestures();
        board.wire_view_controls();
        board.wire_sim_tick();
    }

    fn signals() -> &'static [Signal] {
        static SIGNALS: LazyLock<Vec<Signal>> = LazyLock::new(|| BOARD_SIGNALS.iter().map(|signal| signal.signal()).collect());
        &SIGNALS
    }
}

impl WidgetImpl for FloatingBoardImpl {}

impl BoxImpl for FloatingBoardImpl {}
