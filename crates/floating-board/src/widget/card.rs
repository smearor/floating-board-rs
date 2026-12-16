use crate::domain::BoardError;
use crate::domain::CardContent;
use crate::domain::CardGeometry;
use crate::domain::CardGroup;
use crate::domain::CardId;
use crate::domain::CardPalette;
use crate::domain::CardPosition;
use crate::domain::CardShape;
use crate::domain::DragHandle;
use crate::domain::GroupContext;
use crate::domain::SatelliteRotationMode;
use crate::domain::ScaleFactor;
use crate::domain::TurnDirection;
use crate::l10n::l10n;
use crate::labels::Labels;
use crate::widget::board::FloatingBoard;
use crate::widget::card_config::CardConfig;
use crate::widget::card_layer::CardLayer;
use crate::widget::card_signal::CardSignal;
use crate::widget::css::CLASS_CARD_ANNULUS;
use crate::widget::css::CLASS_CARD_CIRCLE;
use crate::widget::css::CLASS_CARD_FACE;
use crate::widget::css::CLASS_CARD_HEXAGON;
use crate::widget::css::CLASS_CARD_OCTAGON;
use crate::widget::css::CLASS_CARD_SEMICIRCLE;
use crate::widget::css::CLASS_COLLAPSED;
use crate::widget::css::CLASS_FOLDED;
use crate::widget::css::CLASS_HEADERLESS;
use crate::widget::css::install_palette;
use crate::widget::imp::card::CardImpl;
use crate::widget::shape_clip::ShapeClip;
use glib::object::Cast;
use glib::object::ObjectExt;
use gtk4::Accessible;
use gtk4::Buildable;
use gtk4::ConstraintTarget;
use gtk4::DrawingArea;
use gtk4::Orientable;
use gtk4::Orientation;
use gtk4::Picture;
use gtk4::Widget;
use gtk4::cairo::ImageSurface;
use gtk4::cairo::Region;
use gtk4::gdk::Display;
use gtk4::gdk::MemoryFormat;
use gtk4::gdk::MemoryTexture;
use gtk4::glib;
use gtk4::prelude::BoxExt;
use gtk4::prelude::ButtonExt;
use gtk4::prelude::FixedExt;
use gtk4::prelude::LayoutManagerExt;
use gtk4::prelude::WidgetExt;
use gtk4::subclass::prelude::ObjectSubclassIsExt;
use smearor_commons_geometry::Fraction;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Rotation;
use smearor_commons_geometry::RotationDirection;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::Vec2;
use smearor_commons_geometry::WidgetSizeExt;
use smearor_commons_i18n::WidgetI18nExt;
use smearor_commons_layout::Seat;
use smearor_commons_physics::AngularVelocity;
use smearor_commons_physics::Velocity;
use tracing::debug;

glib::wrapper! {
    /// A floating card on the board: header strip plus consumer content.
    ///
    /// Cards are views on board-owned state - `geometry`, `position`,
    /// `rotation` and `scale` always delegate to the `FloatingBoard` this card
    /// belongs to.
    ///
    /// # Signals
    ///
    /// `card-moved`, `card-rotated`, `card-scaled`, `card-raised`, `card-folded`,
    /// `card-seat-changed`
    pub struct Card(ObjectSubclass<CardImpl>)
        @extends Widget, gtk4::Box,
        @implements Accessible, Buildable, ConstraintTarget, Orientable;
}

