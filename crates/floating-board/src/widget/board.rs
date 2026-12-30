use crate::domain::BoardError;
use crate::domain::BoardLayout;
use crate::domain::BoundsMode;
use crate::domain::CardAnchor;
use crate::domain::CardFoldTiming;
use crate::domain::CardGeometry;
use crate::domain::CardGroup;
use crate::domain::CardGroupId;
use crate::domain::CardId;
use crate::domain::CardPlacement;
use crate::domain::CardPosition;
use crate::domain::CardShape;
use crate::domain::CoupleError;
use crate::domain::FrameStamp;
use crate::domain::GenerationCounter;
use crate::domain::GotoRotation;
use crate::domain::GotoTransition;
use crate::domain::GroupEvent;
use crate::domain::Link;
use crate::domain::LinkId;
use crate::domain::LinkKind;
use crate::domain::OpScope;
use crate::domain::SatelliteRotationMode;
use crate::domain::ScaleFactor;
use crate::domain::SeatAnchor;
use crate::domain::SegmentCount;
use crate::domain::SimConfig;
use crate::domain::SlotConfig;
use crate::domain::SlotIndex;
use crate::domain::SlotPlacement;
use crate::domain::TurnDirection;
use crate::l10n::l10n;
use crate::labels::Labels;
use crate::widget::board_signal::BoardSignal;
use crate::widget::card::Card;
use crate::widget::card_alignment::CardAlignment;
use crate::widget::card_close_action::CardCloseAction;
use crate::widget::card_config::CardConfig;
use crate::widget::card_layer::CardLayer;
use crate::widget::css::CLASS_VIEW_CONTROLS;
use crate::widget::css::ensure_default_css;
use crate::widget::imp::board::FloatingBoardImpl;
use crate::widget::imp::card_entry::CardEntry;
use crate::widget::imp::fold_animation::FoldAnimation;
use crate::widget::imp::quad_baseline::QuadBaseline;
use crate::widget::imp::quad_baseline::QuadMemberBaseline;
use crate::widget::imp::rotation_driver::RotationDriver;
use crate::widget::imp::rotation_tween::RotationTween;
use crate::widget::imp::snap_drag::SnapCandidate;
use crate::widget::imp::snap_drag::SnapDrag;
use crate::widget::imp::tracked_touch::TrackedTouch;
use crate::widget::scaling::ScalingWidget;
use glib::ControlFlow;
use glib::Propagation;
use glib::object::Cast;
use glib::object::IsA;
use glib::prelude::ObjectExt;
use glib::subclass::SignalId;
use gtk4::Accessible;
use gtk4::Align;
use gtk4::Buildable;
use gtk4::Button;
use gtk4::ConstraintTarget;
use gtk4::EventControllerLegacy;
use gtk4::EventSequenceState;
use gtk4::GestureClick;
use gtk4::GestureDrag;
use gtk4::GestureRotate;
use gtk4::GestureZoom;
use gtk4::Native;
use gtk4::Orientable;
use gtk4::Overlay;
use gtk4::Widget;
use gtk4::cairo::Region;
use gtk4::gdk::EventType;
use gtk4::gio::prelude::ListModelExtManual;
use gtk4::glib;
use gtk4::prelude::BoxExt;
use gtk4::prelude::ButtonExt;
use gtk4::prelude::EventControllerExt;
use gtk4::prelude::FixedExt;
use gtk4::prelude::GestureDragExt;
use gtk4::prelude::GestureExt;
use gtk4::prelude::GestureSingleExt;
use gtk4::prelude::LayoutManagerExt;
use gtk4::prelude::NativeExt;
use gtk4::prelude::SurfaceExt;
use gtk4::prelude::WidgetExt;
use gtk4::prelude::WidgetExtManual;
use gtk4::subclass::prelude::ObjectSubclassIsExt;
use smearor_commons_animation::EasingFunction;
use smearor_commons_animation::Interpolate;
use smearor_commons_animation::RotationAnimation;
use smearor_commons_animation::RotationZoomAnimation;
use smearor_commons_animation::Span;
use smearor_commons_animation::ThreePhaseSpan;
use smearor_commons_animation::TimedAnimation;
use smearor_commons_animation::Trajectory;
use smearor_commons_geometry::Fraction;
use smearor_commons_geometry::Hexagon;
use smearor_commons_geometry::Octagon;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Polygon;
use smearor_commons_geometry::PolygonOrientation;
use smearor_commons_geometry::Radians;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Rotation;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::ScaleFactor as ViewScaleFactor;
use smearor_commons_geometry::Segment;
use smearor_commons_geometry::Semicircle;
use smearor_commons_geometry::SimilarityTransform;
use smearor_commons_geometry::Site;
use smearor_commons_geometry::Vec2;
use smearor_commons_geometry::VoronoiDiagram;
use smearor_commons_geometry::WidgetSizeExt;
use smearor_commons_i18n::WidgetI18nExt;
use smearor_commons_layout::LayoutItem;
use smearor_commons_layout::LayoutStrategy;
use smearor_commons_layout::Seat;
use smearor_commons_layout::View;
use smearor_commons_layout::WorkspaceSize;
use smearor_commons_physics::AngularVelocity;
use smearor_commons_physics::Body;
use smearor_commons_physics::Circle;
use smearor_commons_physics::Collider;
use smearor_commons_physics::Convex;
use smearor_commons_physics::Joint;
use smearor_commons_physics::JointKind;
use smearor_commons_physics::Mass;
use smearor_commons_physics::Mobility;
use smearor_commons_physics::MomentOfInertia;
use smearor_commons_physics::Obb;
use smearor_commons_physics::Velocity;
use smearor_commons_physics::World;
use smearor_commons_timing::FrameRate;
use smearor_rotation_model::AllowedRotations;
use smearor_rotation_model::AnimationKind;
use smearor_rotation_model::RotationMode;
use smearor_wrot_rotation::RotationControlHandler;
use smearor_wrot_rotation::RotationWidget;
use smearor_wrot_rotation::SmearorRotation;
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;
use std::time::Duration;
use std::time::Instant;
use tracing::debug;
use tracing::trace;
use tracing::warn;

glib::wrapper! {
    /// Composite widget stacking a transparent card layer over the consumer's
    /// content. Cards can be moved, rotated and scaled independently; gestures
    /// landing outside a card fall through to the content beneath.
    ///
    /// # Signals
    ///
    /// `card-added` (`Card`), `card-removed` (`Card`), `geometry-changed`
    pub struct FloatingBoard(ObjectSubclass<FloatingBoardImpl>)
        @extends Widget, gtk4::Box,
        @implements Accessible, Buildable, ConstraintTarget, Orientable;
}

/// Minimum live points before the quad transform applies - a single touch
/// stays a plain touch and never moves the card.
const QUAD_MIN_POINTS: usize = 2;

/// Frame-to-frame angle jump (60°) treated as a degenerate finger crossing
/// (~180° flips when points cross the centroid) rather than real rotation.
const QUAD_ANGLE_JUMP: RotationRad = RotationRad::new(std::f64::consts::PI / 3.0);

/// How long a tracked touch may stay silent before it counts as dead - its
/// `TouchEnd` was routed to a claiming gesture or lost on the wire. Real
/// resting fingers still produce sensor jitter, so they never go silent.
const QUAD_STALE: Duration = Duration::from_millis(1500);

/// Zoom factor applied per click of the corner `+` button (`-` uses
/// its reciprocal).
const VIEW_BUTTON_ZOOM_STEP: ViewScaleFactor = ViewScaleFactor::new(1.25);

/// `goto_card` frames the card's footprint grown by this factor, so
/// the card lands slightly inset instead of filling the screen.
const GOTO_CARD_PADDING: ViewScaleFactor = ViewScaleFactor::new(1.5);

/// Segments sampling the dome's half-arc for a `Semicircle` collider
/// - 9 vertices, strictly convex.
const SIM_DOME_ARC_SEGMENTS: SegmentCount = SegmentCount::new(8);

/// Segments approximating the `Annulus` outer ring - the collider is
/// the ring's convex hull; the hole is not modeled.
const SIM_RING_SEGMENTS: SegmentCount = SegmentCount::new(24);

/// Distance between two slot anchors below which a cycle-closing
/// `couple` counts as consistent (workspace pixels).
const COUPLE_COINCIDENCE: Pixels = Pixels::new(2.0);

/// Normal misalignment below which a cycle-closing `couple` counts as
/// antiparallel (~15 degrees).
const COUPLE_ALIGNMENT: RotationRad = RotationRad::new(0.26);

/// Footprint overlap (px per axis) that counts as a real member
/// collision during `couple` - edge-touching cards stay legal.
const COUPLE_OVERLAP_EPSILON: f64 = 1.0;

/// How fast (workspace px/s) a linked component follows a dragged
/// member: the compliance of the link. Slow pulls stay under the cap -
/// the group tracks 1:1, unbounded. Faster pulls outrun the formation,
/// the slot pair stretches, and `tear_off_radius` rips it.
/// Pointer-velocity samples closer together than this are folded into
/// the next sample instead of feeding `sim_velocity`: event-time
/// quantization (coalesced touch events, sub-ms bursts) would
/// otherwise turn a pixel of jitter into a phantom fling.
const SIM_MIN_SAMPLE_DT: f64 = 0.002;

const COUPLE_FOLLOW_SPEED: f64 = 2400.0;

/// Acceleration bound of the compliant follow (px/s^2): the formation
/// speeds up toward the drag's pace at this rate, not at a speed cap.
/// A smoothly ramped-up drag is tracked at any speed - the slot pair
/// stays closed - while a sudden yank outruns the follow, opens the
/// stretch and rips the link at `tear_off_radius`. The distance metric
/// stays the same; the bounded acceleration makes it rate-sensitive.
const COUPLE_FOLLOW_ACCEL: f64 = 48000.0;
/// Hard ceiling on the follow speed the acceleration bound may build
/// up to - stability bound, not a tear threshold.
const COUPLE_FOLLOW_MAX_SPEED: f64 = 12000.0;
/// Tear slack per unit of formation momentum (s): the effective tear
/// radius grows with how fast the group actually travels -
/// `radius + momentum * GAIN`. A settled pull at speed is hard to rip
/// (the group is up to pace), a yank against a resting group rips at
/// the base radius - "the more you pull, the more force it takes".
const TEAR_SLACK_GAIN: f64 = 0.03;
/// Tear window: ripping is decided at the start of a drag - once the
/// formation has been underway this long, the links are committed and
/// no stretch releases them (a fresh grab opens a fresh window).
const TEAR_LOCK_AFTER: Duration = Duration::from_millis(1000);

/// Approach speed per unit gap of the magnetic attraction (1/s): the
/// servo drives the candidate body's slot-point velocity toward
/// `gap * FREQ` - proportional pull-in that eases to a stop at
/// coincidence instead of slamming into the dragged card.
const SNAP_ATTRACTION_FREQ: f64 = 7.0;

/// Approach speed cap (px/s) of the magnetic attraction - bounds how
/// hard the target can arrive, keeping contact bounces small.
const SNAP_ATTRACTION_MAX_SPEED: f64 = 260.0;

/// Fraction of the velocity error the servo corrects per tick - below
/// full correction stays stable across tick rates.
const SNAP_SERVO_GAIN: f64 = 0.4;

/// Dead zone (px) around coincidence: inside it the contact solver,
/// not the magnet, holds the pair - avoids the attraction fighting
/// the contact response into jitter.
const SNAP_ATTRACTION_DEAD_ZONE: f64 = 3.0;

/// Angular servo of the magnetic attraction (1/s): desired angular
/// velocity proportional to the normal misalignment, so the target
/// card *turns* into dock orientation while it approaches.
const SNAP_ATTRACTION_ANG_FREQ: f64 = 6.0;

/// Angular approach cap (rad/s) of the magnetic attraction.
const SNAP_ATTRACTION_MAX_OMEGA: f64 = 6.0;

/// Fraction of the orientation error the dragged card corrects per
/// update inside `orientation_radius` - an eased alignment instead of
/// a hard rotation snap.
const SNAP_ALIGN_GAIN: f64 = 0.5;

/// Per-update ease of a free target's pose toward the dock when the
/// simulation is off - the kinematic counterpart of the attraction
/// servo.
const SNAP_KINEMATIC_PULL: f64 = 0.12;

/// How far the magnetic field reaches, as a multiple of
/// `SnapConfig::radius`: attraction engages before the cards touch so
/// an angled approach does not bump the target away first.
const SNAP_FIELD_RATIO: f64 = 2.5;

/// Grace period for a released pull-in: after the gesture ends the
/// dock servo keeps the candidate alive this long to finish the
/// physical seat - never seating (obstacle between the slots, the
/// card flung away on release) drops the pair unlinked.
const SNAP_PULL_TIMEOUT: Duration = Duration::from_millis(1500);

/// Velocity servo of the permanent link constraint (1/s): desired
/// closing speed proportional to the anchor gap. Linked cards behave
/// like one rigid body - each anchor chases its partner.
const LINK_CONSTRAINT_FREQ: f64 = 10.0;

/// Follow cap (px/s) of the link constraint: the same ceiling as
/// `COUPLE_FOLLOW_SPEED`, so a fast yank stretches the link
/// elastically until `tear_off_radius` rips it - identical tear
/// semantics with and without the simulation.
const LINK_CONSTRAINT_MAX_SPEED: f64 = COUPLE_FOLLOW_SPEED;

/// Impulse gain of the link constraint - a velocity servo, so it
/// converges without overshoot instead of pushing past coincidence.
const LINK_CONSTRAINT_GAIN: f64 = 0.5;

/// Angular servo of the link constraint (1/s) and its cap (rad/s):
/// desired angular velocity proportional to the normal misalignment,
/// locking the relative rotation of the pair - a slot anchor plus an
/// antiparallel normal is a rigid joint in 2D.
const LINK_CONSTRAINT_ANG_FREQ: f64 = 8.0;
const LINK_CONSTRAINT_MAX_OMEGA: f64 = 8.0;

/// Anchor distance (px) below which the link constraint stops
/// pulling - the servo collapses to pure damping there, so the joint
/// comes to rest instead of jittering against the contact solver.
const LINK_CONSTRAINT_DEAD_ZONE: f64 = 0.3;

/// Normal misalignment (rad) below which the angular servo damps
/// residual spin instead of correcting - the joint rests aligned.
const LINK_CONSTRAINT_ANG_DEAD_ZONE: f64 = 0.02;

/// The embedded-dialog contract probed by
/// [`FloatingBoard::add_dialog_card`]: a `show-header` property is
/// switched off (the card's title bar replaces the picker's header),
/// and `activated`/`cancelled` signals close the card. Probed
/// dynamically via `has_property`/`SignalId::parse_name`, so any
/// widget matching the contract can act as dialog card content -
/// floating-board does not depend on the concrete dialog widgets.
mod dialog_card_contract {
    /// Property switching off the content widget's own header chrome
    /// when it embeds into a card that provides a title bar.
    pub const SHOW_HEADER: &str = "show-header";
    /// Signals resolving (`"activated"`) respectively dismissing
    /// (`"cancelled"`) the dialog - the card closes when it emits one.
    pub const SIGNALS: [&str; 2] = ["activated", "cancelled"];
}