impl Card {
    /// Builds a card owned by `board`. Called from `FloatingBoard::add_card`.
    pub(crate) fn build(id: &CardId, content: &Widget, board: &FloatingBoard, config: &CardConfig) -> Self {
        let card: Self = glib::Object::builder().build();
        let imp = card.imp();
        imp.id.replace(id.clone());
        imp.board.replace(board.downgrade());
        imp.max_width.set(config.max_width);
        imp.max_height.set(config.max_height);

        imp.shape.set(config.shape);
        imp.content.set(config.content);
        imp.hole_ratio.set(Fraction::new(
            config
                .hole_ratio
                .unwrap_or(crate::widget::card_config::DEFAULT_HOLE_RATIO)
                .as_f64()
                .clamp(0.05, 0.95),
        ));
        if config.shape == CardShape::Circle {
            card.add_css_class(CLASS_CARD_CIRCLE);
        }
        if config.shape == CardShape::Semicircle {
            card.add_css_class(CLASS_CARD_SEMICIRCLE);
            // A dome's folded pane belongs on the flat edge, not the
            // center like a circle's.
            if let Some(holder) = imp.folded_holder.get() {
                holder.set_valign(gtk4::Align::End);
            }
        }
        if matches!(config.shape, CardShape::Hexagon | CardShape::Octagon | CardShape::Annulus) {
            card.add_css_class(match config.shape {
                CardShape::Hexagon => CLASS_CARD_HEXAGON,
                CardShape::Octagon => CLASS_CARD_OCTAGON,
                _ => CLASS_CARD_ANNULUS,
            });
            // The face paints the card background inside the clip
            // silhouette (the widget's own CSS background renders
            // outside it and stays transparent) - inserted beneath the
            // stage so content and chrome draw on top. On `Annulus`
            // the face is the ring: the hole stays see-through.
            let face = DrawingArea::new();
            face.add_css_class(CLASS_CARD_FACE);
            face.set_can_target(false);
            if let Some(stage) = card.first_child() {
                face.insert_before(&card, Some(&stage));
            }
            let _ = imp.face.set(face);
        }
        if config.headerless {
            card.add_css_class(CLASS_HEADERLESS);
        }
        if let Some(palette) = &config.palette {
            imp.palette.replace(install_palette(&card, palette));
        }
        // Chrome is composed from `config.effective_chrome_slots()`:
        // inline elements mount into a header strip prepended to the
        // card, grips onto the content overlay, satellite placements
        // are validated and deferred to Phase 2/3.
        card.mount_chrome(config);
        if let Some(label) = imp.title_label.get() {
            label.set_visible(!config.headerless);
        }
        // `Clipped` on every non-rectangular card: a silhouette clip
        // between overlay and holder cuts render and pick at the
        // inner shape - picks in the cut regions fall back to the
        // card, keeping the ring a drag affordance. `Cover` needs no
        // clip here: the card's own silhouette clip is the bound.
        if config.content == CardContent::Clipped
            && config.shape != CardShape::Rectangle
            && let (Some(overlay), Some(holder)) = (imp.content_overlay.get(), imp.content_holder.get())
        {
            let clip = ShapeClip::new(config.shape, imp.hole_ratio.get());
            overlay.set_child(None::<&Widget>);
            clip.set_child(holder);
            overlay.set_child(Some(&clip));
        }
        if let Some(holder) = imp.content_holder.get() {
            // Configured as margin on our own holder rather than padding on
            // the consumer widget: the gap shows the card's background and
            // does not clobber margins the consumer may set on `content`.
            // The margin applies to `Inscribed` only - `Fill`/`Clipped`
            // carry the ring band as their designed inset already, and
            // `Cover` is edge-to-edge.
            let padding = if config.content == CardContent::Inscribed {
                config.content_padding.as_f64() as i32
            } else {
                0
            };
            // `Fill`/`Clipped`/`Cover` extend the content allocation
            // over the card's cut corners. GTK descends into children
            // unconditionally (`contains` is only the leaf check), so
            // the content would claim corner clicks that belong to
            // cards underneath - and GTK offers no non-rectangular
            // pick masks. Marking the holder non-targetable skips the
            // whole content subtree during picking; picks inside the
            // silhouette still reach the card through the
            // silhouette-bound containers. `Inscribed` and `Rectangle`
            // content stays interactive: its bounds never cover cut
            // corners. An `Annulus` card's hole passes picks through in
            // every mode - even `Inscribed` allocations span it - so
            // its content is display-only regardless.
            let interactive = config.shape != CardShape::Annulus && (config.content == CardContent::Inscribed || config.shape == CardShape::Rectangle);
            imp.content_interactive.set(interactive);
            holder.set_can_target(interactive);
            holder.set_margin_top(padding);
            holder.set_margin_bottom(padding);
            holder.set_margin_start(padding);
            holder.set_margin_end(padding);
            holder.append(content);
        }
        if let (Some(folded), Some(holder)) = (&config.folded_content, imp.folded_holder.get()) {
            holder.append(folded);
        }
        card
    }

    /// Semantic identifier of this card.
    pub fn id(&self) -> CardId {
        self.imp().id.borrow().clone()
    }

    /// The title rendered in the header strip (the resolved `CardConfig`
    /// title or the localized fallback).
    pub fn title(&self) -> String {
        self.imp().title_text.borrow().clone()
    }

    /// The board this card belongs to, if it is still on one.
    pub fn board(&self) -> Option<FloatingBoard> {
        self.imp().board.borrow().upgrade()
    }

    /// Current geometry (center position, rotation, scale). For a
    /// `sticky` card the position is expressed in widget pixels; all
    /// other cards report workspace coordinates.
    pub fn geometry(&self) -> CardGeometry {
        self.board().and_then(|board| board.card_geometry(&self.id())).unwrap_or_default()
    }

    /// Applies a full geometry update (position + rotation + scale), clamped
    /// to the board bounds. For a `sticky` card `geometry` is expressed in
    /// widget pixels.
    pub fn set_geometry(&self, geometry: &CardGeometry) {
        if let Some(board) = self.board() {
            board.set_card_geometry(&self.id(), geometry);
        }
    }

    /// Current rotation.
    pub fn rotation(&self) -> Rotation {
        self.geometry().rotation
    }

    /// Sets the rotation immediately (no animation).
    pub fn set_rotation(&self, rotation: Rotation) {
        if let Some(board) = self.board() {
            board.set_card_rotation(&self.id(), rotation);
        }
    }

    /// Sets the rotation with the zoom-snap transition of `RotationWidget`.
    pub fn set_rotation_with_animation(&self, rotation: Rotation) {
        if let Some(board) = self.board() {
            board.set_card_rotation_animated(&self.id(), rotation);
        }
    }

    /// Rotates one snap step in `direction` with the zoom-snap
    /// transition. `snap_target` semantics: snap zones reach half a
    /// step either side of each turn, so a card already past halfway
    /// steps to the turn after the engaged zone - every call produces
    /// a visible step of the shape's `rotation_step` (60 degrees on
    /// `CardShape::Hexagon`, 90 otherwise). This is the wiring behind
    /// `ChromeElement::RotateClockwise`/`RotateCounterClockwise`.
    pub fn rotate_to_next_snap(&self, direction: RotationDirection) {
        let snap = self.imp().shape.get().rotation_snap_target(self.rotation().to_rotation_rad(), direction);
        self.set_rotation_with_animation(snap);
    }

    /// Snaps the rotation back to `Rotation::ZERO` with the zoom-snap
    /// transition.
    pub fn rotate_to_zero(&self) {
        self.set_rotation_with_animation(Rotation::ZERO);
    }

    /// Passes the card one table side in `direction`
    /// (`FloatingBoard::rotate_to_next_user`): the geometric next-seat
    /// step, not roster-aware. For "next *occupied* seat" consumers keep
    /// their roster and call
    /// `FloatingBoard::rotate_to_next_occupied_seat` - e.g. from a
    /// custom satellite. This is the wiring behind
    /// `ChromeElement::NextSeat`/`PreviousSeat`.
    pub fn pass_to_next_user(&self, direction: TurnDirection, move_to_edge: bool) -> Result<(), BoardError> {
        match self.board() {
            Some(board) => board.rotate_to_next_user(&self.id(), direction, move_to_edge),
            None => Err(BoardError::UnknownCard(self.id())),
        }
    }

    /// Glides the card to `target` on the frame clock - the animated
    /// counterpart of [`Self::set_geometry`].
    ///
    /// See [`FloatingBoard::glide_card_geometry`]: ticks apply the
    /// eased geometry through the regular update path, and a newly
    /// started glide supersedes a running one.
    pub fn glide_to(&self, target: &CardGeometry) {
        if let Some(board) = self.board() {
            let _ = board.glide_card_geometry(&self.id(), *target);
        }
    }

    /// Current scale factor.
    pub fn scale(&self) -> ScaleFactor {
        self.geometry().scale
    }

    /// Sets the scale factor, clamped to the card's `scale_limits`.
    pub fn set_scale(&self, scale: ScaleFactor) {
        if let Some(board) = self.board() {
            board.set_card_scale(&self.id(), scale);
        }
    }

    /// Asserts a transient render excursion: rotation/zoom applied
    /// around the card's allocation center at render time, on top of
    /// the logical geometry. Unlike [`set_rotation`](Self::set_rotation)
    /// / [`set_scale`](Self::set_scale) this never re-measures - a
    /// repaint is the whole cost - so it is the channel for per-frame
    /// animation (spawn fades, pulses); `RotationRad::ZERO` /
    /// `ScaleFactor::new(1.0)` restore identity. The footprint math
    /// composes the excursion, keeping rendered bounds truthful
    /// while it runs.
    pub fn set_render_transform(&self, rotation: RotationRad, zoom: ScaleFactor) {
        if let Some(board) = self.board() {
            board.set_card_render_transform(&self.id(), rotation, zoom);
        }
    }

    /// The seat this card is assigned to on the tabletop edge, if any.
    ///
    /// The assignment is decoupled from the visual rotation: rotating
    /// the board or freely spinning the card does not change which user
    /// owns it. Passing the card to the next user advances the seat.
    pub fn seat(&self) -> Option<Seat> {
        self.board().and_then(|board| board.card_seat(&self.id()))
    }

    /// Assigns the card to a seat (or clears the assignment with
    /// `None`). Emits `card-seat-changed` when the assignment differs.
    pub fn set_seat(&self, seat: Option<Seat>) {
        if let Some(board) = self.board() {
            let _ = board.set_card_seat(&self.id(), seat);
        }
    }