/// Wraps an angle into the shortest-arc range `(-PI, PI]` - used for
/// the rigid link transform's rotation delta.
fn signed_arc(angle: RotationRad) -> RotationRad {
    RotationRad::new((angle.as_f64() + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI)
}

/// Rotates `vector` by `angle` (the same convention
/// `Vec2::from_polar` uses: CCW from +x).
fn rotate_vec(vector: Vec2<Pixels>, angle: RotationRad) -> Vec2<Pixels> {
    let (sin, cos) = angle.sin_cos();
    Vec2::new(cos * vector.x - sin * vector.y, sin * vector.x + cos * vector.y)
}

/// The four corners of `bounds` starting top-left, running visually
/// clockwise - used as the rectangle's edge list.
fn rect_vertices(bounds: &Rect<Pixels>) -> [Vec2<Pixels>; 4] {
    let center = bounds.center();
    let half = Vec2::new(bounds.width() / 2.0, bounds.height() / 2.0);
    [
        center - half,
        center + Vec2::new(half.x, -half.y),
        center + half,
        center + Vec2::new(-half.x, half.y),
    ]
}

/// Draws one free-slot marker at `point` (widget coordinates): an open
/// ring for a coupleable anchor, a filled disc with halo for the
/// active snap pair.
/// Convex hull of `points` - Andrew's monotone chain, used for the
/// group silhouette outline in the slot overlay.
fn convex_hull(points: &[Vec2<Pixels>]) -> Vec<Vec2<Pixels>> {
    let mut points = points.to_vec();
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |origin: Vec2<Pixels>, a: Vec2<Pixels>, b: Vec2<Pixels>| (a - origin).x * (b - origin).y - (a - origin).y * (b - origin).x;
    let mut hull: Vec<Vec2<Pixels>> = Vec::with_capacity(points.len() * 2);
    for &point in points.iter() {
        while hull.len() >= 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0 {
            hull.pop();
        }
        hull.push(point);
    }
    let lower = hull.len();
    for &point in points.iter().rev().skip(1) {
        while hull.len() > lower && cross(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0 {
            hull.pop();
        }
        hull.push(point);
    }
    hull.pop();
    hull
}

fn draw_slot_marker(context: &gtk4::cairo::Context, point: Vec2<Pixels>, accent: gtk4::gdk::RGBA, paired: bool) {
    let (x, y) = (point.x, point.y);
    let (red, green, blue) = (f64::from(accent.red()), f64::from(accent.green()), f64::from(accent.blue()));
    match paired {
        true => {
            context.arc(x, y, 6.0, 0.0, std::f64::consts::TAU);
            context.set_source_rgba(red, green, blue, 0.95);
            let _ = context.fill();
            context.arc(x, y, 10.0, 0.0, std::f64::consts::TAU);
            context.set_source_rgba(red, green, blue, 0.35);
            let _ = context.stroke();
        }
        false => {
            context.arc(x, y, 4.0, 0.0, std::f64::consts::TAU);
            context.set_source_rgba(red, green, blue, 0.9);
            let _ = context.stroke();
        }
    }
}

/// Separating-axis overlap of two convex world-space polygons. Edge
/// contact is not an overlap: a touching pair reads a zero projection
/// gap on the touching edge's axis, only a gap beyond
/// `COUPLE_OVERLAP_EPSILON` separates - so docked cards pass while real
/// interpenetration rejects.
fn silhouettes_overlap(a: &[Vec2<Pixels>], b: &[Vec2<Pixels>]) -> bool {
    let project = |polygon: &[Vec2<Pixels>], axis: &Vec2<Pixels>| {
        polygon.iter().fold((f64::MAX, f64::MIN), |(min, max), vertex| {
            let projection = axis.dot(vertex);
            (min.min(projection), max.max(projection))
        })
    };
    for polygon in [a, b] {
        for index in 0..polygon.len() {
            let axis = (polygon[(index + 1) % polygon.len()] - polygon[index]).perpendicular();
            if axis.magnitude().as_f64() <= f64::EPSILON {
                continue;
            }
            let (a_min, a_max) = project(a, &axis);
            let (b_min, b_max) = project(b, &axis);
            if a_max <= b_min + COUPLE_OVERLAP_EPSILON || b_max <= a_min + COUPLE_OVERLAP_EPSILON {
                return false;
            }
        }
    }
    true
}

/// Midpoint plus outward normal of the `index`-th polygon edge. The
/// normal is oriented by the midpoint (center-origin lists), so any
/// winding works.
fn polygon_edge_anchor(vertices: &[Vec2<Pixels>], index: usize) -> Option<(Vec2<Pixels>, RotationRad)> {
    if vertices.len() < 2 {
        return None;
    }
    let from = *vertices.get(index % vertices.len())?;
    let to = vertices[(index + 1) % vertices.len()];
    let midpoint = (from + to) / 2.0;
    let direction = to - from;
    let mut normal = Vec2::new(direction.y, -direction.x);
    if normal.dot::<f64>(&midpoint) < 0.0 {
        normal = -normal;
    }
    Some((midpoint, RotationRad::new(normal.y.atan2(normal.x))))
}

/// First polygon edge a ray from the center along `angle` hits -
/// anchor point plus that edge's outward normal.
fn ray_hit_polygon(vertices: &[Vec2<Pixels>], angle: RotationRad) -> Option<(Vec2<Pixels>, RotationRad)> {
    let ray = Segment::new(Vec2::ZERO, Vec2::from_polar(1e6, angle));
    let mut best: Option<(f64, Vec2<Pixels>, RotationRad)> = None;
    for index in 0..vertices.len() {
        let from = vertices[index];
        let to = vertices[(index + 1) % vertices.len()];
        let Some(hit) = ray.intersection(&Segment::new(from, to)) else {
            continue;
        };
        let distance = hit.distance_f64(&Vec2::ZERO);
        if distance <= 1e-9 || best.is_some_and(|(best_distance, _, _)| distance >= best_distance) {
            continue;
        }
        let direction = to - from;
        let mut normal = Vec2::new(direction.y, -direction.x);
        if normal.dot::<f64>(&hit) < 0.0 {
            normal = -normal;
        }
        best = Some((distance, hit, RotationRad::new(normal.y.atan2(normal.x))));
    }
    best.map(|(_, point, normal)| (point, normal))
}

/// `SlotPlacement::Edge` resolved on `shape`: edge midpoint plus
/// outward normal in the card's unscaled local frame.
fn edge_anchor(shape: &CardShape, bounds: &Rect<Pixels>, index: usize) -> Option<(Vec2<Pixels>, RotationRad)> {
    match shape {
        CardShape::Rectangle => polygon_edge_anchor(&rect_vertices(bounds), index),
        CardShape::Hexagon => polygon_edge_anchor(&Hexagon::inscribed_in(bounds, PolygonOrientation::FlatTop).vertices(), index),
        CardShape::Octagon => polygon_edge_anchor(&Octagon::inscribed_in(bounds, PolygonOrientation::FlatTop).vertices(), index),
        CardShape::Semicircle => match index {
            // The flat diameter edge: midpoint is the dome's center,
            // the normal points down.
            0 => Some((Semicircle::inscribed_in(bounds).center, RotationRad::QUARTER_TURN)),
            _ => None,
        },
        CardShape::Circle | CardShape::Annulus => None,
    }
}

/// `SlotPlacement::Rim` resolved on `shape`: the silhouette point at
/// `angle` plus the outward normal there.
fn rim_anchor(shape: &CardShape, bounds: &Rect<Pixels>, angle: RotationRad) -> Option<(Vec2<Pixels>, RotationRad)> {
    match shape {
        CardShape::Circle | CardShape::Annulus => {
            let radius = bounds.width().min(bounds.height()) / 2.0;
            Some((Vec2::from_polar(radius, angle), angle))
        }
        CardShape::Semicircle => {
            // Angles anchor on the dome's own center: the upper half is
            // the arc, the lower half maps onto the flat chord.
            let dome = Semicircle::inscribed_in(bounds);
            let (sin, cos) = angle.sin_cos();
            match sin <= 0.0 {
                true => Some((dome.center + Vec2::from_polar(dome.radius, angle), angle)),
                false => Some((Vec2::new(dome.radius * cos, dome.center.y), RotationRad::QUARTER_TURN)),
            }
        }
        CardShape::Rectangle => ray_hit_polygon(&rect_vertices(bounds), angle),
        CardShape::Hexagon => ray_hit_polygon(&Hexagon::inscribed_in(bounds, PolygonOrientation::FlatTop).vertices(), angle),
        CardShape::Octagon => ray_hit_polygon(&Octagon::inscribed_in(bounds, PolygonOrientation::FlatTop).vertices(), angle),
    }
}

/// Local-space vertex ring approximating the dome inscribed in
/// `bounds`: `SIM_DOME_ARC_SEGMENTS + 1` points along the half-arc
/// (the diameter endpoints included), strictly convex.
fn dome_vertices(bounds: &Rect<Pixels>) -> Vec<Vec2<Pixels>> {
    let dome = Semicircle::inscribed_in(bounds);
    (0..=SIM_DOME_ARC_SEGMENTS.as_usize())
        .map(|segment| {
            let angle = std::f64::consts::PI + f64::from(segment as i32) * std::f64::consts::PI / f64::from(SIM_DOME_ARC_SEGMENTS);
            dome.center + Vec2::from_polar(dome.radius, RotationRad::new(angle))
        })
        .collect()
}

/// Local-space vertex ring approximating a circle of `radius`: a
/// regular `SIM_RING_SEGMENTS`-gon, strictly convex.
fn ring_vertices(radius: f64) -> Vec<Vec2<Pixels>> {
    (0..SIM_RING_SEGMENTS.as_usize())
        .map(|segment| {
            Vec2::from_polar(
                radius,
                RotationRad::new(f64::from(segment as i32) * 2.0 * std::f64::consts::PI / f64::from(SIM_RING_SEGMENTS)),
            )
        })
        .collect()
}

/// Denies every sequence a gesture currently tracks (`set_state` is like
/// `set_sequence_state(.., Denied)` on all handled sequences; the per-sequence
/// variant is deprecated since GTK 4.10). The gesture stops receiving updates
/// and its `end`/`cancel` handlers run.
fn deny_gesture(gesture: &impl IsA<gtk4::Gesture>) {
    gesture.set_state(EventSequenceState::Denied);
}

impl FloatingBoard {
    /// Creates a board over `content`, which becomes the bottom layer inside
    /// the board's internal overlay.
    pub fn new(content: &impl IsA<Widget>) -> Self {
        ensure_default_css();
        let board: Self = glib::Object::builder().build();
        board.set_content(content);
        board
    }

    /// Replaces the bottom layer widget.
    pub fn set_content(&self, content: &impl IsA<Widget>) {
        if let Some(overlay) = self.overlay() {
            overlay.set_child(Some(content));
        }
    }

    /// The current bottom layer widget.
    pub fn content(&self) -> Option<Widget> {
        self.overlay().and_then(|overlay| overlay.child())
    }

    /// The internal `GtkOverlay`, exposed for edge cases. Consumers should not
    /// need this for regular card management.
    pub fn overlay(&self) -> Option<Overlay> {
        self.imp().overlay.get().cloned()
    }

    /// Adds a card with an auto-generated `card-N` id and returns its id.
    pub fn add_card(&self, content: &impl IsA<Widget>, config: CardConfig) -> CardId {
        loop {
            let sequence = self.imp().sequence.get().incremented();
            let id = CardId::new(format!("card-{sequence}"));
            match self.add_card_with_id(id.clone(), content, config.clone()) {
                Ok(id) => return id,
                Err(BoardError::DuplicateCard(_)) => continue,
                Err(_) => return id,
            }
        }
    }

    /// Adds a card with a caller-chosen semantic id (e.g. `"controls"`).
    ///
    /// The id stays stable in persisted layouts, so consumers can restore
    /// geometry per semantic key.
    pub fn add_card_with_id(&self, id: impl Into<CardId>, content: &impl IsA<Widget>, config: CardConfig) -> Result<CardId, BoardError> {
        let id = id.into();
        if self.imp().cards.borrow().contains_key(&id) {
            return Err(BoardError::DuplicateCard(id));
        }
        let Some(layer) = self.card_layer() else {
            return Err(BoardError::UnknownCard(id));
        };

        let card = Card::build(&id, content.upcast_ref(), self, &config);
        let rotation_widget = RotationWidget::new(SmearorRotation::DEG_0)
            // Rotation comes from the board's own quad transform gesture;
            // smearor's built-in rotate gesture stays off.
            .with_gesture_rotation_enabled(false)
            // The card is nested inside the board's `Fixed` layer - the
            // surface-global input-region clamp would kill input for the
            // rest of the window (`smearor-wrot-rotation` >= 0.2.1).
            .with_input_region_enabled(false)
            // Allocate the card its natural size at any angle - the legacy
            // inverse-solve shrinks non-square children near 45°.
            .with_natural_child_size_enabled(true);
        rotation_widget.set_animation_speed(config.animation_speed_ms);
        // `RotationWidget` defaults `animations_enabled` to false -
        // enable its zoom-snap rotation animation unless the session
        // requests reduced motion.
        rotation_widget.set_animations_enabled(gtk4::Settings::default().is_none_or(|settings| settings.is_gtk_enable_animations()));
        rotation_widget.set_child(Some(&card));
        let scaling = ScalingWidget::new(&rotation_widget);
        layer.put(&scaling, 0.0, 0.0);

        let satellites = self.build_satellites(&layer, &card, &scaling, &config);
        let sequence = self.imp().sequence.replace(self.imp().sequence.get().incremented());
        let (initial_position, pending_anchor) = match config.position {
            CardAnchor::Explicit(position) => (position, None),
            anchor => (CardPosition::default(), Some(anchor)),
        };
        let entry = CardEntry {
            card: card.clone(),
            scaling: scaling.clone(),
            rotation_widget: rotation_widget.clone(),
            config: config.clone(),
            position: Cell::new(initial_position),
            rotation: Cell::new(RotationRad::ZERO),
            scale: Cell::new(ScaleFactor::default()),
            pending_anchor: RefCell::new(pending_anchor),
            card_drag: RefCell::new(None),
            drag_start: Cell::new(CardPosition::default()),
            drag_grab: Cell::new(None),
            resize_grab: Cell::new(None),
            resize_scale: Cell::new(ScaleFactor::default()),
            rotate_grab: Cell::new(None),
            rotate_stepped: Cell::new(false),
            quad_touches: RefCell::new(Vec::new()),
            quad_baseline: RefCell::new(None),
            claimed: RefCell::new(HashMap::new()),
            watched: RefCell::new(HashSet::new()),
            sequence,
            seat: Cell::new(config.seat),
            closable: Cell::new(config.closable),
            sticky: Cell::new(config.sticky),
            layout_generation: Cell::new(GenerationCounter::default()),
            glide_target: Cell::new(None),
            satellites: RefCell::new(satellites),
            satellites_generation: Cell::new(GenerationCounter::default()),
            fold_choreo_closing: Cell::new(false),
            fold_animation: RefCell::new(None),
            fold_morph_pending: Cell::new(false),
            fold_generation: Cell::new(GenerationCounter::default()),
            rotation_animation: RefCell::new(None),
            rotation_animation_generation: Cell::new(GenerationCounter::default()),
            fold_render_rotation: Cell::new(Radians::ZERO),
            fold_render_zoom: Cell::new(ViewScaleFactor::ONE),
            tween_render_rotation: Cell::new(Radians::ZERO),
            tween_render_zoom: Cell::new(ViewScaleFactor::ONE),
            render_rotation: Cell::new(Radians::ZERO),
            render_zoom: Cell::new(ViewScaleFactor::ONE),
            unfold_reveal_pending: Cell::new(false),
            body_id: Cell::new(None),
            pose_owners: Cell::new(0),
            sim_synced_position: Cell::new(Vec2::ZERO),
            sim_synced_rotation: Cell::new(RotationRad::ZERO),
            sim_synced_scale: Cell::new(ScaleFactor::default()),
            sim_synced_folded: Cell::new(false),
            sim_synced_size: Cell::new(Vec2::ZERO),
            sim_velocity: Cell::new(Vec2::ZERO),
            sim_dragging: Cell::new(false),
            sim_sample: RefCell::new(None),
            sim_external_velocity: Cell::new(None),
            sim_external_spin: Cell::new(None),
        };
        self.imp().couples.borrow_mut().register_card(id.clone(), config.effective_slots());
        // Conditioned chrome evaluates once at mount - an
        // `in_group`-gated widget on a fresh card hides right away
        // instead of waiting for the first group mutation.
        entry.card.sync_slot_conditions();
        self.imp().cards.borrow_mut().insert(id.clone(), entry);
        if let Some(owner) = &config.closes_with
            && !self.imp().cards.borrow().contains_key(owner)
        {
            warn!(card = %id, owner = %owner, "closes_with references a card that is not on the board yet - the cascade applies once it is");
        }
        // A new body reconciles on the next frame, not after the
        // current rate-limit slot.
        self.imp().sim_limiter.invalidate();

        // Satellite mount reveal (P5.2): an initially-open set emerges
        // from the collapsed seed instead of appearing at once.
        {
            let cards = self.imp().cards.borrow();
            if let Some(entry) = cards.get(&id) {
                let (settings, _) = entry.config.effective_satellites();
                if settings.open && !entry.satellites.borrow().is_empty() {
                    self.begin_satellite_transitions(entry, true, false);
                }
            }
        }

        // Place the stack immediately for explicit anchors; named anchors
        // resolve at the first board allocation.
        if pending_anchor.is_none() {
            let cards = self.imp().cards.borrow();
            if let Some(entry) = cards.get(&id) {
                self.apply_position(entry);
            }
        }

        self.wire_gestures(&id, &card, &scaling, &rotation_widget, &config);
        if config.z_index.is_some() {
            self.restack();
        }

        debug!(card = %id, "card added");
        self.emit_by_name::<()>(BoardSignal::CardAdded.name(), &[&card]);
        Ok(id)
    }

    /// Adds `content` as a *dialog card* - the board's host contract
    /// for in-window dialogs (the smearor-dialog pickers, say).
    ///
    /// Two conventions are probed dynamically, so any widget can play:
    /// a `show-header` property is switched off - the card's own title
    /// bar replaces the picker's - and `activated`/`cancelled`
    /// signals, when the widget emits them, close the card via
    /// [`Self::close_card`] (veto-capable through `card-close-request`,
    /// honoring `CardConfig::close_action`). The card's own chrome
    /// (close button, minimize) doubles as the in-chrome cancel.
    ///
    /// Unlike a modal overlay dialog this is non-modal: the card
    /// neither blocks nor dims its siblings.
    pub fn add_dialog_card(&self, content: &impl IsA<Widget>, config: CardConfig) -> CardId {
        Self::suppress_dialog_header(content);
        let id = self.add_card(content, config);
        self.wire_dialog_card_signals(&id, content);
        id
    }

    /// Adds `content` as a *dialog card* under a caller-chosen
    /// semantic id - the [`Self::add_card_with_id`] counterpart of
    /// [`Self::add_dialog_card`], same `show-header`/`activated`/
    /// `cancelled` contract. Stable ids let consumers reopen a
    /// semantic dialog (a settings picker, say) and refer to it in
    /// persisted layouts.
    pub fn add_dialog_card_with_id(&self, id: impl Into<CardId>, content: &impl IsA<Widget>, config: CardConfig) -> Result<CardId, BoardError> {
        Self::suppress_dialog_header(content);
        let id = self.add_card_with_id(id, content, config)?;
        self.wire_dialog_card_signals(&id, content);
        Ok(id)
    }

    /// The card's own title bar replaces the picker's: a widget
    /// carrying a `show-header` property gets it switched off before
    /// the card is added.
    fn suppress_dialog_header(content: &impl IsA<Widget>) {
        if content.has_property(dialog_card_contract::SHOW_HEADER) {
            content.set_property(dialog_card_contract::SHOW_HEADER, false);
        }
    }

    /// Closes the card via `close_card` when the content emits
    /// `activated`/`cancelled` - probing dynamically so any widget
    /// can play (veto-capable through `card-close-request`).
    fn wire_dialog_card_signals(&self, id: &CardId, content: &impl IsA<Widget>) {
        for signal in dialog_card_contract::SIGNALS {
            let Some((signal_id, detail)) = SignalId::parse_name(signal, content.type_(), true) else {
                continue;
            };
            let board = self.clone();
            let id = id.clone();
            content.connect_closure_id(
                signal_id,
                detail,
                false,
                glib::closure_local!(move |_: Widget| {
                    let _ = board.close_card(&id);
                }),
            );
        }
    }

    /// Performs the card's configured close action: removes it
    /// (`CardCloseAction::Remove`, the default) or hides it
    /// (`CardCloseAction::Hide`) - the programmatic counterpart of the
    /// header's close button, independent of `CardConfig::closable`.
    ///
    /// The `card-close-request` signal gates every close: any handler
    /// returning `true` vetoes it and the card stays untouched.
    pub fn close_card(&self, id: &CardId) -> Result<(), BoardError> {
        let (card, close_action) = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return Err(BoardError::UnknownCard(id.clone()));
            };
            (entry.card.clone(), entry.config.close_action)
        };
        if self.emit_by_name::<bool>(BoardSignal::CardCloseRequest.name(), &[&card]) {
            debug!(card = %id, "card close vetoed");
            return Ok(());
        }
        match close_action {
            CardCloseAction::Remove => self.remove_card(id),
            CardCloseAction::Hide => self.set_card_visible(id, false),
        }
    }

    /// Removes a card from the board.
    ///
    /// Cards owned by `id` (`CardConfig::closes_with`) are removed
    /// first, leaf-first - their `card-removed` signals precede the
    /// owner's. The cascade bypasses the close veto.
    pub fn remove_card(&self, id: &CardId) -> Result<(), BoardError> {
        if !self.imp().cards.borrow().contains_key(id) {
            return Err(BoardError::UnknownCard(id.clone()));
        }
        for owned in self.cards_closing_with(id) {
            let _ = self.remove_card(&owned);
        }
        // Release the card's links while its entry is still live so the
        // decoupled signals and group events see a consistent board.
        let outcome = self.imp().couples.borrow_mut().unregister_card(id);
        for link in &outcome.links {
            for peer in [&link.a.card, &link.b.card] {
                if let Ok(card) = self.card(peer) {
                    card.emit_card_decoupled();
                }
            }
        }
        self.emit_group_events(&outcome.events);
        let entry = self.imp().cards.borrow_mut().remove(id).ok_or_else(|| BoardError::UnknownCard(id.clone()))?;
        if let Some(body_id) = entry.body_id.get() {
            self.imp().sim.borrow_mut().remove(body_id);
        }
        // A snap drag or pull-in referencing the removed card can never
        // finish - drop it so the slot overlay does not linger stale.
        let references_removed = self
            .imp()
            .snap_drag
            .borrow()
            .as_ref()
            .is_some_and(|drag| drag.dragged == *id || drag.peers.contains(id) || drag.candidate.as_ref().is_some_and(|candidate| candidate.card_b == *id));
        if references_removed {
            self.clear_snap_drag();
        }
        if let Some(layer) = self.card_layer() {
            for satellite in entry.satellites.borrow().iter() {
                layer.remove(&satellite.scaling);
            }
            layer.remove(&entry.scaling);
        }
        debug!(card = %id, "card removed");
        self.emit_by_name::<()>(BoardSignal::CardRemoved.name(), &[&entry.card]);
        Ok(())
    }

    /// Looks up a card by id.
    pub fn card(&self, id: &CardId) -> Result<Card, BoardError> {
        self.imp()
            .cards
            .borrow()
            .get(id)
            .map(|entry| entry.card.clone())
            .ok_or_else(|| BoardError::UnknownCard(id.clone()))
    }

    /// All cards currently on the board, ordered by id.
    pub fn cards(&self) -> Vec<Card> {
        self.imp().cards.borrow().values().map(|entry| entry.card.clone()).collect()
    }

    /// Rigidly couples `slot_a` of card `a` to `slot_b` of card `b`.
    ///
    /// Card `a` - its whole group, if it has one - moves so both slot
    /// anchors coincide and their outward normals stand antiparallel;
    /// card `b` is the fixed side and does not move. The first link
    /// between two cards forms a [`CardGroup`] (master = `b`), links
    /// grow groups and two groups merge on contact. Emits `card-coupled`
    /// on both endpoints plus `group-formed`/`group-merged` as needed.
    ///
    /// A link between already-connected cards is only accepted when the
    /// slots already coincide - the cycle-closing edge - otherwise it is
    /// rejected as [`CoupleError::CycleConflict`].
    pub fn couple(&self, a: &CardId, slot_a: impl Into<SlotIndex>, b: &CardId, slot_b: impl Into<SlotIndex>) -> Result<LinkId, CoupleError> {
        self.couple_kind(a, slot_a, b, slot_b, LinkKind::Rigid)
    }

    /// Couples with an explicit [`LinkKind`]: `Rigid`/`Slide`/`Hinge`
    /// dock anchors coincident (`Elastic` keeps its spring
    /// `rest_length`), with the sim on non-`Rigid` kinds hand the
    /// constraint to a physics `Joint` - see `sim_sync_joints`.
    pub fn couple_kind(
        &self,
        a: &CardId,
        slot_a: impl Into<SlotIndex>,
        b: &CardId,
        slot_b: impl Into<SlotIndex>,
        kind: LinkKind,
    ) -> Result<LinkId, CoupleError> {
        let (slot_a, slot_b) = (slot_a.into(), slot_b.into());
        if a == b {
            return Err(CoupleError::SelfLink(a.clone()));
        }
        let (sticky_a, sticky_b) = {
            let cards = self.imp().cards.borrow();
            let sticky_a = cards
                .get(a)
                .map(|entry| entry.sticky.get())
                .ok_or_else(|| CoupleError::UnknownCard(a.clone()))?;
            let sticky_b = cards
                .get(b)
                .map(|entry| entry.sticky.get())
                .ok_or_else(|| CoupleError::UnknownCard(b.clone()))?;
            (sticky_a, sticky_b)
        };
        if sticky_a != sticky_b {
            return Err(CoupleError::MixedSticky(a.clone(), b.clone()));
        }
        if self.imp().couples.borrow().component_of(a).contains(b) {
            // Cycle-closing edge: consistent only when the slot state
            // already satisfies the kind's constraint - `Rigid`/`Slide`
            // need coincidence + antiparallel normals, `Hinge` drops the
            // normal test (angle free), `Elastic` wants the gap inside
            // `rest_length` tolerance.
            let anchor_a = self.slot_anchor(a, slot_a)?;
            let anchor_b = self.slot_anchor(b, slot_b)?;
            let distance = anchor_a.0.distance_f64(&anchor_b.0);
            let coincident = distance <= COUPLE_COINCIDENCE.as_f64();
            let antiparallel = signed_arc(anchor_b.1 + RotationRad::HALF_TURN - anchor_a.1).as_f64().abs() <= COUPLE_ALIGNMENT.as_f64();
            let consistent = match kind {
                LinkKind::Elastic(..) => (distance - kind.rest_gap().as_f64()).abs() <= COUPLE_COINCIDENCE.as_f64(),
                LinkKind::Hinge => coincident,
                _ => coincident && antiparallel,
            };
            if !consistent {
                return Err(CoupleError::CycleConflict(a.clone(), b.clone()));
            }
        } else {
            self.apply_link_transform(a, slot_a, b, slot_b, kind)?;
        }
        let outcome = self.imp().couples.borrow_mut().couple(a, slot_a, b, slot_b, kind)?;
        for card_id in [a, b] {
            if let Ok(card) = self.card(card_id) {
                card.emit_card_coupled();
            }
        }
        self.emit_group_events(&outcome.events);
        Ok(outcome.link)
    }

    /// Replaces a card's registered couple slots - e.g. when the
    /// consumer's slot layout follows a dynamic count. Links keep
    /// their slot indices: a replacement shorter than an index a
    /// live link still addresses fails as
    /// [`CoupleError::SlotListTruncated`] (drop the link first, then
    /// retry). Moved anchors apply freely - linked partners keep a
    /// coincidence their slot no longer marks, which rigid group
    /// ops tolerate.
    pub fn set_card_slots(&self, card: &CardId, slots: Vec<SlotConfig>) -> Result<(), CoupleError> {
        if !self.imp().cards.borrow().contains_key(card) {
            return Err(CoupleError::UnknownCard(card.clone()));
        }
        self.imp().couples.borrow_mut().set_slots(card, slots)?;
        self.refresh_slot_conditions([card.clone()]);
        Ok(())
    }

    /// Releases a link. When the endpoints disconnected, the group is
    /// repartitioned and `group-split` fires once per resulting
    /// component; `card-decoupled` fires on both endpoints.
    pub fn decouple(&self, link: LinkId) -> Result<(), CoupleError> {
        let outcome = self.imp().couples.borrow_mut().decouple(link)?;
        for card_id in [outcome.link.a.card.clone(), outcome.link.b.card.clone()] {
            if let Ok(card) = self.card(&card_id) {
                card.emit_card_decoupled();
            }
        }
        self.emit_group_events(&outcome.events);
        Ok(())
    }

    /// All links `card` takes part in, ordered by link id.
    pub fn links(&self, card: &CardId) -> Vec<Link> {
        self.imp().couples.borrow().links_of(card)
    }

    /// The group `card` belongs to.
    pub fn card_group(&self, card: &CardId) -> Option<CardGroupId> {
        self.imp().couples.borrow().group_of(card).map(|group| group.id)
    }

    /// The group with the given id - members and master.
    pub fn group(&self, id: CardGroupId) -> Option<CardGroup> {
        self.imp().couples.borrow().group(id).cloned()
    }

    /// Reassigns a group's master to one of its members - the
    /// explicit arm of the merge-master rule.
    pub fn set_group_master(&self, group: CardGroupId, card: &CardId) -> Result<(), CoupleError> {
        let members = {
            let mut couples = self.imp().couples.borrow_mut();
            couples.set_master(group, card)?;
            couples.group(group).map(|group| group.members.clone()).unwrap_or_default()
        };
        self.refresh_slot_conditions(members);
        Ok(())
    }

    /// Whether the card belongs to a link component of two or more -
    /// the `in_group` context flag for chrome and satellites.
    pub fn card_in_group(&self, card: &CardId) -> bool {
        self.imp().couples.borrow().component_of(card).len() > 1
    }

    /// Whether the card is its group's master - the
    /// `is_group_master` context flag for chrome and satellites.
    pub fn card_is_group_master(&self, card: &CardId) -> bool {
        self.imp().couples.borrow().group_of(card).is_some_and(|group| group.master == *card)
    }

    /// Locks or unlocks a group: a locked component can never tear -
    /// any pull, however hard, keeps every link (`tear_off` still
    /// decides whether the group's links are tearable at all; the
    /// lock simply refuses the release while it holds). Emits
    /// `group-lock-changed` once per member so member chrome can
    /// reflect the new state.
    pub fn set_group_locked(&self, group: CardGroupId, locked: bool) -> Result<(), CoupleError> {
        let members = {
            let mut couples = self.imp().couples.borrow_mut();
            couples.set_locked(group, locked)?;
            couples.group(group).map(|group| group.members.clone()).unwrap_or_default()
        };
        {
            let cards = self.imp().cards.borrow();
            for member in &members {
                if let Some(entry) = cards.get(member) {
                    self.emit_by_name::<()>(BoardSignal::GroupLockChanged.name(), &[&entry.card]);
                }
            }
        }
        self.refresh_slot_conditions(members);
        Ok(())
    }

    /// Whether the card's group is locked - the `is_group_locked`
    /// context flag for chrome and satellites. `false` without a group.
    pub fn card_is_group_locked(&self, card: &CardId) -> bool {
        self.imp().couples.borrow().group_locked(card)
    }

    /// World-space anchor of `slot` on `card`: the point on the
    /// silhouette plus its outward normal direction. The basis of the
    /// rigid link transform and of slot visualizations.
    pub fn slot_anchor(&self, card: &CardId, slot: impl Into<SlotIndex>) -> Result<(Vec2<Pixels>, RotationRad), CoupleError> {
        let slot = slot.into();
        let cards = self.imp().cards.borrow();
        let entry = cards.get(card).ok_or_else(|| CoupleError::UnknownCard(card.clone()))?;
        let (offset, normal) = self.slot_local_geometry(card, entry, slot)?;
        let rotation = entry.rotation.get();
        let anchor = Vec2::from(entry.position.get()) + rotate_vec(offset * entry.scale.get().value(), rotation);
        Ok((anchor, (rotation + normal).normalized()))
    }

    /// Moves card `a`'s connected component so its slot anchor satisfies
    /// the link kind's seat against `b`'s - coincident with antiparallel
    /// normals for `Rigid`/`Slide`/`Hinge`, pushed `rest_length` out
    /// along `b`'s outward normal for `Elastic` - then verifies no
    /// member of the moved set overlaps the anchored side.
    fn apply_link_transform(&self, a: &CardId, slot_a: SlotIndex, b: &CardId, slot_b: SlotIndex, kind: LinkKind) -> Result<(), CoupleError> {
        let anchor_a = self.slot_anchor(a, slot_a)?;
        let anchor_b = self.slot_anchor(b, slot_b)?;
        let theta = signed_arc(anchor_b.1 + RotationRad::HALF_TURN - anchor_a.1);
        // `Elastic` seats the anchor pair at its spring rest gap: the
        // anchor sits `rest_length` beyond `b`'s slot along its outward
        // normal instead of coincident.
        let seat = anchor_b.0 + Vec2::from_polar(kind.rest_gap().as_f64(), anchor_b.1);
        let moving = self.imp().couples.borrow().component_of(a);
        let anchored = self.imp().couples.borrow().component_of(b);
        let mut targets: Vec<(CardId, CardGeometry)> = Vec::with_capacity(moving.len());
        {
            let cards = self.imp().cards.borrow();
            for member in &moving {
                let Some(entry) = cards.get(member) else {
                    return Err(CoupleError::UnknownCard(member.clone()));
                };
                let geometry = self.entry_geometry(entry);
                let moved = CardGeometry {
                    position: CardPosition::from(seat + rotate_vec(Vec2::from(geometry.position) - anchor_a.0, theta)),
                    rotation: Rotation::quantized((geometry.rotation.to_rotation_rad() + theta).normalized()),
                    scale: geometry.scale,
                };
                let outline = self.couple_outline(entry, &moved);
                for other in &anchored {
                    let Some(other_entry) = cards.get(other) else {
                        continue;
                    };
                    if silhouettes_overlap(&outline, &self.couple_outline(other_entry, &self.entry_geometry(other_entry))) {
                        return Err(CoupleError::MergeOverlap(member.clone(), other.clone()));
                    }
                }
                targets.push((member.clone(), moved));
            }
        }
        for (member, geometry) in &targets {
            self.set_card_geometry(member, geometry);
            if let Ok(card) = self.card(member) {
                card.emit_card_moved();
            }
        }
        Ok(())
    }

    /// World-space silhouette outline of `entry` under a hypothetical
    /// `geometry` - the merge-overlap test shape. A polygon, not a
    /// rect: bounding boxes of slanted docks overlap heavily although
    /// the silhouettes only touch edge to edge.
    fn couple_outline(&self, entry: &CardEntry, geometry: &CardGeometry) -> Vec<Vec2<Pixels>> {
        let scale = geometry.scale.value();
        let rotation = geometry.rotation.to_rotation_rad();
        let position = Vec2::from(geometry.position);
        self.silhouette_vertices(entry)
            .into_iter()
            .map(|vertex| position + rotate_vec(vertex * scale, rotation))
            .collect()
    }

    /// The slot's anchor in the card's unscaled local frame (center
    /// origin): placement resolved against the card's settled silhouette.
    fn slot_local_geometry(&self, card: &CardId, entry: &CardEntry, slot: SlotIndex) -> Result<(Vec2<Pixels>, RotationRad), CoupleError> {
        // Registered slots (the config's `effective_slots` resolved at
        // `add_card`) are authoritative - the graph rejects unknown
        // indices at `couple` already.
        let config = self
            .imp()
            .couples
            .borrow()
            .slots(card)
            .get(slot.get())
            .copied()
            .ok_or_else(|| CoupleError::UnknownSlot { card: card.clone(), slot })?;
        // Anchors live on the *visible* silhouette: the live measured
        // size follows the fold morph, so a (un)folding card's slots
        // slide with its rendered edge instead of teleporting to the
        // settled footprint and yanking linked partners across. The
        // morph's transitional measure can spike degenerate or
        // oversized values - `live_measure` pins them to the morph's
        // own start->end span.
        let (_, size) = self.live_measure(entry);
        let bounds = Rect::centered(
            Vec2::ZERO,
            match size.x > 0.0 && size.y > 0.0 {
                true => size,
                false => self.sim_settled_size(entry),
            },
        );
        match config.placement {
            SlotPlacement::Explicit { offset, normal } => Ok((offset, normal)),
            SlotPlacement::Rim(angle) => {
                rim_anchor(&entry.config.shape, &bounds, angle).ok_or_else(|| CoupleError::UnsupportedPlacement { card: card.clone(), slot })
            }
            SlotPlacement::Edge(index) => {
                edge_anchor(&entry.config.shape, &bounds, index.into()).ok_or_else(|| CoupleError::UnsupportedPlacement { card: card.clone(), slot })
            }
        }
    }

    /// Maps graph events onto the board's `group-*` signals, each
    /// The cards a scoped op fans out to: the card's whole component
    /// when the scope resolves to `Group` and the card is linked,
    /// otherwise just the card itself.
    fn scoped_members(&self, id: &CardId, scope: OpScope) -> Vec<CardId> {
        match scope {
            OpScope::Group => self.imp().couples.borrow().component_of(id).into_iter().collect(),
            OpScope::Member => vec![id.clone()],
        }
    }

    /// Position centroid of the given members - the pivot group
    /// rotations and scales orbit around.
    fn component_centroid(&self, members: &[CardId], cards: &std::cell::Ref<'_, std::collections::BTreeMap<CardId, CardEntry>>) -> Option<Vec2<Pixels>> {
        let mut centroid = Vec2::ZERO;
        let mut count = 0usize;
        for member in members {
            if let Some(entry) = cards.get(member) {
                centroid += Vec2::from(entry.position.get());
                count += 1;
            }
        }
        (count > 0).then(|| centroid / count as f64)
    }

    /// Rotates the card's whole component around its centroid by the
    /// delta to `target` - the `Group` arm of `rotate_scope`: every
    /// member orbits the pivot and turns by the same delta, so the
    /// rigid formation keeps its slot anchors coincident (the link
    /// constraint sees no gap to fight). `animated` glides the
    /// geometry on the frame clock; otherwise it applies instantly.
    /// Returns `false` when the op does not fan out so callers fall
    /// back to the single-card path.
    fn rotate_component(&self, id: &CardId, target: RotationRad, animated: bool) -> bool {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return false;
        };
        if entry.config.couple_ops.rotate_scope != OpScope::Group {
            return false;
        }
        let members: Vec<CardId> = self.imp().couples.borrow().component_of(id).into_iter().collect();
        if members.len() < 2 {
            return false;
        }
        let delta = signed_arc(target - entry.rotation.get());
        if delta.as_f64().abs() <= f64::EPSILON {
            return true;
        }
        let Some(centroid) = self.component_centroid(&members, &cards) else {
            return false;
        };
        let targets: Vec<(CardId, CardGeometry)> = members
            .iter()
            .filter_map(|member| {
                let member_entry = cards.get(member)?;
                let rel = Vec2::from(member_entry.position.get()) - centroid;
                Some((
                    member.clone(),
                    CardGeometry {
                        position: CardPosition::from(centroid + rel.rotated(delta)),
                        rotation: Rotation::quantized(member_entry.rotation.get() + delta),
                        scale: member_entry.scale.get(),
                    },
                ))
            })
            .collect();
        drop(cards);
        for (member, geometry) in targets {
            match animated {
                true => {
                    let _ = self.glide_card_geometry(&member, geometry);
                }
                false => self.set_card_geometry(&member, &geometry),
            }
        }
        true
    }

    /// Scales the card's whole component around its centroid - the
    /// `Group` arm of `scale_scope`: every member grows by the same
    /// ratio (clamped to its own `scale_limits`) and orbits the pivot
    /// by that ratio. Returns `false` without a group to fan out to.
    fn scale_component(&self, id: &CardId, scale: ScaleFactor) -> bool {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return false;
        };
        if entry.config.couple_ops.scale_scope != OpScope::Group {
            return false;
        }
        let members: Vec<CardId> = self.imp().couples.borrow().component_of(id).into_iter().collect();
        if members.len() < 2 {
            return false;
        }
        let target = scale.clamped(&entry.config.scale_limits);
        let ratio = target.value() / entry.scale.get().value();
        let Some(centroid) = self.component_centroid(&members, &cards) else {
            return false;
        };
        let updates: Vec<(CardId, CardPosition, ScaleFactor)> = members
            .iter()
            .filter_map(|member| {
                let member_entry = cards.get(member)?;
                let member_scale = ScaleFactor::new(member_entry.scale.get().value() * ratio).clamped(&member_entry.config.scale_limits);
                let rel = Vec2::from(member_entry.position.get()) - centroid;
                Some((member.clone(), CardPosition::from(centroid + rel * ratio), member_scale))
            })
            .collect();
        drop(cards);
        for (member, position, member_scale) in updates {
            let card = {
                let cards = self.imp().cards.borrow();
                let Some(member_entry) = cards.get(&member) else {
                    continue;
                };
                member_entry.position.set(position);
                member_entry.scale.set(member_scale);
                member_entry.scaling.set_scale(member_scale.value() * self.card_view_zoom(member_entry));
                self.apply_position(member_entry);
                self.clamp_entry(member_entry);
                member_entry.card.clone()
            };
            card.emit_card_scaled();
        }
        self.emit_geometry_changed();
        true
    }

    /// carrying the affected group's master card.
    fn emit_group_events(&self, events: &[GroupEvent]) {
        for event in events {
            let (signal, master) = match event {
                GroupEvent::Formed(group_id) => (BoardSignal::GroupFormed, self.group(*group_id).map(|group| group.master)),
                GroupEvent::Merged(group_id) => (BoardSignal::GroupMerged, self.group(*group_id).map(|group| group.master)),
                GroupEvent::Split { master, .. } => (BoardSignal::GroupSplit, Some(master.clone())),
            };
            let Some(master) = master else {
                continue;
            };
            if let Ok(card) = self.card(&master) {
                self.emit_by_name::<()>(signal.name(), &[&card]);
            }
            // Group membership/master changed - conditioned chrome and
            // satellites re-evaluate their `SlotCondition` gates.
            let members = match event {
                GroupEvent::Formed(group_id) | GroupEvent::Merged(group_id) => self.imp().couples.borrow().group(*group_id).map(|group| group.members.clone()),
                GroupEvent::Split { master, .. } => Some(self.imp().couples.borrow().component_of(master).into_iter().collect()),
            };
            if let Some(members) = members {
                self.refresh_slot_conditions(members);
            }
        }
    }

    /// Re-evaluates `ChromeSlot::condition`/`SatelliteConfig::condition`
    /// gates on `members`: chrome widgets toggle `visible`, satellites
    /// re-sync their layout (an unsatisfied satellite drops out of the
    /// resolved set).
    fn refresh_slot_conditions(&self, members: impl IntoIterator<Item = CardId>) {
        let cards = self.imp().cards.borrow();
        for id in members {
            let Some(entry) = cards.get(&id) else {
                continue;
            };
            entry.card.sync_slot_conditions();
            self.sync_satellites(entry);
        }
    }

    /// The card's slots that do not take part in a link - the
    /// coupleable anchors a snap drag can grab.
    fn free_slots(&self, id: &CardId) -> Vec<(SlotIndex, SlotConfig)> {
        let couples = self.imp().couples.borrow();
        couples
            .slots(id)
            .iter()
            .enumerate()
            .filter(|(index, _)| !couples.slot_occupied(id, SlotIndex::new(*index)))
            .map(|(index, slot)| (SlotIndex::new(index), *slot))
            .collect()
    }

    /// Magnetic-snap handling for an in-flight card drag.
    ///
    /// A linked card tracks the pointer while its component follows at
    /// a bounded speed (compliant link): slow drags move the group 1:1,
    /// a pull that outruns the follow stretches the slot pair, and a
    /// stretch past `tear_off_radius` releases every link (deferred to
    /// `torn_links` - `decouple` mutates the graph and emits signals).
    /// Free cards search for the nearest free slot pair inside
    /// `SnapConfig::radius` and pull toward it - translation first, the
    /// orientation snap once inside `orientation_radius`.
    fn update_snap_drag(
        &self,
        id: &CardId,
        entry: &CardEntry,
        _gesture: &GestureDrag,
        position: &mut CardPosition,
        rotation_delta: &mut RotationRad,
        torn_links: &mut Vec<LinkId>,
    ) {
        let dt = {
            let mut guard = self.imp().snap_drag.borrow_mut();
            let Some(drag) = guard.as_mut().filter(|drag| drag.dragged == *id) else {
                return;
            };
            let dt = drag.last.elapsed().as_secs_f64().min(0.1);
            drag.last = Instant::now();
            dt
        };
        let links = self.imp().couples.borrow().links_of(id);
        // `group_locked` is the explicit group flag - it changes move
        // semantics (rigid group, pinned member). `tear_locked` is the
        // drag's own elapsed window - it only closes the tear check:
        // ripping is decided at the start, a formation underway
        // `TEAR_LOCK_AFTER` is committed.
        let (torn, group_locked, tear_locked) = self
            .imp()
            .snap_drag
            .borrow()
            .as_ref()
            .map(|drag| (drag.torn, drag.locked, drag.grabbed.elapsed() >= TEAR_LOCK_AFTER))
            .unwrap_or((false, false, false));
        if !links.is_empty() && !torn {
            let ops = entry.config.couple_ops;
            let pull = Vec2::from(*position) - Vec2::from(entry.position.get());
            // A link is compliant, not rigid: the formation follows
            // the pull at bounded *acceleration* while the card tracks
            // the pointer. A smoothly ramped drag keeps every slot
            // pair closed at any speed - the group moves 1:1 - while a
            // pull that outruns the follow stretches the slot pair,
            // and a stretch beyond `tear_off_radius` rips the card
            // free (deferred to `torn_links` - `decouple` mutates the
            // graph and emits signals). A locked group never tears.
            let member_step = match (ops.move_scope, ops.tear_off) {
                // With the sim on the members stay dynamic and the
                // link constraint carries them - no kinematic step.
                _ if self.sim_config().enabled => Vec2::ZERO,
                // Locked or tear-free: the formation is rigid.
                _ if group_locked && ops.move_scope == OpScope::Group => pull,
                (OpScope::Group, false) => pull,
                (OpScope::Group, true) => {
                    let mut guard = self.imp().snap_drag.borrow_mut();
                    match guard.as_mut().filter(|drag| drag.dragged == *id && dt > f64::EPSILON) {
                        Some(drag) => {
                            // Integrate the follow velocity toward the
                            // pace the pull needs, acceleration-bounded.
                            let needed = pull * (1.0 / dt);
                            let dv = needed - drag.follow_velocity;
                            let allowed = COUPLE_FOLLOW_ACCEL * dt;
                            let dv_magnitude = dv.magnitude().as_f64();
                            drag.follow_velocity += match dv_magnitude > allowed && dv_magnitude > f64::EPSILON {
                                true => dv * (allowed / dv_magnitude),
                                false => dv,
                            };
                            let speed = drag.follow_velocity.magnitude().as_f64();
                            if speed > COUPLE_FOLLOW_MAX_SPEED {
                                drag.follow_velocity = drag.follow_velocity * (COUPLE_FOLLOW_MAX_SPEED / speed);
                            }
                            drag.follow_velocity * dt
                        }
                        None => pull,
                    }
                }
                (OpScope::Member, _) => Vec2::ZERO,
            };
            if member_step.magnitude().as_f64() > 0.0 {
                let component = self.imp().couples.borrow().component_of(id);
                let cards = self.imp().cards.borrow();
                for member in component.iter().filter(|member| *member != id) {
                    if let Some(member_entry) = cards.get(member) {
                        member_entry.position.set(member_entry.position.get().translated(member_step));
                        self.apply_position(member_entry);
                    }
                }
            }
            // `Member` without tear-off is fully rigid: the card itself
            // stays pinned, its links never let it move. A locked group
            // pins the same way - the card can never escape the lock.
            if ops.move_scope == OpScope::Member && (!ops.tear_off || group_locked) {
                *position = entry.position.get();
            }
            // The stretch the pull leaves: the card's slot anchor at
            // the pointer pose versus each partner's anchor after the
            // follow step - beyond the *effective* tear radius the link
            // rips. The radius is momentum-adaptive: it grows with how
            // fast the formation actually travels (kinematic: the
            // integrated `follow_velocity`, sim: the peer bodies' real
            // speed), so a pull worked up to pace survives jitter that
            // would rip a resting group. A locked group's stretch may
            // grow without bound; its links never release. The
            // tear-lock window closes the same check for committed
            // drags.
            if ops.tear_off && !group_locked && !tear_locked {
                let target = Vec2::from(*position);
                let rotation = entry.rotation.get();
                let scale = entry.scale.get().value();
                let cards = self.imp().cards.borrow();
                let sim = self.imp().sim.borrow();
                let momentum = {
                    let guard = self.imp().snap_drag.borrow();
                    match (self.sim_config().enabled, guard.as_ref()) {
                        (true, Some(drag)) => drag
                            .peers
                            .iter()
                            .filter_map(|peer| cards.get(peer).and_then(|entry| entry.body_id.get()))
                            .filter_map(|body_id| sim.body(body_id))
                            .map(|body| body.velocity.magnitude_f64())
                            .fold(0.0, f64::max),
                        (_, Some(drag)) => drag.follow_velocity.magnitude().as_f64(),
                        _ => 0.0,
                    }
                };
                let radius = ops.tear_off_radius.as_f64() + momentum * TEAR_SLACK_GAIN;
                let stretched = links.iter().any(|link| {
                    let (mine, theirs) = match link.a.card == *id {
                        true => (&link.a, &link.b),
                        false => (&link.b, &link.a),
                    };
                    let Some(partner_entry) = cards.get(&theirs.card) else {
                        return false;
                    };
                    let (Ok((offset_mine, normal_mine)), Ok((offset_theirs, _))) = (
                        self.slot_local_geometry(id, entry, mine.slot),
                        self.slot_local_geometry(&theirs.card, partner_entry, theirs.slot),
                    ) else {
                        return false;
                    };
                    let anchor_mine = target + rotate_vec(offset_mine * scale, rotation);
                    let anchor_theirs =
                        Vec2::from(partner_entry.position.get()) + rotate_vec(offset_theirs * partner_entry.scale.get().value(), partner_entry.rotation.get());
                    // Stretch past the link's own seat: `Elastic` keeps a
                    // `rest_length` base gap (tear measures extension past
                    // it), `Slide` only counts the transverse pull (riding
                    // the rail is the link's free DOF, not a tear).
                    let gap = anchor_theirs - anchor_mine;
                    let excess = match link.kind {
                        LinkKind::Elastic(..) => (gap.magnitude().as_f64() - link.kind.rest_gap().as_f64()).max(0.0),
                        LinkKind::Slide => gap.dot::<f64>(&Vec2::from_polar(1.0, (rotation + normal_mine).normalized())).abs(),
                        _ => gap.magnitude().as_f64(),
                    };
                    excess > radius
                });
                if stretched {
                    debug!(card = %id, radius, links = links.len(), "snap drag link stretched past tear radius");
                    if let Some(drag) = self.imp().snap_drag.borrow_mut().as_mut() {
                        drag.torn = true;
                    }
                    torn_links.extend(links.iter().map(|link| link.id));
                }
            }
            self.queue_slot_overlay();
            return;
        }

        let snap = entry.config.couple_ops.snap;
        let candidate = match self
            .snap_candidate(id, entry, position)
            .filter(|candidate| candidate.distance <= snap.radius.as_f64())
        {
            Some(candidate) => Some(candidate),
            // Hysteresis: once engaged, the pair holds until the raw
            // intent leaves the field - a threshold straddling the
            // engage radius would flap the card between its pulled
            // and raw pose every update.
            None => self
                .imp()
                .snap_drag
                .borrow()
                .as_ref()
                .and_then(|drag| drag.candidate.clone())
                .and_then(|engaged| {
                    self.snap_pair_distance(id, entry, position, &engaged)
                        .filter(|distance| *distance <= snap.radius.as_f64() * SNAP_FIELD_RATIO)
                        .map(|distance| SnapCandidate { distance, ..engaged })
                }),
        };
        let mut aligned = false;
        if let Some(candidate) = &candidate
            && let (Ok((offset_a, normal_a)), Ok(anchor_b)) =
                (self.slot_local_geometry(id, entry, candidate.slot_a), self.slot_anchor(&candidate.card_b, candidate.slot_b))
        {
            let rotation = entry.rotation.get();
            let anchor_a = Vec2::from(*position) + rotate_vec(offset_a * entry.scale.get().value(), rotation);
            let normal_a = (rotation + normal_a).normalized();
            // The impulse pull-in (`sim_snap_attraction`) owns the
            // docked approach while the sim runs - the pose tween only
            // serves as the kinematic fallback.
            let pull_in = self.sim_pull_in(entry);
            if candidate.distance <= snap.orientation_radius.as_f64() {
                // Orientation stage: ease toward antiparallel normals
                // (a fraction per update) instead of a hard snap -
                // the card settles into dock orientation.
                let theta = signed_arc(anchor_b.1 + RotationRad::HALF_TURN - normal_a) * SNAP_ALIGN_GAIN;
                if !pull_in {
                    *position = CardPosition::from(anchor_b.0 + rotate_vec(Vec2::from(*position) - anchor_a, theta));
                    *rotation_delta = theta;
                }
                aligned = true;
            } else if !pull_in {
                // Translation stage: close the gap between the slots.
                *position = CardPosition::from(Vec2::from(*position) + (anchor_b.0 - anchor_a));
            }
            self.snap_target_alignment(id, entry, candidate, normal_a);
        }
        if let Some(drag) = self.imp().snap_drag.borrow_mut().as_mut() {
            drag.candidate = candidate.map(|mut candidate| {
                candidate.aligned = aligned;
                candidate
            });
        }
        self.queue_slot_overlay();
    }

    /// The nearest free-slot pair between the dragged card and a card
    /// outside its component, polarity-compatible and sticky-space
    /// matched - `None` without candidates.
    fn snap_candidate(&self, id: &CardId, entry: &CardEntry, position: &CardPosition) -> Option<SnapCandidate> {
        let dragged_free = self.free_slots(id);
        if dragged_free.is_empty() {
            return None;
        }
        let component = self.imp().couples.borrow().component_of(id);
        // After a tear-off the former component stays off-limits for
        // the rest of this drag - re-snapping to the just-ripped group
        // would feel like the move got stuck.
        let torn_peers = match self.imp().snap_drag.borrow().as_ref() {
            Some(drag) if drag.torn && drag.dragged == *id => drag.peers.iter().cloned().collect::<BTreeSet<CardId>>(),
            _ => BTreeSet::new(),
        };
        let cards = self.imp().cards.borrow();
        let rotation = entry.rotation.get();
        let scale = entry.scale.get().value();
        let mut best: Option<SnapCandidate> = None;
        for (slot_a, config_a) in &dragged_free {
            let Ok((offset_a, _)) = self.slot_local_geometry(id, entry, *slot_a) else {
                continue;
            };
            let anchor_a = Vec2::from(*position) + rotate_vec(offset_a * scale, rotation);
            for (other_id, other) in cards.iter() {
                if other_id == id || component.contains(other_id) || torn_peers.contains(other_id) || other.sticky.get() != entry.sticky.get() {
                    continue;
                }
                for (slot_b, config_b) in self.free_slots(other_id) {
                    if !config_a.polarity.accepts(config_b.polarity) {
                        continue;
                    }
                    let Ok((offset_b, _)) = self.slot_local_geometry(other_id, other, slot_b) else {
                        continue;
                    };
                    let anchor_b = Vec2::from(other.position.get()) + rotate_vec(offset_b * other.scale.get().value(), other.rotation.get());
                    let distance = anchor_a.distance_f64(&anchor_b);
                    if best.as_ref().is_none_or(|candidate| distance < candidate.distance) {
                        best = Some(SnapCandidate {
                            slot_a: *slot_a,
                            card_b: other_id.clone(),
                            slot_b,
                            distance,
                            aligned: false,
                        });
                    }
                }
            }
        }
        best
    }

    /// Raw distance of a previously engaged slot pair - `None` once it
    /// stopped being coupleable (slot taken, partner gone, sticky
    /// flip). Keeps the engaged candidate alive through the hysteresis
    /// band between engage radius and field edge.
    fn snap_pair_distance(&self, id: &CardId, entry: &CardEntry, position: &CardPosition, candidate: &SnapCandidate) -> Option<f64> {
        {
            let couples = self.imp().couples.borrow();
            if couples.slot_occupied(id, candidate.slot_a) || couples.slot_occupied(&candidate.card_b, candidate.slot_b) {
                return None;
            }
        }
        let cards = self.imp().cards.borrow();
        let other = cards.get(&candidate.card_b)?;
        if other.sticky.get() != entry.sticky.get() {
            return None;
        }
        let (offset_a, _) = self.slot_local_geometry(id, entry, candidate.slot_a).ok()?;
        let (offset_b, _) = self.slot_local_geometry(&candidate.card_b, other, candidate.slot_b).ok()?;
        let anchor_a = Vec2::from(*position) + rotate_vec(offset_a * entry.scale.get().value(), entry.rotation.get());
        let anchor_b = Vec2::from(other.position.get()) + rotate_vec(offset_b * other.scale.get().value(), other.rotation.get());
        Some(anchor_a.distance_f64(&anchor_b))
    }

    /// Gently turns a free-moving snap *target* into dock alignment
    /// while the dragged card approaches - the kinematic counterpart
    /// of `sim_snap_attraction`, engaged only when the simulation is
    /// off. Singleton, non-sticky targets only: a linked target can
    /// only move coherently with its component, which belongs to the
    /// group ops (P3), not to the drag.
    fn snap_target_alignment(&self, id: &CardId, entry: &CardEntry, candidate: &SnapCandidate, normal_a: RotationRad) {
        if self.sim_config().enabled {
            return;
        }
        if !self.imp().couples.borrow().links_of(&candidate.card_b).is_empty() {
            return;
        }
        let cards = self.imp().cards.borrow();
        let Some(other) = cards.get(&candidate.card_b) else {
            return;
        };
        // `snap_align_target: false` marks the card an immovable
        // anchor - only the dragged card eases into alignment.
        if !other.config.couple_ops.snap_align_target {
            return;
        }
        if other.sticky.get() != entry.sticky.get() || other.card.id() == *id {
            return;
        }
        let Ok((offset_b, normal_b)) = self.slot_local_geometry(&candidate.card_b, other, candidate.slot_b) else {
            return;
        };
        let Ok((offset_a, _)) = self.slot_local_geometry(id, entry, candidate.slot_a) else {
            return;
        };
        let rotation = other.rotation.get();
        let scale = other.scale.get().value();
        let anchor_b = Vec2::from(other.position.get()) + rotate_vec(offset_b * scale, rotation);
        let anchor_a = Vec2::from(entry.position.get()) + rotate_vec(offset_a * entry.scale.get().value(), entry.rotation.get());
        let theta = signed_arc(normal_a + RotationRad::HALF_TURN - (rotation + normal_b).normalized()) * SNAP_KINEMATIC_PULL;
        if theta.as_f64().abs() > f64::EPSILON {
            let rendered = rotation + theta + self.card_view(other).rotation;
            other.rotation_widget.set_rotation(SmearorRotation::from(rendered));
        }
        let gap = anchor_a - anchor_b;
        if gap.magnitude().as_f64() > SNAP_ATTRACTION_DEAD_ZONE {
            other.position.set(other.position.get().translated(gap * SNAP_KINEMATIC_PULL));
            self.apply_position(other);
        }
    }

    /// Every free-slot pair between the dragged card and any other card
    /// that already coincides at release - distance within
    /// `COUPLE_COINCIDENCE`, normals antiparallel within
    /// `COUPLE_ALIGNMENT`, nearest first. A vertex-docked card (the hex
    /// pocket) can mate two links at once; `couple` re-verifies each
    /// pair, so stale entries degrade to rejected instead of corrupt.
    fn snap_commit_pairs(&self, id: &CardId, entry: &CardEntry) -> Vec<(SlotIndex, CardId, SlotIndex, LinkKind)> {
        let dragged_free = self.free_slots(id);
        let cards = self.imp().cards.borrow();
        let rotation = entry.rotation.get();
        let scale = entry.scale.get().value();
        let mut pairs: Vec<(f64, SlotIndex, CardId, SlotIndex, LinkKind)> = Vec::new();
        for (slot_a, config_a) in &dragged_free {
            let Ok((offset_a, normal_a)) = self.slot_local_geometry(id, entry, *slot_a) else {
                continue;
            };
            let anchor_a = Vec2::from(entry.position.get()) + rotate_vec(offset_a * scale, rotation);
            let normal_a = (rotation + normal_a).normalized();
            for (other_id, other) in cards.iter() {
                if other_id == id || other.sticky.get() != entry.sticky.get() {
                    continue;
                }
                for (slot_b, config_b) in self.free_slots(other_id) {
                    if !config_a.polarity.accepts(config_b.polarity) {
                        continue;
                    }
                    let Ok((offset_b, normal_b)) = self.slot_local_geometry(other_id, other, slot_b) else {
                        continue;
                    };
                    let anchor_b = Vec2::from(other.position.get()) + rotate_vec(offset_b * other.scale.get().value(), other.rotation.get());
                    let distance = anchor_a.distance_f64(&anchor_b);
                    let antiparallel = signed_arc((other.rotation.get() + normal_b).normalized() + RotationRad::HALF_TURN - normal_a)
                        .as_f64()
                        .abs();
                    if distance <= COUPLE_COINCIDENCE.as_f64() && antiparallel <= COUPLE_ALIGNMENT.as_f64() {
                        // The link kind comes from the slots' declared
                        // `kind` - only an agreement applies, a
                        // mismatched pair stays `Rigid`.
                        let kind = match config_a.kind == config_b.kind {
                            true => config_a.kind,
                            false => LinkKind::Rigid,
                        };
                        pairs.push((distance, *slot_a, other_id.clone(), slot_b, kind));
                    }
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        pairs
            .into_iter()
            .map(|(_, slot_a, card_b, slot_b, kind)| (slot_a, card_b, slot_b, kind))
            .collect()
    }

    /// The [`LinkKind`] a snap on `slot_a` ↔ `slot_b` forms: the
    /// slots' declared kinds must agree, a mismatch (or unknown slot)
    /// stays `Rigid`.
    fn slot_link_kind(&self, a: &CardId, slot_a: SlotIndex, b: &CardId, slot_b: SlotIndex) -> LinkKind {
        let couples = self.imp().couples.borrow();
        let kind_a = couples.slots(a).get(slot_a.get()).map(|slot| slot.kind);
        let kind_b = couples.slots(b).get(slot_b.get()).map(|slot| slot.kind);
        match (kind_a, kind_b) {
            (Some(kind_a), Some(kind_b)) if kind_a == kind_b => kind_a,
            _ => LinkKind::Rigid,
        }
    }

    /// Redraws the snap overlay (slot markers + ghost pose). Also
    /// keeps its visibility in sync with whether it has content at
    /// all - every state change that could show or hide the markers
    /// funnels through here, and a visible but idle `DrawingArea`
    /// would cost a board-sized cairo node rasterization per frame.
    pub(crate) fn queue_slot_overlay(&self) {
        if let Some(area) = self.imp().slot_overlay.get() {
            // `group_overlay` only styles hulls drawn during an active snap
            // drag - by itself it produces no overlay content.
            let visible = self.imp().snap_drag.borrow().is_some() || self.imp().debug_colliders.get();
            area.set_visible(visible);
            if visible {
                area.queue_draw();
            }
        }
    }

    /// Takes the snap drag state and resyncs the slot overlay. Every
    /// clear path must go through here: a `take()` alone leaves the
    /// `DrawingArea` showing its last rendered frame - neither
    /// `set_visible(false)` nor a repaint happens without the
    /// re-queue.
    fn clear_snap_drag(&self) -> Option<SnapDrag> {
        let drag = self.imp().snap_drag.borrow_mut().take();
        self.queue_slot_overlay();
        drag
    }

    /// Closes the residual anchor gaps of every link in the card's
    /// component: relaxation passes distributing each gap
    /// half-and-half between the pair (the whole step onto the
    /// non-sticky side when one is sticky). Multi-link pockets settle
    /// flush across all their slots at once. The sim's link
    /// constraint does this continuously; with the sim off this runs
    /// once at commit.
    fn snug_component_links(&self, id: &CardId) {
        let links: Vec<Link> = {
            let couples = self.imp().couples.borrow();
            let component = couples.component_of(id);
            couples.links().filter(|link| component.contains(&link.a.card)).cloned().collect()
        };
        if links.is_empty() {
            return;
        }
        let cards = self.imp().cards.borrow();
        let mut moved: BTreeSet<CardId> = BTreeSet::new();
        for _ in 0..6 {
            for link in &links {
                let (Some(entry_a), Some(entry_b)) = (cards.get(&link.a.card), cards.get(&link.b.card)) else {
                    continue;
                };
                let (Ok((offset_a, _)), Ok((offset_b, _))) = (
                    self.slot_local_geometry(&link.a.card, entry_a, link.a.slot),
                    self.slot_local_geometry(&link.b.card, entry_b, link.b.slot),
                ) else {
                    continue;
                };
                let anchor = |entry: &CardEntry, offset: Vec2<Pixels>| {
                    Vec2::from(entry.position.get()) + rotate_vec(offset * entry.scale.get().value(), entry.rotation.get())
                };
                // Relax to the kind's seat gap: `Elastic` links settle
                // at `rest_length` (a compressed spring pushes apart as
                // much as a stretched one pulls), the rest target
                // coincidence.
                let gap = anchor(entry_a, offset_a) - anchor(entry_b, offset_b);
                let distance = gap.magnitude().as_f64();
                if distance <= f64::EPSILON {
                    continue;
                }
                let gap = gap * ((distance - link.kind.rest_gap().as_f64()) / distance);
                if gap.magnitude().as_f64() < 0.1 {
                    continue;
                }
                // Sticky anchors absolutely - the free side closes the
                // whole gap.
                let step = gap * 0.5;
                let (step_a, step_b) = match (entry_a.sticky.get(), entry_b.sticky.get()) {
                    (false, true) => (-gap, Vec2::ZERO),
                    (true, false) => (Vec2::ZERO, gap),
                    _ => (-step, step),
                };
                for (entry, step) in [(entry_a, step_a), (entry_b, step_b)] {
                    if step.magnitude().as_f64() <= f64::EPSILON {
                        continue;
                    }
                    entry.position.set(entry.position.get().translated(step));
                    self.apply_position(entry);
                    moved.insert(entry.card.id());
                }
            }
        }
        drop(cards);
        for card_id in moved {
            if let Some(entry) = self.imp().cards.borrow().get(&card_id) {
                entry.card.emit_card_moved();
            }
        }
    }

    /// `DrawingArea` draw function of the snap overlay: free-slot
    /// markers on every coupleable card plus the ghost pose of the
    /// snap candidate while a snap drag is in flight.
    pub(crate) fn draw_slot_overlay(&self, context: &gtk4::cairo::Context) {
        if self.imp().debug_colliders.get() {
            self.draw_sim_colliders(context);
        }
        let Some(drag) = self.imp().snap_drag.borrow().clone() else {
            return;
        };
        let cards = self.imp().cards.borrow();
        let Some(dragged) = cards.get(&drag.dragged) else {
            return;
        };
        let accent = self
            .imp()
            .slot_overlay
            .get()
            .map(|area| area.color())
            .unwrap_or_else(|| gtk4::gdk::RGBA::new(0.3, 0.6, 1.0, 1.0));
        let widget = self.widget_bounds();
        let component = self.imp().couples.borrow().component_of(&drag.dragged);
        context.set_line_width(2.0);
        for (other_id, other) in cards.iter() {
            // Same-component slots cannot be linked - no marker.
            if component.contains(other_id) && other_id != &drag.dragged {
                continue;
            }
            for (slot, _config) in self.free_slots(other_id) {
                let Ok((offset, _)) = self.slot_local_geometry(other_id, other, slot) else {
                    continue;
                };
                let anchor = Vec2::from(other.position.get()) + rotate_vec(offset * other.scale.get().value(), other.rotation.get());
                let point = self.card_view(other).to_widget(anchor, widget);
                let paired = drag.candidate.as_ref().is_some_and(|candidate| {
                    (*other_id == drag.dragged && candidate.slot_a == slot) || (*other_id == candidate.card_b && candidate.slot_b == slot)
                });
                draw_slot_marker(context, point, accent, paired);
            }
        }
        if let Some(candidate) = &drag.candidate
            && dragged.config.couple_ops.snap.preview
        {
            self.draw_snap_ghost(context, dragged, candidate, accent, widget);
        }
        // Group silhouettes: the convex hull of each coupled
        // component's member outlines marks the cluster as one entity
        // while its slots are still offered individually.
        if !self.group_overlay() {
            return;
        }
        context.set_dash(&[4.0, 4.0], 0.0);
        for group in self.imp().couples.borrow().groups() {
            if group.members.len() < 2 {
                continue;
            }
            let hull_view = self.card_view(dragged);
            let mut points: Vec<Vec2<Pixels>> = Vec::new();
            for member in &group.members {
                let Some(entry) = cards.get(member) else {
                    continue;
                };
                points.extend(self.couple_outline(entry, &self.entry_geometry(entry)));
            }
            let hull = convex_hull(&points);
            if hull.len() < 3 {
                continue;
            }
            context.new_path();
            for (index, vertex) in hull.iter().enumerate() {
                let point = hull_view.to_widget(*vertex, widget);
                match index {
                    0 => context.move_to(point.x, point.y),
                    _ => context.line_to(point.x, point.y),
                }
            }
            context.close_path();
            context.set_source_rgba(accent.red().into(), accent.green().into(), accent.blue().into(), 0.5);
            let _ = context.stroke();
        }
        context.set_dash(&[], 0.0);
    }

    /// Whether the snap overlay draws each coupled group's convex-hull
    /// silhouette - default `true`.
    pub fn group_overlay(&self) -> bool {
        self.imp().group_overlay.get()
    }

    /// Shows or hides the group-silhouette hull in the snap overlay.
    pub fn set_group_overlay(&self, visible: bool) {
        self.imp().group_overlay.set(visible);
        self.queue_slot_overlay();
    }

    /// Draws every sim body's collider outline over the card layer -
    /// the stroked path is the exact shape the solver tests, overlaid
    /// on the rendered card so a measure/position drift is visible
    /// instead of guessed at. Repainted every sim tick while on.
    pub fn set_debug_colliders(&self, enabled: bool) {
        self.imp().debug_colliders.set(enabled);
        self.queue_slot_overlay();
    }

    /// Whether the collider debug overlay is drawn.
    pub fn debug_colliders(&self) -> bool {
        self.imp().debug_colliders.get()
    }

    /// Strokes every sim body's collider outline in widget space -
    /// each card's body polygon is transformed by its own view (the
    /// sticky/identity split mirrors [`Self::card_view`]).
    fn draw_sim_colliders(&self, context: &gtk4::cairo::Context) {
        let sim = self.imp().sim.borrow();
        let cards = self.imp().cards.borrow();
        let widget = self.widget_bounds();
        context.set_line_width(1.5);
        context.set_source_rgba(1.0, 0.35, 0.35, 0.9);
        // Body poses are workspace coordinates for every mobility -
        // sticky included (`sim_body_pose` maps them through the
        // view), so the workspace view is the right mapping here, not
        // the card's render view.
        let view = self.view();
        let to_widget = |point: Vec2<Pixels>| view.to_widget(point, widget);
        for entry in cards.values() {
            let Some(body_id) = entry.body_id.get() else {
                continue;
            };
            let Some(body) = sim.body(body_id) else {
                continue;
            };
            match &body.collider {
                Collider::Obb(obb) => {
                    let corners = [
                        Vec2::new(-obb.half_extents.x, -obb.half_extents.y),
                        Vec2::new(obb.half_extents.x, -obb.half_extents.y),
                        Vec2::new(obb.half_extents.x, obb.half_extents.y),
                        Vec2::new(-obb.half_extents.x, obb.half_extents.y),
                    ];
                    for (index, corner) in corners.iter().enumerate() {
                        let point = to_widget(body.position + corner.rotated(body.angle));
                        match index {
                            0 => context.move_to(point.x, point.y),
                            _ => context.line_to(point.x, point.y),
                        }
                    }
                    context.close_path();
                }
                Collider::Circle(circle) => {
                    let center = to_widget(body.position);
                    let radius = circle.radius * self.view_zoom();
                    context.arc(center.x, center.y, radius, 0.0, std::f64::consts::TAU);
                }
                Collider::Convex(convex) => {
                    for (index, vertex) in convex.vertices.iter().enumerate() {
                        let point = to_widget(body.position + vertex.rotated(body.angle));
                        match index {
                            0 => context.move_to(point.x, point.y),
                            _ => context.line_to(point.x, point.y),
                        }
                    }
                    context.close_path();
                }
            }
            let _ = context.stroke();
            // Diagnostics: the predicted rendered footprint (green) and
            // the stack's actual layer rect (blue) expose which side of
            // the render chain diverges from the body.
            let footprint = self.rendered_footprint(entry);
            context.set_source_rgba(0.35, 1.0, 0.35, 0.9);
            context.rectangle(footprint.min.x, footprint.min.y, footprint.size.x, footprint.size.y);
            let _ = context.stroke();
            if let Some(layer) = self.card_layer() {
                let top_left = Vec2::<Pixels>::from(layer.child_position(&entry.scaling));
                let allocated = entry.scaling.allocated_size().to_f64().with_unit::<Pixels>();
                context.set_source_rgba(0.35, 0.55, 1.0, 0.9);
                context.rectangle(top_left.x, top_left.y, allocated.x, allocated.y);
                let _ = context.stroke();
            }
            context.set_source_rgba(1.0, 0.35, 0.35, 0.9);
        }
    }

    /// The ghost: the dragged card's silhouette at its landing pose -
    /// the rigid link transform resolved against the candidate slot.
    fn draw_snap_ghost(&self, context: &gtk4::cairo::Context, entry: &CardEntry, candidate: &SnapCandidate, accent: gtk4::gdk::RGBA, widget: Rect<Pixels>) {
        let (Ok((offset_a, normal_a)), Ok(anchor_b)) = (
            self.slot_local_geometry(&entry.card.id(), entry, candidate.slot_a),
            self.slot_anchor(&candidate.card_b, candidate.slot_b),
        ) else {
            return;
        };
        let rotation = entry.rotation.get();
        let scale = entry.scale.get().value();
        let anchor_a = Vec2::from(entry.position.get()) + rotate_vec(offset_a * scale, rotation);
        let theta = signed_arc(anchor_b.1 + RotationRad::HALF_TURN - (rotation + normal_a).normalized());
        let ghost_position = anchor_b.0 + rotate_vec(Vec2::from(entry.position.get()) - anchor_a, theta);
        let ghost_rotation = rotation + theta;
        let view = self.card_view(entry);
        let mut first = true;
        context.new_path();
        for vertex in self.silhouette_vertices(entry) {
            let point = view.to_widget(ghost_position + rotate_vec(vertex * scale, ghost_rotation), widget);
            match first {
                true => {
                    context.move_to(point.x, point.y);
                    first = false;
                }
                false => context.line_to(point.x, point.y),
            }
        }
        context.close_path();
        context.set_source_rgba(accent.red().into(), accent.green().into(), accent.blue().into(), 0.18);
        let _ = context.fill_preserve();
        context.set_source_rgba(accent.red().into(), accent.green().into(), accent.blue().into(), 0.85);
        context.set_dash(&[6.0, 4.0], 0.0);
        context.set_line_width(2.0);
        let _ = context.stroke();
        context.set_dash(&[], 0.0);
    }

    /// The card's silhouette as a local-space polygon (unscaled, center
    /// origin): exact for polygonal shapes, sampled for the curved
    /// ones - the ghost outline.
    fn silhouette_vertices(&self, entry: &CardEntry) -> Vec<Vec2<Pixels>> {
        let bounds = Rect::centered(Vec2::ZERO, self.sim_settled_size(entry));
        match entry.config.shape {
            CardShape::Rectangle => rect_vertices(&bounds).to_vec(),
            CardShape::Circle | CardShape::Annulus => ring_vertices(bounds.width() / 2.0),
            CardShape::Semicircle => dome_vertices(&bounds),
            CardShape::Hexagon => Hexagon::inscribed_in(&bounds, PolygonOrientation::FlatTop).vertices().to_vec(),
            CardShape::Octagon => Octagon::inscribed_in(&bounds, PolygonOrientation::FlatTop).vertices().to_vec(),
        }
    }

    /// The card's alignment state - model position vs stored layer
    /// placement vs rendered bounds. Diagnostics API for
    /// input-region coverage checks: [`CardAlignment::drift`] is the
    /// violation of the invariant `rendered.center() == position`
    /// and stays `None` while the card does not render.
    pub fn card_alignment(&self, card: &Card) -> CardAlignment {
        let position = card.geometry().position;
        let rendered = card.rendered_bounds();
        let rendered_center = {
            let cards = self.imp().cards.borrow();
            match cards.get(&card.id()) {
                Some(entry) => self.card_view(entry).to_widget(position.0, self.widget_bounds()),
                None => position.0,
            }
        };
        CardAlignment {
            card_id: card.id(),
            position,
            placed: card.placed_position(),
            rendered,
            drift: rendered.map(|bounds| bounds.center() - rendered_center),
        }
    }

    /// Snapshot of every card's geometry for consumer-side persistence.
    ///
    /// Card positions are workspace coordinates; the snapshot also stores
    /// the workspace size and the configured view (`None` = default view).
    pub fn layout_snapshot(&self) -> BoardLayout {
        let cards = self.imp().cards.borrow();
        let mut layout = BoardLayout::new(
            cards
                .iter()
                .map(|(id, entry)| {
                    CardPlacement::new(id.clone(), self.entry_geometry(entry), entry.card.folded())
                        .with_seat(entry.seat.get())
                        .with_sticky(entry.sticky.get())
                })
                .collect(),
        );
        layout.workspace = self.imp().workspace_size.get();
        layout.view = *self.imp().view.borrow();
        layout.seat_anchor = self.imp().seat_anchor.get();
        {
            let couples = self.imp().couples.borrow();
            layout.links = couples.links().cloned().collect();
            layout.groups = couples.groups().cloned().collect();
        }
        layout
    }

    /// Restores a previously snapshotted layout.
    ///
    /// Unknown card ids are skipped (logged, not an error); geometry is
    /// clamped to the current workspace bounds so nothing restores
    /// off-screen. The stored workspace size and view are applied first.
    pub fn restore_layout(&self, layout: &BoardLayout) {
        self.cancel_view_flight();
        self.imp().workspace_size.set(layout.workspace);
        self.imp().view.replace(layout.view);
        self.imp().seat_anchor.set(layout.seat_anchor);
        self.on_board_allocated();
        for placement in &layout.cards {
            let (card, rotation_widget, scaling) = {
                let cards = self.imp().cards.borrow();
                match cards.get(&placement.id) {
                    Some(entry) => {
                        entry.sticky.set(placement.sticky);
                        entry.position.set(placement.geometry.position);
                        entry.scale.set(placement.geometry.scale.clamped(&entry.config.scale_limits));
                        entry.pending_anchor.borrow_mut().take();
                        // A restore supersedes in-flight glides: bumping
                        // the generation stops their ticks and retires
                        // the recorded target for seat fan-out.
                        entry.layout_generation.set(entry.layout_generation.get().incremented());
                        entry.glide_target.take();
                        (entry.card.clone(), entry.rotation_widget.clone(), entry.scaling.clone())
                    }
                    None => {
                        warn!(card = %placement.id, "skipping unknown card in layout restore");
                        continue;
                    }
                }
            };
            // Notify handlers re-borrow the card map, so widget calls happen
            // outside of it.
            {
                let cards = self.imp().cards.borrow();
                if let Some(entry) = cards.get(&placement.id) {
                    rotation_widget.set_rotation(SmearorRotation::from(placement.geometry.rotation.to_rotation_rad() + self.card_view(entry).rotation));
                    scaling.set_scale(placement.geometry.scale.value() * self.card_view_zoom(entry));
                }
            }
            card.set_folded(placement.folded);
            let _ = self.set_card_seat(&placement.id, placement.seat);
            let cards = self.imp().cards.borrow();
            if let Some(entry) = cards.get(&placement.id) {
                self.apply_position(entry);
                self.clamp_entry(entry);
            }
        }
        // Couple topology rides the layout: links restore after the
        // placements so slot anchors resolve against settled geometry.
        // A link that no longer fits (occupied slot, unknown card,
        // polarity) fails soft - logged, the rest still applies.
        for link in &layout.links {
            if let Err(error) = self.couple_kind(&link.a.card, link.a.slot, &link.b.card, link.b.slot, link.kind) {
                warn!(link = ?link.id, %error, "skipping link in layout restore");
            }
        }
        // Group state beyond membership (which the links recompute):
        // master and the tear lock. Ids re-allocate on rebuild, so the
        // stored group matches by master membership.
        for stored in &layout.groups {
            let Some(current) = self.imp().couples.borrow().group_of(&stored.master).map(|group| group.id) else {
                continue;
            };
            let _ = self.set_group_master(current, &stored.master);
            let _ = self.set_group_locked(current, stored.locked);
        }
        self.emit_geometry_changed();
    }

    /// Arranges cards with an `smearor-commons-layout` strategy and
    /// applies the result in one shot (unanimated).
    ///
    /// `ids` selects which cards participate: `Some(&[CardId])`
    /// arranges just those (every id must exist), `None` arranges all
    /// currently visible cards in insertion order. Each card becomes a
    /// [`LayoutItem`] carrying its displayed footprint, its live
    /// rotation and the seat from `CardConfig::seat`; the returned
    /// placements are applied through the regular geometry path, so
    /// bounds clamping, scale limits and `geometry-changed` behave
    /// exactly like a manual manipulation.
    ///
    /// `Placement::size` is the target footprint - cards keep their
    /// configured scale, only position and rotation are applied.
    ///
    /// `animated` glides each card on the frame clock towards its
    /// placement (`EaseInOut`, duration from
    /// `CardConfig::animation_speed_ms`); `false` applies immediately.
    /// A new call supersedes animations still running on the same
    /// card.
    ///
    /// Returns [`BoardError::Layout`] when the strategy reports that
    /// the cards do not fit; the board is left untouched then.
    pub fn apply_layout(&self, strategy: &dyn LayoutStrategy<Pixels>, ids: Option<&[CardId]>, animated: bool) -> Result<(), BoardError> {
        let mut selected: Vec<(CardId, ScaleFactor, LayoutItem<Pixels>)> = Vec::new();
        {
            let cards = self.imp().cards.borrow();
            match ids {
                Some(ids) => {
                    for id in ids {
                        let Some(entry) = cards.get(id) else {
                            return Err(BoardError::UnknownCard(id.clone()));
                        };
                        // Sticky cards are pinned to the screen and do
                        // not participate in workspace layouts.
                        if !entry.sticky.get() {
                            selected.push((id.clone(), entry.scale.get(), self.layout_item(entry)));
                        }
                    }
                }
                None => {
                    let mut visible: Vec<(&CardId, &CardEntry)> = cards.iter().filter(|(_, entry)| entry.scaling.is_visible() && !entry.sticky.get()).collect();
                    visible.sort_by_key(|(_, entry)| entry.sequence);
                    for (id, entry) in visible {
                        selected.push((id.clone(), entry.scale.get(), self.layout_item(entry)));
                    }
                }
            }
        }

        let items: Vec<LayoutItem<Pixels>> = selected.iter().map(|(_, _, item)| *item).collect();
        let placements = strategy.arrange(self.workspace_bounds(), &items)?;

        for ((id, scale, _), placement) in selected.iter().zip(placements.iter()) {
            // The placement expresses the target footprint; the card's
            // configured scale is preserved.
            let target = CardGeometry {
                position: CardPosition::from(placement.center),
                rotation: placement.rotation,
                scale: *scale,
            };
            if animated {
                self.glide_card_geometry(id, target)?;
            } else {
                self.set_card_geometry(id, &target);
            }
        }
        Ok(())
    }

    /// The Voronoi partition over the live card positions inside
    /// [`workspace_bounds`](Self::workspace_bounds), with the card
    /// roster as index key: `ids[i]` owns `diagram.cells[i]` around
    /// `diagram.sites[i]`, recomputed per call.
    ///
    /// The roster is the `apply_layout` set - visible, non-sticky
    /// cards in `sequence` order: sticky cards are pinned to the
    /// screen and hidden cards claim no workspace region.
    fn territory_partition(&self) -> (Vec<CardId>, VoronoiDiagram<Pixels>) {
        let cards = self.imp().cards.borrow();
        let mut roster: Vec<(&CardId, &CardEntry)> = cards.iter().filter(|(_, entry)| entry.scaling.is_visible() && !entry.sticky.get()).collect();
        roster.sort_by_key(|(_, entry)| entry.sequence);
        let ids = roster.iter().map(|(id, _)| (*id).clone()).collect();
        let sites = roster.into_iter().map(|(_, entry)| self.entry_geometry(entry).position.0).collect();
        (ids, VoronoiDiagram::new(sites, self.workspace_bounds()))
    }

    /// The card whose territory `point` (workspace coordinates) lies
    /// in - the owner of empty space under the pointer.
    ///
    /// Territory is the Voronoi partition over the live card
    /// positions: each roster card owns the region of
    /// [`workspace_bounds`](Self::workspace_bounds) closest to it, so
    /// every workspace point maps to exactly one card. Consumers use
    /// it to route empty-space gestures (context menus, drops) to the
    /// spatially responsible card.
    ///
    /// `None` on an empty board or a point outside every cell.
    pub fn card_territory(&self, point: Vec2<Pixels>) -> Option<CardId> {
        let (ids, diagram) = self.territory_partition();
        diagram.cells.iter().zip(ids).find_map(|(cell, id)| cell.polygon.contains(&point).then_some(id))
    }

    /// The workspace region `id` owns - its Voronoi cell polygon
    /// inside [`workspace_bounds`](Self::workspace_bounds).
    ///
    /// `Ok(None)` when the card exists but claims no territory
    /// (sticky, hidden, or its cell is empty because it stands
    /// outside the workspace edge). The polygon is recomputed from
    /// the live positions per call.
    pub fn card_zone(&self, id: &CardId) -> Result<Option<Polygon<Pixels>>, BoardError> {
        if !self.imp().cards.borrow().contains_key(id) {
            return Err(BoardError::UnknownCard(id.clone()));
        }
        let (ids, diagram) = self.territory_partition();
        let Some(index) = ids.iter().position(|candidate| candidate == id) else {
            return Ok(None);
        };
        Ok(diagram.cells.get(index).map(|cell| cell.polygon.clone()))
    }

    /// The cards whose territories border `id`'s - Delaunay-adjacent
    /// on the live positions.
    ///
    /// Adjacency is the natural peer set for couple suggestions,
    /// grab-neighbors drags and adjacency-driven UI: two cards are
    /// adjacent exactly when their territories share a ridge, so a
    /// card dropped between them belongs to both. Returned in
    /// `sequence` order; `Ok(vec![])` when `id` owns no territory
    /// (sticky or hidden).
    pub fn adjacent_cards(&self, id: &CardId) -> Result<Vec<CardId>, BoardError> {
        if !self.imp().cards.borrow().contains_key(id) {
            return Err(BoardError::UnknownCard(id.clone()));
        }
        let (ids, diagram) = self.territory_partition();
        let Some(index) = ids.iter().position(|candidate| candidate == id) else {
            return Ok(Vec::new());
        };
        Ok(diagram.neighbors(Site(index)).map(|site| ids[site.0].clone()).collect())
    }

    /// Passes the card to the next user's seat around the table.
    ///
    /// The starting seat is the card's explicit `seat` assignment -
    /// falling back to `Seat::nearest(rotation)` for unassigned cards -
    /// stepped once in `direction` (the `offset` along the edge is
    /// preserved). The card glides there animated: it rotates to the
    /// target side's reading orientation and, with `move_to_edge`
    /// (the common case), slides to `anchor_margin` in front of that
    /// edge. With `move_to_edge = false` it only rotates in place.
    ///
    /// The step is on table *sides* - use
    /// [`Self::rotate_to_next_occupied_seat`] to hop between occupied
    /// seats instead. The passed card slips into the nearest free spot
    /// at the seat's edge lane (or the lane behind it when the edge
    /// queue reaches farther than a second row would), never on top of
    /// another card.
    ///
    /// An explicitly assigned seat is advanced and persisted
    /// (`card-seat-changed`); unassigned cards stay unassigned - the
    /// next pass derives their seat from the rotation again.
    ///
    /// Returns [`BoardError::UnknownCard`] for an id not on the board.
    pub fn rotate_to_next_user(&self, id: &CardId, direction: TurnDirection, move_to_edge: bool) -> Result<(), BoardError> {
        let seat = self.card_seat_or_nearest(id)?;
        let target = match direction {
            TurnDirection::Clockwise => seat.clockwise(),
            TurnDirection::CounterClockwise => seat.counter_clockwise(),
        };
        self.glide_card_to_seat(id, target, move_to_edge, false)
    }

    /// Passes the card to the next *occupied* seat of `seats`.
    ///
    /// Like [`Self::rotate_to_next_user`], but the destination is the
    /// roster seat with the smallest clockwise (or counter-clockwise)
    /// distance along the table perimeter: empty sides are skipped and
    /// several seats on one side are visited in order. This is the
    /// semantic a consumer's user list carries - "next player", not
    /// "next edge".
    ///
    /// Unlike [`Self::rotate_to_next_user`], a reached roster seat is
    /// always assigned to the card (`card-seat-changed`), including
    /// previously unassigned cards: being passed to a user makes the
    /// card belong to their seat, and the persisted position is what
    /// lets repeated passes keep hopping the roster instead of
    /// re-deriving a mid-edge starting point.
    ///
    /// The passed card slips into the nearest free spot at the seat's
    /// edge lane (or the lane behind it when the edge queue reaches
    /// farther than a second row would), never on top of another card.
    ///
    /// Returns [`BoardError::UnknownCard`] for an id not on the board
    /// and [`BoardError::NoNextSeat`] when the roster holds no seat
    /// other than the card's current one (empty rosters included).
    pub fn rotate_to_next_occupied_seat(&self, id: &CardId, seats: &[Seat], direction: TurnDirection, move_to_edge: bool) -> Result<(), BoardError> {
        let seat = self.card_seat_or_nearest(id)?;
        let target = match direction {
            TurnDirection::Clockwise => seat.next_in(seats),
            TurnDirection::CounterClockwise => seat.previous_in(seats),
        };
        let Some(target) = target else {
            return Err(BoardError::NoNextSeat(id.clone()));
        };
        self.glide_card_to_seat(id, target, move_to_edge, true)
    }

    /// Current geometry of a card (rotation is read live from the widget).
    pub(crate) fn card_geometry(&self, id: &CardId) -> Option<CardGeometry> {
        self.imp().cards.borrow().get(id).map(|entry| self.entry_geometry(entry))
    }

    /// Applies a full geometry update, clamped to the board bounds.
    /// For a sticky card `geometry` is expressed in widget pixels,
    /// not workspace coordinates.
    pub(crate) fn set_card_geometry(&self, id: &CardId, geometry: &CardGeometry) {
        let (rotation_widget, scaling, scale) = {
            let cards = self.imp().cards.borrow();
            match cards.get(id) {
                Some(entry) => {
                    entry.position.set(geometry.position);
                    let scale = geometry.scale.clamped(&entry.config.scale_limits);
                    entry.scale.set(scale);
                    entry.pending_anchor.borrow_mut().take();
                    (entry.rotation_widget.clone(), entry.scaling.clone(), scale)
                }
                None => return,
            }
        };
        {
            let cards = self.imp().cards.borrow();
            if let Some(entry) = cards.get(id) {
                rotation_widget.set_rotation(SmearorRotation::from(geometry.rotation.to_rotation_rad() + self.card_view(entry).rotation));
                scaling.set_scale(scale.value() * self.card_view_zoom(entry));
                self.apply_position(entry);
                self.clamp_entry(entry);
            }
        }
        self.emit_geometry_changed();
    }

    /// Sets the card rotation immediately (no animation).
    pub(crate) fn set_card_rotation(&self, id: &CardId, rotation: Rotation) {
        if self.rotate_component(id, rotation.to_rotation_rad(), false) {
            return;
        }
        let cards = self.imp().cards.borrow();
        if let Some(entry) = cards.get(id) {
            // An instant write wins over a running tween - cancel it
            // so the notify path below lands the model write-back
            // and the `card-rotated` emission normally.
            self.cancel_rotation_tween(entry);
            // The notify::rotation handler performs re-centering, clamping and
            // signal emission. The widget carries the rendered rotation -
            // card rotation plus the view's on-screen rotation (identity
            // for sticky cards).
            let rendered = rotation.to_rotation_rad() + self.card_view(entry).rotation;
            entry.rotation_widget.set_rotation(SmearorRotation::from(rendered));
        }
    }

    /// Sets the card rotation with the zoom-snap transition: the model
    /// `rotation` lands on the target immediately - contract readers
    /// and `card-rotated` see the final value at once - while the
    /// rendered pose tweens into it. The `rotation_animation` slot
    /// suppresses the `notify::rotation` model write-back and the
    /// per-frame `card-rotated` for the duration, the same guard the
    /// fold morph uses for its pose excursions; position/clamp work
    /// still runs per frame via `on_card_rotated`.
    pub(crate) fn set_card_rotation_animated(&self, id: &CardId, rotation: Rotation) {
        if self.rotate_component(id, rotation.to_rotation_rad(), true) {
            return;
        }
        let cards = self.imp().cards.borrow();
        if let Some(entry) = cards.get(id) {
            // The contract report loop (PropertiesChanged -> report ->
            // forwarded Set) stays closed only when the setter no-ops
            // on an unchanged value: an echoed `Rotation` must not
            // re-arm the tween or re-emit `card-rotated`. The model
            // already holding the target also means a running tween
            // is headed there - leave it be.
            if entry.rotation.get().signed_delta_to(rotation.to_rotation_rad()).abs() <= RotationRad::from_degrees(0.0001) {
                return;
            }
            let rendered = rotation.to_rotation_rad() + self.card_view(entry).rotation;
            // While the fold morph drives the rendered pose the widget
            // is off-limits: `notify` write-back is suppressed and the
            // morph's own normalize lands the widget on
            // `entry.rotation + view` at completion - so only the
            // model lands here, instantly and untweened.
            let folding = entry.fold_animation.try_borrow().map(|slot| slot.is_some()).unwrap_or(true);
            if !entry.rotation_widget.animations_enabled() || entry.rotation_widget.frame_clock().is_none() || folding {
                if folding {
                    entry.rotation.set(rotation.to_rotation_rad());
                    self.apply_position(entry);
                    self.clamp_entry(entry);
                    entry.card.emit_card_rotated();
                    self.emit_geometry_changed();
                } else {
                    // No animation surface (settings or no frame
                    // clock): the instant write path - notify syncs
                    // the model.
                    entry.rotation_widget.set_rotation(SmearorRotation::from(rendered));
                }
                return;
            }
            // A tween interrupted mid-flight stops at the current
            // rendered pose and the new one takes off from there -
            // read it before replacing the slot (the stale excursion
            // cells keep composing that pose until the first tick
            // overwrites them).
            let start = entry.rotation_widget.rotation();
            entry.rotation_animation.take();
            entry.rotation_animation_generation.set(entry.rotation_animation_generation.get().incremented());

            // Model + signals land now, at the final value. Rebasing
            // the excursion cell keeps `render_transform` composing
            // the pose the widget currently shows until the first
            // tick overwrites it.
            entry.rotation.set(rotation.to_rotation_rad());
            entry
                .tween_render_rotation
                .set((start - (rotation.to_rotation_rad() + self.card_view(entry).rotation)).0);
            self.apply_position(entry);
            self.clamp_entry(entry);
            entry.card.emit_card_rotated();
            self.emit_geometry_changed();

            let duration = Duration::from_millis(entry.rotation_widget.animation_speed());
            let overshoot_amount = entry.rotation_widget.animation_overshoot();
            let mut driver = match entry.rotation_widget.animation_kind() {
                AnimationKind::Rotation => {
                    RotationDriver::Plain(RotationAnimation::new(Span::new(start, rendered), duration, EasingFunction::Overshoot { overshoot_amount }))
                }
                AnimationKind::RotationZoom => RotationDriver::Zoom(RotationZoomAnimation::new(
                    (
                        Span::new(start, rendered),
                        ThreePhaseSpan::new(
                            ViewScaleFactor::ONE,
                            entry.rotation_widget.animation_zoom(),
                            ViewScaleFactor::ONE,
                            Fraction::new(1.0 / 3.0),
                            Fraction::new(2.0 / 3.0),
                        ),
                    ),
                    duration,
                    EasingFunction::Overshoot { overshoot_amount },
                )),
            };
            driver.start();
            entry.rotation_animation.replace(Some(RotationTween { driver }));
            let generation = entry.rotation_animation_generation.get().incremented();
            entry.rotation_animation_generation.set(generation);
            let card_id = entry.card.id();
            self.add_tick_callback(move |board, _frame_clock| {
                let done = {
                    let cards = board.imp().cards.borrow();
                    let Some(entry) = cards.get(&card_id) else {
                        return ControlFlow::Break;
                    };
                    if entry.rotation_animation_generation.get() != generation {
                        return ControlFlow::Break;
                    }
                    {
                        let mut slot = entry.rotation_animation.borrow_mut();
                        let Some(state) = slot.as_mut() else {
                            return ControlFlow::Break;
                        };
                        let Some((rotation, zoom)) = state.driver.value() else {
                            return ControlFlow::Break;
                        };
                        // The eased pose lives in the excursion cells -
                        // `sync_rendered_transform` composes model +
                        // excursions onto the widgets, so every other
                        // re-sync (allocation pass, view move)
                        // reproduces the pose instead of stomping it.
                        entry
                            .tween_render_rotation
                            .set((rotation - (entry.rotation.get() + board.card_view(entry).rotation)).0);
                        entry.tween_render_zoom.set(zoom);
                        board.sync_rendered_transform(entry);
                        state.driver.is_complete()
                    }
                };
                if done {
                    let cards = board.imp().cards.borrow();
                    if let Some(entry) = cards.get(&card_id)
                        && entry.rotation_animation.take().is_some()
                    {
                        entry.tween_render_rotation.set(Radians::ZERO);
                        entry.tween_render_zoom.set(ViewScaleFactor::ONE);
                        board.sync_rendered_transform(entry);
                        board.apply_position(entry);
                    }
                }
                if done { ControlFlow::Break } else { ControlFlow::Continue }
            });
        }
    }

    /// Stops a running rotation tween: drops the slot, bumps the
    /// generation so its tick callback retires, clears the excursion
    /// cells and re-syncs the rendered pose to the logical state.
    fn cancel_rotation_tween(&self, entry: &CardEntry) {
        if entry.rotation_animation.take().is_some() {
            entry.rotation_animation_generation.set(entry.rotation_animation_generation.get().incremented());
            entry.tween_render_rotation.set(Radians::ZERO);
            entry.tween_render_zoom.set(ViewScaleFactor::ONE);
            self.sync_rendered_transform(entry);
        }
    }

    /// Sets the card scale, clamped to its `scale_limits`.
    pub(crate) fn set_card_scale(&self, id: &CardId, scale: ScaleFactor) {
        if self.scale_component(id, scale) {
            return;
        }
        let card = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            let scale = scale.clamped(&entry.config.scale_limits);
            entry.scale.set(scale);
            entry.scaling.set_scale(scale.value() * self.card_view_zoom(entry));
            self.apply_position(entry);
            self.clamp_entry(entry);
            entry.card.clone()
        };
        card.emit_card_scaled();
        self.emit_geometry_changed();
    }

    /// Asserts a transient render excursion on a card: rotation/zoom
    /// applied around the card's allocation center at render time,
    /// on top of its logical geometry. Unlike `set_card_rotation` /
    /// `set_card_scale` this never re-measures - a `queue_draw`
    /// repaint is the whole cost, which makes it the channel for
    /// per-frame animation (spawn fades, pulses). The footprint math
    /// composes the excursion, so rendered bounds stay truthful while
    /// it runs. `RotationRad::ZERO`/`ScaleFactor::ONE` restore
    /// identity.
    pub(crate) fn set_card_render_transform(&self, id: &CardId, rotation: RotationRad, zoom: ScaleFactor) {
        let cards = self.imp().cards.borrow();
        if let Some(entry) = cards.get(id) {
            let zoom = ViewScaleFactor::new(zoom.value());
            entry.render_rotation.set(rotation.0);
            entry.render_zoom.set(zoom);
            entry.scaling.set_render_transform(rotation, zoom);
        }
    }

    /// Resets a card to its configured initial geometry: the `position`
    /// anchor re-resolved against the current bounds, `Deg0` rotation and
    /// scale `1.0`.
    ///
    /// Rotation goes through the widget first (the `notify::rotation` handler
    /// applies the interim state); the anchor then resolves against the
    /// reset footprint.
    pub fn reset_card(&self, id: &CardId) -> Result<(), BoardError> {
        let (rotation_widget, scaling, sticky) = {
            let cards = self.imp().cards.borrow();
            let entry = cards.get(id).ok_or_else(|| BoardError::UnknownCard(id.clone()))?;
            entry.scale.set(ScaleFactor::default());
            (entry.rotation_widget.clone(), entry.scaling.clone(), entry.sticky.get())
        };
        rotation_widget.set_rotation(SmearorRotation::from(match sticky {
            true => RotationRad::ZERO,
            false => self.view().rotation,
        }));
        scaling.set_scale(match sticky {
            true => 1.0,
            false => self.view_zoom(),
        });
        {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return Ok(());
            };
            match entry.config.position {
                CardAnchor::Explicit(position) => {
                    entry.pending_anchor.borrow_mut().take();
                    entry.position.set(position);
                }
                anchor => {
                    let bounds = match entry.sticky.get() {
                        true => self.widget_bounds(),
                        false => self.workspace_bounds(),
                    };
                    if bounds.is_degenerate() {
                        entry.pending_anchor.replace(Some(anchor));
                    } else {
                        entry.pending_anchor.borrow_mut().take();
                        let footprint = self.workspace_card_size(entry);
                        entry.position.set(self.anchored_position(entry, &bounds, footprint));
                    }
                }
            }
            self.apply_position(entry);
            self.clamp_entry(entry);
        }
        self.emit_geometry_changed();
        Ok(())
    }

    /// Moves the card to the top of the card layer. `raise_scope =
    /// Group` lifts the whole component as a block: the members keep
    /// their relative stacking order and land on top together.
    pub(crate) fn raise_card(&self, id: &CardId) {
        let raised = {
            let cards = self.imp().cards.borrow();
            let Some(layer) = self.card_layer() else {
                return;
            };
            let Some(entry) = cards.get(id) else {
                return;
            };
            let members = self.scoped_members(id, entry.config.couple_ops.raise_scope);
            // Current stacking order across the members: the layer's
            // child order, later sibling = above.
            let mut ordered = Vec::new();
            let mut child = layer.first_child();
            while let Some(widget) = child {
                if let Some(member) = members.iter().find(|member| cards.get(*member).is_some_and(|entry| entry.scaling == widget)) {
                    ordered.push(member.clone());
                }
                child = widget.next_sibling();
            }
            ordered
                .iter()
                .filter_map(|member| {
                    let entry = cards.get(member)?;
                    let top_left = self.stack_top_left(entry);
                    // `insert_after` reorders within the same parent without
                    // unrealizing: `remove`+`put` would unmap the subtree and
                    // abort cancellable work in interactive content (e.g.
                    // `GtkFileChooserWidget` drops in-flight folder loads on
                    // unmap and surfaces "operation aborted" dialogs).
                    entry.scaling.insert_after(&layer, layer.last_child().as_ref());
                    layer.move_(&entry.scaling, top_left.x, top_left.y);
                    self.restack_satellites(entry, &layer);
                    Some(entry.card.clone())
                })
                .collect::<Vec<Card>>()
        };
        for card in raised {
            card.emit_card_raised();
        }
    }

    /// Re-centers the card on its stored position and re-clamps it (called
    /// after size changes like folding).
    pub(crate) fn recenter_card(&self, id: &CardId) {
        let cards = self.imp().cards.borrow();
        if let Some(entry) = cards.get(id) {
            self.apply_position(entry);
            self.clamp_entry(entry);
        }
    }

    /// Animated counterpart of `Card::set_folded`: the card state swaps
    /// atomically, then the configured `fold_animation` program tweens
    /// footprint, zoom, rotation and content-pane opacities into the
    /// target presentation. Falls back to the atomic swap when
    /// animations are off; when the satellite close choreography
    /// diverts the fold, the pending morph replays in `finish_fold`.
    /// `fold_scope = Group` fans the fold out to the whole component.
    pub(crate) fn set_card_folded_animated(&self, id: &CardId, folded: bool) {
        let members = {
            let cards = self.imp().cards.borrow();
            match cards.get(id) {
                Some(entry) => self.scoped_members(id, entry.config.couple_ops.fold_scope),
                None => return,
            }
        };
        for member in members {
            self.fold_member_animated(&member, folded);
        }
    }

    /// The per-card arm of [`Self::set_card_folded_animated`], without
    /// the `fold_scope` fan-out.
    fn fold_member_animated(&self, id: &CardId, folded: bool) {
        let (animated, card, start_size) = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            if entry.card.folded() == folded {
                return;
            }
            let animated = entry.fold_animation_enabled(folded);
            // Mark folds up front: the choreography's revert and the
            // motion tick consult this flag while `set_folded` is still
            // unwinding, deciding when the morph plays
            // (`CardFoldTiming`).
            entry.fold_morph_pending.set(animated && folded);
            // The unfold morph may gate the satellite reveal
            // (`unfold_timing`): `on_card_folded` checks this flag
            // while `set_folded` is still unwinding.
            let reveal_gated = match entry.config.effective_fold_timing(false) {
                CardFoldTiming::Overlap(at) => at > Fraction::ZERO,
                CardFoldTiming::Sequential => true,
            };
            entry.unfold_reveal_pending.set(animated && !folded && reveal_gated);
            let (_, natural) = entry.card.measure_size();
            (animated, entry.card.clone(), natural.to_f64().with_unit::<Pixels>())
        };
        card.set_folded(folded);
        if !animated {
            return;
        }
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return;
        };
        if entry.card.folded() == folded {
            // No choreography diverted the fold - the morph plays now
            // and no pending request remains.
            entry.fold_morph_pending.set(false);
            let (_, end) = entry.card.measure_size();
            self.begin_fold_animation(entry, folded, start_size, end.to_f64().with_unit::<Pixels>());
        }
    }

    /// The satellite choreography's final step (`ApplyFold` in the
    /// motion tick): applies the real fold - through the fold
    /// animation when a `set_card_folded_animated` request was
    /// diverted into the choreography.
    pub(crate) fn finish_fold(&self, entry: &CardEntry) {
        if entry.fold_morph_pending.replace(false) && entry.fold_animation_enabled(true) && !entry.card.folded() {
            let (_, natural) = entry.card.measure_size();
            let start_size = natural.to_f64().with_unit::<Pixels>();
            entry.card.set_folded(true);
            if entry.card.folded() {
                let (_, end) = entry.card.measure_size();
                self.begin_fold_animation(entry, true, start_size, end.to_f64().with_unit::<Pixels>());
            }
        } else {
            entry.card.set_folded(true);
        }
    }

    /// Installs the fold-transition ghost on an already-swapped card:
    /// both content panes render in the stage overlay while the fold
    /// tick tweens footprint, zoom, rotation and pane opacities per
    /// `CardFoldAnimation::pose`. `end_size` is the target footprint -
    /// measured after the swap, or `Card::folded_natural_size` when an
    /// overlapping morph starts while the card still stands unfolded.
    /// The last frame hands over to `Card::apply_folded_presentation`.
    pub(crate) fn begin_fold_animation(&self, entry: &CardEntry, to_folded: bool, start_size: Vec2<Pixels>, end_size: Vec2<Pixels>) {
        // The fold morph takes over the rendered pose - a running
        // rotation tween must stop driving the excursion cells (its
        // model target stays; the morph normalizes to it at the end).
        self.cancel_rotation_tween(entry);
        // A fold interrupted mid-flight normalizes to the old
        // animation's target before the new one starts.
        if let Some(previous) = entry.fold_animation.take() {
            entry.fold_generation.set(entry.fold_generation.get().incremented());
            entry.fold_render_rotation.set(Radians::ZERO);
            entry.fold_render_zoom.set(ViewScaleFactor::ONE);
            entry.card.apply_folded_presentation(previous.to_folded);
            entry.scaling.set_scale(entry.scale.get().value() * self.card_view_zoom(entry));
            entry
                .rotation_widget
                .set_rotation(SmearorRotation::from(entry.rotation.get() + self.card_view(entry).rotation));
            // A gated reveal from the interrupted unfold must not
            // strand the satellite set - fire it now.
            if entry.unfold_reveal_pending.replace(false) {
                self.begin_satellite_transitions(entry, true, false);
            }
        }
        let imp = entry.card.imp();
        let collapsed = imp.folded_holder.get().is_some_and(|holder| holder.first_child().is_some());
        // The pane the transition leaves renders again for its
        // fade-out and stops accepting input.
        if let Some(holder) = imp.content_holder.get() {
            holder.set_visible(true);
        }
        if collapsed && let Some(holder) = imp.folded_holder.get() {
            holder.set_visible(true);
        }
        let (out_pane, in_pane): (Option<Widget>, Option<Widget>) = if to_folded {
            (
                imp.content_overlay.get().map(|pane| pane.clone().upcast()),
                imp.folded_holder.get().filter(|_| collapsed).map(|pane| pane.clone().upcast()),
            )
        } else {
            (
                imp.folded_holder.get().filter(|_| collapsed).map(|pane| pane.clone().upcast()),
                imp.content_overlay.get().map(|pane| pane.clone().upcast()),
            )
        };
        if let Some(pane) = &out_pane {
            pane.set_opacity(1.0);
            pane.set_can_target(false);
        }
        if let Some(pane) = &in_pane {
            pane.set_opacity(0.0);
        }
        let mut animation = TimedAnimation::new(Span::new(0.0, 1.0), entry.transition_duration(), EasingFunction::EaseInOut);
        animation.start();
        let reveal_at = match entry.config.effective_fold_timing(false) {
            CardFoldTiming::Sequential => Fraction::ONE,
            CardFoldTiming::Overlap(at) => at.clamped(),
        };
        entry.fold_animation.replace(Some(FoldAnimation {
            animation,
            to_folded,
            kind: entry.config.effective_fold_animation(to_folded),
            reveal_at,
            start_size,
            end_size,
            base_rotation: entry.rotation.get() + self.card_view(entry).rotation,
            base_scale: ViewScaleFactor::new(entry.scale.get().value() * self.card_view_zoom(entry)),
        }));
        entry.fold_render_rotation.set(Radians::ZERO);
        entry.fold_render_zoom.set(ViewScaleFactor::ONE);
        // Pin the measure to the start size right away - without it
        // the card would render one frame at its real post-swap size
        // before the first tick pose lands.
        imp.morph_measure.set(Some(start_size.to_i32_round()));
        entry.card.queue_resize();
        let generation = entry.fold_generation.get().incremented();
        entry.fold_generation.set(generation);
        let card_id = entry.card.id();
        self.add_tick_callback(move |board, _frame_clock| {
            let done = {
                let cards = board.imp().cards.borrow();
                let Some(entry) = cards.get(&card_id) else {
                    return ControlFlow::Break;
                };
                if entry.fold_generation.get() != generation {
                    return ControlFlow::Break;
                }
                let (complete, reveal_due) = {
                    let mut slot = entry.fold_animation.borrow_mut();
                    let Some(state) = slot.as_mut() else {
                        return ControlFlow::Break;
                    };
                    let progress = Fraction::new(state.animation.value().unwrap_or(0.0));
                    if let Some(pose) = state.kind.pose(progress, state.start_size, state.end_size) {
                        let imp = entry.card.imp();
                        // Excursion cells go first - the GTK calls
                        // below re-enter footprint math synchronously
                        // through notify handlers.
                        entry.fold_render_rotation.set(pose.rotation);
                        entry.fold_render_zoom.set(pose.zoom);
                        // The footprint tween goes through the layout:
                        // `size_request` could never shrink the card
                        // below the fading pane's own minimum.
                        imp.morph_measure.set(Some(pose.footprint.to_i32_round()));
                        entry.card.queue_resize();
                        entry.scaling.set_scale((pose.zoom * state.base_scale).as_f64());
                        entry
                            .rotation_widget
                            .set_rotation(SmearorRotation::from(state.base_rotation + RotationRad::from(pose.rotation)));
                        if state.to_folded {
                            if let Some(pane) = imp.content_overlay.get() {
                                pane.set_opacity(pose.opacity_out.as_f64());
                            }
                            if let Some(pane) = imp.folded_holder.get() {
                                pane.set_opacity(pose.opacity_in.as_f64());
                            }
                        } else {
                            if let Some(pane) = imp.folded_holder.get() {
                                pane.set_opacity(pose.opacity_out.as_f64());
                            }
                            if let Some(pane) = imp.content_overlay.get() {
                                pane.set_opacity(pose.opacity_in.as_f64());
                            }
                        }
                    }
                    // A gated satellite reveal fires once the unfold
                    // morph's progress passes the `unfold_timing`
                    // fraction (`Sequential` fires at completion).
                    let reveal_due = !state.to_folded && entry.unfold_reveal_pending.get() && progress >= state.reveal_at;
                    if reveal_due {
                        entry.unfold_reveal_pending.set(false);
                    }
                    (state.animation.is_complete(), reveal_due)
                };
                if reveal_due {
                    board.begin_satellite_transitions(entry, true, false);
                }
                // The shrinking footprint re-centers on its anchor -
                // after the fold slot borrow is released, since the
                // position math reads the applied excursions.
                board.apply_position(entry);
                complete
            };
            if done {
                {
                    let cards = board.imp().cards.borrow();
                    if let Some(entry) = cards.get(&card_id)
                        && let Some(state) = entry.fold_animation.take()
                    {
                        entry.fold_render_rotation.set(Radians::ZERO);
                        entry.fold_render_zoom.set(ViewScaleFactor::ONE);
                        entry.card.apply_folded_presentation(state.to_folded);
                        entry.scaling.set_scale(entry.scale.get().value() * board.card_view_zoom(entry));
                        entry
                            .rotation_widget
                            .set_rotation(SmearorRotation::from(entry.rotation.get() + board.card_view(entry).rotation));
                        // A reveal still gated at morph end fires now -
                        // its trigger point was never reached.
                        if entry.unfold_reveal_pending.replace(false) {
                            board.begin_satellite_transitions(entry, true, false);
                        }
                    }
                }
                board.recenter_card(&card_id);
                return ControlFlow::Break;
            }
            ControlFlow::Continue
        });
    }

    /// Rotated footprint of a card in card-layer (board) coordinates - for
    /// safe-area unions and input regions.
    pub fn card_footprint(&self, id: &CardId) -> Result<Region, BoardError> {
        let cards = self.imp().cards.borrow();
        let entry = cards.get(id).ok_or_else(|| BoardError::UnknownCard(id.clone()))?;
        Ok(self.entry_footprint(entry))
    }

    /// Union of every card's rotated footprint in card-layer (board)
    /// coordinates. Consumers restricting the surface input region to
    /// interactive chrome - e.g. touch-passthrough overlays - union this
    /// with their own regions after translating to surface coordinates.
    pub fn cards_region(&self) -> Region {
        let region = Region::create();
        for entry in self.imp().cards.borrow().values() {
            // Hidden cards keep their geometry but contribute no input
            // footprint - a stale rect would dead-zone the canvas.
            if !entry.scaling.is_visible() {
                continue;
            }
            if let Err(error) = region.union(&self.entry_footprint(entry)) {
                warn!(%error, "failed to union card footprint");
            }
        }
        region
    }

    /// The surface input region restricted to interactive content:
    /// [`Self::cards_region`] (rotated card footprints, translated
    /// from board-widget space into surface space) unioned with the
    /// CSD titlebar and `extras` - app chrome that is not a board card
    /// (e.g. photo-book's card satellites).
    ///
    /// CSD windows paint their shadow inside the surface: widget
    /// coordinates sit a shadow margin away from surface coordinates,
    /// so every rect takes the [`Native::surface_transform`] offset.
    /// Layer-shell surfaces carry no decoration - the titlebar scan
    /// simply finds nothing.
    ///
    /// Pure computation - applying the result is
    /// [`Self::sync_cards_input_region`]'s job; consumers reporting
    /// the region elsewhere (e.g. a `ClickThroughRegion` D-Bus
    /// mirror) call this without touching the surface.
    pub fn cards_input_region<W, E>(&self, window: &W, extras: E) -> Region
    where
        W: IsA<Native> + IsA<Widget>,
        E: IntoIterator<Item = Widget>,
    {
        let (transform_x, transform_y) = window.surface_transform();
        let region = self.cards_region();
        if let Some(bounds) = self.compute_bounds(window) {
            region.translate((bounds.x() + transform_x as f32).round() as i32, (bounds.y() + transform_y as f32).round() as i32);
        }
        let mut rects = Vec::new();
        let mut push = |widget: &Widget| {
            if widget.is_visible()
                && let Some(mut bounds) = widget.compute_bounds(window)
            {
                bounds.offset(transform_x as f32, transform_y as f32);
                // One pixel of slack covers the anti-aliased rim; the
                // enclosing i32 rect keeps every touched pixel inside.
                rects.push(Rect::<Pixels<f64>>::from(bounds).outset(Pixels::new(1.0)).to_i32_enclosing().into());
            }
        };
        // Window chrome: a CSD titlebar is an internal child of the
        // window - `titlebar()` only knows a custom one. Without its
        // rect the window could not be dragged, resized or closed.
        let mut child = window.first_child();
        while let Some(widget) = child {
            if widget.has_css_class("titlebar") {
                push(&widget);
                break;
            }
            child = widget.next_sibling();
        }
        for widget in extras {
            push(&widget);
        }
        if let Err(error) = region.union(&Region::create_rectangles(&rects)) {
            warn!(%error, "failed to union input region extras");
        }
        region
    }

    /// Computes [`Self::cards_input_region`] and applies it via
    /// `surface.set_input_region` - no-op before the window is
    /// realized. The caller gates *when* this runs (passthrough
    /// opacity, click-through mode, frame-clock `layout` hooks) and
    /// owns [`Self::set_input_region_managed`]; the board owns only
    /// the geometry.
    pub fn sync_cards_input_region<W, E>(&self, window: &W, extras: E)
    where
        W: IsA<Native> + IsA<Widget>,
        E: IntoIterator<Item = Widget>,
    {
        let Some(surface) = window.surface() else { return };
        let region = self.cards_input_region(window, extras);
        surface.set_input_region(Some(&region));
    }

    /// Shows or hides the card's whole transform stack. A hidden card keeps
    /// its geometry and entry, drops out of [`Self::cards_region`] and can be
    /// re-shown here - the menu-driven counterpart of [`Self::remove_card`].
    /// Emits `card-visibility-changed` with the card.
    pub fn set_card_visible(&self, id: &CardId, visible: bool) -> Result<(), BoardError> {
        let card = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return Err(BoardError::UnknownCard(id.clone()));
            };
            if entry.scaling.is_visible() == visible {
                return Ok(());
            }
            entry.scaling.set_visible(visible);
            self.sync_satellites(entry);
            entry.card.clone()
        };
        self.emit_by_name::<()>(BoardSignal::CardVisibilityChanged.name(), &[&card]);
        // Owned cards (`closes_with`) follow their owner's
        // visibility - hidden panels reappear when the owner does.
        for owned in self.cards_closing_with(id) {
            let _ = self.set_card_visible(&owned, visible);
        }
        self.emit_geometry_changed();
        Ok(())
    }

    /// Opens or closes the card's whole satellite set. The initial
    /// state comes from `CardSatellites::open`; a closed set hides
    /// like a folded card hides it - placements keep resolving in the
    /// background, so reopening lands on current positions. With
    /// animations enabled the satellites stagger-tween between the
    /// collapsed seed and their resolved placements (Phase 5).
    pub fn set_satellites_open(&self, id: &CardId, open: bool) -> Result<(), BoardError> {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return Err(BoardError::UnknownCard(id.clone()));
        };
        // Transitions begin from the pre-flip state: `begin`'s close
        // eligibility checks the logical `open` flag, so the flag commit
        // happens only after the batch was created.
        self.begin_satellite_transitions(entry, open, false);
        for satellite in entry.satellites.borrow().iter() {
            satellite.open.set(open);
        }
        self.sync_satellites(entry);
        Ok(())
    }

    /// Whether the card's satellite set is open - `None` for an
    /// unknown card, `true` for a card without satellites.
    pub fn satellites_open(&self, id: &CardId) -> Option<bool> {
        let cards = self.imp().cards.borrow();
        let entry = cards.get(id)?;
        Some(entry.satellites.borrow().first().is_none_or(|satellite| satellite.open.get()))
    }

    /// Sets the card's satellite rotation semantics:
    /// `CoRotate` turns the whole arrangement with the card,
    /// `KeepCardAngle` keeps the dock positions rotating but the
    /// satellite widgets screen-upright, `CounterRotate` keeps the
    /// orbit fixed on screen. Applies live - the set re-resolves
    /// immediately, new positions tween in with the usual
    /// retarget transition.
    pub fn set_card_satellite_rotation_mode(&self, id: &CardId, mode: SatelliteRotationMode) -> Result<(), BoardError> {
        {
            let mut cards = self.imp().cards.borrow_mut();
            let Some(entry) = cards.get_mut(id) else {
                return Err(BoardError::UnknownCard(id.clone()));
            };
            let mut satellites = entry.config.satellites.clone().unwrap_or_default();
            if satellites.rotation_mode == mode {
                return Ok(());
            }
            satellites.rotation_mode = mode;
            entry.config.satellites = Some(satellites);
        }
        let cards = self.imp().cards.borrow();
        if let Some(entry) = cards.get(id) {
            self.sync_satellites(entry);
        }
        Ok(())
    }

    /// The seat the card is currently assigned to, if any - the
    /// explicit `CardConfig::seat` or the seat it was passed to.
    /// Independent of the card's visual rotation.
    pub fn card_seat(&self, id: &CardId) -> Option<Seat> {
        self.imp().cards.borrow().get(id).and_then(|entry| entry.seat.get())
    }

    /// Assigns the card to a seat (or clears the assignment with
    /// `None`). Emits `card-seat-changed` on the card when the
    /// assignment differs; position and rotation are untouched.
    pub fn set_card_seat(&self, id: &CardId, seat: Option<Seat>) -> Result<(), BoardError> {
        let members = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return Err(BoardError::UnknownCard(id.clone()));
            };
            // `seat_scope = Group` assigns the whole component - a
            // seated cluster belongs to the one seat.
            self.scoped_members(id, entry.config.couple_ops.seat_scope)
        };
        let mut changed = Vec::new();
        {
            let cards = self.imp().cards.borrow();
            for member in &members {
                if let Some(entry) = cards.get(member)
                    && entry.seat.get() != seat
                {
                    entry.seat.set(seat);
                    changed.push(entry.card.clone());
                }
            }
        }
        for card in changed {
            card.emit_card_seat_changed();
        }
        Ok(())
    }

    /// Whether the card is pinned to the screen (`CardConfig::sticky`).
    pub fn card_sticky(&self, id: &CardId) -> Result<bool, BoardError> {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return Err(BoardError::UnknownCard(id.clone()));
        };
        Ok(entry.sticky.get())
    }

    /// Pins the card to the screen (`sticky = true`) or releases it
    /// back onto the workspace (`false`). A sticky card ignores the
    /// `View` camera entirely: it keeps its on-screen position,
    /// rotation and zoom while the view pans, zooms or rotates, and
    /// it clamps against the widget rect.
    ///
    /// Toggling never moves the card visually: the stored geometry
    /// switches space at the seam - pinning captures the current
    /// rendered geometry into widget pixels, releasing maps it back
    /// through `to_workspace`. Sticky cards are skipped by
    /// [`Self::apply_layout`], and passing one to a seat releases the
    /// pin first (`rotate_to_next_user`,
    /// `rotate_to_next_occupied_seat`).
    ///
    /// Returns [`BoardError::UnknownCard`] for an id not on the board.
    pub fn set_card_sticky(&self, id: &CardId, sticky: bool) -> Result<(), BoardError> {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return Err(BoardError::UnknownCard(id.clone()));
        };
        if entry.sticky.get() == sticky {
            return Ok(());
        }
        let view = self.view();
        let widget = self.widget_bounds();
        if sticky {
            // Workspace -> screen: capture the rendered geometry.
            if !widget.is_degenerate() {
                entry.position.set(CardPosition::from(view.to_widget(entry.position.get().into(), widget)));
            }
            entry.rotation.set((entry.rotation.get() + view.rotation).normalized());
            entry.scale.set(ScaleFactor::new(entry.scale.get().value() * self.view_zoom()));
        } else {
            // Screen -> workspace: map back through the view.
            if !widget.is_degenerate() {
                entry.position.set(CardPosition::from(view.to_workspace(entry.position.get().into(), widget)));
            }
            entry.rotation.set((entry.rotation.get() - view.rotation).normalized());
            entry.scale.set(ScaleFactor::new(entry.scale.get().value() / self.view_zoom()));
        }
        entry.sticky.set(sticky);
        self.sync_rendered_transform(entry);
        self.clamp_entry(entry);
        drop(cards);
        self.emit_geometry_changed();
        Ok(())
    }

    /// Whether the card's transform stack is currently shown.
    pub fn is_card_visible(&self, id: &CardId) -> Result<bool, BoardError> {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return Err(BoardError::UnknownCard(id.clone()));
        };
        Ok(entry.scaling.is_visible())
    }

    /// Whether the card offers its close affordance - the runtime
    /// state toggled by [`Self::set_card_closable`].
    pub fn is_card_closable(&self, id: &CardId) -> Result<bool, BoardError> {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return Err(BoardError::UnknownCard(id.clone()));
        };
        Ok(entry.closable.get())
    }

    /// Shows or hides the card's close affordance at runtime - the
    /// live counterpart of `CardConfig::closable`, which only builds
    /// the button at mount.
    ///
    /// An existing close button flips visibility; a card mounted
    /// `closable: false` gets its button built lazily and appended
    /// at the header's end. Cards without a header strip (curved
    /// shapes, headerless chrome) get no button - they keep the
    /// affordance only when a `ChromeElement::Close` slot was
    /// mounted. Closing programmatically (`close_card`) is
    /// unaffected either way.
    pub fn set_card_closable(&self, id: &CardId, closable: bool) -> Result<(), BoardError> {
        let card = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return Err(BoardError::UnknownCard(id.clone()));
            };
            if entry.closable.get() == closable {
                return Ok(());
            }
            entry.closable.set(closable);
            entry.card.clone()
        };
        let imp = card.imp();
        if let Some(button) = imp.close_button.get() {
            button.set_visible(closable);
        } else if closable {
            // The card mounted without the affordance - build the
            // button lazily and append it at the header's end.
            let button = card.build_close_button();
            let _ = imp.close_button.set(button.clone());
            match imp.header.get() {
                Some(header) => {
                    if let Some(header) = header.downcast_ref::<gtk4::Box>() {
                        header.append(&button);
                    }
                    #[cfg(feature = "adwaita")]
                    if let Some(header) = header.downcast_ref::<libadwaita::HeaderBar>() {
                        header.pack_end(&button);
                    }
                }
                None => {
                    debug!(card = %id, "set_card_closable(true) on a card without a header - no button mounted");
                }
            }
        }
        Ok(())
    }

    /// Ids of the cards owned by `id` (`CardConfig::closes_with`) -
    /// the cascade `remove_card` and `set_card_visible` follow.
    fn cards_closing_with(&self, id: &CardId) -> Vec<CardId> {
        self.imp()
            .cards
            .borrow()
            .values()
            .filter(|entry| entry.config.closes_with.as_ref() == Some(id))
            .map(|entry| entry.card.id())
            .collect()
    }

    /// The anchor's resolved position for `entry`, composed of the
    /// raw anchor resolution, the `stack_gap` accumulation along the
    /// anchor's stack direction and the `anchor_offset` nudge.
    fn anchored_position(&self, entry: &CardEntry, bounds: &Rect<Pixels>, footprint: Vec2<Pixels>) -> CardPosition {
        let anchor = entry.config.position;
        let mut position = anchor.resolve(bounds, footprint, entry.config.anchor_margin);
        if let Some(gap) = entry.config.stack_gap {
            position = position.translated(self.stack_offset(&anchor, entry, gap));
        }
        position.translated(entry.config.anchor_offset)
    }

    /// How far along the anchor's `stack_direction` `entry` sits: the
    /// sum of every stacked sibling mounted before it (insertion
    /// sequence) of the sibling's tangent extent plus `gap`.
    /// `Explicit` anchors never stack.
    fn stack_offset(&self, anchor: &CardAnchor, entry: &CardEntry, gap: Pixels) -> Vec2<Pixels> {
        let Some(direction) = anchor.stack_direction() else {
            return Vec2::ZERO;
        };
        let cards = self.imp().cards.borrow();
        let mut distance = 0.0;
        for sibling in cards.values() {
            if std::ptr::eq(sibling, entry) || sibling.sequence >= entry.sequence || sibling.config.stack_gap.is_none() || sibling.config.position != *anchor {
                continue;
            }
            let extent = self.workspace_card_size(sibling);
            distance += extent.x * direction.x + extent.y * direction.y + gap.as_f64();
        }
        direction * distance
    }

    /// Rotated footprint rasterized from the card's natural size, scale and
    /// rotation, centered on its board position.
    fn entry_footprint(&self, entry: &CardEntry) -> Region {
        self.rendered_entry_footprint(entry).unwrap_or_else(|| self.model_entry_footprint(entry))
    }

    /// Footprint of the transform stack as it is actually rendered: the
    /// scaling widget's live position on the card layer, its rendered
    /// scale and its rendered rotation. The input region must track the
    /// rendered quad - `entry.position`/`entry.scale` can run ahead of
    /// `apply_position`/`sync_rendered_transform`, and an idle frame
    /// clock would freeze a stale model-derived region on the surface
    /// while the cards visibly sit elsewhere. `ScalingLayout` centers
    /// the natural-size child inside the stack's allocation, so the
    /// footprint centers on the allocation center.
    fn rendered_entry_footprint(&self, entry: &CardEntry) -> Option<Region> {
        let layer = self.card_layer()?;
        let allocated = entry.scaling.allocated_size().to_f64().with_unit::<Pixels>();
        if allocated.x <= 0.0 || allocated.y <= 0.0 {
            return None;
        }
        let (_, natural) = entry.card.measure_size();
        let size = natural.to_f64().with_unit::<Pixels>() * entry.scaling.scale();
        if size.x <= 0.0 || size.y <= 0.0 {
            return None;
        }
        let center = Vec2::<Pixels>::from(layer.child_position(&entry.scaling)) + allocated / 2.0;
        let footprint = Rect::<Pixels>::centered(center, size);
        footprint
            .rotated_region(entry.rotation_widget.rotation())
            .map_err(|error| warn!(%error, "failed to build card footprint region"))
            .ok()
    }

    /// Model-projected footprint for the frames before the transform
    /// stack has a live allocation - [`Self::rendered_entry_footprint`]
    /// takes over once `entry.scaling` is realized.
    fn model_entry_footprint(&self, entry: &CardEntry) -> Region {
        let (_, natural) = entry.card.measure_size();
        let (excursion, zoom) = self.render_transform(entry);
        let scale = entry.scale.get().value() * zoom * self.card_view_zoom(entry);
        let view = self.card_view(entry);
        let center = view.to_widget(entry.position.get().into(), self.widget_bounds());
        let footprint = Rect::<Pixels>::centered(center, natural.to_f64().with_unit::<Pixels>() * scale);
        footprint
            .rotated_region(entry.rotation.get() + excursion + view.rotation)
            .unwrap_or_else(|error| {
                warn!(%error, "failed to build card footprint region");
                Region::create()
            })
    }

    /// Whether an external consumer manages the surface input region.
    pub fn input_region_managed(&self) -> bool {
        self.imp().input_region_managed.get()
    }

    /// Hands the surface input region to an external consumer: the board
    /// stops resetting it on every allocation (its default defense against
    /// `RotationWidget`'s own region narrowing). Consumers computing custom
    /// input regions - e.g. restricting input to cards plus chrome in
    /// touch-passthrough overlays - must set this so their region survives
    /// the next layout pass.
    pub fn set_input_region_managed(&self, managed: bool) {
        self.imp().input_region_managed.set(managed);
    }

    /// Reconciles model and render state after each allocation pass -
    /// resolves pending anchors, syncs card transforms to the view and
    /// re-clamps. Called by the board's own layout manager
    /// (`FloatingBoardLayout::allocate`): GTK4 delegates allocation to
    /// the layout manager for widgets that have one (like `GtkBox`), so
    /// a `size_allocate` vfunc would never run.
    pub(crate) fn on_board_allocated(&self) {
        // smearor-wrot-rotation is designed for layer-shell surfaces and
        // narrows the surface input region to each card's footprint on every
        // allocation. Inside the board all card allocations run through this
        // pass, so restoring the full input region here wins per layout pass.
        // Skipped while a consumer manages the region itself
        // (`set_input_region_managed`) - e.g. touch-passthrough overlays that
        // restrict input to the cards.
        if !self.imp().input_region_managed.get()
            && let Some(surface) = self.native().and_then(|native| native.surface())
        {
            surface.set_input_region(None);
        }
        let workspace = self.workspace_bounds();
        if workspace.is_degenerate() {
            return;
        }
        let mut resolved = false;
        let mut changed = false;
        {
            let cards = self.imp().cards.borrow();
            for entry in cards.values() {
                if entry.pending_anchor.borrow().is_some() {
                    // Sticky anchors resolve against the widget rect -
                    // their geometry lives in screen coordinates.
                    let bounds = match entry.sticky.get() {
                        true => self.widget_bounds(),
                        false => workspace,
                    };
                    let footprint = self.workspace_card_size(entry);
                    entry.position.set(self.anchored_position(entry, &bounds, footprint));
                    entry.pending_anchor.borrow_mut().take();
                    resolved = true;
                }
                // Reconcile render state with position state on every
                // allocation: `gtk4::Fixed` positions are only ever moved via
                // apply_position, so cards added before the first allocation
                // would otherwise stay at (0,0). The view zoom can also
                // change with the allocation (a `Fixed` workspace fits to
                // the widget), so the rendered transform is re-synced.
                changed |= self.sync_rendered_transform(entry);
            }
        }
        self.clamp_all();
        // Every write in the loop above (scale, rotation, `move_`)
        // invalidates `stack_top_left`'s inputs - the scaling widget's
        // new allocation only exists next pass - so a changed pass must
        // request one more. `queue_resize`/`queue_allocate` issued from
        // inside the allocate cycle get dropped, so the request goes
        // through a one-shot idle - otherwise the frame clock can go
        // idle mid-settle and freeze the divergence until the next
        // pointer event forces a frame (the board visibly jumping).
        if changed {
            let board = self.downgrade();
            glib::idle_add_local_once(move || {
                if let Some(board) = board.upgrade() {
                    board.queue_resize();
                }
            });
        }
        if resolved {
            self.emit_geometry_changed();
        }
    }

    /// `notify::rotation` on the card's `RotatedLayout`: re-centers the card
    /// (the rotated bounding box changes size), clamps and emits signals.
    fn on_card_rotated(&self, id: &CardId) {
        let (card, excursion) = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            // While the fold morph or a board-driven rotation tween
            // drives the rotation widget the rendered angle is a
            // transient pose excursion, not a logical rotation -
            // writing it back would fold the excursion into the
            // model, and emitting `card-rotated` would publish
            // intermediate frames as contract values.
            let folding = entry.fold_animation.try_borrow().map(|slot| slot.is_some()).unwrap_or(true);
            // `try_borrow_mut` distinguishes the two notify sources:
            // the tween tick holds the slot mutably while posing, so
            // a failed borrow means this notify IS the excursion -
            // suppress the write-back. A borrowable occupied slot
            // means an outside write raced the tween (layout restore,
            // quad/drag transforms, an instant `set_rotation`) - last
            // writer wins: cancel the tween and let the write
            // through as a normal model write.
            let tweening = match entry.rotation_animation.try_borrow_mut() {
                Err(_) => true,
                Ok(mut slot) => {
                    if slot.take().is_some() {
                        entry.rotation_animation_generation.set(entry.rotation_animation_generation.get().incremented());
                        entry.tween_render_rotation.set(Radians::ZERO);
                        entry.tween_render_zoom.set(ViewScaleFactor::ONE);
                    }
                    false
                }
            };
            let excursion = folding || tweening;
            // The widget carries card rotation + view rotation; the model
            // keeps the workspace part. Synced before position/clamp work
            // reads it.
            if !excursion {
                entry.rotation.set(entry.rotation_widget.rotation() - self.card_view(entry).rotation);
            }
            // smearor-wrot-rotation queues allocation rather than resize, so
            // the RotatedLayout measure would stay stale; `layout_changed`
            // invalidates the measure chain and a 90 degree turn correctly
            // swaps the child's width/height.
            if let Some(manager) = entry.rotation_widget.layout_manager() {
                manager.layout_changed();
            }
            entry.scaling.queue_resize();
            self.apply_position(entry);
            self.clamp_entry(entry);
            (entry.card.clone(), excursion)
        };
        if !excursion {
            card.emit_card_rotated();
        }
        self.emit_geometry_changed();
    }

    /// Slot activation at sequence begin: the quad drags are `exclusive`,
    /// so GTK's own `GtkGestureSingle` distribution hands each slot a
    /// different touch sequence and `begin` only fires for the sequence this
    /// slot actually owns. The slot records the finger's workspace
    /// position at touch-down, not only once GTK recognizes a drag.
    /// Routes a raw touch event from the quad tracker: `TouchBegin`
    /// registers the sequence as a live point, `TouchUpdate` moves it and
    /// feeds the similarity transform, `TouchEnd`/`TouchCancel` removes it.
    fn on_quad_touch_event(
        &self,
        id: &CardId,
        controller: &gtk4::EventControllerLegacy,
        event: &gtk4::gdk::Event,
        card_drag: Option<&gtk4::GestureDrag>,
        click: &gtk4::GestureClick,
    ) {
        let event_type = event.event_type();
        if !matches!(event_type, EventType::TouchBegin | EventType::TouchUpdate | EventType::TouchEnd | EventType::TouchCancel) {
            return;
        }
        // `event_sequence` is a plain (non-Option) binding - calling it on
        // sequence-less events asserts on a NULL pointer, so it may only run
        // after the touch-type check above.
        self.sweep_quad_touches(id);
        let sequence = event.event_sequence();
        match event_type {
            EventType::TouchBegin => {
                // Diagnostic: two TouchBegins for one physical contact
                // (slot + emulated/pointer dupe) would look identical
                // here - sequence address + device distinguishes them.
                debug!(card = %id, sequence = ?sequence, "quad touch begin");
                {
                    let cards = self.imp().cards.borrow();
                    if let Some(entry) = cards.get(id)
                        && let Some(point) = self.event_point_in_workspace(entry, controller, event)
                    {
                        self.activate_quad_touch(entry, sequence, point, card_drag, click);
                    }
                }
                self.emit_geometry_changed();
            }
            EventType::TouchUpdate => {
                {
                    let cards = self.imp().cards.borrow();
                    let Some(entry) = cards.get(id) else {
                        return;
                    };
                    let Some(point) = self.event_point_in_workspace(entry, controller, event) else {
                        return;
                    };
                    let tracked = {
                        let mut touches = entry.quad_touches.borrow_mut();
                        let Some(tracked) = touches.iter_mut().find(|touch| touch.sequence == sequence) else {
                            return;
                        };
                        tracked.point = point;
                        tracked.last_event = Instant::now();
                        touches.len()
                    };
                    debug!(card = %id, tracked, point = ?point, "quad touch update");
                    self.apply_quad_transform(entry);
                }
                self.emit_geometry_changed();
            }
            EventType::TouchEnd | EventType::TouchCancel => {
                self.release_quad_touch(id, &sequence);
            }
            _ => {}
        }
    }

    /// Attaches a `sequence-state-changed` watcher to every `Gesture`
    /// controller in the card subtree that does not have one yet. The
    /// watcher marks claimed sequences on the entry - the mark
    /// survives the gesture's own reset, which a `sequence_state`
    /// query would not. Walked lazily on each sweep so gestures
    /// children add at runtime are covered too.
    fn watch_claims(&self, entry: &CardEntry) {
        let root = entry.scaling.clone().upcast::<gtk4::Widget>();
        let card_id = entry.card.id();
        let mut stack = vec![root];
        while let Some(widget) = stack.pop() {
            for controller in widget.observe_controllers().iter::<glib::Object>() {
                let Ok(controller) = controller else {
                    continue;
                };
                let Some(gesture) = controller.downcast_ref::<gtk4::Gesture>() else {
                    continue;
                };
                // The wrapper reference is a temporary - the stable
                // identity is the underlying GObject pointer.
                let address = glib::translate::ToGlibPtr::<*mut gtk4::ffi::GtkGesture>::to_glib_none(&gesture).0 as usize;
                if !entry.watched.borrow_mut().insert(address) {
                    continue;
                }
                let board_weak = self.downgrade();
                let card_id = card_id.clone();
                gesture.connect_sequence_state_changed(move |_, sequence, state| {
                    if state != EventSequenceState::Claimed {
                        return;
                    }
                    if let (Some(board), Some(sequence)) = (board_weak.upgrade(), sequence) {
                        let cards = board.imp().cards.borrow();
                        if let Some(entry) = cards.get(&card_id) {
                            entry.claimed.borrow_mut().insert(sequence.clone(), Instant::now());
                        }
                    }
                });
            }
            let mut child = widget.first_child();
            while let Some(ref sibling) = child {
                stack.push(sibling.clone());
                child = sibling.next_sibling();
            }
        }
    }

    /// Drops tracked touches that are no longer live. Two cases:
    /// a touch *claimed* by another gesture (its remaining events are routed
    /// to the claimer only) and a touch that went *silent* - its `TouchEnd`
    /// already went to a claimer or was lost on the wire, so only the event
    /// timestamp reveals it is dead. Without the sweep a dead touch lingers
    /// as a phantom point, keeps the transform "active" for a single new
    /// finger and distorts radius/angle. Claims are checked against every
    /// gesture in the card subtree - the board's own click/drag as well as
    /// child widgets (buttons, toggles), even ones added at runtime.
    fn sweep_quad_touches(&self, id: &CardId) {
        let pruned = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            self.watch_claims(entry);
            // Slot ids recycle: a mark older than the stale window can
            // only belong to a press that already ended - expire it so
            // the next touch on the same slot is not shadowed.
            entry.claimed.borrow_mut().retain(|_, ts| ts.elapsed() < QUAD_STALE);
            let pruned = {
                let mut touches = entry.quad_touches.borrow_mut();
                let claimed = entry.claimed.borrow();
                let before = touches.len();
                touches.retain(|touch| touch.last_event.elapsed() < QUAD_STALE && !claimed.contains_key(&touch.sequence));
                before - touches.len()
            };
            if pruned > 0 {
                debug!(card = %id, pruned, "quad touches pruned (claimed or stale)");
                if entry.quad_touches.borrow().len() >= QUAD_MIN_POINTS {
                    self.refresh_quad_baseline(entry);
                } else if let Some(baseline) = entry.quad_baseline.borrow_mut().take() {
                    self.unpin_quad_members(&baseline);
                }
            }
            pruned
        };
        if pruned > 0 {
            self.emit_geometry_changed();
        }
    }

    /// Drops a quad touch: re-baselines for the remaining fingers or
    /// finishes the transform and emits the collected signals.
    fn release_quad_touch(&self, id: &CardId, sequence: &gtk4::gdk::EventSequence) {
        let (card, moved, rotated, scaled) = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            let active = {
                let mut touches = entry.quad_touches.borrow_mut();
                let Some(index) = touches.iter().position(|touch| touch.sequence == *sequence) else {
                    return;
                };
                touches.remove(index);
                entry.claimed.borrow_mut().remove(sequence);
                touches.len()
            };
            debug!(card = %id, active, "quad touch released");
            if active >= QUAD_MIN_POINTS {
                // A finger left while the transform is still running: snap a
                // fresh baseline so the remaining fingers continue smoothly.
                self.refresh_quad_baseline(entry);
                (entry.card.clone(), false, false, false)
            } else {
                let baseline = entry.quad_baseline.borrow_mut().take();
                self.clamp_entry(entry);
                let flags = baseline.map(|b| (b.moved, b.rotated, b.scaled)).unwrap_or_default();
                (entry.card.clone(), flags.0, flags.1, flags.2)
            }
        };
        if moved {
            card.emit_card_moved();
        }
        if rotated {
            card.emit_card_rotated();
        }
        if scaled {
            card.emit_card_scaled();
        }
        self.emit_geometry_changed();
    }

    /// Activates a quad touch: records the finger's workspace position,
    /// denies the card's own drag once the transform threshold is reached
    /// (no double-move while the quad transform runs) and (re-)takes the
    /// baseline snapshot.
    fn activate_quad_touch(
        &self,
        entry: &CardEntry,
        sequence: gtk4::gdk::EventSequence,
        point: Vec2<Pixels>,
        card_drag: Option<&gtk4::GestureDrag>,
        click: &gtk4::GestureClick,
    ) {
        if entry.claimed.borrow().contains_key(&sequence) {
            debug!(point = ?point, "quad touch skipped - sequence claimed");
            return;
        }
        let active = {
            let mut touches = entry.quad_touches.borrow_mut();
            touches.push(TrackedTouch {
                sequence,
                point,
                last_event: Instant::now(),
            });
            touches.len()
        };
        debug!(active, point = ?point, "quad touch activated");
        if active == QUAD_MIN_POINTS {
            debug!("quad transform active - denying card drag and click");
            if let Some(card_drag) = card_drag {
                deny_gesture(card_drag);
            }
            // GestureClick claims every sequence on press; the claim
            // steals the first touch's remaining events and makes the
            // sweep prune it, so the tracker could never
            // reach two live points. Denying releases the claims - both
            // sequences stream to the tracker again (raise-on-release
            // is suppressed mid-gesture).
            deny_gesture(click);
        }
        if active >= QUAD_MIN_POINTS {
            self.refresh_quad_baseline(entry);
        }
    }

    /// Touch position of a raw event in widget coordinates - delegates to
    /// the layer, which owns the target coordinate space.
    fn event_point_in_layer(&self, controller: &EventControllerLegacy, event: &gtk4::gdk::Event) -> Option<Vec2<Pixels>> {
        self.card_layer()?.event_pointer(controller, event)
    }

    /// Touch position of a raw event in workspace coordinates - the
    /// layer point mapped back through the view (input path). `None`
    /// while the widget is degenerate (the inverse map cannot scale
    /// by zero).
    fn event_point_in_workspace(&self, entry: &CardEntry, controller: &EventControllerLegacy, event: &gtk4::gdk::Event) -> Option<Vec2<Pixels>> {
        let widget = self.widget_bounds();
        if widget.is_degenerate() {
            return None;
        }
        let layer_point = self.event_point_in_layer(controller, event)?;
        // Sticky cards live in widget coordinates - their input path
        // skips the view inverse just like their render path does.
        match entry.sticky.get() {
            true => Some(layer_point),
            false => Some(self.view().to_workspace(layer_point, widget)),
        }
    }

    /// Takes a fresh baseline: current geometry plus the live quad points.
    /// Called on activation and whenever the point count changes, so adding
    /// or lifting fingers never produces a jump. A linked card under at
    /// least one `Group` scope snapshots the component members too -
    /// the quad then fans the similarity out to the whole formation.
    fn refresh_quad_baseline(&self, entry: &CardEntry) {
        let points: Vec<Vec2<Pixels>> = entry.quad_touches.borrow().iter().map(|touch| touch.point).collect();
        let previous = entry.quad_baseline.borrow_mut().take();
        if points.len() < QUAD_MIN_POINTS {
            if let Some(previous) = &previous {
                self.unpin_quad_members(previous);
            }
            return;
        }
        let (moved, rotated, scaled) = previous.as_ref().map(|b| (b.moved, b.rotated, b.scaled)).unwrap_or_default();
        debug!(points = ?points, position = ?entry.position.get(), scale = entry.scale.get().value(), rotation_deg = entry.rotation.get().to_degrees(), "quad baseline snapshot");
        let members = self.quad_members(entry, previous.as_ref());
        if let Some(previous) = &previous {
            // Members that dropped out of the snapshot release their pin.
            for stale in previous.members.iter().filter(|stale| !members.iter().any(|member| member.card == stale.card)) {
                if let Some(stale_entry) = self.imp().cards.borrow().get(&stale.card) {
                    stale_entry.pose_owners.set(stale_entry.pose_owners.get().saturating_sub(1));
                }
            }
        }
        entry.quad_baseline.replace(Some(QuadBaseline {
            position: entry.position.get(),
            scale: entry.scale.get(),
            rotation: entry.rotation.get(),
            points,
            moved,
            rotated,
            scaled,
            applied_angle: RotationRad::ZERO,
            members,
        }));
    }

    /// The linked members a quad transform fans out to: empty unless
    /// the card is linked and at least one of move/rotate/scale is
    /// `Group`-scoped. New members get pinned pose-owned so a running
    /// sim follows their poses instead of writing back; change flags
    /// carry over from the previous baseline.
    fn quad_members(&self, entry: &CardEntry, previous: Option<&QuadBaseline>) -> Vec<QuadMemberBaseline> {
        let ops = entry.config.couple_ops;
        let grouped = ops.move_scope == OpScope::Group || ops.rotate_scope == OpScope::Group || ops.scale_scope == OpScope::Group;
        if !grouped {
            return Vec::new();
        }
        let component = self.imp().couples.borrow().component_of(&entry.card.id());
        if component.len() < 2 {
            return Vec::new();
        }
        let sim_on = self.sim_config().enabled;
        let cards = self.imp().cards.borrow();
        component
            .iter()
            .filter(|member| **member != entry.card.id())
            .filter_map(|member| {
                let member_entry = cards.get(member)?;
                let carried = previous.and_then(|previous| previous.members.iter().find(|pm| pm.card == *member));
                if carried.is_none() && sim_on {
                    member_entry.pose_owners.set(member_entry.pose_owners.get() + 1);
                }
                let (moved, rotated, scaled) = carried.map(|pm| (pm.moved, pm.rotated, pm.scaled)).unwrap_or_default();
                Some(QuadMemberBaseline {
                    card: member.clone(),
                    position: member_entry.position.get(),
                    scale: member_entry.scale.get(),
                    rotation: member_entry.rotation.get(),
                    moved,
                    rotated,
                    scaled,
                })
            })
            .collect()
    }

    /// Releases the pose-owner pins a dropped quad baseline held on
    /// linked members.
    fn unpin_quad_members(&self, baseline: &QuadBaseline) {
        if baseline.members.is_empty() {
            return;
        }
        let cards = self.imp().cards.borrow();
        for member in &baseline.members {
            if let Some(entry) = cards.get(&member.card) {
                entry.pose_owners.set(entry.pose_owners.get().saturating_sub(1));
            }
        }
    }

    /// Applies the similarity transform fitted between the baseline point
    /// cloud and the current points: the card center follows the same
    /// rotation/scale/translation the fingers describe.
    fn apply_quad_transform(&self, entry: &CardEntry) {
        let current: Vec<Vec2<Pixels>> = entry.quad_touches.borrow().iter().map(|touch| touch.point).collect();
        let mut baseline_ref = entry.quad_baseline.borrow_mut();
        let Some(baseline) = baseline_ref.as_mut() else {
            return;
        };
        let Some(fit) = SimilarityTransform::fit(&baseline.points, &current) else {
            return;
        };
        // Finger crossings through the centroid flip the point-cloud angle
        // by ~180° in a single update - far faster than a real hand can
        // rotate. Re-baseline on such jumps instead of applying them.
        if baseline.applied_angle.signed_delta_to(fit.rotation).abs() > QUAD_ANGLE_JUMP {
            drop(baseline_ref);
            self.refresh_quad_baseline(entry);
            return;
        }
        baseline.applied_angle = fit.rotation;
        let angle = if entry.config.rotatable { fit.rotation } else { RotationRad::ZERO };
        let scale = if entry.config.scalable {
            ScaleFactor::new(baseline.scale.value() * fit.scale.as_f64()).clamped(&entry.config.scale_limits)
        } else {
            baseline.scale
        };
        debug!(
            fitted_angle_deg = fit.rotation.to_degrees(),
            fitted_scale = fit.scale.as_f64(),
            applied_angle_deg = angle.to_degrees(),
            applied_scale = scale.value(),
            centroid_now = ?fit.current_centroid,
            "quad transform computed"
        );
        let applied_ratio = scale / baseline.scale;
        if entry.config.draggable {
            // The center follows the gated/clamped transform, not the raw
            // fit, so `apply` is recomputed with the effective angle/ratio.
            let rel = baseline.position.0 - fit.baseline_centroid;
            let position = CardPosition::from(fit.current_centroid + rel.rotated(angle) * f64::from(applied_ratio));
            if position != entry.position.get() {
                baseline.moved = true;
                entry.position.set(position);
            }
        }
        if entry.config.rotatable {
            let rendered = baseline.rotation + angle + self.card_view(entry).rotation;
            if rendered.signed_delta_to(entry.rotation_widget.rotation()).abs() > RotationRad::from_degrees(0.01) {
                baseline.rotated = true;
                entry.rotation_widget.set_rotation(SmearorRotation::from(rendered));
            }
        }
        if entry.config.scalable && scale != entry.scale.get() {
            baseline.scaled = true;
            entry.scale.set(scale);
            entry.scaling.set_scale(scale.value() * self.card_view_zoom(entry));
        }
        // Group-scoped dimensions fan the same similarity out to the
        // linked members: angle and ratio gated by their scopes, the
        // orbit around the fitted centroid.
        let ops = entry.config.couple_ops;
        let group_angle = match entry.config.rotatable && ops.rotate_scope == OpScope::Group {
            true => angle,
            false => RotationRad::ZERO,
        };
        let group_ratio = match entry.config.scalable && ops.scale_scope == OpScope::Group {
            true => f64::from(applied_ratio),
            false => 1.0,
        };
        let member_updates: Vec<(CardId, CardPosition, RotationRad, ScaleFactor)> =
            match ops.move_scope == OpScope::Group || group_angle != RotationRad::ZERO || group_ratio != 1.0 {
                false => Vec::new(),
                true => baseline
                    .members
                    .iter()
                    .map(|member| {
                        let rel = Vec2::from(member.position) - fit.baseline_centroid;
                        (
                            member.card.clone(),
                            CardPosition::from(fit.current_centroid + rel.rotated(group_angle) * group_ratio),
                            member.rotation + group_angle,
                            ScaleFactor::new(member.scale.value() * group_ratio),
                        )
                    })
                    .collect(),
            };
        for member in baseline.members.iter_mut() {
            if member_updates.iter().any(|(id, ..)| id == &member.card) {
                member.moved = true;
                member.rotated |= group_angle != RotationRad::ZERO;
                member.scaled |= group_ratio != 1.0;
            }
        }
        drop(baseline_ref);
        self.apply_position(entry);
        if entry.config.bounds_mode == BoundsMode::Contained {
            self.clamp_entry(entry);
        }
        for (member_id, position, rotation, scale) in member_updates {
            let cards = self.imp().cards.borrow();
            let Some(member_entry) = cards.get(&member_id) else {
                continue;
            };
            member_entry.position.set(position);
            let scale = scale.clamped(&member_entry.config.scale_limits);
            member_entry.scale.set(scale);
            member_entry.scaling.set_scale(scale.value() * self.card_view_zoom(member_entry));
            let rendered = rotation + self.card_view(member_entry).rotation;
            member_entry.rotation_widget.set_rotation(SmearorRotation::from(rendered));
            self.apply_position(member_entry);
            if member_entry.config.bounds_mode == BoundsMode::Contained {
                self.clamp_entry(member_entry);
            }
        }
    }

    /// Records the card position and the pointer's workspace position at
    /// drag begin; the update delta is measured between two workspace pointer
    /// samples, which stays stable while the card follows the pointer.
    fn on_card_drag_begin(&self, id: &CardId, gesture: &GestureDrag) {
        if let Some(entry) = self.imp().cards.borrow().get(id) {
            entry.drag_start.set(entry.position.get());
            entry.drag_grab.set(self.pointer_in_workspace(entry, gesture));
            entry.pose_owners.set(entry.pose_owners.get() + 1);
            entry.sim_dragging.set(true);
            entry.sim_velocity.set(Vec2::ZERO);
            entry.sim_sample.replace(None);
            // Snap tracking engages when the drag can couple (free slots)
            // or tear off (existing links).
            let linked = !self.imp().couples.borrow().links_of(id).is_empty();
            if linked || !self.free_slots(id).is_empty() {
                // A group move drives the other component members by
                // pose: pin them pose-owned so the simulation follows
                // instead of writing its stale body poses back. With
                // the sim on they stay `Dynamic` instead - the link
                // constraint carries them physically, collisions
                // included.
                let sim_on = self.sim_config().enabled;
                let cards = self.imp().cards.borrow();
                let peers: Vec<CardId> = self
                    .imp()
                    .couples
                    .borrow()
                    .component_of(id)
                    .into_iter()
                    .filter(|member| member != id)
                    .filter(|member| {
                        if let Some(member_entry) = cards.get(member) {
                            if !sim_on {
                                member_entry.pose_owners.set(member_entry.pose_owners.get() + 1);
                            }
                            true
                        } else {
                            false
                        }
                    })
                    .collect();
                self.imp().snap_drag.replace(Some(SnapDrag {
                    dragged: id.clone(),
                    candidate: None,
                    torn: false,
                    peers,
                    last: Instant::now(),
                    grabbed: Instant::now(),
                    locked: self.imp().couples.borrow().group_locked(id),
                    follow_velocity: Vec2::ZERO,
                    follow_budget: LINK_CONSTRAINT_MAX_SPEED * 0.2,
                    released: None,
                    last_delta: Vec2::ZERO,
                }));
                self.queue_slot_overlay();
            }
        }
    }

    /// Moves the card so it follows the pointer.
    ///
    /// `GestureDrag` reports offsets in the coordinate space of the drag
    /// source - which lives *inside* the rotating/scaling transform stack and
    /// *moves* with the card. Mapping that delta with `compute_point` under
    /// the current transform creates a feedback loop (the reference frame
    /// shifts as the card tracks the pointer) that shows up as jitter and
    /// roughly half pointer speed. Instead, the pointer's board position is
    /// taken straight from the event's surface coordinates, which are
    /// independent of the widget's own transform.
    fn on_card_drag_update(&self, id: &CardId, gesture: &GestureDrag, offset: Vec2<Pixels>) {
        let mut torn_links = Vec::new();
        {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            let delta = self.drag_delta(gesture, offset, entry);
            let mut position = entry.drag_start.get().translated(delta);
            let mut rotation_delta = RotationRad::ZERO;
            self.update_snap_drag(id, entry, gesture, &mut position, &mut rotation_delta, &mut torn_links);
            trace!(card = %id, delta = ?delta, position = ?(position.x().as_f64(), position.y().as_f64()), "drag update");
            if let Some(drag) = self.imp().snap_drag.borrow_mut().as_mut().filter(|drag| drag.dragged == *id) {
                drag.last_delta = delta;
            }
            // Under the impulse pull-in the body owns the pose: the
            // gesture still evaluates candidates and tears links, but
            // the card renders where the servo puts it.
            if !self.sim_pull_in(entry) {
                entry.position.set(position);
                self.apply_position(entry);
                if rotation_delta != RotationRad::ZERO {
                    let rendered = entry.rotation.get() + rotation_delta + self.card_view(entry).rotation;
                    entry.rotation_widget.set_rotation(SmearorRotation::from(rendered));
                }
                if entry.config.bounds_mode == BoundsMode::Contained {
                    self.clamp_entry(entry);
                }
            }
            self.track_sim_velocity(entry, gesture);
        }
        // Deferred out of the `cards` borrow: `decouple` mutates the graph
        // and emits signals whose handlers may call back into the board.
        for link in torn_links {
            if let Err(error) = self.decouple(link) {
                warn!(card = %id, %error, "tear-off decouple failed");
            }
        }
        self.emit_geometry_changed();
    }

    fn on_card_drag_end(&self, id: &CardId, gesture: &GestureDrag, offset: Vec2<Pixels>) {
        self.on_card_drag_update(id, gesture, offset);
        // An engaged pull-in outlives the gesture: `snap_drag` stays
        // for the dock servo, which finishes the physical seat and
        // commits it (or drops the pair on `SNAP_PULL_TIMEOUT`).
        let pull_in = {
            let cards = self.imp().cards.borrow();
            cards.get(id).is_some_and(|entry| self.sim_pull_in(entry))
        };
        debug!(card = %id, pull_in, "drag end");
        let snap = match pull_in {
            true => {
                let kept = self.imp().snap_drag.borrow().clone();
                if let Some(drag) = self.imp().snap_drag.borrow_mut().as_mut() {
                    drag.released = Some(Instant::now());
                }
                kept
            }
            false => self.clear_snap_drag(),
        };
        if let Some(drag) = &snap {
            let cards = self.imp().cards.borrow();
            for peer in &drag.peers {
                if let Some(member_entry) = cards.get(peer) {
                    member_entry.pose_owners.set(member_entry.pose_owners.get().saturating_sub(1));
                }
            }
        }
        self.queue_slot_overlay();
        let card = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            // The end event's gesture offset can be unreliable (its
            // reference space moved with the card): the last workspace
            // pointer sample is the trustworthy release point. With an
            // engaged snap candidate the pulled pose wins instead - it
            // is where the card visually stands and where `couple`
            // below expects it.
            let snapped = snap.as_ref().is_some_and(|drag| drag.candidate.is_some());
            if let (Some((_, now)), Some(grab), false) = (*entry.sim_sample.borrow(), entry.drag_grab.get(), snapped) {
                entry.position.set(entry.drag_start.get().translated(now - grab));
                self.apply_position(entry);
            }
            entry.pose_owners.set(entry.pose_owners.get().saturating_sub(1));
            entry.sim_dragging.set(false);
            entry.sim_sample.replace(None);
            self.clamp_entry(entry);
            entry.card.clone()
        };
        card.emit_card_moved();
        self.emit_geometry_changed();
        // Snap commit: the engaged candidate links first (the magnet
        // held it into place), then every other coincident slot pair -
        // a vertex-docked card can close two links at once (the hex
        // pocket). `couple` re-verifies and rejects stale candidates.
        // A sim pull-in defers this to the dock servo's seat check.
        if !pull_in && let Some(drag) = snap.filter(|drag| drag.dragged == *id) {
            let mut pairs: Vec<(SlotIndex, CardId, SlotIndex, LinkKind)> = Vec::new();
            if let Some(candidate) = &drag.candidate {
                pairs.push((
                    candidate.slot_a,
                    candidate.card_b.clone(),
                    candidate.slot_b,
                    self.slot_link_kind(id, candidate.slot_a, &candidate.card_b, candidate.slot_b),
                ));
            }
            {
                let cards = self.imp().cards.borrow();
                if let Some(entry) = cards.get(id) {
                    for pair in self.snap_commit_pairs(id, entry) {
                        if !pairs.contains(&pair) {
                            pairs.push(pair);
                        }
                    }
                }
            }
            let mut linked = false;
            for (slot_a, card_b, slot_b, kind) in pairs {
                match self.couple_kind(id, slot_a, &card_b, slot_b, kind) {
                    Ok(_) => linked = true,
                    Err(error) => debug!(card = %id, %error, "snap commit rejected"),
                }
            }
            // Without the sim, snug the committed component flush in
            // one relaxation pass - with the sim the link constraint
            // settles it continuously.
            if linked && !self.sim_config().enabled {
                self.snug_component_links(id);
            }
        }
    }

    /// Captures the pointer's board position and the current scale at
    /// resize-drag begin. The radial distance card-center to pointer is the
    /// drag's reference frame - radial distance is rotation-invariant, so a
    /// rotated card resizes identically to an unrotated one.
    fn on_card_resize_begin(&self, id: &CardId, gesture: &GestureDrag) {
        if let Some(entry) = self.imp().cards.borrow().get(id) {
            entry.resize_grab.set(self.pointer_in_workspace(entry, gesture));
            entry.resize_scale.set(entry.scale.get());
            entry.pose_owners.set(entry.pose_owners.get() + 1);
        }
    }

    /// Scales the card around its center by the ratio between the pointer's
    /// current and grab-time radial distance. `entry.position` is never
    /// touched - the card center stays put while the footprint grows or
    /// shrinks around it.
    fn on_card_resize_update(&self, id: &CardId, gesture: &GestureDrag) {
        {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            let Some(scale) = self.resize_scale_for(gesture, entry) else {
                return;
            };
            debug!(card = %id, scale = scale.value(), "resize update");
            entry.scale.set(scale);
            entry.scaling.set_scale(scale.value() * self.card_view_zoom(entry));
            self.apply_position(entry);
            if entry.config.bounds_mode == BoundsMode::Contained {
                self.clamp_entry(entry);
            }
        }
        self.emit_geometry_changed();
    }

    fn on_card_resize_end(&self, id: &CardId, gesture: &GestureDrag) {
        self.on_card_resize_update(id, gesture);
        let card = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            entry.resize_grab.set(None);
            entry.pose_owners.set(entry.pose_owners.get().saturating_sub(1));
            self.clamp_entry(entry);
            entry.card.clone()
        };
        card.emit_card_scaled();
        self.emit_geometry_changed();
    }

    /// The resize drag's scale target at the gesture's current pointer
    /// position; `None` until the pointer maps into workspace coordinates.
    fn resize_scale_for(&self, gesture: &GestureDrag, entry: &CardEntry) -> Option<ScaleFactor> {
        entry.resize_target(self.pointer_in_workspace(entry, gesture)?)
    }

    /// Captures the pointer's board position at rotate-drag begin. The
    /// pointer's angular sweep around the card center is the drag's
    /// reference frame - it decides the step direction.
    fn on_card_rotate_begin(&self, id: &CardId, gesture: &GestureDrag) {
        if let Some(entry) = self.imp().cards.borrow().get(id) {
            entry.rotate_grab.set(self.pointer_in_workspace(entry, gesture));
            entry.rotate_stepped.set(false);
            entry.pose_owners.set(entry.pose_owners.get() + 1);
        }
    }

    /// Steps the rotation to the next quarter turn once the pointer's
    /// angular sweep around the card center passes the trigger. Only one
    /// step runs per drag - further swiping in the same gesture is
    /// ignored, the zoom-snap animation carries the card to the target.
    fn on_card_rotate_update(&self, id: &CardId, gesture: &GestureDrag) {
        let (rotation_widget, rendered_target, target) = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return;
            };
            let Some(now) = self.pointer_in_workspace(entry, gesture) else {
                return;
            };
            let Some(target) = entry.rotate_target(now, entry.rotation.get()) else {
                return;
            };
            entry.rotate_stepped.set(true);
            debug!(card = %id, target_deg = target.to_degrees(), "rotate step");
            (entry.rotation_widget.clone(), target + self.card_view(entry).rotation, target)
        };
        // A `Group`-scoped rotate orbits the whole component around
        // its centroid - the dragged card included.
        if self.rotate_component(id, target, true) {
            return;
        }
        rotation_widget.set_rotation_with_animation(rendered_target);
    }

    fn on_card_rotate_end(&self, id: &CardId, _gesture: &GestureDrag) {
        if let Some(entry) = self.imp().cards.borrow().get(id) {
            entry.rotate_grab.set(None);
            entry.pose_owners.set(entry.pose_owners.get().saturating_sub(1));
        }
    }

    /// Pointer position in card-layer (widget) coordinates - delegates to
    /// the layer, which owns the target coordinate space.
    fn pointer_in_layer(&self, gesture: &GestureDrag) -> Option<Vec2<Pixels>> {
        self.card_layer()?.gesture_pointer(gesture)
    }

    /// Pointer position in workspace coordinates - the layer point mapped
    /// back through the view (input path). `None` while the widget is
    /// degenerate (the inverse map cannot scale by zero).
    fn pointer_in_workspace(&self, entry: &CardEntry, gesture: &GestureDrag) -> Option<Vec2<Pixels>> {
        let widget = self.widget_bounds();
        if widget.is_degenerate() {
            return None;
        }
        let layer_point = self.pointer_in_layer(gesture)?;
        match entry.sticky.get() {
            true => Some(layer_point),
            false => Some(self.view().to_workspace(layer_point, widget)),
        }
    }

    /// Drag delta in workspace coordinates: current pointer position minus
    /// the pointer position captured at drag begin. Falls back to undoing
    /// the card's own `rotate . scale` on the widget-space offset before
    /// the first allocation (the view factors cancel: the offset lives
    /// inside the card's rendered transform).
    fn drag_delta(&self, gesture: &GestureDrag, offset: Vec2<Pixels>, entry: &CardEntry) -> Vec2<Pixels> {
        if let (Some(now), Some(grab)) = (self.pointer_in_workspace(entry, gesture), entry.drag_grab.get()) {
            return now - grab;
        }
        let rotation = entry.rotation.get();
        let scale = entry.scale.get().value();
        offset.rotated(rotation) * scale
    }

    /// Re-resolves the drag affordance for the card's current folded
    /// state and moves the drag controller when the source widget
    /// changed (`WholeCardFolded`/`WholeCardUnfolded` switch between the
    /// card and the header strip on fold).
    fn refresh_drag_source(&self, entry: &CardEntry) {
        let Some(drag) = entry.card_drag.borrow().clone() else {
            return;
        };
        let source = entry.card.drag_source(entry.config.drag_handle);
        if drag.widget().as_ref() == Some(&source) {
            return;
        }
        if let Some(old) = drag.widget() {
            old.remove_controller(&drag);
        }
        source.add_controller(drag);
    }

    /// Reorders the card layer by `z_index` (stable by insertion sequence).
    fn restack(&self) {
        let Some(layer) = self.card_layer() else {
            return;
        };
        let cards = self.imp().cards.borrow();
        let mut ordered: Vec<&CardEntry> = cards.values().collect();
        ordered.sort_by_key(|entry| (entry.config.z_index.unwrap_or(i32::MAX), entry.sequence));
        for entry in ordered {
            let top_left = self.stack_top_left(entry);
            // See `raise_card`: reorder without unmapping the subtree.
            entry.scaling.insert_after(&layer, layer.last_child().as_ref());
            layer.move_(&entry.scaling, top_left.x, top_left.y);
            self.restack_satellites(entry, &layer);
        }
    }

    fn wire_gestures(&self, id: &CardId, card: &Card, scaling: &ScalingWidget, rotation_widget: &RotationWidget, config: &CardConfig) {
        // Fold changes the card footprint - layout persistence and
        // input-region consumers track it through `geometry-changed`.
        // Fold choreography (P5.4): a fold first animates the satellite
        // set into the collapsed seed, then the card collapses; an
        // unfold replays the reveal.
        let board_weak = self.downgrade();
        let card_id = id.clone();
        card.connect_local("card-folded", false, move |_| {
            if let Some(board) = board_weak.upgrade() {
                {
                    let cards = board.imp().cards.borrow();
                    if let Some(entry) = cards.get(&card_id) {
                        board.refresh_drag_source(entry);
                        board.on_card_folded(entry);
                    }
                }
                board.emit_geometry_changed();
            }
            None
        });

        // Rotation tracking: RotatedLayout exposes `rotation` as a notify-able
        // property, covering both gesture and programmatic changes.
        if let Some(manager) = rotation_widget.layout_manager() {
            let board_weak = self.downgrade();
            let card_id = id.clone();
            manager.connect_notify_local(Some("rotation"), move |_, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_rotated(&card_id);
                }
            });
        }

        // Raise on release: a click raises the card, and a finished drag ends
        // raised too. Raising on press would cancel the in-flight sequence.
        let click = GestureClick::new();
        click.set_button(0);
        let board_weak = self.downgrade();
        let card_id = id.clone();
        click.connect_released(move |_, _, _, _| {
            if let Some(board) = board_weak.upgrade() {
                board.raise_card(&card_id);
            }
        });
        scaling.add_controller(click.clone());

        let mut card_drag: Option<GestureDrag> = None;
        if config.draggable {
            let drag = GestureDrag::new();
            // Name tag: the adwaita chrome strips foreign gestures off
            // the HeaderBar (its internal window-move drag fights the
            // card drag) but spares controllers carrying this name.
            drag.set_name(Some(crate::widget::chrome::CARD_GESTURE_NAME));
            drag.set_button(0);
            let board_weak = self.downgrade();
            let card_id = id.clone();
            drag.connect_drag_begin(move |gesture, _, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_drag_begin(&card_id, gesture);
                }
            });
            let board_weak = self.downgrade();
            let card_id = id.clone();
            drag.connect_drag_update(move |gesture, offset_x, offset_y| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_drag_update(&card_id, gesture, Vec2::new(offset_x, offset_y));
                }
            });
            let board_weak = self.downgrade();
            let card_id = id.clone();
            drag.connect_drag_end(move |gesture, offset_x, offset_y| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_drag_end(&card_id, gesture, Vec2::new(offset_x, offset_y));
                }
            });
            card.drag_source(config.drag_handle).add_controller(drag.clone());
            // Click-to-unfold: `released` fires even after a card drag
            // (the drag never claims the sequence), so the tap is
            // decided by geometry: any position/rotation/scale change
            // between press and release was a manipulation, not a tap.
            if config.unfold_on_click {
                let unfold_click = GestureClick::new();
                unfold_click.set_button(0);
                let press_geometry = std::rc::Rc::new(Cell::new((CardPosition::default(), 0.0f64, 0.0f64)));
                unfold_click.connect_pressed({
                    let board_weak = self.downgrade();
                    let card_id = id.clone();
                    let press_geometry = press_geometry.clone();
                    move |_, _, _, _| {
                        if let Some(board) = board_weak.upgrade() {
                            let cards = board.imp().cards.borrow();
                            if let Some(entry) = cards.get(&card_id) {
                                press_geometry.set((entry.position.get(), entry.rotation.get().to_degrees(), entry.scale.get().value()));
                            }
                        }
                    }
                });
                let board_weak = self.downgrade();
                let card_id = id.clone();
                unfold_click.connect_released(move |_, _, _, _| {
                    let Some(board) = board_weak.upgrade() else {
                        return;
                    };
                    let tap = {
                        let cards = board.imp().cards.borrow();
                        cards.get(&card_id).is_some_and(|entry| {
                            let (position, rotation, scale) = press_geometry.get();
                            entry.position.get() == position
                                && entry.rotation.get().to_degrees() == rotation
                                && entry.scale.get().value() == scale
                                && entry.card.folded()
                        })
                    };
                    if tap {
                        board.set_card_folded_animated(&card_id, false);
                    }
                });
                card.add_controller(unfold_click);
            }
            if let Some(entry) = self.imp().cards.borrow().get(id) {
                entry.card_drag.replace(Some(drag.clone()));
            }
            card_drag = Some(drag);
        }

        // Resize grip: a dedicated drag on the card's bottom-right
        // affordance scales the card around its center. The grip sits deeper
        // in the bubble chain than the card drag and the `scaling` click, so
        // its press wins the sequence claim before either can react.
        if let Some(grip) = card.resize_grip() {
            let resize = GestureDrag::new();
            resize.set_button(0);
            // Mark claimed sequences immediately: the grip drag claims a
            // press before the quad tracker sees it, and without the mark
            // the touch would register as a (phantom) transform point.
            let board_weak = self.downgrade();
            let card_id = id.clone();
            resize.connect_sequence_state_changed(move |_, sequence, state| {
                if state != EventSequenceState::Claimed {
                    return;
                }
                if let (Some(board), Some(sequence)) = (board_weak.upgrade(), sequence) {
                    let cards = board.imp().cards.borrow();
                    if let Some(entry) = cards.get(&card_id) {
                        entry.claimed.borrow_mut().insert(sequence.clone(), Instant::now());
                    }
                }
            });
            let board_weak = self.downgrade();
            let card_id = id.clone();
            resize.connect_drag_begin(move |gesture, _, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_resize_begin(&card_id, gesture);
                }
            });
            let board_weak = self.downgrade();
            let card_id = id.clone();
            resize.connect_drag_update(move |gesture, _, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_resize_update(&card_id, gesture);
                }
            });
            let board_weak = self.downgrade();
            let card_id = id.clone();
            resize.connect_drag_end(move |gesture, _, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_resize_end(&card_id, gesture);
                }
            });
            grip.add_controller(resize);
        }

        // Rotate grip: a dedicated drag on the card's bottom-left
        // affordance steps the rotation to the next quarter turn in the
        // swipe direction. Like the resize grip it sits deeper in the
        // bubble chain than the card drag and the `scaling` click, so
        // its press wins the sequence claim before either can react.
        if let Some(grip) = card.rotate_grip() {
            let rotate = GestureDrag::new();
            rotate.set_button(0);
            // Same phantom-touch guard as the resize grip: mark claimed
            // sequences so the quad tracker never counts them.
            let board_weak = self.downgrade();
            let card_id = id.clone();
            rotate.connect_sequence_state_changed(move |_, sequence, state| {
                if state != EventSequenceState::Claimed {
                    return;
                }
                if let (Some(board), Some(sequence)) = (board_weak.upgrade(), sequence) {
                    let cards = board.imp().cards.borrow();
                    if let Some(entry) = cards.get(&card_id) {
                        entry.claimed.borrow_mut().insert(sequence.clone(), Instant::now());
                    }
                }
            });
            let board_weak = self.downgrade();
            let card_id = id.clone();
            rotate.connect_drag_begin(move |gesture, _, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_rotate_begin(&card_id, gesture);
                }
            });
            let board_weak = self.downgrade();
            let card_id = id.clone();
            rotate.connect_drag_update(move |gesture, _, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_rotate_update(&card_id, gesture);
                }
            });
            let board_weak = self.downgrade();
            let card_id = id.clone();
            rotate.connect_drag_end(move |gesture, _, _| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_card_rotate_end(&card_id, gesture);
                }
            });
            grip.add_controller(rotate);
        }

        // Quad transform tracker: a raw `EventControllerLegacy` observing
        // every touch sequence on the card. Unlike `GestureSingle` siblings
        // it sees all sequences without claiming any, so each finger maps to
        // a tracked point and interactive content keeps working. With
        // `QUAD_MIN_POINTS` or more live points a similarity transform
        // applies - centroid delta moves, radius ratio scales, point-cloud
        // rotation rotates - so move, rotate and zoom are one mechanism
        // instead of arbitrated gestures. `FBD_NO_QUAD` disables it for
        // A/B testing.
        let quad_enabled = std::env::var_os("FBD_NO_QUAD").is_none() && (config.draggable || config.rotatable || config.scalable);
        if quad_enabled {
            let tracker = EventControllerLegacy::new();
            let board_weak = self.downgrade();
            let card_id = id.clone();
            let click_for_tracker = click.clone();
            tracker.connect_event(move |controller, event| {
                if let Some(board) = board_weak.upgrade() {
                    board.on_quad_touch_event(&card_id, controller, event, card_drag.as_ref(), &click_for_tracker);
                }
                Propagation::Proceed
            });
            scaling.add_controller(tracker);
        }
    }

    /// Emits `geometry-changed` on the board.
    pub(crate) fn emit_geometry_changed(&self) {
        self.emit_by_name::<()>(BoardSignal::GeometryChanged.name(), &[]);
    }

    /// Emits `view-changed` on the board - camera and view-gesture
    /// flag changes funnel here.
    pub(crate) fn emit_view_changed(&self) {
        self.emit_by_name::<()>(BoardSignal::ViewChanged.name(), &[]);
    }

    pub(crate) fn card_layer(&self) -> Option<CardLayer> {
        self.imp().card_layer.get().cloned()
    }

    /// The rendering surface rectangle: the card layer's allocation in
    /// widget pixels, origin at `(0, 0)`.
    /// The viewport rectangle: the board widget's own allocation. Not
    /// the card layer's - a `GtkFixed`-style layer measures at its
    /// children bounding box, so its allocated size shifts with card
    /// positions and must not feed view mapping or seat placement.
    /// The layer sits at origin (0,0) inside the board, so both share
    /// the same coordinate space.
    pub(crate) fn widget_bounds(&self) -> Rect<Pixels> {
        Rect::new(Vec2::ZERO, self.allocated_size().to_f64().with_unit::<Pixels>())
    }

    /// The logical bounds the cards live in (workspace coordinates): the
    /// workspace extent for `FollowWidget`/`Fixed`, the view's shown
    /// region for `Infinite` - the view is the only edge an unbounded
    /// workspace has.
    pub fn workspace_bounds(&self) -> Rect<Pixels> {
        let widget = self.widget_bounds();
        self.imp()
            .workspace_size
            .get()
            .extent(widget.size)
            .unwrap_or_else(|| self.view().shown_region(widget.size))
    }

    /// The effective camera: the configured view or the default view
    /// covering the workspace extent (`Infinite` falls back to the
    /// widget rect - an identity mapping).
    pub fn view(&self) -> View<Pixels> {
        self.imp().view.borrow().unwrap_or_else(|| {
            let widget = self.widget_bounds();
            let region = self.imp().workspace_size.get().extent(widget.size).unwrap_or(widget);
            View::covering(region)
        })
    }

    /// Sets an explicit camera over the workspace: which workspace
    /// region maps onto the widget and at which on-screen rotation.
    /// Re-renders and re-clamps every card. Once set, the view is
    /// pinned - resizes keep it ([`Self::reset_view`] releases the pin).
    /// `view.rotation` snaps to [`Self::view_rotation_snap`] when a
    /// snap vocabulary is configured.
    pub fn set_view(&self, view: View<Pixels>) {
        self.cancel_view_flight();
        self.pin_view(View {
            rotation: self.snap_view_rotation(view.rotation),
            ..view
        });
    }

    /// Returns to the default view covering the workspace extent, which
    /// tracks the widget while it stays untouched.
    pub fn reset_view(&self) {
        self.cancel_view_flight();
        self.imp().view.replace(None);
        self.on_view_changed();
    }

    /// Whether empty-space gestures may move the camera - default
    /// `false`. When enabled, a drag on free space pans, a pinch zooms
    /// around the gesture center and a two-finger twist rotates around
    /// it. Card gestures keep precedence: they sit deeper in the
    /// bubble chain and claim sequences before these gestures see
    /// them, and touches starting on a card are denied up front.
    pub fn view_gestures(&self) -> bool {
        self.imp().view_gestures.get()
    }

    /// Enables or disables the empty-space view gestures.
    pub fn set_view_gestures(&self, enabled: bool) {
        self.imp().view_gestures.set(enabled);
        self.emit_view_changed();
    }

    /// The rotation positions the camera snaps to - arbitrary angles;
    /// default empty (free rotation, the historical behavior). The
    /// same [`AllowedRotations`] the `ViewRotationBackend` reports on
    /// `io.smearor.Rotation1`.
    pub fn view_rotation_snap(&self) -> AllowedRotations {
        self.imp().view_rotation_snap.borrow().clone()
    }

    /// Opt-in camera snap vocabulary: when `snap` is non-empty the
    /// view rotation rests only on the listed positions - `set_view`,
    /// `rotate_view`, `goto_*` flight targets and the settle of the
    /// two-finger rotate gesture snap to the nearest allowed position
    /// (circular distance; ties go to the earlier entry). The list is
    /// arbitrary angles: `AllowedRotations::of::<QuarterTurn>()` for
    /// table sides, `RotationRad::EIGHTH_TURN` multiples for a
    /// 45-degree raster, a generated `(0..12).map(..)` for a
    /// five-minute clock dial.
    /// `ViewRotationBackend` reports the same list as
    /// `AllowedRotations`/`RotationMode` on `io.smearor.Rotation1`.
    /// An empty `snap` restores free rotation.
    pub fn set_view_rotation_snap(&self, snap: impl Into<AllowedRotations>) {
        *self.imp().view_rotation_snap.borrow_mut() = snap.into();
        self.emit_view_changed();
    }

    /// `rotation` snapped to the nearest [`Self::view_rotation_snap`]
    /// position - `rotation` unchanged unless the effective
    /// [`Self::view_rotation_mode`] is `steps` with a non-empty
    /// vocabulary.
    pub(crate) fn snap_view_rotation(&self, rotation: RotationRad) -> RotationRad {
        if self.view_rotation_mode() != RotationMode::Steps {
            return rotation;
        }
        self.imp().view_rotation_snap.borrow().nearest(rotation).unwrap_or(rotation)
    }

    /// The `RotationMode` reported through `ViewRotationBackend` -
    /// the explicit override when one was set, otherwise derived
    /// from the snap vocabulary: non-empty -> `steps`, empty ->
    /// `free`.
    pub fn view_rotation_mode(&self) -> RotationMode {
        self.imp().view_rotation_mode.get().unwrap_or_else(|| {
            if self.imp().view_rotation_snap.borrow().is_empty() {
                RotationMode::Free
            } else {
                RotationMode::Steps
            }
        })
    }

    /// Reports an explicit `RotationMode` instead of deriving it from
    /// the snap vocabulary - `None` restores the derivation. An
    /// explicit `free` keeps reporting `AllowedRotations` but takes
    /// no snap, `none` rejects contract rotation writes.
    pub fn set_view_rotation_mode(&self, mode: Option<RotationMode>) {
        self.imp().view_rotation_mode.set(mode);
        self.emit_view_changed();
    }

    /// The `PreferredRotations` the backend reports - soft snap
    /// targets free-rotation consumers (the rotation dial magnet)
    /// attract to; default empty.
    pub fn view_rotation_preferred(&self) -> AllowedRotations {
        self.imp().view_rotation_preferred.borrow().clone()
    }

    /// Sets the reported `PreferredRotations` list.
    pub fn set_view_rotation_preferred(&self, preferred: impl Into<AllowedRotations>) {
        *self.imp().view_rotation_preferred.borrow_mut() = preferred.into();
        self.emit_view_changed();
    }

    /// Whether the corner view controls (zoom in, zoom out, reset)
    /// are overlaid on the board - default `false`. Styling via the
    /// `floating-board-view-controls` CSS class.
    pub fn view_buttons(&self) -> bool {
        self.imp().view_buttons.get()
    }

    /// Shows or hides the corner view-control buttons.
    pub fn set_view_buttons(&self, enabled: bool) {
        self.imp().view_buttons.set(enabled);
        if let Some(controls) = self.imp().view_controls.get() {
            controls.set_visible(enabled);
        }
    }

    /// Shifts the camera by `delta` workspace pixels (programmatic
    /// pan). Pins an explicit view - the default view no longer tracks
    /// the workspace extent afterwards ([`Self::reset_view`] releases
    /// the pin).
    pub fn pan_view(&self, delta: Vec2<Pixels>) {
        self.mutate_view(|view| view.pan(delta));
    }

    /// Zooms around the workspace `anchor`: a `factor` of 2 brings the
    /// view twice as close while the anchor keeps its widget position
    /// (zoom-to-point). Pins an explicit view like [`Self::pan_view`].
    pub fn zoom_view(&self, anchor: Vec2<Pixels>, factor: ViewScaleFactor) {
        self.mutate_view(|view| view.zoom_at(anchor, factor));
    }

    /// Rotates the camera by `delta` around the workspace `pivot`,
    /// which keeps its widget position. Pins an explicit view like
    /// [`Self::pan_view`]. The resulting rotation snaps to
    /// [`Self::view_rotation_snap`] when a snap vocabulary is
    /// configured - the two-finger gesture bypasses this method so
    /// the twist tracks freely and only its settle snaps.
    pub fn rotate_view(&self, pivot: Vec2<Pixels>, delta: RotationRad) {
        self.mutate_view(|view| {
            view.rotate_around(pivot, delta);
            view.rotation = self.snap_view_rotation(view.rotation);
        });
    }

    /// Flies the camera onto a card: the target view centers the
    /// card's workspace footprint grown by `GOTO_CARD_PADDING`, and
    /// `rotation` decides whether the camera keeps its rotation or
    /// turns the card upright for the viewer. `transition` picks the
    /// flight - `Snap` applies the target instantly, `Glide` flies
    /// straight there and `Transit` pulls back to an overview of both
    /// regions first (Prezi-style). The target card's
    /// `animation_speed_ms` times the flight.
    ///
    /// A running flight is replaced by the next `goto_card`, and any
    /// programmatic or gesture-driven view change ends it. The
    /// destination is a pinned view like [`Self::set_view`] -
    /// [`Self::reset_view`] releases it.
    ///
    /// Returns [`BoardError::UnknownCard`] for an id not on the board.
    pub fn goto_card(&self, id: &CardId, transition: GotoTransition, rotation: GotoRotation) -> Result<(), BoardError> {
        let (geometry, footprint, sticky, duration) = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return Err(BoardError::UnknownCard(id.clone()));
            };
            // The camera targets the in-flight glide destination, not
            // the mid-flight spot.
            let geometry = self.effective_geometry(entry);
            (
                geometry,
                self.workspace_footprint_at(entry, &geometry),
                entry.sticky.get(),
                Duration::from_millis(entry.config.animation_speed_ms),
            )
        };
        let from = self.view();
        let region = match sticky {
            // A sticky card is pinned to the glass - `goto_card` aims
            // the camera at the workspace region behind it.
            true => {
                let widget = self.widget_bounds();
                let rendered = self.rendered_footprint_at(self.imp().cards.borrow().get(id).ok_or_else(|| BoardError::UnknownCard(id.clone()))?, &geometry);
                let corners = rendered
                    .corners()
                    .into_iter()
                    .map(|corner| from.to_workspace(corner, widget))
                    .collect::<Vec<_>>();
                let behind = Rect::from_points(corners).unwrap_or(rendered);
                Rect::centered(behind.center(), behind.size * GOTO_CARD_PADDING)
            }
            false => Rect::centered(footprint.center(), footprint.size * GOTO_CARD_PADDING),
        };
        let target = View {
            region,
            rotation: match (rotation, sticky) {
                (GotoRotation::Keep, _) | (GotoRotation::Upright, true) => from.rotation,
                // Rendered rotation is `card + view`, so a view of
                // `-card` draws the card upright on screen.
                (GotoRotation::Upright, false) => (-geometry.rotation.to_rotation_rad()).normalized(),
            },
        };
        self.fly_view_to(from, target, transition, duration);
        Ok(())
    }

    /// Flies the camera to an arbitrary target view - the public
    /// counterpart of `goto_card` for framings that are not a card
    /// close-up: an overview, or the seat corner a passed card
    /// travels to. `transition` picks the same `Snap`/`Glide`/
    /// `Transit` machinery, `duration` the flight time.
    pub fn goto_view(&self, target: View<Pixels>, transition: GotoTransition, duration: Duration) {
        self.fly_view_to(self.view(), target, transition, duration);
    }

    /// Where the pass-to-seat operations anchor seat edges - default
    /// `SeatAnchor::View` (the visible screen edge where users sit).
    pub fn seat_anchor(&self) -> SeatAnchor {
        self.imp().seat_anchor.get()
    }

    /// Sets the seat anchor for `rotate_to_next_user` and
    /// `rotate_to_next_occupied_seat`. `View` resolves seats in screen
    /// space - the card lands at the widget edge facing the user,
    /// whatever the camera does; `Workspace` keeps seats on the
    /// workspace extent (fixed positions on the virtual table).
    /// Generic `LayoutStrategy` runs are unaffected.
    ///
    /// With `View`, a seat edge beyond the workspace extent can land
    /// outside `workspace_bounds`; `clamp_entry` then pulls the card
    /// partially back inside.
    pub fn set_seat_anchor(&self, anchor: SeatAnchor) {
        self.imp().seat_anchor.set(anchor);
    }

    /// The bounds seat placements resolve against: the widget rect
    /// (screen space) under `SeatAnchor::View`, the workspace extent
    /// under `SeatAnchor::Workspace`. The view-anchored result is
    /// mapped back through `to_workspace` in `glide_card_to_seat`.
    fn seat_bounds(&self) -> Rect<Pixels> {
        match self.imp().seat_anchor.get() {
            SeatAnchor::View => self.widget_bounds(),
            SeatAnchor::Workspace => self.workspace_bounds(),
        }
    }

    /// Resolves the effective view (the default when unpinned), applies
    /// `f` and pins the result back as an explicit view.
    fn mutate_view(&self, f: impl FnOnce(&mut View<Pixels>)) {
        self.cancel_view_flight();
        let mut view = self.view();
        f(&mut view);
        self.pin_view(view);
    }

    /// Ends a running `goto_card` flight - its ticks notice the
    /// bumped generation and stop themselves.
    fn cancel_view_flight(&self) {
        self.imp().view_flight.set(self.imp().view_flight.get().incremented());
    }

    /// Stores `view` as the pinned camera and re-renders - the write
    /// path shared by `set_view`/`mutate_view` and the flight ticks.
    fn pin_view(&self, view: View<Pixels>) {
        self.imp().view.replace(Some(view));
        self.on_view_changed();
    }

    /// Moves the camera `from` its current view to `target` along the
    /// chosen `transition`. Takes over any running flight first. The
    /// target's rotation snaps to `view_rotation_snap` when a snap
    /// vocabulary is configured, so flights land on allowed positions.
    fn fly_view_to(&self, from: View<Pixels>, target: View<Pixels>, transition: GotoTransition, duration: Duration) {
        let target = View {
            rotation: self.snap_view_rotation(target.rotation),
            ..target
        };
        let generation = self.imp().view_flight.get().incremented();
        self.imp().view_flight.set(generation);
        match transition {
            GotoTransition::Snap => self.pin_view(target),
            GotoTransition::Glide => self.start_view_flight(Span::new(from, target), duration, generation),
            GotoTransition::Transit => {
                let transit = self.transit_view(from, target);
                self.start_view_flight(ThreePhaseSpan::new(from, transit, target, Fraction::new(0.5), Fraction::new(0.5)), duration, generation);
            }
        }
    }

    /// The pull-back waypoint of a `Transit` flight: a region covering
    /// both the current and the target shown region, at half the
    /// rotation arc - the Prezi overview the flight crosses through.
    fn transit_view(&self, from: View<Pixels>, target: View<Pixels>) -> View<Pixels> {
        let widget = self.widget_bounds().size;
        let corners = from
            .shown_region(widget)
            .corners()
            .into_iter()
            .chain(target.shown_region(widget).corners())
            .collect::<Vec<_>>();
        View {
            region: Rect::from_points(corners).unwrap_or(target.region),
            rotation: from.rotation.interpolate(target.rotation, Fraction::new(0.5)),
        }
    }

    /// Frame-clock view flight: ticks pin the eased view until the
    /// animation completes or `view_flight` moved on.
    fn start_view_flight<S: Trajectory<Value = View<Pixels>> + 'static>(&self, trajectory: S, duration: Duration, generation: GenerationCounter) {
        let mut animation = TimedAnimation::new(trajectory, duration, EasingFunction::EaseInOut);
        animation.start();
        let board = self.clone();
        self.add_tick_callback(move |_, _frame_clock| {
            if board.imp().view_flight.get() != generation {
                return ControlFlow::Break;
            }
            let Some(view) = animation.value() else {
                return ControlFlow::Break;
            };
            board.pin_view(view);
            if animation.is_complete() { ControlFlow::Break } else { ControlFlow::Continue }
        });
    }

    /// The workspace point currently shown at the widget center - the
    /// natural anchor for button-driven zooms.
    fn view_center(&self) -> Vec2<Pixels> {
        let widget = self.widget_bounds();
        self.view().to_workspace(widget.center(), widget)
    }

    /// `true` when `point` (layer coordinates) lands on empty space -
    /// outside every visible card's rendered footprint. Conservative:
    /// the footprint is the rotated bounding box, so at odd angles the
    /// denied zone is a bit larger than the visible card.
    fn empty_space_at(&self, point: Vec2<Pixels>) -> bool {
        let cards = self.imp().cards.borrow();
        !cards
            .values()
            .any(|entry| entry.card.is_visible() && self.rendered_footprint(entry).contains(&point))
    }

    /// `true` when the drag's start point is on empty space.
    fn drag_starts_on_empty_space(&self, gesture: &GestureDrag) -> bool {
        gesture
            .start_point()
            .map(|(x, y)| self.empty_space_at(Vec2::<Pixels>::new(x, y)))
            .unwrap_or(true)
    }

    /// `true` when every touch point the gesture tracks sits on empty
    /// space - a pinch or twist straddling a card leaves the camera
    /// alone (the card's own gestures get the fingers instead).
    fn gesture_on_empty_space<G: IsA<gtk4::Gesture>>(&self, gesture: &G) -> bool {
        gesture.sequences().iter().all(|sequence| {
            gesture
                .point(Some(sequence))
                .map(|(x, y)| self.empty_space_at(Vec2::<Pixels>::new(x, y)))
                .unwrap_or(true)
        })
    }

    /// Empty-space view gestures on the overlay: drag pans, pinch
    /// zooms around the gesture center, two-finger twist rotates
    /// around it. Attached to the overlay because the card layer
    /// reports `contains() = false` and is never an event target, so
    /// events on empty space bubble up from the content through the
    /// overlay. Each gesture is denied at begin unless `view_gestures`
    /// is on and all its touch points land on empty space; card
    /// gestures deeper in the bubble chain also claim card-bound
    /// sequences first.
    pub(crate) fn wire_view_gestures(&self) {
        let Some(overlay) = self.overlay() else { return };

        let pan = GestureDrag::new();
        pan.set_button(0);
        let board_weak = self.downgrade();
        pan.connect_drag_begin(move |gesture, _, _| {
            if let Some(board) = board_weak.upgrade() {
                board.on_view_pan_begin(gesture);
            }
        });
        let board_weak = self.downgrade();
        pan.connect_drag_update(move |gesture, _, _| {
            if let Some(board) = board_weak.upgrade() {
                board.on_view_pan_update(gesture);
            }
        });
        overlay.add_controller(pan);

        let zoom = GestureZoom::new();
        let board_weak = self.downgrade();
        zoom.connect_begin(move |gesture, _| {
            if let Some(board) = board_weak.upgrade() {
                board.on_view_zoom_begin(gesture);
            }
        });
        let board_weak = self.downgrade();
        zoom.connect_scale_changed(move |gesture, scale| {
            if let Some(board) = board_weak.upgrade() {
                board.on_view_zoom_changed(gesture, scale);
            }
        });
        overlay.add_controller(zoom);

        let rotate = GestureRotate::new();
        let board_weak = self.downgrade();
        rotate.connect_begin(move |gesture, _| {
            if let Some(board) = board_weak.upgrade() {
                board.on_view_rotate_begin(gesture);
            }
        });
        let board_weak = self.downgrade();
        rotate.connect_angle_changed(move |gesture, _angle, delta| {
            if let Some(board) = board_weak.upgrade() {
                board.on_view_rotate_changed(gesture, delta);
            }
        });
        let board_weak = self.downgrade();
        rotate.connect_end(move |gesture, _sequence| {
            if let Some(board) = board_weak.upgrade() {
                board.on_view_rotate_end(gesture);
            }
        });
        overlay.add_controller(rotate);
    }

    /// Corner view controls: `+`/`-` zoom around the widget center and
    /// `⟲` returns to the default view. Overlaid bottom-right and
    /// visible while `view_buttons` is set.
    pub(crate) fn wire_view_controls(&self) {
        let Some(overlay) = self.overlay() else { return };
        let controls = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        controls.set_halign(Align::End);
        controls.set_valign(Align::End);
        controls.set_margin_end(8);
        controls.set_margin_bottom(8);
        controls.add_css_class(CLASS_VIEW_CONTROLS);
        controls.set_visible(self.imp().view_buttons.get());

        let zoom_in = Button::with_label("+");
        zoom_in.set_tooltip_i18n(l10n(), Labels::ViewZoomIn);
        let zoom_out = Button::with_label("−");
        zoom_out.set_tooltip_i18n(l10n(), Labels::ViewZoomOut);
        let reset = Button::with_label("⟲");
        reset.set_tooltip_i18n(l10n(), Labels::ViewReset);

        let board_weak = self.downgrade();
        zoom_in.connect_clicked(move |_| {
            if let Some(board) = board_weak.upgrade() {
                board.zoom_view(board.view_center(), VIEW_BUTTON_ZOOM_STEP);
            }
        });
        let board_weak = self.downgrade();
        zoom_out.connect_clicked(move |_| {
            if let Some(board) = board_weak.upgrade() {
                board.zoom_view(board.view_center(), VIEW_BUTTON_ZOOM_STEP.inverse());
            }
        });
        let board_weak = self.downgrade();
        reset.connect_clicked(move |_| {
            if let Some(board) = board_weak.upgrade() {
                board.reset_view();
            }
        });

        controls.append(&zoom_in);
        controls.append(&zoom_out);
        controls.append(&reset);
        overlay.add_overlay(&controls);
        let _ = self.imp().view_controls.set(controls);
    }

    /// Arms a view pan - denied unless `view_gestures` is on and the
    /// drag began on empty space.
    fn on_view_pan_begin(&self, gesture: &GestureDrag) {
        self.imp().view_pan_offset.set(Vec2::ZERO);
        if !self.imp().view_gestures.get() || !self.drag_starts_on_empty_space(gesture) {
            deny_gesture(gesture);
        }
    }

    /// Pans so the workspace point under the drag start follows the
    /// finger: the workspace-space delta between consecutive drag
    /// offsets is applied to the view region.
    fn on_view_pan_update(&self, gesture: &GestureDrag) {
        let (Some((start_x, start_y)), Some((dx, dy))) = (gesture.start_point(), gesture.offset()) else {
            return;
        };
        let previous_offset = self.imp().view_pan_offset.get();
        let offset = Vec2::<Pixels>::new(dx, dy);
        self.imp().view_pan_offset.set(offset);
        let start = Vec2::<Pixels>::new(start_x, start_y);
        let widget = self.widget_bounds();
        let view = self.view();
        let previous = view.to_workspace(start + previous_offset, widget);
        let now = view.to_workspace(start + offset, widget);
        self.pan_view(previous - now);
    }

    /// Arms the view zoom tracker - denied unless `view_gestures` is
    /// on and all touches sit on empty space.
    fn on_view_zoom_begin(&self, gesture: &GestureZoom) {
        self.imp().view_zoom_scale.set(ViewScaleFactor::ONE);
        if !self.imp().view_gestures.get() || !self.gesture_on_empty_space(gesture) {
            deny_gesture(gesture);
        }
    }

    /// Applies the incremental zoom factor around the gesture's
    /// bounding-box center (zoom-to-point in workspace coordinates).
    fn on_view_zoom_changed(&self, gesture: &GestureZoom, scale: f64) {
        let previous = self.imp().view_zoom_scale.get();
        let scale = ViewScaleFactor::new(scale);
        self.imp().view_zoom_scale.set(scale);
        let factor = f64::from(scale / previous);
        if !factor.is_finite() || factor <= 0.0 || (factor - 1.0).abs() < 1e-9 {
            return;
        }
        let Some((center_x, center_y)) = gesture.bounding_box_center() else { return };
        let anchor = self.view().to_workspace(Vec2::<Pixels>::new(center_x, center_y), self.widget_bounds());
        self.zoom_view(anchor, ViewScaleFactor::new(factor));
    }

    /// Arms the view rotate tracker - denied unless `view_gestures` is
    /// on and all touches sit on empty space.
    fn on_view_rotate_begin(&self, gesture: &GestureRotate) {
        self.imp().view_rotate_delta.set(RotationRad::ZERO);
        if !self.imp().view_gestures.get() || !self.gesture_on_empty_space(gesture) {
            deny_gesture(gesture);
        }
    }

    /// Applies the incremental twist around the gesture's
    /// bounding-box center.
    fn on_view_rotate_changed(&self, gesture: &GestureRotate, delta: f64) {
        let previous = self.imp().view_rotate_delta.get();
        let delta = RotationRad::new(delta);
        self.imp().view_rotate_delta.set(delta);
        let step = delta - previous;
        if step.as_f64().abs() < f64::EPSILON {
            return;
        }
        let Some((center_x, center_y)) = gesture.bounding_box_center() else { return };
        let pivot = self.view().to_workspace(Vec2::<Pixels>::new(center_x, center_y), self.widget_bounds());
        // `mutate_view`, not `rotate_view`: the twist tracks the
        // fingers freely; `on_view_rotate_end` snaps the settle.
        self.mutate_view(|view| view.rotate_around(pivot, step));
    }

    /// Settles the twist on the nearest `view_rotation_snap` position
    /// when a snap vocabulary is configured - an unchanged angle costs
    /// no re-pin.
    fn on_view_rotate_end(&self, _gesture: &GestureRotate) {
        let view = self.view();
        let snapped = self.snap_view_rotation(view.rotation);
        if snapped != view.rotation {
            self.pin_view(View { rotation: snapped, ..view });
        }
    }

    /// The workspace extent mode: `FollowWidget` (default - the
    /// historical behavior where the board is exactly the widget),
    /// `Fixed` or `Infinite`.
    pub fn workspace_size(&self) -> WorkspaceSize<Pixels> {
        self.imp().workspace_size.get()
    }

    /// Sets the workspace extent and re-renders: pending anchors resolve
    /// against the new bounds, all cards re-sync their rendered
    /// transform and get re-clamped.
    pub fn set_workspace_size(&self, size: WorkspaceSize<Pixels>) {
        self.imp().workspace_size.set(size);
        self.on_board_allocated();
        self.emit_geometry_changed();
    }

    /// The camera a card renders through: the board's view for
    /// regular cards, the identity view (`covering` the widget,
    /// rotation zero) for sticky cards pinned to the screen - so
    /// `to_widget`, `to_workspace`, `+ rotation` and `x zoom` all
    /// become no-ops for them.
    pub(crate) fn card_view(&self, entry: &CardEntry) -> View<Pixels> {
        match entry.sticky.get() {
            true => View::covering(self.widget_bounds()),
            false => self.view(),
        }
    }

    /// The view zoom a card renders at - `1.0` for sticky cards, which
    /// carry their on-screen scale in `entry.scale` directly.
    pub(crate) fn card_view_zoom(&self, entry: &CardEntry) -> f64 {
        match entry.sticky.get() {
            true => 1.0,
            false => self.view_zoom(),
        }
    }

    /// Uniform scale of the view mapping - widget pixels per workspace
    /// pixel. `1.0` while the widget or the shown region is degenerate.
    fn view_zoom(&self) -> f64 {
        let widget = self.widget_bounds();
        let shown = self.view().shown_region(widget.size);
        if widget.size.x <= 0.0 || shown.size.x <= 0.0 {
            return 1.0;
        }
        widget.size.x / shown.size.x
    }

    /// Re-renders every card through the current view and re-clamps -
    /// after a view or workspace change.
    fn on_view_changed(&self) {
        {
            let cards = self.imp().cards.borrow();
            for entry in cards.values() {
                self.sync_rendered_transform(entry);
            }
        }
        // An infinite workspace clamps card *operations* against the
        // view region; re-clamping on view changes would pull
        // out-of-view cards along with the camera and lock panning to
        // the card cluster. For `FollowWidget`/`Fixed` the bounds are
        // view-independent, so this is a cheap no-op.
        if !matches!(self.imp().workspace_size.get(), WorkspaceSize::Infinite) {
            self.clamp_all();
        }
        self.emit_geometry_changed();
        self.emit_view_changed();
    }

    /// Re-composes the transform stack for the current view: rendered
    /// rotation = card rotation + view rotation, rendered scale =
    /// card scale x view zoom, position = `to_widget(center)`.
    /// `notify::rotation` syncs the model rotation back. Returns
    /// `true` when it wrote anything (scale, rotation or position) -
    /// callers needing convergence bookkeeping use the flag to request
    /// the follow-up pass the new allocation requires.
    fn sync_rendered_transform(&self, entry: &CardEntry) -> bool {
        // The fold morph's excursions compose on top of the logical
        // transform - syncing without them would erase the pose every
        // allocation pass (the morph triggers one per frame).
        let mut changed = false;
        let (excursion, zoom) = self.render_transform(entry);
        let rendered_rotation = entry.rotation.get() + excursion + self.card_view(entry).rotation;
        if rendered_rotation.signed_delta_to(entry.rotation_widget.rotation()).abs() > RotationRad::from_degrees(0.0001) {
            entry.rotation_widget.set_rotation(SmearorRotation::from(rendered_rotation));
            changed = true;
        }
        let rendered_scale = entry.scale.get().value() * zoom * self.card_view_zoom(entry);
        if (entry.scaling.scale() - rendered_scale).abs() > 1e-6 {
            entry.scaling.set_scale(rendered_scale);
            changed = true;
        }
        self.apply_position(entry) || changed
    }

    /// Card footprint in workspace coordinates: the displayed
    /// (unscaled by the view) size centered on the stored position.
    /// Used for clamping, layout strategies and seat fan-out.
    fn workspace_footprint(&self, entry: &CardEntry) -> Rect<Pixels> {
        self.workspace_footprint_at(entry, &self.entry_geometry(entry))
    }

    /// Workspace footprint for an arbitrary `geometry` (an in-flight
    /// glide target): the natural size at `geometry`'s scale rotated
    /// by its rotation, centered on its position.
    fn workspace_footprint_at(&self, entry: &CardEntry, geometry: &CardGeometry) -> Rect<Pixels> {
        let (_, natural) = self.live_measure(entry);
        // The fold morph's rotation/zoom excursions are a render-time
        // pose, not logical geometry - clamping and seat math would
        // fight the transiently growing rotated bounding box.
        let size = (natural * geometry.scale.value()).rotated_bounds(geometry.rotation.to_rotation_rad());
        let size = match size.x > 0.0 && size.y > 0.0 {
            true => size,
            false => self.rendered_size(entry) / self.card_view_zoom(entry),
        };
        Rect::centered(geometry.position.into(), size)
    }

    /// Footprint rectangle of the transform stack in layer (widget)
    /// coordinates: the rendered size centered on the view-mapped
    /// position. Used for `gtk4::Fixed` placement and z-restacking.
    fn rendered_footprint(&self, entry: &CardEntry) -> Rect<Pixels> {
        self.rendered_footprint_at(entry, &self.entry_geometry(entry))
    }

    /// Rendered footprint for an arbitrary `geometry` (an in-flight
    /// glide target): the natural size at `geometry`'s scale times
    /// view zoom, rotated by its rotation + view rotation, centered
    /// on the view-mapped position. Same degenerate-bounds fallback
    /// as [`Self::rendered_footprint`].
    fn rendered_footprint_at(&self, entry: &CardEntry, geometry: &CardGeometry) -> Rect<Pixels> {
        let view = self.card_view(entry);
        let (_, natural) = self.live_measure(entry);
        let (excursion, zoom) = self.render_transform(entry);
        let size = (natural * (geometry.scale.value() * zoom * self.card_view_zoom(entry)))
            .rotated_bounds(geometry.rotation.to_rotation_rad() + excursion + view.rotation);
        let size = match size.x > 0.0 && size.y > 0.0 {
            true => size,
            false => entry.scaling.allocated_size().to_f64().with_unit::<Pixels>(),
        };
        let widget = self.widget_bounds();
        let center = match widget.is_degenerate() {
            true => geometry.position.into(),
            false => view.to_widget(geometry.position.into(), widget),
        };
        Rect::centered(center, size)
    }

    /// The size `gtk4::Fixed` allocates a transform stack at
    /// `geometry`: minimum width plus natural height at that width -
    /// Fixed's child contract is `(min, natural)`, not `(natural,
    /// natural)`. `ScalingLayout` then centers the natural-size child
    /// inside that allocation, so a stack moved to the *natural*
    /// footprint min renders displaced by `(nat - min) / 2`.
    fn stack_alloc_size(&self, entry: &CardEntry, geometry: &CardGeometry) -> Vec2<Pixels> {
        let (minimum, natural) = self.live_measure(entry);
        // The fold morph's excursions must be predicted here: the
        // `Fixed` layer allocates the stack at the scaling widget's
        // measured natural - which includes the zoom - so leaving it
        // out would mis-place the stack and wobble the card off its
        // center during the dip.
        let (excursion, zoom) = self.render_transform(entry);
        let scale = geometry.scale.value() * zoom * self.card_view_zoom(entry);
        let rotation = geometry.rotation.to_rotation_rad() + excursion + self.card_view(entry).rotation;
        let min_size = (minimum * scale).rotated_bounds(rotation);
        let nat_size = (natural * scale).rotated_bounds(rotation);
        Vec2::new(min_size.x, nat_size.y)
    }

    /// Top-left for `entry.scaling` on the card layer that centers the
    /// rendered stack on the view-mapped card position: the footprint
    /// center minus half the stack's allocation. The live allocation
    /// is the authority once realized - `gtk4::Fixed`'s child contract
    /// diverges from [`Self::stack_alloc_size`]'s prediction whenever
    /// min and natural split (rotated or growable content), and the
    /// half-difference would show up as a rendered offset. The
    /// prediction only carries the pre-allocation frames.
    fn stack_top_left(&self, entry: &CardEntry) -> Vec2<Pixels> {
        let footprint = self.rendered_footprint(entry);
        let center = footprint.center();
        let allocated = entry.scaling.allocated_size().to_f64().with_unit::<Pixels>();
        let alloc = match allocated.x > 0.0 && allocated.y > 0.0 {
            true => allocated,
            false => self.stack_alloc_size(entry, &self.entry_geometry(entry)),
        };
        Vec2::new(center.x - alloc.x / 2.0, center.y - alloc.y / 2.0)
    }

    /// The geometry a card is effectively at for obstacle purposes:
    /// its in-flight glide target while the glide runs (its
    /// `layout_generation` still matches), otherwise the live
    /// geometry. Fan-out treats a card heading for a seat as already
    /// there, so passes during the animation do not stack on it.
    fn effective_geometry(&self, entry: &CardEntry) -> CardGeometry {
        match entry.glide_target.get() {
            Some((generation, target)) if generation == entry.layout_generation.get() => target,
            _ => self.entry_geometry(entry),
        }
    }

    /// Positions the transform stack so its rendered center matches the
    /// view-mapped `entry.position` (`gtk4::Fixed` positions by
    /// top-left). No-ops when the stack already sits at the target
    /// spot, avoiding needless relayouts. Returns `true` when it moved.
    fn apply_position(&self, entry: &CardEntry) -> bool {
        let Some(layer) = self.card_layer() else {
            return false;
        };
        let target = self.stack_top_left(entry);
        let current = Vec2::<Pixels>::from(layer.child_position(&entry.scaling));
        let delta = current - target;
        let moved = delta.x.abs() > 0.5 || delta.y.abs() > 0.5;
        if moved {
            layer.move_(&entry.scaling, target.x, target.y);
        }
        self.sync_satellites(entry);
        moved
    }

    /// The rect a card's footprint may occupy: the workspace extent -
    /// except under `SeatAnchor::View`, where the visible surface is
    /// the user-facing domain: the shown region maps onto the widget
    /// rect exactly, so cards may rest anywhere on screen (seats live
    /// at screen edges there, and `rotate_to_next_user` parks even
    /// unassigned cards at them). The domain is the bounding rect of
    /// extent and shown region - convex, so glide paths between
    /// workspace interior and screen edge stay inside.
    fn clamp_bounds(&self, entry: &CardEntry) -> Rect<Pixels> {
        // A sticky card lives on the glass: its bounds are the widget
        // rect itself, unaffected by workspace or camera.
        if entry.sticky.get() {
            return self.widget_bounds();
        }
        self.nonsticky_clamp_bounds()
    }

    /// The clamp domain of a regular (non-sticky) card: the workspace
    /// extent union the shown region under `SeatAnchor::View` - the
    /// rect the sim walls ring as well.
    fn nonsticky_clamp_bounds(&self) -> Rect<Pixels> {
        let workspace = self.workspace_bounds();
        match self.imp().seat_anchor.get() {
            SeatAnchor::View => {
                let shown = self.view().shown_region(self.widget_bounds().size);
                Rect::from_points([workspace.min, workspace.max(), shown.min, shown.max()]).unwrap_or(workspace)
            }
            SeatAnchor::Workspace => workspace,
        }
    }

    /// Pushes the card back inside [`Self::clamp_bounds`].
    /// `BoundsMode::Loose` cards keep only `min_visible` workspace
    /// pixels inside; `Contained` cards get their whole footprint
    /// pulled back.
    fn clamp_entry(&self, entry: &CardEntry) {
        let bounds = self.clamp_bounds(entry);
        if bounds.is_degenerate() {
            return;
        }
        let footprint = self.workspace_footprint(entry);
        let delta = match entry.config.bounds_mode {
            BoundsMode::Loose => footprint.clamp_offset(&bounds, entry.config.min_visible.value()),
            // Contained clamps the union of card and visible satellite
            // bounds - satellites are kept inside the board with it.
            BoundsMode::Contained => self.footprint_with_satellites(entry, footprint).contain_offset(&bounds),
        };
        if delta != Vec2::ZERO {
            // if delta.magnitude().as_f64() > 100.0 {
            //     warn!(card = %entry.card.id(), delta = ?(delta.x, delta.y), footprint = ?footprint, bounds = ?bounds, "clamp_entry: large push");
            // }
            entry.position.set(entry.position.get().translated(delta));
            self.apply_position(entry);
        }
    }

    fn clamp_all(&self) {
        let cards = self.imp().cards.borrow();
        for entry in cards.values() {
            self.clamp_entry(entry);
        }
    }

    /// Enables or disables the impulse simulation - shorthand for
    /// flipping [`SimConfig::enabled`] via [`Self::set_sim_config`].
    pub fn set_sim_enabled(&self, enabled: bool) {
        let mut config = self.sim_config();
        config.enabled = enabled;
        self.set_sim_config(&config);
    }

    /// Replaces the sim tuning. Enabling inserts a body per card
    /// (sticky cards enter as `Static` obstacles) and lets the sim
    /// tick drive free cards - dragged cards push others with the
    /// pointer's momentum, releases above `throw_min_speed` throw.
    /// Disabling removes all bodies and returns the board to purely
    /// consumer-driven poses. Walls, materials and pointer sampling
    /// apply live: existing bodies pick up the new material on the
    /// next tick and the wall ring is rebuilt. The sim stays
    /// *advisory* throughout: `apply_position` and clamps keep final
    /// say and their result is fed back.
    pub fn set_sim_config(&self, config: &SimConfig) {
        let old = self.imp().sim_config.replace(*config);
        if old == *config {
            return;
        }
        // The step-rate gate mirrors `min_frame_dt` - the limiter's
        // own clock already counts elapsed time toward the new rate.
        if config.min_frame_dt > Duration::ZERO {
            self.imp().sim_limiter.set_rate(FrameRate::new(1.0 / config.min_frame_dt.as_secs_f64()));
        }
        // Wall flags/material/thickness and bounds changes all funnel
        // through `sim_sync_walls` - forgetting the ring forces it.
        self.imp().sim_wall_bounds.set(None);
        if old.enabled == config.enabled {
            return;
        }
        if config.enabled {
            let mut sim = self.imp().sim.borrow_mut();
            for entry in self.imp().cards.borrow().values() {
                self.sim_ensure_body(&mut sim, entry);
            }
        } else {
            let mut sim = self.imp().sim.borrow_mut();
            for body_id in self.imp().sim_walls.borrow_mut().drain(..) {
                sim.remove(body_id);
            }
            for entry in self.imp().cards.borrow().values() {
                if let Some(body_id) = entry.body_id.take() {
                    sim.remove(body_id);
                }
                entry.sim_dragging.set(false);
                entry.sim_velocity.set(Vec2::ZERO);
                entry.sim_sample.replace(None);
            }
        }
    }

    /// The current sim tuning.
    pub fn sim_config(&self) -> SimConfig {
        self.imp().sim_config.get()
    }

    /// Whether the impulse simulation drives card poses.
    pub fn is_sim_enabled(&self) -> bool {
        self.sim_config().enabled
    }

    /// Installs the sim frame callback - one tick per rendered frame,
    /// inert while `sim_enabled` is off. See
    /// `concepts/planned/PHYSICS_INTEGRATION.md` for the contract.
    pub(crate) fn wire_sim_tick(&self) {
        self.add_tick_callback(move |board, frame_clock| {
            board.sim_tick(frame_clock);
            ControlFlow::Continue
        });
    }

    /// One sim frame: reconcile bodies with their pose owners, step
    /// the world by the frame delta, then write `Dynamic` poses back
    /// through the regular transform/clamp path. `Kinematic` and
    /// `Static` bodies are pose assertions, not proposals - only
    /// `Dynamic` writes back.
    fn sim_tick(&self, frame_clock: &gtk4::gdk::FrameClock) {
        let _sim_span = tracing::debug_span!("sim_tick").entered();
        let config = self.sim_config();
        if !config.enabled {
            self.imp().sim_last_frame.set(FrameStamp::ZERO);
            return;
        }
        let now = FrameStamp::new(frame_clock.frame_time());
        let tick_dt = match self.imp().sim_last_tick.replace(now) {
            FrameStamp::ZERO => Duration::ZERO,
            prev => now.duration_since(prev, config.max_frame_dt),
        };
        let last = self.imp().sim_last_frame.get();
        let dt = match last {
            FrameStamp::ZERO => Duration::ZERO,
            _ => now.duration_since(last, config.max_frame_dt),
        };
        // `min_frame_dt` targets a step interval on the tick grid:
        // rounding the accumulated `dt` by half a tick snaps a cap
        // landing between ticks to the nearer grid point - a 60 Hz cap
        // on a 75 Hz clock steps every tick (75 Hz) instead of every
        // other (37.5 Hz). The limiter is still consulted each tick so
        // `invalidate` (kicks, fresh cards) lands a step on the next
        // frame instead of waiting the full slot.
        let limiter_passed = self.imp().sim_limiter.acquire();
        if config.min_frame_dt > Duration::ZERO && dt + tick_dt / 2 < config.min_frame_dt && !limiter_passed {
            return;
        }
        self.imp().sim_last_frame.set(now);
        let mut sim = self.imp().sim.borrow_mut();
        let mut changed = false;
        let mut bumped = Vec::new();
        let mut settled = Vec::new();
        let mut snap_seated = None;
        {
            let cards = self.imp().cards.borrow();
            {
                let _phase = tracing::debug_span!("sim_reconcile").entered();
                for entry in cards.values() {
                    self.sim_reconcile(&mut sim, entry);
                }
                self.sim_sync_walls(&mut sim);
            }
            if dt > Duration::ZERO {
                let _phase = tracing::debug_span!("sim_step").entered();
                self.sim_sync_joints(&mut sim, &cards);
                snap_seated = self.sim_snap_attraction(&mut sim, &cards);
                self.sim_link_constraints(&mut sim, &cards, dt);
                sim.step(dt);
            }

            {
                let _phase = tracing::debug_span!("sim_write_back").entered();
                for entry in cards.values() {
                    changed |= self.sim_write_back(&mut sim, entry);
                }
            }
            if self.imp().debug_colliders.get()
                && let Some(layer) = self.card_layer()
            {
                // Collider diagnostics: the body's widget-mapped center
                // must equal the stack's actual center. Any gap splits
                // into predicted-alloc error (stack_top_left) or pose
                // authority drift - print all candidates.
                let widget = self.widget_bounds();
                for entry in cards.values() {
                    let Some(body_id) = entry.body_id.get() else {
                        continue;
                    };
                    let Some(body) = sim.body(body_id) else {
                        continue;
                    };
                    let view = self.card_view(entry);
                    let body_center = view.to_widget(body.position, widget);
                    let top_left = Vec2::<Pixels>::from(layer.child_position(&entry.scaling));
                    let allocated = entry.scaling.allocated_size().to_f64().with_unit::<Pixels>();
                    let stack_center = top_left + allocated / 2.0;
                    let gap = stack_center - body_center;
                    if gap.magnitude().as_f64() > 8.0 {
                        let predicted = self.stack_alloc_size(entry, &self.entry_geometry(entry));
                        let (minimum, natural) = self.live_measure(entry);
                        warn!(
                            card = %entry.card.id(),
                            gap = ?gap,
                            body_position = ?body.position,
                            entry_position = ?entry.position.get(),
                            stack_top_left = ?top_left,
                            stack_alloc = ?allocated,
                            predicted_alloc = ?predicted,
                            measure_min = ?minimum,
                            measure_nat = ?natural,
                            "collider diverges from rendered stack"
                        );
                    }
                }
            }
            if dt > Duration::ZERO {
                let _phase = tracing::debug_span!("sim_events").entered();
                bumped = self.sim_contact_cards(&sim, &cards);
                settled = self.sim_rested_cards(&sim, &cards);
            }
        }
        drop(sim);
        if let Some((card_a, candidate)) = snap_seated {
            self.snap_commit_pull_in(&card_a, &candidate);
        }
        for card in bumped {
            card.emit_card_bumped();
        }
        for card in settled {
            card.emit_card_settled();
        }
        if self.imp().debug_colliders.get() {
            self.queue_slot_overlay();
        }
        if changed {
            self.emit_geometry_changed();
            // Sim motion moved card poses (attraction, bumps): the
            // slot markers must track - the overlay otherwise only
            // redraws on drag updates and would freeze mid-drag.
            if self.imp().snap_drag.borrow().is_some() {
                self.queue_slot_overlay();
            }
        }
    }

    /// The cards whose bodies entered a contact in the last
    /// [`World::step`] - both pair members get the bump, wall contacts
    /// count for the card side only. Each card appears once no matter
    /// how many contacts it began this tick.
    fn sim_contact_cards(&self, sim: &World<Pixels>, cards: &std::cell::Ref<'_, std::collections::BTreeMap<CardId, CardEntry>>) -> Vec<Card> {
        let mut bumped: Vec<Card> = Vec::new();
        for contact in sim.contacts() {
            if contact.kind != smearor_commons_physics::ContactKind::Began {
                continue;
            }
            for body in [contact.pair.0, contact.pair.1] {
                if let Some(entry) = cards.values().find(|entry| entry.body_id.get() == Some(body))
                    && !bumped.iter().any(|card: &Card| card.id() == entry.card.id())
                {
                    bumped.push(entry.card.clone());
                }
            }
        }
        bumped
    }

    /// The cards whose bodies came to rest in the last
    /// [`World::step`] - the `rested()` edge triggers persistence, not
    /// every tick of stillness.
    fn sim_rested_cards(&self, sim: &World<Pixels>, cards: &std::cell::Ref<'_, std::collections::BTreeMap<CardId, CardEntry>>) -> Vec<Card> {
        sim.rested()
            .filter_map(|body| cards.values().find(|entry| entry.body_id.get() == Some(body)))
            .map(|entry| entry.card.clone())
            .collect()
    }

    /// The dock servo of the magnetic coupling: while a snap
    /// candidate stands inside the field (`SnapConfig::radius` x
    /// `SNAP_FIELD_RATIO`), a velocity servo drives the slot anchors
    /// of both cards toward coincidence and their normals toward
    /// antiparallel - impulses applied at the slot anchors, so the
    /// pull also torques the cards into dock orientation. `Dynamic`
    /// bodies only; the kinematic drag is immune by nature. Each
    /// side's impulse is divided by its component's member count, so
    /// docking against an existing group pulls gently - the link
    /// constraint inside the group redistributes the pull.
    /// Pulls the engaged pair together and returns the seated pair to
    /// commit - `Some((dragged, candidate))` once the anchors satisfy
    /// the kind's coincidence test. A released pull-in (`released`
    /// set) keeps serving until the seat lands, the pair leaves the
    /// field, or `SNAP_PULL_TIMEOUT` expires - the latter two drop the
    /// drag state entirely.
    fn sim_snap_attraction(
        &self,
        sim: &mut World<Pixels>,
        cards: &std::cell::Ref<'_, std::collections::BTreeMap<CardId, CardEntry>>,
    ) -> Option<(CardId, SnapCandidate)> {
        let drag = self.imp().snap_drag.borrow().clone()?;
        if let Some(released) = drag.released
            && released.elapsed() > SNAP_PULL_TIMEOUT
        {
            debug!(card = %drag.dragged, "pull-in timed out unseated");
            self.clear_snap_drag();
            return None;
        }
        let entry = cards.get(&drag.dragged)?;
        let Some(candidate) = self.snap_candidate(&drag.dragged, entry, &entry.position.get()) else {
            if drag.released.is_some() {
                self.clear_snap_drag();
            }
            return None;
        };
        let field = entry.config.couple_ops.snap.radius.as_f64() * SNAP_FIELD_RATIO;
        if candidate.distance > field {
            if drag.released.is_some() {
                self.clear_snap_drag();
            }
            return None;
        }
        let target = cards.get(&candidate.card_b)?;
        if target.sticky.get() != entry.sticky.get() {
            return None;
        }
        let (Ok((offset_a, normal_a)), Ok((offset_b, normal_b))) = (
            self.slot_local_geometry(&drag.dragged, entry, candidate.slot_a),
            self.slot_local_geometry(&candidate.card_b, target, candidate.slot_b),
        ) else {
            return None;
        };
        // Sticky positions are widget coordinates - sim math is
        // workspace, so both anchor and normal cross `to_workspace`
        // (the rotation joins via the view's turn, matching
        // `sim_body_pose`).
        let view = self.view();
        let widget = self.widget_bounds();
        let world_normal = |entry: &CardEntry, normal: RotationRad| match entry.sticky.get() {
            true => (entry.rotation.get() + normal - view.rotation).normalized(),
            false => (entry.rotation.get() + normal).normalized(),
        };
        let normal_a = world_normal(entry, normal_a);
        let normal_b = world_normal(target, normal_b);
        let world_anchor = |entry: &CardEntry, offset: Vec2<Pixels>| {
            let anchor = Vec2::from(entry.position.get()) + rotate_vec(offset * entry.scale.get().value(), entry.rotation.get());
            match entry.sticky.get() {
                true => view.to_workspace(anchor, widget),
                false => anchor,
            }
        };
        let anchors = [world_anchor(entry, offset_a), world_anchor(target, offset_b)];
        let kind = self.slot_link_kind(&drag.dragged, candidate.slot_a, &candidate.card_b, candidate.slot_b);
        // `Elastic` docks at `rest_gap` - the servo eases toward that
        // band, never toward coincidence: a pull landing below the
        // band stalls otherwise (no force pushes back out and the
        // dead zone stops the pull), leaving the seat unreachable.
        let target_gap = match kind {
            LinkKind::Elastic(..) => kind.rest_gap().as_f64(),
            _ => 0.0,
        };
        // Each side is pulled toward the *other's* anchor, its share
        // divided by the component's member count - a link constraint
        // inside the group carries the pull to every member, and
        // docking against a heavy group stays gentle.
        let couples = self.imp().couples.borrow();
        for (body_id, card, my_anchor, other_anchor, my_normal, other_normal) in [
            (entry.body_id.get(), &drag.dragged, anchors[0], anchors[1], normal_a, normal_b),
            (target.body_id.get(), &candidate.card_b, anchors[1], anchors[0], normal_b, normal_a),
        ] {
            let Some(body_id) = body_id else {
                continue;
            };
            let share = couples.component_of(card).len().max(1) as f64;
            let Some(impulse) = ({
                let Some(body) = sim.body_mut(body_id) else {
                    continue;
                };
                let Mobility::Dynamic { mass, .. } = body.mobility else {
                    continue;
                };
                let gap = other_anchor - my_anchor;
                let gap_magnitude = gap.magnitude().as_f64();
                let remaining = gap_magnitude - target_gap;
                let lever = my_anchor - body.position;
                let point_velocity = body.velocity + lever.perpendicular() * body.angular_velocity.as_f64();
                // Linear servo: desired speed proportional to the
                // remaining gap, capped, easing to zero at the target
                // band - negative `remaining` pushes apart, so an
                // over-pulled `Elastic` pair spreads to `rest_gap`.
                let mut desired = match gap_magnitude > f64::EPSILON {
                    true => gap * (remaining / gap_magnitude * SNAP_ATTRACTION_FREQ),
                    false => Vec2::ZERO,
                };
                if desired.magnitude().as_f64() > SNAP_ATTRACTION_MAX_SPEED {
                    desired = desired * (SNAP_ATTRACTION_MAX_SPEED / desired.magnitude().as_f64());
                }
                // Angular servo: desired angular velocity proportional
                // to the normal misalignment - the card turns into
                // dock orientation while it approaches.
                let misalign = signed_arc(other_normal + RotationRad::HALF_TURN - my_normal).as_f64();
                let desired_omega = (misalign * SNAP_ATTRACTION_ANG_FREQ).clamp(-SNAP_ATTRACTION_MAX_OMEGA, SNAP_ATTRACTION_MAX_OMEGA);
                body.angular_velocity = Radians::new(body.angular_velocity.as_f64() + (desired_omega - body.angular_velocity.as_f64()) * SNAP_SERVO_GAIN);
                // Same anti-runaway cap as `sim_link_constraints`:
                // the impulse stays inside the servo's own speed
                // authority even when `point_velocity` spikes.
                (remaining.abs() > SNAP_ATTRACTION_DEAD_ZONE).then(|| {
                    let impulse = (desired - point_velocity) * (mass.as_f64() / share) * SNAP_SERVO_GAIN;
                    let cap = (mass.as_f64() / share) * SNAP_ATTRACTION_MAX_SPEED * SNAP_SERVO_GAIN;
                    let magnitude = impulse.magnitude().as_f64();
                    match magnitude > cap {
                        true => impulse * (cap / magnitude),
                        false => impulse,
                    }
                })
            }) else {
                continue;
            };
            sim.apply_impulse(body_id, impulse, my_anchor);
            if let Some(body) = sim.body_mut(body_id) {
                body.angular_velocity = Radians::new(body.angular_velocity.as_f64().clamp(-SNAP_ATTRACTION_MAX_OMEGA, SNAP_ATTRACTION_MAX_OMEGA));
            }
        }
        drop(couples);
        // Seat: the anchors the servo just pulled together satisfy the
        // kind's constraint - the same coincidence test `couple` makes.
        // The gesture-side `drag.candidate` gates the commit so a
        // rejected pair is not retried every tick. `released` gates it
        // additionally: while the pointer still owns the drag the seat
        // is a preview only - a mid-drag commit would couple cards the
        // user may still pull away, and the deferred pull-in is what
        // carries the physical seat past `drag_end`.
        let distance = (anchors[1] - anchors[0]).magnitude().as_f64();
        // The seat threshold is the servo's dead-zone edge, not
        // `COUPLE_COINCIDENCE`: impulses stop at the dead zone, so a
        // tighter seat could stall in between and time out unlinked.
        // `apply_link_transform` resolves the residual gap exactly.
        let coincident = distance <= SNAP_ATTRACTION_DEAD_ZONE;
        let antiparallel = signed_arc(normal_b + RotationRad::HALF_TURN - normal_a).as_f64().abs() <= COUPLE_ALIGNMENT.as_f64();
        let seated = match kind {
            LinkKind::Elastic(..) => (distance - kind.rest_gap().as_f64()).abs() <= SNAP_ATTRACTION_DEAD_ZONE,
            LinkKind::Hinge => coincident,
            _ => coincident && antiparallel,
        };
        match seated && drag.candidate.is_some() && drag.released.is_some() {
            true => Some((drag.dragged.clone(), candidate)),
            false => None,
        }
    }

    /// Commits the slot pair a pull-in seated physically - contact,
    /// not tween. A mid-drag commit re-anchors `drag_start` onto the
    /// docked pose so the card does not teleport to the pointer when
    /// it goes kinematic again; a released commit ends the deferred
    /// drag state. Rejection consumes the engagement: mid-drag the
    /// card falls back to the pointer, released the pull-in gives up.
    fn snap_commit_pull_in(&self, card_a: &CardId, candidate: &SnapCandidate) {
        let kind = self.slot_link_kind(card_a, candidate.slot_a, &candidate.card_b, candidate.slot_b);
        match self.couple_kind(card_a, candidate.slot_a, &candidate.card_b, candidate.slot_b, kind) {
            Ok(link) => debug!(card = %card_a, link = ?link, "pull-in committed"),
            Err(error) => debug!(card = %card_a, %error, "pull-in commit rejected"),
        }
        let released = {
            let mut guard = self.imp().snap_drag.borrow_mut();
            match guard.as_mut().filter(|drag| drag.dragged == *card_a) {
                Some(drag) => {
                    let released = drag.released.is_some();
                    if !released {
                        drag.candidate = None;
                        let cards = self.imp().cards.borrow();
                        if let Some(entry) = cards.get(card_a) {
                            entry.drag_start.set(CardPosition::from(Vec2::from(entry.position.get()) - drag.last_delta));
                        }
                    }
                    released
                }
                None => true,
            }
        };
        if released {
            self.clear_snap_drag();
        }
    }

    /// The constraint share one endpoint carries: `0.5` when the
    /// *other* endpoint can be corrected too, `1.0` when it cannot
    /// (kinematic, static or bodiless).
    fn sim_dynamic_share(&self, sim: &World<Pixels>, other_body: Option<smearor_commons_physics::BodyId>) -> f64 {
        match other_body.and_then(|id| sim.body(id)) {
            Some(body) if matches!(body.mobility, Mobility::Dynamic { .. }) => 0.5,
            _ => 1.0,
        }
    }

    /// The card of an active `Member`-scope drag - its links resist
    /// instead of carrying the component: both `sim_link_constraints`
    /// and `sim_sync_joints` skip them for the drag's duration so the
    /// stretch can grow toward `tear_off_radius`. A locked group's
    /// links are never skipped - it is carried, always.
    fn sim_member_drag_card(&self, cards: &std::cell::Ref<'_, std::collections::BTreeMap<CardId, CardEntry>>) -> Option<CardId> {
        self.imp()
            .snap_drag
            .borrow()
            .as_ref()
            .filter(|drag| !drag.torn)
            .filter(|drag| {
                cards
                    .get(&drag.dragged)
                    .is_some_and(|entry| entry.config.couple_ops.move_scope == OpScope::Member && !drag.locked)
            })
            .map(|drag| drag.dragged.clone())
    }

    /// Mirrors the graph's non-`Rigid` links as physics `Joint`s:
    /// `Elastic` maps to `JointKind::Spring` at its `SpringConfig`,
    /// `Hinge` to the pivot, `Slide` to a rail whose free axis runs
    /// along the slot edge (perpendicular to the slot's local normal).
    /// `Rigid` links stay with the velocity servo - the solver's weld
    /// cannot express the follow budget and tear semantics it
    /// implements. Reconciles per tick: joints of member-dragged links
    /// drop for the drag's duration and are re-inserted - recaptured -
    /// at its end; anchors retune live so a rescaling card's joint
    /// follows its silhouette.
    fn sim_sync_joints(&self, sim: &mut World<Pixels>, cards: &std::cell::Ref<'_, std::collections::BTreeMap<CardId, CardEntry>>) {
        let member_drag = self.sim_member_drag_card(cards);
        let mut desired: std::collections::BTreeMap<LinkId, Joint<Pixels>> = std::collections::BTreeMap::new();
        for link in self.imp().couples.borrow().links() {
            if matches!(link.kind, LinkKind::Rigid) || member_drag.as_ref().is_some_and(|dragged| link.involves(dragged)) {
                continue;
            }
            let (Some(entry_a), Some(entry_b)) = (cards.get(&link.a.card), cards.get(&link.b.card)) else {
                continue;
            };
            let (Some(body_a), Some(body_b)) = (entry_a.body_id.get(), entry_b.body_id.get()) else {
                continue;
            };
            let (Ok((offset_a, normal_a)), Ok((offset_b, _))) = (
                self.slot_local_geometry(&link.a.card, entry_a, link.a.slot),
                self.slot_local_geometry(&link.b.card, entry_b, link.b.slot),
            ) else {
                continue;
            };
            let kind = match link.kind {
                LinkKind::Elastic(config) => JointKind::Spring(config),
                LinkKind::Hinge => JointKind::Hinge,
                LinkKind::Slide => JointKind::Slide {
                    axis: (normal_a + RotationRad::QUARTER_TURN).normalized(),
                },
                _ => continue,
            };
            // `collide_connected` stays on: the joint binds rim anchors,
            // not the card surfaces - contact keeps coupled cards from
            // overlapping, and at `rest_gap` the spring agrees with it.
            let mut joint = Joint::new(body_a, offset_a * entry_a.scale.get().value(), body_b, offset_b * entry_b.scale.get().value(), kind);
            joint.collide_connected = true;
            desired.insert(link.id, joint);
        }
        let mut joints = self.imp().sim_joints.borrow_mut();
        // Stale: link gone, kind back to `Rigid`, member-dragged or an
        // endpoint body lost - the world also drops joints whose
        // endpoint was removed, so `remove_joint` may already be a no-op.
        joints.retain(|link_id, joint_id| {
            let keep = desired.contains_key(link_id);
            if !keep {
                sim.remove_joint(*joint_id);
            }
            keep
        });
        for (link_id, spec) in desired {
            match joints.get(&link_id).copied() {
                Some(joint_id) => {
                    // Retune anchors on scale drift; a kind change
                    // (impossible today - link kind is immutable) would
                    // need a re-insert to recapture `Rigid`/`Slide`
                    // offsets.
                    let mut reinsert = false;
                    for (id, joint) in sim.joints_mut() {
                        if id == joint_id {
                            match joint.kind == spec.kind {
                                true => {
                                    joint.anchor_a = spec.anchor_a;
                                    joint.anchor_b = spec.anchor_b;
                                    joint.collide_connected = spec.collide_connected;
                                }
                                false => reinsert = true,
                            }
                            break;
                        }
                    }
                    if reinsert {
                        sim.remove_joint(joint_id);
                        joints.insert(link_id, sim.insert_joint(spec));
                    }
                }
                None => {
                    joints.insert(link_id, sim.insert_joint(spec));
                }
            }
        }
    }

    /// Every `Link` behaves like a rigid joint: a velocity servo at
    /// each slot anchor keeps the anchor pair coincident, and an
    /// angular servo keeps the normals antiparallel - anchor plus
    /// locked orientation is a rigid joint in 2D. `Dynamic` bodies
    /// only: a kinematic endpoint (the dragged card, or a pinned
    /// peer while the sim is off) is the reference the dynamic side
    /// is pulled toward. The follow cap equals `COUPLE_FOLLOW_SPEED`,
    /// so a fast yank stretches the link elastically until
    /// `tear_off_radius` rips it - the same contract the kinematic
    /// follow enforces with the sim off, plus real force propagation
    /// through a component (pulling one member carries its group)
    /// and a permanently snug fit across multi-link pockets.
    fn sim_link_constraints(&self, sim: &mut World<Pixels>, cards: &std::cell::Ref<'_, std::collections::BTreeMap<CardId, CardEntry>>, dt: Duration) {
        // Under a `Member`-scope drag the dragged (kinematic) card
        // resists its links instead of carrying the component: skip
        // its links so the servo does not fake a group move - the
        // peers stay, the stretch grows, the link tears. A locked
        // group's links are never skipped - it is carried, always.
        // Under a `Group`-scope drag the component's links get a
        // follow budget grown at bounded acceleration (`follow_budget`
        // ramps at `COUPLE_FOLLOW_ACCEL`): a smoothly accelerating
        // drag is tracked at any speed while a yank outruns the
        // budget, opens the stretch and tears - the rate-sensitive
        // counterpart of the kinematic `follow_velocity`.
        let member_drag = self.sim_member_drag_card(cards);
        let follow = {
            let mut guard = self.imp().snap_drag.borrow_mut();
            guard
                .as_mut()
                .filter(|drag| !drag.torn)
                .filter(|drag| {
                    cards
                        .get(&drag.dragged)
                        .is_some_and(|entry| entry.config.couple_ops.move_scope == OpScope::Group)
                })
                .map(|drag| {
                    drag.follow_budget = (drag.follow_budget + COUPLE_FOLLOW_ACCEL * dt.as_secs_f64()).min(COUPLE_FOLLOW_MAX_SPEED);
                    (self.imp().couples.borrow().component_of(&drag.dragged), drag.follow_budget)
                })
        };
        let links: Vec<Link> = self.imp().couples.borrow().links().cloned().collect();
        for link in links {
            // Non-`Rigid` links are `sim_sync_joints` business - the
            // servo would fight the physics joint every tick.
            if !matches!(link.kind, LinkKind::Rigid) || member_drag.as_ref().is_some_and(|dragged| link.a.card == *dragged || link.b.card == *dragged) {
                continue;
            }
            let (Some(entry_a), Some(entry_b)) = (cards.get(&link.a.card), cards.get(&link.b.card)) else {
                continue;
            };
            let (Ok((offset_a, normal_a)), Ok((offset_b, normal_b))) = (
                self.slot_local_geometry(&link.a.card, entry_a, link.a.slot),
                self.slot_local_geometry(&link.b.card, entry_b, link.b.slot),
            ) else {
                continue;
            };
            let view = self.view();
            let widget = self.widget_bounds();
            // Sticky `entry.position` is widget coordinates - the
            // servo works in workspace, so anchor and normal cross
            // `to_workspace` like `sim_body_pose` does.
            let world = |entry: &CardEntry, offset: Vec2<Pixels>, normal: RotationRad| {
                let anchor = Vec2::from(entry.position.get()) + rotate_vec(offset * entry.scale.get().value(), entry.rotation.get());
                let normal = entry.rotation.get() + normal;
                match entry.sticky.get() {
                    true => (view.to_workspace(anchor, widget), (normal - view.rotation).normalized()),
                    false => (anchor, normal.normalized()),
                }
            };
            let (anchor_a, normal_a) = world(entry_a, offset_a, normal_a);
            let (anchor_b, normal_b) = world(entry_b, offset_b, normal_b);
            // Share the correction: two dynamic endpoints each close
            // half the gap and half the misalignment, a single
            // dynamic side carries the full one - full-rate on both
            // sides would overshoot and oscillate around coincidence.
            let cap_speed = follow
                .as_ref()
                .filter(|(component, _)| component.contains(&link.a.card))
                .map(|(_, budget)| *budget)
                .unwrap_or(LINK_CONSTRAINT_MAX_SPEED);
            let share_a = self.sim_dynamic_share(sim, entry_b.body_id.get());
            let share_b = self.sim_dynamic_share(sim, entry_a.body_id.get());
            for (body_id, share, mine, theirs, my_normal, other_normal) in [
                (entry_a.body_id.get(), share_a, anchor_a, anchor_b, normal_a, normal_b),
                (entry_b.body_id.get(), share_b, anchor_b, anchor_a, normal_b, normal_a),
            ] {
                let Some(body_id) = body_id else {
                    continue;
                };
                let Some(impulse) = ({
                    let Some(body) = sim.body_mut(body_id) else {
                        continue;
                    };
                    let Mobility::Dynamic { mass, .. } = body.mobility else {
                        continue;
                    };
                    let gap = theirs - mine;
                    // PROBE(fold-fling)
                    if gap.magnitude().as_f64() > 400.0 {
                        warn!(gap = ?(gap.x, gap.y), mine = ?mine, theirs = ?theirs, "link constraint: large gap");
                    }
                    let lever = mine - body.position;
                    let point_velocity = body.velocity + lever.perpendicular() * body.angular_velocity.as_f64();
                    // Inside the dead zone `desired` collapses to zero:
                    // the same impulse then damps the anchor's residual
                    // velocity, letting the joint actually come to rest.
                    let mut desired = match gap.magnitude().as_f64() > LINK_CONSTRAINT_DEAD_ZONE {
                        true => gap * (LINK_CONSTRAINT_FREQ * share),
                        false => Vec2::ZERO,
                    };
                    if desired.magnitude().as_f64() > cap_speed {
                        desired = desired * (cap_speed / desired.magnitude().as_f64());
                    }
                    let misalign = signed_arc(other_normal + RotationRad::HALF_TURN - my_normal).as_f64();
                    let desired_omega = match misalign.abs() > LINK_CONSTRAINT_ANG_DEAD_ZONE {
                        true => (misalign * LINK_CONSTRAINT_ANG_FREQ * share).clamp(-LINK_CONSTRAINT_MAX_OMEGA, LINK_CONSTRAINT_MAX_OMEGA),
                        false => 0.0,
                    };
                    body.angular_velocity =
                        Radians::new(body.angular_velocity.as_f64() + (desired_omega - body.angular_velocity.as_f64()) * LINK_CONSTRAINT_GAIN);
                    // The impulse can never command a velocity change
                    // beyond the servo's own speed cap: a wild
                    // `point_velocity` (e.g. a tiny folded inertia
                    // spinning up on anchor torque) would otherwise
                    // amplify into a runaway kick every tick.
                    let impulse = (desired - point_velocity) * mass.as_f64() * LINK_CONSTRAINT_GAIN;
                    let cap = mass.as_f64() * cap_speed * LINK_CONSTRAINT_GAIN;
                    let magnitude = impulse.magnitude().as_f64();
                    Some(match magnitude > cap {
                        true => impulse * (cap / magnitude),
                        false => impulse,
                    })
                }) else {
                    continue;
                };
                sim.apply_impulse(body_id, impulse, mine);
                // Clamp omega to the joint's own budget: contact or
                // torque runaway must not feed back into next tick's
                // `point_velocity`.
                if let Some(body) = sim.body_mut(body_id) {
                    body.angular_velocity = Radians::new(body.angular_velocity.as_f64().clamp(-LINK_CONSTRAINT_MAX_OMEGA, LINK_CONSTRAINT_MAX_OMEGA));
                }
            }
        }
    }

    /// Reconciles one card's body with its pose owner: inserts the
    /// body on first sight, flips mobility (sticky -> `Static`,
    /// owner-driven -> `Kinematic`, free -> `Dynamic`), teleports the
    /// body on externally written poses and refreshes the collider
    /// on scale changes. `Kinematic` bodies assert the owner's pose
    /// plus the measured pointer velocity every tick, so a dragged
    /// card pushes others - and releases with momentum: the flip to
    /// `Dynamic` keeps the velocity field untouched (the throw).
    fn sim_reconcile(&self, sim: &mut World<Pixels>, entry: &CardEntry) {
        if !self.sim_ensure_body(sim, entry) {
            return;
        }
        let Some(body_id) = entry.body_id.get() else {
            return;
        };
        let Some(body) = sim.body_mut(body_id) else {
            entry.body_id.set(None);
            return;
        };
        let mut just_flipped = false;
        if entry.sticky.get() {
            if !matches!(body.mobility, Mobility::Static) {
                body.mobility = Mobility::Static;
            }
        } else if self.sim_owned(entry) {
            if !matches!(body.mobility, Mobility::Kinematic) {
                body.mobility = Mobility::Kinematic;
            }
        } else if !matches!(body.mobility, Mobility::Dynamic { .. }) {
            let (mass, inertia) = self.card_mass_inertia(entry);
            body.mobility = Mobility::Dynamic { mass, inertia };
            body.resting = false;
            just_flipped = true;
            // Release momentum: drops below `throw_min_speed` (or with
            // throws off) settle where they were let go.
            let config = self.sim_config();
            if !config.throw || body.velocity.magnitude_f64() < config.throw_min_speed.as_f64() {
                body.velocity = Vec2::ZERO;
                body.angular_velocity = Radians::ZERO;
            }
        }
        let (position, angle) = self.sim_body_pose(entry);
        match body.mobility {
            Mobility::Static | Mobility::Kinematic => {
                // The owner (finger, glide, pin) is pose authority:
                // assert the card's pose every tick. `sim_velocity`
                // only carries the drag-measured pointer speed.
                body.position = position;
                body.angle = angle;
                body.velocity = match entry.sim_dragging.get() {
                    true => entry.sim_velocity.get(),
                    false => Vec2::ZERO,
                };
                body.angular_velocity = Radians::ZERO;
            }
            Mobility::Dynamic { .. } => {
                if just_flipped {
                    // Fresh out of the kinematic phase: the entry pose
                    // is the newest authority (the release point) -
                    // adopt it but keep the released momentum.
                    body.position = position;
                    body.angle = angle;
                } else if position != entry.sim_synced_position.get() || angle != entry.sim_synced_rotation.get() {
                    // An outside writer (anchor resolution, layout,
                    // programmatic set) moved or turned the card - the
                    // stale-marker diff teleports the body and drops
                    // its momentum; the sim follows authority, never
                    // fights it.
                    // PROBE(fold-fling)
                    if (position - entry.sim_synced_position.get()).magnitude().as_f64() > 100.0 {
                        warn!(card = %entry.card.id(), from = ?entry.sim_synced_position.get(), to = ?position, "sim_reconcile: large teleport");
                    }
                    body.position = position;
                    body.angle = angle;
                    body.velocity = Vec2::ZERO;
                    body.angular_velocity = Radians::ZERO;
                } else {
                    // Scripted velocity drive (`set_card_velocity`):
                    // the body keeps pose authority in the sim while
                    // its momentum is asserted every tick - collisions
                    // deflect it for real and restitution can bounce.
                    // Linear and angular channels release separately.
                    if let Some(velocity) = entry.sim_external_velocity.get() {
                        body.velocity = velocity;
                        body.resting = false;
                    }
                    if let Some(spin) = entry.sim_external_spin.get() {
                        body.angular_velocity = spin;
                        body.resting = false;
                    }
                }
            }
        }
        let material = self.sim_config().card_material;
        if body.material != material {
            body.material = material;
        }
        self.sim_refresh_collider(body, entry);
        entry.sim_synced_position.set(position);
        entry.sim_synced_rotation.set(angle);
    }

    /// Applies a `Dynamic` body's proposed pose to the card: transform
    /// stack, bounds clamp, then the resolved pose fed back into the
    /// body so the sim sees the board's authority instead of pushing
    /// outward forever. Returns `true` when the pose actually moved.
    fn sim_write_back(&self, sim: &mut World<Pixels>, entry: &CardEntry) -> bool {
        let Some(body_id) = entry.body_id.get() else {
            return false;
        };
        let Some(body) = sim.body(body_id) else {
            return false;
        };
        if !matches!(body.mobility, Mobility::Dynamic { .. }) {
            return false;
        }
        let (position, angle) = (body.position, body.angle);
        if position == entry.sim_synced_position.get() && angle == entry.sim_synced_rotation.get() {
            return false;
        }
        // if (position - Vec2::<Pixels>::from(entry.position.get())).magnitude().as_f64() > 100.0 {
        //     warn!(card = %entry.card.id(), from = ?entry.position.get(), to = ?position, "sim_write_back: large jump");
        // }
        entry.position.set(CardPosition::from(position));
        entry.rotation.set(angle);
        self.sync_rendered_transform(entry);
        self.clamp_entry(entry);
        let synced_position = Vec2::<Pixels>::from(entry.position.get());
        let synced_rotation = entry.rotation.get();
        if synced_position != position
            && let Some(body) = sim.body_mut(body_id)
        {
            body.position = synced_position;
        }
        entry.sim_synced_position.set(synced_position);
        entry.sim_synced_rotation.set(synced_rotation);
        true
    }

    /// Keeps the `Static` wall ring around the non-sticky clamp
    /// bounds current: built lazily, rebuilt when the bounds move
    /// (view pan/zoom under `SeatAnchor::View`, resizes), dropped for
    /// `Infinite` workspaces and degenerate bounds. Walls bound every
    /// dynamic card alike - the crate has no collision filtering yet,
    /// so `Loose` cards bounce off the table edge too.
    fn sim_sync_walls(&self, sim: &mut World<Pixels>) {
        let config = self.sim_config();
        let infinite = matches!(self.imp().workspace_size.get(), WorkspaceSize::Infinite);
        let bounds = match infinite || !config.walls {
            true => None,
            false => {
                let bounds = self.nonsticky_clamp_bounds();
                match bounds.is_degenerate() {
                    true => None,
                    false => Some(bounds),
                }
            }
        };
        if bounds == self.imp().sim_wall_bounds.get() {
            return;
        }
        for body_id in self.imp().sim_walls.borrow_mut().drain(..) {
            sim.remove(body_id);
        }
        self.imp().sim_wall_bounds.set(bounds);
        let Some(bounds) = bounds else {
            return;
        };
        let thickness = config.wall_thickness.as_f64();
        let center = bounds.center();
        let horizontal = Vec2::new(bounds.width() / 2.0 + thickness, thickness / 2.0);
        let vertical = Vec2::new(thickness / 2.0, bounds.height() / 2.0 + thickness);
        let material = config.wall_material;
        for (wall_center, half) in [
            (Vec2::new(center.x, bounds.min.y - thickness / 2.0), horizontal),
            (Vec2::new(center.x, bounds.min.y + bounds.height() + thickness / 2.0), horizontal),
            (Vec2::new(bounds.min.x - thickness / 2.0, center.y), vertical),
            (Vec2::new(bounds.min.x + bounds.width() + thickness / 2.0, center.y), vertical),
        ] {
            let Ok(obb) = Obb::new(half) else {
                continue;
            };
            let mut wall = Body::static_body(Collider::Obb(obb), material);
            wall.position = wall_center;
            self.imp().sim_walls.borrow_mut().push(sim.insert(wall));
        }
    }

    /// Whether an external owner drives the card's pose right now - a
    /// drag/resize/rotate owner counter, an active quad transform or
    /// an in-flight glide. Owned cards run `Kinematic`.
    /// `true` while the dragged card's engaged snap candidate rides
    /// the dock servo: sim enabled and the card not sticky (sticky
    /// bodies are `Static` regardless). The impulse pull-in replaces
    /// the drag's pose tween - the card stays `Dynamic` so the
    /// servo's impulses seat it physically and collisions along the
    /// approach actually resolve.
    fn sim_pull_in(&self, entry: &CardEntry) -> bool {
        self.sim_config().enabled
            && !entry.sticky.get()
            && self
                .imp()
                .snap_drag
                .borrow()
                .as_ref()
                .is_some_and(|drag| drag.dragged == entry.card.id() && drag.candidate.is_some())
    }

    fn sim_owned(&self, entry: &CardEntry) -> bool {
        !self.sim_pull_in(entry) && (entry.pose_owners.get() > 0 || entry.quad_baseline.borrow().is_some() || entry.glide_target.get().is_some())
    }

    /// The body pose matching the card: workspace position and
    /// rotation for regular cards. Sticky cards live in widget
    /// coordinates, so their pose maps back through the board's view
    /// (identity under the default covering view).
    fn sim_body_pose(&self, entry: &CardEntry) -> (Vec2<Pixels>, RotationRad) {
        let position = Vec2::<Pixels>::from(entry.position.get());
        match entry.sticky.get() {
            // Workspace, not widget: a sticky card's widget-space
            // pose crosses `to_workspace`, so its angle sheds the
            // view's turn (the map adds it back on the way out).
            true => (self.view().to_workspace(position, self.widget_bounds()), entry.rotation.get() - self.view().rotation),
            false => (position, entry.rotation.get()),
        }
    }

    /// The card's natural footprint in its *settled* folded or
    /// unfolded presentation. `Widget::measure` answers the pinned
    /// `size_request` / a stale value while a fold morph runs - a
    /// collider built from it stays pinned to the pre-transition
    /// shape one state behind, because `sim_synced_folded` already
    /// advanced. The helpers measure through the card's layout
    /// manager, which always re-runs the shape measure vfunc.
    fn sim_settled_size(&self, entry: &CardEntry) -> Vec2<Pixels> {
        match entry.card.folded() {
            true => entry.card.folded_natural_size(),
            false => entry.card.unfolded_natural_size(),
        }
    }

    /// The footprint the collider should mirror: the card's
    /// *allocated* size once realized - `Overflow::Hidden` makes the
    /// allocation the exact clip bound of what renders, so tracking it
    /// keeps the collider glued to the visible silhouette even when a
    /// measure path and the allocation disagree (async media sizes,
    /// mid-morph tweens). Falls back to the settled natural measure
    /// while the card is unrealized (`0 x 0`). Sticky bodies live in
    /// workspace coordinates (their pose crosses `to_workspace`), so
    /// their widget-space footprint divides by the view zoom - else
    /// the collider inflates by exactly that factor under zoom.
    fn sim_footprint_size(&self, entry: &CardEntry) -> Vec2<Pixels> {
        let allocated = entry.card.allocated_size().to_f64().with_unit::<Pixels>();
        let size = match allocated.x > 0.0 && allocated.y > 0.0 {
            true => allocated,
            false => self.sim_settled_size(entry),
        };
        match entry.sticky.get() {
            true => size / self.view_zoom(),
            false => size,
        }
    }

    /// The card's live measured `(minimum, natural)` sizes, hardened
    /// against the fold morph's transitional measure: mid-morph the
    /// shapes' measure path can spike degenerate or oversized values,
    /// which would otherwise poison footprints, clamps and slot
    /// anchors. While a morph runs its own start->end span bounds the
    /// measurement; outside morphs the live measure passes through.
    /// (Measuring the *other* fold state instead - e.g. via
    /// `folded_natural_size` - is not an option here: it swaps the
    /// card's presentation, real visibility churn every tick that
    /// cancels in-flight click sequences on the content.)
    fn live_measure(&self, entry: &CardEntry) -> (Vec2<Pixels>, Vec2<Pixels>) {
        let (minimum, natural) = entry.card.measure_size();
        let (minimum, natural) = (minimum.to_f64().with_unit::<Pixels>(), natural.to_f64().with_unit::<Pixels>());
        let span = entry
            .fold_animation
            .try_borrow()
            .ok()
            .and_then(|slot| slot.as_ref().map(|anim| (anim.start_size, anim.end_size)));
        match span {
            Some((start, end)) => {
                let (lo_x, hi_x) = (start.x.min(end.x), start.x.max(end.x));
                let (lo_y, hi_y) = (start.y.min(end.y), start.y.max(end.y));
                let clamped = (
                    Vec2::new(minimum.x.clamp(lo_x, hi_x), minimum.y.clamp(lo_y, hi_y)),
                    Vec2::new(natural.x.clamp(lo_x, hi_x), natural.y.clamp(lo_y, hi_y)),
                );
                // PROBE(fold-fling)
                if (natural - clamped.1).magnitude().as_f64() > 30.0 {
                    warn!(card = %entry.card.id(), raw = ?natural, clamped = ?clamped.1, span = ?(start, end), "live_measure: morph spike");
                }
                clamped
            }
            None => (minimum, natural),
        }
    }

    /// The collider matching the card's shape and live scale:
    /// `Rectangle` -> `Obb`, `Circle` -> `Circle`, the flat-top
    /// polygons -> `Convex` of their inscribed vertices, `Semicircle`
    /// -> `Convex` sampling the dome's arc, `Annulus` -> `Convex`
    /// approximating the outer ring (the hole is not modeled). The
    /// verts are local space centered on the card - matching how the
    /// body pose anchors the collider.
    /// `None` while the card measures degenerate (not yet realized).
    fn card_collider(&self, entry: &CardEntry) -> Option<Collider<Pixels>> {
        let size = self.sim_footprint_size(entry) * entry.scale.get().value();
        if size.x <= 0.0 || size.y <= 0.0 {
            return None;
        }
        let bounds = Rect::centered(Vec2::ZERO, size);
        match entry.config.shape {
            CardShape::Rectangle => Obb::new(size / 2.0).map(Collider::Obb).ok(),
            CardShape::Circle => Circle::new(size.x / 2.0).map(Collider::Circle).ok(),
            CardShape::Hexagon => Convex::new(Hexagon::inscribed_in(&bounds, PolygonOrientation::FlatTop).vertices().to_vec())
                .map(Collider::Convex)
                .ok(),
            CardShape::Octagon => Convex::new(Octagon::inscribed_in(&bounds, PolygonOrientation::FlatTop).vertices().to_vec())
                .map(Collider::Convex)
                .ok(),
            CardShape::Semicircle => Convex::new(dome_vertices(&bounds)).map(Collider::Convex).ok(),
            CardShape::Annulus => Convex::new(ring_vertices(bounds.width() / 2.0)).map(Collider::Convex).ok(),
        }
    }

    /// Rebuilds the body collider when the card's folded state,
    /// scale or settled size diverged from the synced markers - a
    /// content-driven resize (video natural size, growable editors)
    /// changes the footprint without touching either flag.
    fn sim_refresh_collider(&self, body: &mut Body<Pixels>, entry: &CardEntry) {
        let folded = entry.card.folded();
        let size = self.sim_footprint_size(entry);
        if entry.scale.get() == entry.sim_synced_scale.get() && folded == entry.sim_synced_folded.get() && size == entry.sim_synced_size.get() {
            return;
        }
        // Diagnose for collider/render mismatch: `settled` is the size
        // the collider is built from, `allocated` what GTK actually
        // gave the card widget. `collider` is the body's workspace
        // extent and `rendered` the visible footprint - both mapped to
        // widget pixels so a positional drift reads as a plain offset.
        let widget = self.widget_bounds();
        let view = self.view();
        let extent = size * entry.scale.get().value();
        let collider = Rect::centered(body.position, extent);
        debug!(
            card = %entry.card.id(),
            settled = ?size,
            live = ?entry.card.measure_size().1,
            allocated = ?entry.card.allocated_size(),
            collider_min = ?view.to_widget(collider.min, widget),
            collider_max = ?view.to_widget(collider.min + extent, widget),
            rendered = ?self.rendered_footprint(entry),
            folded,
            "sim collider rebuilt"
        );
        if let Some(collider) = self.card_collider(entry) {
            body.collider = collider;
        }
        if let Mobility::Dynamic { .. } = body.mobility {
            let (mass, inertia) = self.card_mass_inertia(entry);
            body.mobility = Mobility::Dynamic { mass, inertia };
        }
        entry.sim_synced_scale.set(entry.scale.get());
        entry.sim_synced_folded.set(folded);
        entry.sim_synced_size.set(size);
        // A grown card re-centers its stack in the allocation pass;
        // until that lands the rendered center may lag the stored
        // position - re-assert it so pose authority and collider
        // never drift half a size-delta apart. `queue_resize` forces
        // the pass: a content widget whose natural changed without
        // queuing up the stack (media streams prepare async) would
        // otherwise keep the stale allocation - and the render/collider
        // sizes would diverge permanently.
        entry.scaling.queue_resize();
        self.apply_position(entry);
    }

    /// Mass and moment of inertia from the scaled footprint: mass
    /// tracks footprint area so bigger cards feel heavier; inertia
    /// uses the box or disk formula matching the collider family.
    fn card_mass_inertia(&self, entry: &CardEntry) -> (Mass, MomentOfInertia) {
        let size = self.sim_footprint_size(entry) * entry.scale.get().value();
        let mass = (size.x * size.y).max(1.0);
        let inertia = match entry.config.shape {
            CardShape::Rectangle => mass * (size.x * size.x + size.y * size.y) / 12.0,
            shape => 0.5 * mass * shape.bounding_radius(size).as_f64().powi(2),
        };
        (Mass::new(mass), MomentOfInertia::new(inertia.max(1.0)))
    }

    /// Inserts the card's body when it has none and is measurable.
    /// `Body::dynamic` rejects degenerate masses - a card measured
    /// before realization defers to the next reconcile. Sticky cards
    /// enter as `Static` obstacles.
    fn sim_ensure_body(&self, sim: &mut World<Pixels>, entry: &CardEntry) -> bool {
        if entry.body_id.get().is_some() {
            return true;
        }
        let Some(collider) = self.card_collider(entry) else {
            return false;
        };
        let material = self.sim_config().card_material;
        let mut body = if entry.sticky.get() {
            Body::static_body(collider, material)
        } else {
            let (mass, inertia) = self.card_mass_inertia(entry);
            let Ok(body) = Body::dynamic(mass, inertia, collider, material) else {
                return false;
            };
            body
        };
        let (position, angle) = self.sim_body_pose(entry);
        body.position = position;
        body.angle = angle;
        entry.body_id.set(Some(sim.insert(body)));
        entry.sim_synced_position.set(position);
        entry.sim_synced_rotation.set(angle);
        entry.sim_synced_scale.set(entry.scale.get());
        entry.sim_synced_size.set(self.sim_settled_size(entry));
        true
    }

    /// Feeds the pointer's workspace velocity into `sim_velocity`:
    /// an exponentially smoothed `dp/dt` sample pair, capped at
    /// `SIM_MAX_VELOCITY`. Read by the kinematic state while the drag
    /// owns the card - the last sample survives `drag_end` and becomes
    /// the throw.
    fn track_sim_velocity(&self, entry: &CardEntry, gesture: &GestureDrag) {
        let Some(now) = self.pointer_in_workspace(entry, gesture) else {
            return;
        };
        // The event's own timestamp, not `Instant::now()`: coalesced
        // events processed in the same frame share a wall-clock instant
        // but carry distinct timestamps - measured per wall clock, a
        // microsecond `dt` would amplify a pixel of jitter into a
        // phantom fling.
        let instant = f64::from(gesture.current_event_time()) / 1000.0;
        let Some((previous_instant, previous_point)) = *entry.sim_sample.borrow() else {
            entry.sim_sample.replace(Some((instant, now)));
            return;
        };
        let dt = instant - previous_instant;
        if dt < SIM_MIN_SAMPLE_DT {
            // Keep the stored sample - the next event's delta then
            // averages over the longer span instead of feeding a
            // quantized dt.
            return;
        }
        entry.sim_sample.replace(Some((instant, now)));
        let fresh = (now - previous_point) / dt;
        let config = self.sim_config();
        let blended = entry.sim_velocity.get() * (1.0 - config.pointer_smoothing.as_f64()) + fresh * config.pointer_smoothing.as_f64();
        let magnitude = blended.magnitude_f64();
        entry.sim_velocity.set(match magnitude > config.max_pointer_velocity.as_f64() {
            true => blended * (config.max_pointer_velocity.as_f64() / magnitude),
            false => blended,
        });
    }

    /// `Contained` clamp footprint: the union of the card's workspace
    /// footprint and every *visible* satellite's resolved bounds
    /// (P2.4) - a dragged card pulls its satellites back inside the
    /// board with it. Satellites without a placement (hidden, or not
    /// yet synced) contribute nothing.
    fn footprint_with_satellites(&self, entry: &CardEntry, card_footprint: Rect<Pixels>) -> Rect<Pixels> {
        let mut points = vec![card_footprint.min, card_footprint.max()];
        for satellite in entry.satellites.borrow().iter() {
            if !satellite.scaling.is_visible() {
                continue;
            }
            let Some(geometry) = satellite.last_geometry.get() else {
                continue;
            };
            let (_, natural) = satellite.widget.measure_size();
            let size = (natural.to_f64().with_unit::<Pixels>() * geometry.scale.value()).rotated_bounds(geometry.rotation.to_rotation_rad());
            let rect = Rect::centered(geometry.position.into(), size);
            points.push(rect.min);
            points.push(rect.max());
        }
        Rect::from_points(points).unwrap_or(card_footprint)
    }

    /// The card's extent in workspace units: the natural size at the
    /// card's own scale, rotated by the card rotation - the footprint
    /// layout, clamping and anchors see (view-independent). Falls back
    /// to the rendered size divided by the view zoom before measuring
    /// is possible.
    fn workspace_card_size(&self, entry: &CardEntry) -> Vec2<Pixels> {
        let size = self.predicted_workspace_size(entry);
        if size.x > 0.0 && size.y > 0.0 {
            size
        } else {
            self.rendered_size(entry) / self.card_view_zoom(entry)
        }
    }

    /// The size the transform stack occupies on the layer in widget
    /// pixels: the predicted rendered size (natural size at card scale
    /// x view zoom, rotated by card + view rotation), falling back to
    /// the allocated size before measuring is possible.
    fn rendered_size(&self, entry: &CardEntry) -> Vec2<Pixels> {
        let size = self.predicted_rendered_size(entry);
        if size.x > 0.0 && size.y > 0.0 {
            size
        } else {
            entry.scaling.allocated_size().to_f64().with_unit::<Pixels>()
        }
    }

    /// Transient render transform on top of the logical geometry:
    /// the fold morph's pose excursions composed with the
    /// consumer-asserted `set_card_render_transform` excursion. Every
    /// footprint and allocation calculation composes them onto the
    /// logical values so the rendered bounds stay truthful while the
    /// excursions run.
    fn render_transform(&self, entry: &CardEntry) -> (RotationRad, f64) {
        (
            RotationRad::from(entry.fold_render_rotation.get() + entry.tween_render_rotation.get() + entry.render_rotation.get()),
            entry.fold_render_zoom.get().as_f64() * entry.tween_render_zoom.get().as_f64() * entry.render_zoom.get().as_f64(),
        )
    }

    /// Predicted workspace extent: rotated bounding box of the card's
    /// natural size times the card scale. Workspace semantics see the
    /// logical geometry - the fold morph's transient excursions only
    /// matter on the rendered side.
    fn predicted_workspace_size(&self, entry: &CardEntry) -> Vec2<Pixels> {
        let (_, natural) = entry.card.measure_size();
        (natural.to_f64().with_unit::<Pixels>() * entry.scale.get().value()).rotated_bounds(entry.rotation.get())
    }

    /// Predicted rendered extent: rotated bounding box of the card's
    /// natural size times the rendered scale (card scale x view zoom).
    fn predicted_rendered_size(&self, entry: &CardEntry) -> Vec2<Pixels> {
        let (_, natural) = entry.card.measure_size();
        let (excursion, zoom) = self.render_transform(entry);
        let scale = entry.scale.get().value() * zoom * self.card_view_zoom(entry);
        (natural.to_f64().with_unit::<Pixels>() * scale).rotated_bounds(entry.rotation.get() + excursion + self.card_view(entry).rotation)
    }

    pub(crate) fn entry_geometry(&self, entry: &CardEntry) -> CardGeometry {
        CardGeometry {
            position: entry.position.get(),
            rotation: Rotation::quantized(entry.rotation.get()),
            scale: entry.scale.get(),
        }
    }

    /// Technical layout input for a card: displayed footprint, live
    /// rotation and explicit seat assignment.
    fn layout_item(&self, entry: &CardEntry) -> LayoutItem<Pixels> {
        LayoutItem {
            size: self.workspace_card_size(entry),
            rotation: Rotation::quantized(entry.rotation.get()),
            seat: entry.seat.get(),
        }
    }

    /// The card's effective seat for passing operations: its explicit
    /// assignment or the seat nearest its live rotation.
    fn card_seat_or_nearest(&self, id: &CardId) -> Result<Seat, BoardError> {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return Err(BoardError::UnknownCard(id.clone()));
        };
        Ok(entry.seat.get().unwrap_or_else(|| {
            // `View` derives the facing side from the rendered
            // rotation (what users see on screen); `Workspace` uses
            // the card's table-space rotation.
            match self.imp().seat_anchor.get() {
                SeatAnchor::View => Seat::nearest(entry.rotation.get() + self.card_view(entry).rotation),
                SeatAnchor::Workspace => Seat::nearest(self.entry_geometry(entry).rotation.to_rotation_rad()),
            }
        }))
    }

    /// Shared tail of the pass-to-seat operations: computes the target
    /// placement for `target_seat`, persists the seat
    /// (`card-seat-changed`) when the card already had an explicit
    /// assignment or `assign_seat` asks for it, and glides the card
    /// there.
    fn glide_card_to_seat(&self, id: &CardId, target_seat: Seat, move_to_edge: bool, assign_seat: bool) -> Result<(), BoardError> {
        // Passing a pinned card sends it onto the table: release the
        // screen pin first so the seat target lands in workspace
        // coordinates (the conversion keeps it visually in place).
        self.set_card_sticky(id, false)?;
        let anchor = self.imp().seat_anchor.get();
        let view = self.view();
        let widget = self.widget_bounds();
        let zoom = self.view_zoom();
        let (geometry, footprint, had_seat, margin) = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return Err(BoardError::UnknownCard(id.clone()));
            };
            let geometry = self.entry_geometry(entry);
            // The footprint is expressed at the target orientation, so
            // the placement centers the *rotated* bounding box. `View`
            // works in screen space: the rendered size at the rendered
            // current rotation, the screen-pixel margin. `footprint_for`
            // covers quarter turns only - the canonical extent
            // re-rotated to the target covers corner diagonals too.
            let target_rad = target_seat.anchor.rotation().to_rotation_rad();
            let canonical = |size: Vec2<Pixels>, rotation: Rotation| match rotation {
                Rotation::QuarterTurn(turn) if turn.swaps_axes() => Vec2::new(size.y, size.x),
                _ => size,
            };
            let footprint = match anchor {
                SeatAnchor::View => canonical(self.rendered_size(entry), Rotation::quantized(entry.rotation.get() + view.rotation)).rotated_bounds(target_rad),
                SeatAnchor::Workspace => canonical(self.workspace_card_size(entry), geometry.rotation).rotated_bounds(target_rad),
            };
            (
                geometry,
                footprint,
                entry.seat.get().is_some(),
                match anchor {
                    SeatAnchor::View => entry.config.anchor_margin.as_f64() * zoom,
                    SeatAnchor::Workspace => entry.config.anchor_margin.as_f64(),
                },
            )
        };

        if had_seat || assign_seat {
            self.set_card_seat(id, Some(target_seat))?;
        }

        let bounds = self.seat_bounds();
        let placement = if move_to_edge && !bounds.is_degenerate() {
            // Every other card physically occupies space near the seat:
            // the fan-out solver slips the passed card into the nearest
            // free lane slot beside them instead of stacking on top.
            // `View` runs the whole lane in screen space.
            let taken: Vec<(Vec2<Pixels>, Vec2<Pixels>)> = self
                .imp()
                .cards
                .borrow()
                .iter()
                .filter(|(other_id, entry)| *other_id != id && (anchor == SeatAnchor::View || !entry.sticky.get()))
                .map(|(_, entry)| {
                    // Cards gliding to a seat count at their
                    // destination: a pass issued while a sibling is
                    // still moving fans out around its landing spot
                    // instead of stacking on it.
                    let geometry = self.effective_geometry(entry);
                    let footprint = match anchor {
                        SeatAnchor::View => self.rendered_footprint_at(entry, &geometry),
                        SeatAnchor::Workspace => self.workspace_footprint_at(entry, &geometry),
                    };
                    (footprint.center(), footprint.size)
                })
                .collect();
            target_seat.fanned_placement(bounds, footprint, margin, &taken, margin)
        } else {
            target_seat.placement(bounds, footprint, margin)
        };
        let target = CardGeometry {
            // Degenerate bounds (unrealized board) fall back to
            // rotation-in-place, like `clamp_entry` early-returns.
            position: if move_to_edge && !bounds.is_degenerate() {
                CardPosition::from(match anchor {
                    SeatAnchor::View => view.to_workspace(placement.center, widget),
                    SeatAnchor::Workspace => placement.center,
                })
            } else {
                geometry.position
            },
            // Under `View` the placement's quarter turn is a *screen*
            // orientation: subtracting the camera rotation makes the
            // rendered card land on it. Under `Workspace` it is the
            // table-space rotation already.
            rotation: match anchor {
                SeatAnchor::View => Rotation::quantized(placement.rotation.to_rotation_rad() - view.rotation),
                SeatAnchor::Workspace => placement.rotation,
            },
            scale: geometry.scale,
        };

        // `pass_scope = Group`: the whole component moves as a rigid
        // block - every member glides by the same position delta and
        // turns by the same rotation delta around the passed card's
        // target center, keeping the formation intact.
        let group_members = {
            let cards = self.imp().cards.borrow();
            match cards.get(id) {
                Some(entry) => self.scoped_members(id, entry.config.couple_ops.pass_scope),
                None => Vec::new(),
            }
        };
        if group_members.len() > 1 {
            let delta_rotation = target.rotation.to_rotation_rad() - geometry.rotation.to_rotation_rad();
            let members: Vec<(CardId, CardGeometry)> = {
                let cards = self.imp().cards.borrow();
                group_members
                    .iter()
                    .filter(|member| *member != id)
                    .filter_map(|member| {
                        let entry = cards.get(member)?;
                        let rel = Vec2::from(entry.position.get()) - Vec2::from(geometry.position);
                        Some((
                            member.clone(),
                            CardGeometry {
                                position: CardPosition::from(Vec2::from(target.position) + rel.rotated(delta_rotation)),
                                rotation: Rotation::quantized(entry.rotation.get() + delta_rotation),
                                scale: entry.scale.get(),
                            },
                        ))
                    })
                    .collect()
            };
            if had_seat || assign_seat {
                for member in &members {
                    let _ = self.set_card_seat(&member.0, Some(target_seat));
                }
            }
            for (member, member_target) in members {
                let _ = self.glide_card_geometry(&member, member_target);
            }
        }

        self.glide_card_geometry(id, target)
    }

    /// Asserts a card's linear and angular velocity in the physics
    /// simulation - the scripted-drive channel for external motion
    /// controllers.
    ///
    /// While `velocity`/`spin` is `Some`, the reconcile writes it onto
    /// the dynamic body every tick; pose authority stays with the sim,
    /// so the card keeps colliding - contacts deflect it and exchange
    /// real momentum, unlike position writes which teleport the body
    /// and zero its velocity. Pass `None` to release a channel; both
    /// release independently.
    ///
    /// The card must remain `Dynamic` for the channel to take effect:
    /// while a drag, glide or snap pull-in owns the pose, the stored
    /// velocity is dormant and resumes once the owner lets go. Without
    /// the sim enabled the value is stored but never consumed.
    ///
    /// Returns [`BoardError::UnknownCard`] for an id not on the board.
    pub fn set_card_velocity(&self, id: &CardId, velocity: Option<Velocity<Pixels>>, spin: Option<AngularVelocity>) -> Result<(), BoardError> {
        let cards = self.imp().cards.borrow();
        let Some(entry) = cards.get(id) else {
            return Err(BoardError::UnknownCard(id.clone()));
        };
        entry.sim_external_velocity.set(velocity);
        entry.sim_external_spin.set(spin);
        // A fresh velocity must not wait out a `min_frame_dt` slot -
        // the kick lands on the next frame.
        self.imp().sim_limiter.invalidate();
        Ok(())
    }

    /// Glides a card towards `target` on the frame clock. Each tick
    /// applies the eased `CardGeometry` through the regular
    /// `set_card_geometry` path, so re-centering, clamping and signal
    /// emission stay identical to an instant update.
    ///
    /// Starting a new glide bumps the card's `layout_generation`;
    /// ticks of a superseded animation notice the stale generation and
    /// stop themselves.
    ///
    /// Returns [`BoardError::UnknownCard`] for an id not on the board.
    pub fn glide_card_geometry(&self, id: &CardId, target: CardGeometry) -> Result<(), BoardError> {
        let (scaling, from, duration, generation) = {
            let cards = self.imp().cards.borrow();
            let Some(entry) = cards.get(id) else {
                return Err(BoardError::UnknownCard(id.clone()));
            };
            let generation = entry.layout_generation.get().incremented();
            entry.layout_generation.set(generation);
            // Seat fan-out reads the destination as the card's
            // effective geometry, so passes during the glide fan out
            // around the landing spot instead of the mid-flight one.
            entry.glide_target.set(Some((generation, target)));
            (
                entry.scaling.clone(),
                self.entry_geometry(entry),
                Duration::from_millis(entry.config.animation_speed_ms),
                generation,
            )
        };
        let mut animation = TimedAnimation::new(Span::new(from, target), duration, EasingFunction::EaseInOut);
        animation.start();
        let board = self.clone();
        let id = id.clone();
        scaling.add_tick_callback(move |_, _frame_clock| {
            let Some(geometry) = animation.value() else {
                return ControlFlow::Break;
            };
            {
                let cards = board.imp().cards.borrow();
                match cards.get(&id) {
                    Some(entry) if entry.layout_generation.get() == generation => {}
                    _ => return ControlFlow::Break,
                }
            }
            board.set_card_geometry(&id, &geometry);
            if animation.is_complete() {
                let cards = board.imp().cards.borrow();
                if let Some(entry) = cards.get(&id) {
                    entry.glide_target.take();
                }
                return ControlFlow::Break;
            }
            ControlFlow::Continue
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(center_x: f64, size: f64) -> Vec<Vec2<Pixels>> {
        let half = size / 2.0;
        [
            Vec2::new(center_x - half, -half),
            Vec2::new(center_x + half, -half),
            Vec2::new(center_x + half, half),
            Vec2::new(center_x - half, half),
        ]
        .to_vec()
    }

    #[test]
    fn silhouettes_overlap_edge_touching_does_not_count() {
        // Two squares sharing one edge exactly - the docked case.
        assert!(!silhouettes_overlap(&square(0.0, 10.0), &square(10.0, 10.0)));
    }

    #[test]
    fn silhouettes_overlap_interpenetrating_counts() {
        assert!(silhouettes_overlap(&square(0.0, 10.0), &square(8.0, 10.0)));
    }

    #[test]
    fn silhouettes_overlap_separated_does_not_count() {
        assert!(!silhouettes_overlap(&square(0.0, 10.0), &square(15.0, 10.0)));
    }

    #[test]
    fn silhouettes_overlap_rotated_touch_does_not_count() {
        // A diamond against the right edge of a square: bounding boxes
        // would overlap, the silhouettes only touch at a corner point.
        let diamond = [Vec2::new(10.0, -5.0), Vec2::new(15.0, 0.0), Vec2::new(10.0, 5.0), Vec2::new(5.0, 0.0)].to_vec();
        assert!(!silhouettes_overlap(&square(0.0, 10.0), &diamond));
    }
}