    /// Whether the card is pinned to the screen: a sticky card keeps
    /// its on-screen position, rotation and zoom while the view camera
    /// pans, zooms or rotates (`CardConfig::sticky`).
    pub fn sticky(&self) -> bool {
        self.board().and_then(|board| board.card_sticky(&self.id()).ok()).unwrap_or(false)
    }

    /// Pins the card to the screen (`true`) or releases it back onto
    /// the workspace (`false`). Toggling never moves the card
    /// visually - the stored geometry converts between workspace and
    /// widget coordinates at the seam. See
    /// [`FloatingBoard::set_card_sticky`].
    pub fn set_sticky(&self, sticky: bool) {
        if let Some(board) = self.board() {
            let _ = board.set_card_sticky(&self.id(), sticky);
        }
    }

    /// Center position in workspace coordinates.
    pub fn position(&self) -> CardPosition {
        self.geometry().position
    }

    /// The card's rendered bounds in board coordinates - the
    /// axis-aligned box `compute_bounds` reports for the actual widget
    /// with every rotation and scale of its transform stack applied.
    /// This is the ground truth of where the card draws; the model
    /// footprint only matches it when the layout kept the card
    /// centered on its stored position. `None` while the card is not
    /// on a board or not realized yet.
    pub fn rendered_bounds(&self) -> Option<Rect<Pixels>> {
        let board = self.board()?;
        self.compute_bounds(&board).map(Rect::from)
    }

    /// The transform stack's stored position on the card layer - the
    /// `(x, y)` the layer was last asked to place it at (`put`). The
    /// widget chain is card -> rotation -> scaling -> layer, so the
    /// scaling widget's parent is the layer and `child_position`
    /// reports the stored spot. `None` while the widget tree is not
    /// attached yet. Comparing `placed` with the rendered bounds shows
    /// whether the layer actually moved the stack where
    /// `apply_position` put it; comparing `placed + size/2` with
    /// `position` shows whether the board's model and its placement
    /// agree.
    pub fn placed_position(&self) -> Option<Vec2<Pixels>> {
        let scaling = self.parent()?.parent()?;
        let layer = scaling.parent()?;
        let layer = layer.downcast::<CardLayer>().ok()?;
        let (x, y) = layer.child_position(&scaling);
        Some(Vec2::new(x, y))
    }

    /// Every ancestor of the card up to the root with its widget
    /// type, its `(0,0)` origin mapped to board coordinates and its
    /// GTK allocation - the layer-by-layer view that pinpoints which
    /// level of the card -> rotation -> scaling -> layer chain
    /// introduces a render-vs-placement offset. Empty while the card
    /// is not on a board.
    pub fn ancestor_chain(&self) -> Vec<String> {
        let Some(board) = self.board() else {
            return Vec::new();
        };
        let mut chain = Vec::new();
        let mut widget: Option<Widget> = Some(self.clone().upcast());
        while let Some(current) = widget {
            let origin = current.compute_point(&board, &gtk4::graphene::Point::new(0.0, 0.0));
            let bounds = current.compute_bounds(&current);
            chain.push(format!("{}: origin={:?} alloc={:?}", current.type_().name(), origin, bounds));
            widget = current.parent();
        }
        chain
    }

    /// Moves the card so its center is at `position`, clamped to the bounds.
    pub fn set_position(&self, position: CardPosition) {
        let mut geometry = self.geometry();
        geometry.position = position;
        self.set_geometry(&geometry);
    }

    /// Asserts the card's linear and angular velocity in the physics
    /// simulation - delegates to [`FloatingBoard::set_card_velocity`].
    /// The scripted drive channel: while `Some` the sim asserts each
    /// value every tick while pose authority stays with the sim, so
    /// the card still collides and bounces for real. Pass `None` to
    /// release a channel.
    pub fn set_velocity(&self, velocity: Option<Velocity<Pixels>>, spin: Option<AngularVelocity>) {
        if let Some(board) = self.board() {
            let _ = board.set_card_velocity(&self.id(), velocity, spin);
        }
    }

    /// Performs the card's configured close action
    /// (`CardCloseAction::Remove` or `Hide`) - the programmatic
    /// equivalent of clicking the header's close button.
    pub fn close(&self) {
        if let Some(board) = self.board() {
            let _ = board.close_card(&self.id());
        }
    }

    /// Whether the card offers its close affordance - the runtime
    /// state toggled by [`Self::set_closable`].
    pub fn closable(&self) -> bool {
        self.board().is_some_and(|board| board.is_card_closable(&self.id()).unwrap_or_default())
    }

    /// Shows or hides the header close button at runtime - the live
    /// counterpart of `CardConfig::closable`. The button builds
    /// lazily when the card mounted without one and a header strip
    /// exists; programmatic closes are unaffected either way.
    pub fn set_closable(&self, closable: bool) {
        if let Some(board) = self.board() {
            let _ = board.set_card_closable(&self.id(), closable);
        }
    }

    /// Sets the card's satellite rotation semantics - see
    /// [`FloatingBoard::set_card_satellite_rotation_mode`].
    pub fn set_satellite_rotation_mode(&self, mode: SatelliteRotationMode) {
        if let Some(board) = self.board() {
            let _ = board.set_card_satellite_rotation_mode(&self.id(), mode);
        }
    }

    /// Moves the card to the top of the card layer.
    pub fn raise(&self) {
        if let Some(board) = self.board() {
            board.raise_card(&self.id());
        }
    }

    /// Resets position, rotation and scale to the card's configured initial
    /// geometry (the `position` anchor, `Deg0`, scale `1.0`).
    pub fn reset(&self) {
        if let Some(board) = self.board() {
            let _ = board.reset_card(&self.id());
        }
    }

    /// Whether the card belongs to a link component of two or more -
    /// the `in_group` context flag consumers gate member chrome and
    /// satellites on (a decouple affordance only makes sense on a
    /// linked card). Re-evaluate from `card-coupled`/`card-decoupled`
    /// or the board's `group-*` signals.
    pub fn in_group(&self) -> bool {
        self.board().is_some_and(|board| board.card_in_group(&self.id()))
    }

    /// Whether the card is its group's master - the
    /// `is_group_master` context flag for master chrome and group
    /// satellites. `false` without a group.
    pub fn is_group_master(&self) -> bool {
        self.board().is_some_and(|board| board.card_is_group_master(&self.id()))
    }

    /// Whether the card's group is locked - the `is_group_locked`
    /// context flag: a locked group can never tear, no pull releases
    /// its links. `false` without a group.
    pub fn is_group_locked(&self) -> bool {
        self.board().is_some_and(|board| board.card_is_group_locked(&self.id()))
    }

    /// The card's [`GroupContext`] - the flag bundle
    /// [`SlotCondition`]s evaluate against (`in_group`,
    /// `group_master`, `group_locked`).
    pub(crate) fn group_context(&self) -> GroupContext {
        GroupContext {
            in_group: self.in_group(),
            group_master: self.is_group_master(),
            group_locked: self.is_group_locked(),
        }
    }

    /// Re-evaluates every `ChromeSlot::condition` against the card's
    /// current [`GroupContext`] and toggles the mounted widgets'
    /// `visible` flags - the header/arc items stay mounted (their
    /// slots keep their order), an unsatisfied condition just hides
    /// the widget. Called by the board after every group mutation
    /// (`couple`, `decouple`, `set_group_master`, `set_group_locked`);
    /// satellites resync through `FloatingBoard::sync_satellites`.
    pub(crate) fn sync_slot_conditions(&self) {
        let ctx = self.group_context();
        let imp = self.imp();
        for items in [imp.arc_items.borrow(), imp.bar_items.borrow(), imp.top_items.borrow()] {
            for (widget, slot) in items.iter() {
                if let Some(condition) = slot.condition {
                    widget.set_visible(condition.satisfied_by(&ctx));
                }
            }
        }
        for (condition, widget) in imp.conditioned_chrome.borrow().iter() {
            widget.set_visible(condition.satisfied_by(&ctx));
        }
    }

    /// The card's group, when it takes part in a link component.
    pub fn group(&self) -> Option<CardGroup> {
        let board = self.board()?;
        board.card_group(&self.id()).and_then(|id| board.group(id))
    }

    /// Toggles the folded state, animated per
    /// `CardConfig::fold_animation` when the card sits on a board.
    pub fn fold(&self) {
        let folded = !self.folded();
        if let Some(board) = self.board() {
            board.set_card_folded_animated(&self.id(), folded);
        } else {
            self.set_folded(folded);
        }
    }

    /// Folds or unfolds the card. With `CardConfig::folded_content` set,
    /// folding swaps the whole card - header included - for that widget
    /// (`.floating-card-collapsed` strips the chrome); without it, folding
    /// hides the content and keeps only the header strip
    /// (`.floating-card-folded`). Unfolding restores the full card.
    /// Installs or replaces the card's color palette at runtime -
    /// the same scoped-CSS mechanism `CardConfig::palette` uses at
    /// build time. A replaced palette's provider is uninstalled so
    /// repeated re-coloring does not stack rules; an empty palette
    /// restores the themed colors.
    pub fn set_palette(&self, palette: &CardPalette) {
        let imp = self.imp();
        if let Some((class, provider)) = imp.palette.take() {
            self.remove_css_class(&class);
            if let Some(display) = Display::default() {
                gtk4::style_context_remove_provider_for_display(&display, &provider);
            }
        }
        imp.palette.replace(install_palette(self, palette));
    }

    pub fn set_folded(&self, folded: bool) {
        let imp = self.imp();
        if imp.folded.get() == folded {
            return;
        }
        imp.folded.set(folded);
        self.apply_folded_presentation(folded);
        // Folding changes the measured size; the center anchor must be kept.
        if let Some(board) = self.board() {
            board.recenter_card(&self.id());
        }
        debug!(card = %self.id(), folded, "card folded state changed");
        self.emit_by_name::<()>(CardSignal::Folded.name(), &[]);
    }

    /// Applies the folded state's presentation: pane visibility, size
    /// pins, grip availability and CSS classes. `set_folded` runs this
    /// on each state change; the fold transition
    /// (`CardConfig::fold_animation`) replays it at the transition end,
    /// so the last animated frame hands over to the exact target state.
    pub(crate) fn apply_folded_presentation(&self, folded: bool) {
        let imp = self.imp();
        // A fold morph's measure override ends with the target
        // presentation - the card returns to child-driven measure
        // (or the folded pin below).
        imp.morph_measure.set(None);
        let collapsed = imp.folded_holder.get().is_some_and(|holder| holder.first_child().is_some());
        if let Some(holder) = imp.content_holder.get() {
            if folded && !collapsed {
                // Pin the card width while folded to the header: without
                // the content the natural width shrinks and the fold
                // button would end up outside the shrunken header. A
                // collapsed card is meant to shrink instead.
                let natural = self.natural_via_layout().to_i32_round().with_unit::<()>();
                // A folded card collapses onto its shape's silhouette:
                // the circle keeps its ring, the dome its 2r x r
                // proportion - `collapsed_extent` decides per shape.
                let extent = imp.shape.get().collapsed_extent(natural);
                self.set_size_request(extent.x, extent.y);
            }
            holder.set_visible(!folded);
        }
        // Arc and bar chrome belong to the curved card's full
        // presentation - a folded dome shows its folded holder alone.
        if let Some(band) = imp.arc_band.get() {
            band.set_visible(!folded);
        }
        if let Some(band) = imp.bar_band.get() {
            band.set_visible(!folded);
        }
        if let Some(band) = imp.top_band.get() {
            band.set_visible(!folded);
        }
        for (widget, _) in imp.arc_items.borrow().iter() {
            widget.set_visible(!folded);
        }
        for (widget, _) in imp.bar_items.borrow().iter() {
            widget.set_visible(!folded);
        }
        for (widget, _) in imp.top_items.borrow().iter() {
            widget.set_visible(!folded);
        }
        // A custom folded widget replaces the header too; restore it on
        // unfold (the header is always visible while unfolded, also in
        // headerless mode where CSS slims it).
        if let Some(header) = imp.header.get()
            && collapsed
        {
            header.set_visible(!folded && imp.header_shown.get());
        }
        if let Some(holder) = imp.folded_holder.get() {
            holder.set_visible(folded && collapsed);
        }
        // The folded pane is an overlay child of the stage and never
        // claims layout space - a collapsed card's size must be pinned
        // to the folded presentation's natural measure explicitly.
        if folded && collapsed {
            // `folded_natural` decides per shape: the curved silhouettes
            // measure through their shape measure, `Rectangle` through
            // the folded pane itself.
            if let Some(natural) = imp.folded_natural() {
                self.set_size_request(natural.x, natural.y);
            }
        } else if !folded {
            self.set_size_request(-1, -1);
        }
        // The grips sit on the content overlay - hide them while folded.
        if let Some(grip) = imp.resize_grip.get() {
            grip.set_visible(!folded && imp.resizable.get());
        }
        if let Some(grip) = imp.rotate_grip.get() {
            grip.set_visible(!folded && imp.rotate_grip_enabled.get());
        }
        if let Some(button) = imp.fold_button.get() {
            // Only the builtin `go-*` icon pair toggles - adwaita and
            // satellite minimize buttons keep their symbolic icon.
            if button.icon_name().is_some_and(|icon| icon.starts_with("go-")) {
                button.set_icon_name(if folded { "go-up-symbolic" } else { "go-down-symbolic" });
            }
            button.set_tooltip_i18n(l10n(), if folded { Labels::CardUnfold } else { Labels::CardFold });
        }
        if folded {
            self.add_css_class(CLASS_FOLDED);
            if collapsed {
                self.add_css_class(CLASS_COLLAPSED);
            }
        } else {
            self.remove_css_class(CLASS_FOLDED);
            self.remove_css_class(CLASS_COLLAPSED);
        }
        // Fold-transition handoff: restore steady-state opacity and
        // targeting on both panes (a running transition animates them).
        if let Some(pane) = imp.content_overlay.get() {
            pane.set_opacity(1.0);
            pane.set_can_target(true);
        }
        if let Some(holder) = imp.folded_holder.get() {
            holder.set_opacity(1.0);
            holder.set_can_target(true);
        }
        if let Some(holder) = imp.content_holder.get() {
            // Restore the build-time decision - immersive content on
            // shaped cards (and every `Annulus` content, whose hole
            // must stay click-through) stays non-targetable.
            holder.set_can_target(imp.content_interactive.get());
        }
    }

    /// Whether the card is folded to its header.
    pub fn folded(&self) -> bool {
        self.imp().folded.get()
    }

    /// The card's natural size in its folded presentation, measured by
    /// applying the folded state, measuring, and restoring - all
    /// synchronously within one frame, so nothing renders the
    /// intermediate state. The fold choreography needs the folded
    /// footprint *before* the real swap when an `Overlap` morph starts
    /// mid-close.
    pub(crate) fn folded_natural_size(&self) -> Vec2<Pixels> {
        let imp = self.imp();
        // `apply_folded_presentation` clears `morph_measure` as
        // stale-pin cleanup - correct at steady state, fatal mid-morph:
        // a running fold animation would lose its footprint tween for
        // the remaining frames. Keep the pin across the swap.
        let pinned = imp.morph_measure.get();
        let folded = self.folded();
        self.apply_folded_presentation(true);
        let folded_natural = self.natural_via_layout();
        self.apply_folded_presentation(folded);
        imp.morph_measure.set(pinned);
        folded_natural
    }

    /// The card's natural size in its unfolded presentation - the
    /// `folded_natural_size` counterpart. Needed while a fold morph
    /// still pins `morph_measure` to the folded footprint: the sim
    /// derives collider and mass from the target presentation, not
    /// the in-flight interpolation.
    pub(crate) fn unfolded_natural_size(&self) -> Vec2<Pixels> {
        let imp = self.imp();
        // Same pin conservation as `folded_natural_size` - the swaps
        // must not wipe a running morph's measure override.
        let pinned = imp.morph_measure.get();
        let folded = self.folded();
        self.apply_folded_presentation(false);
        let unfolded_natural = self.natural_via_layout();
        self.apply_folded_presentation(folded);
        imp.morph_measure.set(pinned);
        unfolded_natural
    }

    /// The card's natural size measured through its own layout
    /// manager. Unlike `Widget::measure` - which may answer a pinned
    /// `size_request` or a stale value while a fold morph is in
    /// flight - the layout measure always re-runs the
    /// `CardShapeLayout` vfunc and re-reads the currently visible
    /// pane, so the fold helpers can trust it mid-transition.
    fn natural_via_layout(&self) -> Vec2<Pixels> {
        let Some(layout) = self.layout_manager() else {
            return self.measure_size().1.to_f64().with_unit::<Pixels>();
        };
        let (_, natural_width, ..) = layout.measure(self, Orientation::Horizontal, -1);
        let (_, natural_height, ..) = layout.measure(self, Orientation::Vertical, -1);
        Vec2::<(), f64>::new(f64::from(natural_width), f64::from(natural_height)).with_unit::<Pixels>()
    }

    /// Rotated footprint of the card in widget (rendered) coordinates.
    ///
    /// The union of all card footprints forms the dynamic safe-area of the
    /// board (used e.g. by robofigure to avoid drawing under cards).
    pub fn footprint(&self) -> Region {
        self.board()
            .and_then(|board| board.card_footprint(&self.id()).ok())
            .unwrap_or_else(Region::create)
    }

    /// The consumer content widget of this card.
    pub fn content(&self) -> Option<Widget> {
        self.imp().content_holder.get().and_then(|holder| holder.first_child())
    }

    /// Mounts `surface` masked to the card's silhouette as the card's
    /// content: [`mask_silhouette`](crate::widget::mask_silhouette)
    /// cuts the alpha once here, replacing the per-frame silhouette
    /// clip - a moving card's snapshot then composites one texture
    /// instead of running the clip machinery every frame. For static
    /// raster content; pair with `CardContent::Cover` so the holder
    /// allocates the full bounding box the surface was drawn at.
    ///
    /// The clip is off for the whole card afterwards: the `face`
    /// widget is hidden (it only exists to paint the background
    /// inside the clip), and every other child renders outside the
    /// silhouette if it would - use this on cards whose visuals are
    /// the masked content alone. Repeated calls re-mask and swap the
    /// content (a resize wants a re-rendered surface, not a stretch).
    /// The surface is consumed: `mask_silhouette` keeps it the only
    /// reference so its pixels can be read back for the texture.
    pub fn set_masked_content(&self, surface: ImageSurface) {
        let imp = self.imp();
        let Some(mut masked) = crate::widget::mask_silhouette(imp.shape.get(), imp.hole_ratio.get(), surface) else {
            return;
        };
        let (width, height) = (masked.width(), masked.height());
        let stride = masked.stride() as usize;
        let Ok(data) = masked.data() else { return };
        let bytes = glib::Bytes::from(&data[..stride * height as usize]);
        drop(data);
        // cairo `ARgb32` is premultiplied BGRA in memory on
        // little-endian - `B8g8r8a8Premultiplied` uploads it without a
        // swizzle.
        let texture = MemoryTexture::new(width, height, MemoryFormat::B8g8r8a8Premultiplied, &bytes, stride);
        let picture = Picture::for_paintable(&texture);
        picture.set_size_request(width, height);
        // The holder may measure a pixel under the request when the
        // shape's inscribed content extent truncates differently -
        // the raster can absorb that without a warning.
        picture.set_can_shrink(true);
        if let Some(holder) = imp.content_holder.get() {
            // A standing fade on the outgoing content carries over -
            // the masked upload continues at the same opacity.
            if let Some(outgoing) = holder.first_child() {
                picture.set_opacity(outgoing.opacity());
            }
            while let Some(child) = holder.first_child() {
                holder.remove(&child);
            }
            holder.append(&picture);
        }
        imp.masked_content.set(true);
        // The face only paints the background inside the silhouette
        // clip - with the clip off its rectangle would bleed through
        // the masked-out corners.
        if let Some(face) = imp.face.get() {
            face.set_visible(false);
        }
        self.queue_draw();
    }

    /// Emits `card-moved` (called by the board at drag end).
    pub(crate) fn emit_card_moved(&self) {
        self.emit_by_name::<()>(CardSignal::Moved.name(), &[]);
    }

    /// Emits `card-rotated` (called by the board on rotation changes).
    pub(crate) fn emit_card_rotated(&self) {
        self.emit_by_name::<()>(CardSignal::Rotated.name(), &[]);
    }

    /// Emits `card-scaled` (called by the board at pinch end).
    pub(crate) fn emit_card_scaled(&self) {
        self.emit_by_name::<()>(CardSignal::Scaled.name(), &[]);
    }

    /// Emits `card-raised` (called by the board on raise).
    pub(crate) fn emit_card_raised(&self) {
        self.emit_by_name::<()>(CardSignal::Raised.name(), &[]);
    }

    /// Emits `card-seat-changed` (called by the board when the seat
    /// assignment changes).
    pub(crate) fn emit_card_seat_changed(&self) {
        self.emit_by_name::<()>(CardSignal::SeatChanged.name(), &[]);
    }

    /// Emits `card-bumped` (called by the board when the sim reports a
    /// new contact on the card's body - cards and walls alike).
    pub(crate) fn emit_card_bumped(&self) {
        self.emit_by_name::<()>(CardSignal::Bumped.name(), &[]);
    }

    /// Emits `card-settled` (called by the board when the card's body
    /// comes to rest - the layout-persistence trigger).
    pub(crate) fn emit_card_settled(&self) {
        self.emit_by_name::<()>(CardSignal::Settled.name(), &[]);
    }

    /// Emits `card-coupled` (called by the board after `couple` linked
    /// one of this card's slots).
    pub(crate) fn emit_card_coupled(&self) {
        self.emit_by_name::<()>(CardSignal::Coupled.name(), &[]);
    }

    /// Emits `card-decoupled` (called by the board after a link on this
    /// card was released - `decouple` or `remove_card`).
    pub(crate) fn emit_card_decoupled(&self) {
        self.emit_by_name::<()>(CardSignal::Decoupled.name(), &[]);
    }

    /// Widget acting as the bottom-right resize affordance, if built.
    pub(crate) fn resize_grip(&self) -> Option<Widget> {
        self.imp().resize_grip.get().cloned().map(|grip| grip.upcast())
    }

    /// Widget acting as the bottom-left rotate affordance, if built.
    pub(crate) fn rotate_grip(&self) -> Option<Widget> {
        self.imp().rotate_grip.get().cloned().map(|grip| grip.upcast())
    }

    /// Widget acting as the drag affordance for the given handle mode
    /// and the card's current folded state. `WholeCardFolded` and
    /// `WholeCardUnfolded` drag the whole card in their named state and
    /// fall back to the header strip in the other - an unfolded
    /// `WholeCardFolded` card keeps its interactive content usable.
    pub(crate) fn drag_source(&self, drag_handle: DragHandle) -> Widget {
        if drag_handle.drags_whole_card(self.imp().folded.get()) {
            return self.clone().upcast();
        }
        match drag_handle {
            DragHandle::Handle => self
                .imp()
                .handle_label
                .get()
                .cloned()
                .map(|h| h.upcast())
                .unwrap_or_else(|| self.clone().upcast()),
            _ => self.imp().header.get().cloned().unwrap_or_else(|| self.clone().upcast()),
        }
    }
}
