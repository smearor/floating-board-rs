mod table;

use clap::Parser;
use floating_board::BoardLayout;
use floating_board::Card;
use floating_board::CardAnchor;
use floating_board::CardColor;
use floating_board::CardConfig;
use floating_board::CardFoldAnimation;
use floating_board::CardId;
use floating_board::CardPalette;
use floating_board::CardPosition;
use floating_board::CardSatellites;
use floating_board::CardShape;
use floating_board::ChromeElement;
use floating_board::ChromeSlot;
use floating_board::ChromeStyle;
use floating_board::DragHandle;
use floating_board::FloatingBoard;
use floating_board::GotoRotation;
use floating_board::GotoTransition;
use floating_board::MinVisible;
use floating_board::SatelliteConfig;
use floating_board::ScaleBounds;
use floating_board::SeatAnchor;
use floating_board::SlotConfig;
use floating_board::SlotPlacement;
use floating_board::SlotPolarity;
use floating_board::TurnDirection;
use floating_board::domain::CoupleOps;
use floating_board::domain::LinkKind;
use floating_board::domain::SlotSet;
use gtk4::Align;
use gtk4::Button;
use gtk4::CheckButton;
use gtk4::EventSequenceState;
use gtk4::GestureDrag;
use gtk4::Label;
use gtk4::Orientation;
use gtk4::Scale;
use gtk4::SpinButton;
use gtk4::Switch;
use gtk4::ToggleButton;
use gtk4::glib::closure_local;
use gtk4::prelude::*;
use gtk4_layer_shell::Edge;
use gtk4_layer_shell::LayerShell;
use smearor_commons_color::Color;
use smearor_commons_drawing::CairoTarget;
use smearor_commons_drawing::DrawPrimitiveOps;
use smearor_commons_drawing::FillCircle;
use smearor_commons_drawing::FillPolygon;
use smearor_commons_drawing::FillRect;
use smearor_commons_drawing::FillSector;
use smearor_commons_drawing::StrokeCircle;
use smearor_commons_drawing::StrokePolygon;
use smearor_commons_drawing::StrokeRect;
use smearor_commons_drawing::StrokeSector;
use smearor_commons_drawing::gtk::drawing_target;
use smearor_commons_geometry::Annulus;
use smearor_commons_geometry::Arc;
use smearor_commons_geometry::Circle;
use smearor_commons_geometry::Fraction;
use smearor_commons_geometry::Hexagon;
use smearor_commons_geometry::Octagon;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Polygon;
use smearor_commons_geometry::PolygonOrientation;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::Rotation;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::ScaleFactor;
use smearor_commons_geometry::Semicircle;
use smearor_commons_geometry::Size;
use smearor_commons_geometry::Vec2;
use smearor_commons_geometry::WidgetSizeExt;
use smearor_commons_layer::SmearorLayer;
use smearor_commons_layout::AnchorWeights;
use smearor_commons_layout::EdgeStripLayout;
use smearor_commons_layout::FlowLayout;
use smearor_commons_layout::Seat;
use smearor_commons_layout::SeatLayout;
use smearor_commons_layout::TableSide;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use table::DemoUser;
use table::MARKER_RADIUS;
use table::USERS;
use table::build_table_face;
use table::free_edge_offset;
use table::least_crowded_side;
use table::marker_position;
use table::next_user;
use table::seat_badge_markup;
use table::seat_for_point;
use tracing::debug;
use tracing_subscriber::EnvFilter;

/// Interactive test application for the floating board.
///
/// Three pre-configured cards plus dynamic cards added at runtime. The toolbar
/// exercises snapshot/restore; a status line shows live signal feedback.
/// Run with `cargo run --example demo`.
fn main() {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();
    // Optional Adwaita chrome (`ChromeStyle::Adwaita` on the "chrome"
    // card): `cargo run --example demo --features adwaita`.
    #[cfg(feature = "adwaita")]
    if let Err(error) = floating_board::adw::init() {
        panic!("libadwaita init failed: {error}");
    }
    let args = DemoArgs::parse();
    let application = gtk4::Application::new(Some("io.smearor.floating-board.demo"), Default::default());
    application.connect_activate(move |application| build_ui(application, args.layer));
    // `run` would feed `--layer` to GApplication (which rejects
    // unknown arguments) - clap already consumed argv, so GTK sees
    // just the program name.
    let program = std::env::args().next().unwrap_or_default();
    application.run_with_args(&[program]);
}

/// Interactive test application for the floating board.
#[derive(clap::Parser)]
#[command(version, about = "Interactive floating-board demo")]
struct DemoArgs {
    /// Run as a full-surface layer-shell surface on this layer instead
    /// of a regular window: background, bottom, top or overlay.
    ///
    /// `FromStr` is pinned explicitly - the auto-inferred parser would
    /// prefer `SmearorLayer`'s lenient `From<&str>` and silently fall
    /// back to `Top` on typos.
    #[arg(long, value_name = "LAYER", value_parser = |s: &str| s.parse::<SmearorLayer>())]
    layer: Option<SmearorLayer>,
}

fn build_ui(application: &gtk4::Application, layer: Option<SmearorLayer>) {
    // Mutable user roster: seat markers are draggable in seat mode, so
    // badges and the pass roster read this live state, not USERS.
    let users: Rc<RefCell<Vec<DemoUser>>> = Rc::new(RefCell::new(USERS.to_vec()));
    let window = gtk4::ApplicationWindow::new(application);
    window.set_title(Some("floating-board demo"));
    match layer {
        Some(layer) if gtk4_layer_shell::is_supported() => {
            // Full-surface layer-shell: anchored to all four edges the
            // surface spans the whole output, the compositor stacks it
            // by layer. No exclusive zone - the demo floats above
            // regular content instead of pushing it aside.
            window.init_layer_shell();
            window.set_layer(layer.into());
            window.set_namespace(Some("floating-board-demo"));
            for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
                window.set_anchor(edge, true);
            }
            window.set_exclusive_zone(0);
        }
        Some(_) => {
            tracing::warn!("layer-shell unsupported on this display - running as a regular window");
            window.set_default_size(1920, 1080);
        }
        None => window.set_default_size(1920, 1080),
    }
    // DPI diagnostic: pointer/sim speeds live in *logical* pixels, so
    // they only feel right when logical px approximate physical ones.
    // A mismatched scale factor (or a display reporting wrong mm) is
    // the prime suspect when throws hit harder than the flick felt.
    window.connect_realize(|window| {
        let monitor = window
            .surface()
            .and_then(|surface| surface.display().monitor_at_surface(&surface))
            .map(|monitor| (monitor.geometry(), monitor.scale_factor(), monitor.width_mm(), monitor.height_mm()));
        debug!(scale_factor = window.scale_factor(), monitor = ?monitor, "demo display");
    });

    // --- Bottom layer: ordinary application content -------------------------
    // Clicks on empty areas of the card layer fall through to these widgets.
    let content = gtk4::Box::new(Orientation::Vertical, 0);

    // Demo-local styling: the round button the Settings card folds into.
    let css = gtk4::CssProvider::new();
    css.load_from_string(".round-button { border-radius: 50%; min-width: 46px; min-height: 46px; padding: 0; }");
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(&display, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    // The demo has no toolbar: every control lives on a sticky card
    // pinned to the glass, so they stay reachable however the camera
    // moves.

    // Per-shape spawn configuration - the Settings/Shapes tab edits it
    // live: color applies to already-spawned cards too, link kind and
    // the coupling parameters land on the next spawned card.
    let spawns = Rc::new(RefCell::new(shape_spawns()));
    let spawned = Rc::new(RefCell::new(Vec::<(CardShape, Vec<CardId>)>::new()));
    let content_button = Button::with_label("Content button (click-through)");
    let add_button = shape_button(CardShape::Rectangle, "Add Card", &spawns.borrow());
    let add_circle_button = shape_button(CardShape::Circle, "Add Circle Card", &spawns.borrow());
    let add_annulus_button = shape_button(CardShape::Annulus, "Add Annulus Card", &spawns.borrow());
    let add_semicircle_button = shape_button(CardShape::Semicircle, "Add Semicircle Card", &spawns.borrow());
    let add_hexagon_button = shape_button(CardShape::Hexagon, "Add Hexagon Card", &spawns.borrow());
    let add_octagon_button = shape_button(CardShape::Octagon, "Add Octagon Card", &spawns.borrow());
    let add_video_button = Button::new();
    add_video_button.set_child(Some(&video_icon(24)));
    add_video_button.set_tooltip_text(Some("Add Video Card"));
    let pass_left_button = Button::with_label("← Pass card");
    let pass_right_button = Button::with_label("Pass card →");
    let goto_controls_button = Button::with_label("Goto Controls");
    let goto_parameters_button = Button::with_label("Goto Parameters");
    let goto_chrome_button = Button::with_label("Goto Chrome");
    let rotate_plus_button = Button::with_label("Rotate all 90°");
    let rotate_zero_button = Button::with_label("Rotate all to 0°");
    let rotate_minus_button = Button::with_label("Rotate all -90°");
    let arrange_center_button = Button::with_label("Arrange at center");
    let arrange_seat_button = Button::with_label("Arrange at Seat");
    let arrange_side_button = Button::with_label("Arrange at Table Side");
    let snapshot_button = Button::with_label("Snapshot");
    let restore_button = Button::with_label("Restore");
    restore_button.set_sensitive(false);
    let mode_toggle = ToggleButton::with_label("Seats");
    mode_toggle.set_active(true);
    mode_toggle.set_valign(Align::Center);
    mode_toggle.set_tooltip_text(Some("On: passes hop to the next occupied seat - Off: passes step one table side"));
    let add_user_button = Button::with_label("+ user");
    let remove_user_button = Button::with_label("− user");
    let gestures_toggle = gtk4::ToggleButton::with_label("View gestures");
    gestures_toggle.set_valign(Align::Center);
    let buttons_toggle = gtk4::ToggleButton::with_label("View buttons");
    buttons_toggle.set_valign(Align::Center);
    buttons_toggle.set_active(true);
    buttons_toggle.set_tooltip_text(Some("Show the view-control card (sticky, bottom-right)"));
    let seat_anchor_toggle = gtk4::ToggleButton::with_label("Seats @ view");
    seat_anchor_toggle.set_valign(Align::Center);
    seat_anchor_toggle.set_active(true);
    seat_anchor_toggle.set_tooltip_text(Some("On: passes land at the visible edge - Off: seats anchor at the workspace extent"));
    let prezi_toggle = gtk4::ToggleButton::with_label("Prezi goto");
    prezi_toggle.set_valign(Align::Center);
    prezi_toggle.set_tooltip_text(Some("On: goto pulls back to an overview first - Off: direct flight"));
    let upright_toggle = gtk4::ToggleButton::with_label("Goto upright");
    upright_toggle.set_valign(Align::Center);
    upright_toggle.set_active(true);
    upright_toggle.set_tooltip_text(Some("On: the camera turns the card upright - Off: keep the view rotation"));

    let face = build_table_face(users.clone());
    face.set_vexpand(true);

    let status = Label::new(Some("Ready. Move a card."));
    status.set_halign(Align::Start);
    status.set_margin_top(4);
    status.set_margin_bottom(4);
    status.set_margin_start(8);

    // Only the drawing area sits inside the board - the card layer
    // covers it alone, so the toolbar and status line always stay
    // clickable and unobscured. The click-through row at the bottom
    // keeps demonstrating that empty card-layer space falls through
    // to the content beneath.
    let board_content = gtk4::Box::new(Orientation::Vertical, 0);
    board_content.append(&face);
    let click_row = gtk4::Box::new(Orientation::Horizontal, 0);
    click_row.set_halign(Align::Center);
    click_row.set_margin_bottom(6);
    click_row.append(&content_button);
    board_content.append(&click_row);

    // --- The board ----------------------------------------------------------
    // The board wraps only its own content area, so cards can never
    // cover the toolbar or the status line.
    let board = FloatingBoard::new(&board_content);
    board.set_vexpand(true);
    board.set_sim_enabled(true);

    // Camera chrome as a sticky card: pinned to the bottom-right
    // corner of the glass - it stays put while the view pans, zooms
    // or rotates. The "View buttons" check toggles its visibility.
    let view_controls = gtk4::Box::new(Orientation::Horizontal, 4);
    let zoom_out_button = Button::with_label("−");
    zoom_out_button.set_tooltip_text(Some("Zoom out"));
    let zoom_in_button = Button::with_label("+");
    zoom_in_button.set_tooltip_text(Some("Zoom in"));
    let rotate_left_button = Button::with_label("⟲");
    rotate_left_button.set_tooltip_text(Some("Rotate the table left"));
    let rotate_right_button = Button::with_label("⟳");
    rotate_right_button.set_tooltip_text(Some("Rotate the table right"));
    let reset_button = Button::with_label("⌂");
    reset_button.set_tooltip_text(Some("Reset view"));
    for button in [&zoom_out_button, &zoom_in_button, &rotate_left_button, &rotate_right_button, &reset_button] {
        view_controls.append(button);
    }
    let view_card_id = board
        .add_card_with_id(
            "view-controls",
            &view_controls,
            CardConfig {
                title: Some("View".to_string()),
                position: CardAnchor::BottomRight,
                sticky: true,
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| CardId::new("view-controls"));
    {
        let board = board.clone();
        zoom_in_button.connect_clicked(move |_| {
            let anchor = board.view().region.center();
            board.zoom_view(anchor, ScaleFactor::new(1.25));
        });
    }
    {
        let board = board.clone();
        zoom_out_button.connect_clicked(move |_| {
            let anchor = board.view().region.center();
            board.zoom_view(anchor, ScaleFactor::new(0.8));
        });
    }
    {
        let board = board.clone();
        rotate_left_button.connect_clicked(move |_| {
            let pivot = board.view().region.center();
            board.rotate_view(pivot, RotationRad::from_degrees(15.0));
        });
    }
    {
        let board = board.clone();
        rotate_right_button.connect_clicked(move |_| {
            let pivot = board.view().region.center();
            board.rotate_view(pivot, RotationRad::from_degrees(-15.0));
        });
    }
    {
        let board = board.clone();
        reset_button.connect_clicked(move |_| board.reset_view());
    }

    // Sticky control cards: all demo chrome lives on the glass, grouped
    // by topic. Each card explains what its controls do - the cards
    // stay reachable under every camera position.
    let explain = |text: &str| {
        let label = Label::new(Some(text));
        label.add_css_class("dim-label");
        label.set_wrap(false);
        label.set_halign(Align::Start);
        label
    };
    // Every notebook page gets the same inner margin so controls do
    // not hug the tab edge.
    let tab_page = || {
        let page = gtk4::Box::new(Orientation::Vertical, 4);
        page.set_margin_top(8);
        page.set_margin_bottom(8);
        page.set_margin_start(8);
        page.set_margin_end(8);
        page
    };

    // Session: board content, seat roster and persistence, grouped
    // into topic tabs - Cards spawns cards, User manages the seat
    // roster, Snapshot/Restore round-trips the whole board.
    let session_card = gtk4::Box::new(Orientation::Vertical, 4);
    let session_tabs = gtk4::Notebook::new();
    session_card.append(&session_tabs);
    let cards_page = tab_page();
    let shape_row = gtk4::Box::new(Orientation::Horizontal, 4);
    shape_row.set_halign(Align::Start);
    for button in [
        &add_button,
        &add_circle_button,
        &add_annulus_button,
        &add_semicircle_button,
        &add_hexagon_button,
        &add_octagon_button,
    ] {
        shape_row.append(button);
    }
    shape_row.append(&add_video_button);
    cards_page.append(&shape_row);
    cards_page.append(&explain("Adds a dynamic card in the given shape\n(pass/goto/sticky buttons inside)."));
    session_tabs.append_page(&cards_page, Some(&Label::new(Some("Cards"))));
    let user_page = tab_page();
    let user_row = gtk4::Box::new(Orientation::Horizontal, 4);
    user_row.append(&add_user_button);
    user_row.append(&remove_user_button);
    user_page.append(&user_row);
    user_page.append(&explain("Adds/removes a seat marker on the table\nedge. Passes land at the next occupied seat."));
    session_tabs.append_page(&user_page, Some(&Label::new(Some("User"))));
    let snapshot_page = tab_page();
    let snapshot_row = gtk4::Box::new(Orientation::Horizontal, 4);
    snapshot_row.append(&snapshot_button);
    snapshot_row.append(&restore_button);
    snapshot_page.append(&snapshot_row);
    snapshot_page.append(&explain("Snapshot/Restore round-trips geometry,\nseats, workspace and view."));
    session_tabs.append_page(&snapshot_page, Some(&Label::new(Some("Snapshot/Restore"))));
    // Folds into a single round burger-menu button.
    let session_folded = Button::from_icon_name("open-menu-symbolic");
    session_folded.add_css_class("round-button");
    session_folded.set_tooltip_text(Some("Session"));
    let session_id = board.add_card(
        &session_card,
        CardConfig {
            title: Some("Session".to_string()),
            position: CardAnchor::TopLeft,
            sticky: true,
            foldable: true,
            folded_content: Some(session_folded.clone().upcast()),
            ..Default::default()
        },
    );
    if let Ok(card) = board.card(&session_id) {
        session_folded.connect_clicked(move |_| card.set_folded(false));
    }

    // Layout: how cards travel and align, grouped into topic tabs -
    // each page explains its controls.
    let layout_card = gtk4::Box::new(Orientation::Vertical, 4);
    let layout_tabs = gtk4::Notebook::new();
    layout_card.append(&layout_tabs);
    let navigation_page = tab_page();
    let navigation_row = gtk4::Box::new(Orientation::Horizontal, 4);
    navigation_row.append(&pass_left_button);
    navigation_row.append(&pass_right_button);
    navigation_page.append(&navigation_row);
    navigation_page.append(&explain("Passes the controls card to the previous/next\nseat (or table side in Table mode)."));
    layout_tabs.append_page(&navigation_page, Some(&Label::new(Some("Navigation"))));
    let goto_page = tab_page();
    let goto_row = gtk4::Box::new(Orientation::Horizontal, 4);
    goto_row.append(&goto_controls_button);
    goto_row.append(&goto_parameters_button);
    goto_row.append(&goto_chrome_button);
    goto_page.append(&goto_row);
    goto_page.append(&explain(
        "Flies the camera onto a card - centered,\nslightly inset, upright unless the settings\nsay otherwise.",
    ));
    layout_tabs.append_page(&goto_page, Some(&Label::new(Some("Goto"))));
    let rotate_page = tab_page();
    let rotate_row = gtk4::Box::new(Orientation::Horizontal, 4);
    rotate_row.append(&rotate_plus_button);
    rotate_row.append(&rotate_zero_button);
    rotate_row.append(&rotate_minus_button);
    rotate_page.append(&rotate_row);
    rotate_page.append(&explain("Turns every card by ±90° or back upright -\nwith the zoom-snap animation."));
    layout_tabs.append_page(&rotate_page, Some(&Label::new(Some("Rotate"))));
    let arrange_page = tab_page();
    let arrange_row = gtk4::Box::new(Orientation::Horizontal, 4);
    arrange_row.append(&arrange_center_button);
    arrange_row.append(&arrange_seat_button);
    arrange_row.append(&arrange_side_button);
    arrange_page.append(&arrange_row);
    arrange_page.append(&explain(
        "Center: flow layout around the board middle.\nSeat: each card docks at its assigned seat.\nTable side: strips along the table edges.",
    ));
    layout_tabs.append_page(&arrange_page, Some(&Label::new(Some("Arrange"))));
    let workspace_page = tab_page();
    let mode_row = gtk4::Box::new(Orientation::Horizontal, 4);
    mode_row.append(&mode_toggle);
    workspace_page.append(&mode_row);
    workspace_page.append(&explain("Seats: passes hop to the next occupied seat.\nTable: passes step one table side."));
    layout_tabs.append_page(&workspace_page, Some(&Label::new(Some("Workspace"))));
    let _layout_id = board.add_card(
        &layout_card,
        CardConfig {
            title: Some("Layout".to_string()),
            position: CardAnchor::TopCenter,
            sticky: true,
            foldable: true,
            ..Default::default()
        },
    );

    // Settings: view gestures, seats, navigation and physics,
    // grouped into topic tabs - each page explains its controls.
    let settings_card = gtk4::Box::new(Orientation::Vertical, 4);
    let settings_tabs = gtk4::Notebook::new();
    settings_card.append(&settings_tabs);
    gestures_toggle.set_halign(Align::Start);
    let gestures_page = tab_page();
    gestures_page.append(&gestures_toggle);
    gestures_page.append(&explain("View gestures: pan/zoom/rotate\non empty space."));
    settings_tabs.append_page(&gestures_page, Some(&Label::new(Some("Gestures"))));
    seat_anchor_toggle.set_halign(Align::Start);
    let seats_page = tab_page();
    seats_page.append(&seat_anchor_toggle);
    seats_page.append(&explain("Seats @ view: passes land at the\nvisible edge - off: seats anchor\nat the workspace extent."));
    settings_tabs.append_page(&seats_page, Some(&Label::new(Some("Seats"))));
    buttons_toggle.set_halign(Align::Start);
    prezi_toggle.set_halign(Align::Start);
    upright_toggle.set_halign(Align::Start);
    let navigation_page = tab_page();
    navigation_page.append(&buttons_toggle);
    navigation_page.append(&prezi_toggle);
    navigation_page.append(&upright_toggle);
    navigation_page.append(&explain(
        "View buttons: the camera card bottom-right.\nPrezi goto: pull back to an overview first.\nGoto upright: turn the target card readable.",
    ));
    settings_tabs.append_page(&navigation_page, Some(&Label::new(Some("Navigation"))));
    let sim_config = board.sim_config();
    let sim_enabled_toggle = ToggleButton::with_label("Sim enabled");
    sim_enabled_toggle.set_halign(Align::Start);
    sim_enabled_toggle.set_active(sim_config.enabled);
    sim_enabled_toggle.set_tooltip_text(Some("Impulse physics: free cards collide, glide and knock each other"));
    let sim_walls_toggle = ToggleButton::with_label("Walls");
    sim_walls_toggle.set_halign(Align::Start);
    sim_walls_toggle.set_active(sim_config.walls);
    sim_walls_toggle.set_tooltip_text(Some("Cards bounce off the board edge"));
    let sim_throw_toggle = ToggleButton::with_label("Throw");
    sim_throw_toggle.set_halign(Align::Start);
    sim_throw_toggle.set_active(sim_config.throw);
    sim_throw_toggle.set_tooltip_text(Some("Cards let go above a flick speed keep gliding"));

    let group_overlay_toggle = ToggleButton::with_label("Group hull");
    group_overlay_toggle.set_halign(Align::Start);
    group_overlay_toggle.set_active(board.group_overlay());
    group_overlay_toggle.set_tooltip_text(Some("Convex hull around coupled card groups in the snap overlay"));
    let debug_colliders_toggle = ToggleButton::with_label("Colliders");
    debug_colliders_toggle.set_halign(Align::Start);
    debug_colliders_toggle.set_active(board.debug_colliders());
    debug_colliders_toggle.set_tooltip_text(Some(
        "Red: sim collider. Green: predicted rendered footprint. Blue: actual stack allocation - all three should coincide.",
    ));
    let physics_page = tab_page();
    physics_page.append(&sim_enabled_toggle);
    physics_page.append(&sim_walls_toggle);
    physics_page.append(&sim_throw_toggle);
    physics_page.append(&group_overlay_toggle);
    physics_page.append(&debug_colliders_toggle);
    physics_page.append(&explain(
        "Sim enabled: impulse physics on free cards.\nWalls: cards bounce off the board edge.\nThrow: releases above a flick speed glide on.\nGroup hull: convex silhouette around coupled groups.\nColliders: outlines the physics collision shapes over the cards.",
    ));
    settings_tabs.append_page(&physics_page, Some(&Label::new(Some("Physics"))));
    // Shapes: per-shape spawn configuration - accent color, the link
    // kind its slots declare and the coupling physics parameters of
    // the next spawned card. Color applies to spawned cards live;
    // the rest lands on spawn.
    let shapes_page = tab_page();
    {
        let grid = gtk4::Grid::new();
        grid.set_column_spacing(8);
        grid.set_row_spacing(6);
        for (column, header) in ["Shape", "Color", "Link kind", "Rest px", "Stiff k", "Damp c", "Tear px", "Snap px"]
            .iter()
            .enumerate()
        {
            let label = Label::new(Some(header));
            label.add_css_class("dim-label");
            label.set_halign(Align::Start);
            grid.attach(&label, column as i32, 0, 1, 1);
        }
        let color_dialog = gtk4::ColorDialog::new();
        color_dialog.set_with_alpha(false);
        let spawn_buttons: [(CardShape, Button); 6] = [
            (CardShape::Rectangle, add_button.clone()),
            (CardShape::Circle, add_circle_button.clone()),
            (CardShape::Annulus, add_annulus_button.clone()),
            (CardShape::Semicircle, add_semicircle_button.clone()),
            (CardShape::Hexagon, add_hexagon_button.clone()),
            (CardShape::Octagon, add_octagon_button.clone()),
        ];
        for (row, (shape, spawn_button)) in spawn_buttons.iter().enumerate() {
            let row = (row + 1) as i32;
            let cfg = spawn_cfg(&spawns.borrow(), *shape).clone();
            let name = gtk4::Box::new(Orientation::Horizontal, 6);
            name.append(&shape_icon(*shape, cfg.color));
            name.append(&Label::new(Some(&format!("{shape:?}"))));
            grid.attach(&name, 0, row, 1, 1);

            // Color: applies to the spawn button's swatch and every
            // already-spawned card of the shape via `set_palette`.
            let color_button = gtk4::ColorDialogButton::new(Some(color_dialog.clone()));
            color_button.set_rgba(&gtk4::gdk::RGBA::new(cfg.color.r as f32, cfg.color.g as f32, cfg.color.b as f32, 1.0));
            {
                let spawns = spawns.clone();
                let spawned = spawned.clone();
                let board = board.clone();
                let shape = *shape;
                let spawn_button = spawn_button.clone();
                color_button.connect_rgba_notify(move |button| {
                    let rgba = button.rgba();
                    let color = Color::<f64>::new(f64::from(rgba.red()), f64::from(rgba.green()), f64::from(rgba.blue()));
                    if let Some((_, cfg)) = spawns.borrow_mut().iter_mut().find(|(candidate, _)| *candidate == shape) {
                        cfg.color = color;
                    }
                    spawn_button.set_child(Some(&shape_icon(shape, color)));
                    let spawned = spawned.borrow();
                    for id in spawned
                        .iter()
                        .find(|(candidate, _)| *candidate == shape)
                        .map(|(_, ids)| ids)
                        .into_iter()
                        .flatten()
                    {
                        if let Ok(card) = board.card(id) {
                            let mut palette = CardPalette::new();
                            palette.insert(CardColor::Background, color);
                            card.set_palette(&palette);
                        }
                    }
                });
            }
            grid.attach(&color_button, 1, row, 1, 1);

            // Link kind: a grouped button row - the pick applies to
            // the slots of the next spawned card.
            let kind_row = gtk4::Box::new(Orientation::Horizontal, 0);
            kind_row.add_css_class("linked");
            let mut kind_buttons: Vec<(LinkKind, ToggleButton)> = Vec::new();
            for (kind, label) in [
                (LinkKind::Rigid, "Rigid"),
                (LinkKind::elastic(smearor_commons_geometry::Distance::new(cfg.rest_length)), "Elastic"),
                (LinkKind::Hinge, "Hinge"),
                (LinkKind::Slide, "Slide"),
            ] {
                let button = ToggleButton::with_label(label);
                if let Some((_, first)) = kind_buttons.first() {
                    button.set_group(Some(first));
                }
                let active = matches!(
                    (cfg.kind, kind),
                    (LinkKind::Rigid, LinkKind::Rigid)
                        | (LinkKind::Elastic(..), LinkKind::Elastic(..))
                        | (LinkKind::Hinge, LinkKind::Hinge)
                        | (LinkKind::Slide, LinkKind::Slide)
                );
                button.set_active(active);
                {
                    let spawns = spawns.clone();
                    let shape = *shape;
                    button.connect_toggled(move |button| {
                        if !button.is_active() {
                            return;
                        }
                        if let Some((_, cfg)) = spawns.borrow_mut().iter_mut().find(|(candidate, _)| *candidate == shape) {
                            cfg.kind = kind;
                        }
                    });
                }
                kind_row.append(&button);
                kind_buttons.push((kind, button));
            }
            grid.attach(&kind_row, 2, row, 1, 1);

            // Physical parameters: spring tuning for `Elastic` rows
            // (sensitive only then) plus per-card coupling knobs.
            let spin_for = |value: f64, min: f64, max: f64, step: f64, write: SpawnFieldWrite| {
                let spin = SpinButton::with_range(min, max, step);
                spin.set_digits(0);
                spin.set_value(value);
                let spawns = spawns.clone();
                let shape = *shape;
                spin.connect_value_changed(move |spin| {
                    if let Some((_, cfg)) = spawns.borrow_mut().iter_mut().find(|(candidate, _)| *candidate == shape) {
                        write(cfg, spin.value());
                    }
                });
                spin
            };
            let rest = spin_for(cfg.rest_length, 0.0, 500.0, 4.0, Rc::new(|cfg: &mut SpawnShape, value| cfg.rest_length = value));
            let stiff = spin_for(cfg.stiffness, 1_000.0, 5_000_000.0, 10_000.0, Rc::new(|cfg: &mut SpawnShape, value| cfg.stiffness = value));
            let damp = spin_for(cfg.damping, 0.0, 500_000.0, 1_000.0, Rc::new(|cfg: &mut SpawnShape, value| cfg.damping = value));
            let tear = spin_for(cfg.tear_off_radius, 16.0, 512.0, 8.0, Rc::new(|cfg: &mut SpawnShape, value| cfg.tear_off_radius = value));
            let snap = spin_for(cfg.snap_radius, 8.0, 256.0, 4.0, Rc::new(|cfg: &mut SpawnShape, value| cfg.snap_radius = value));
            grid.attach(&rest, 3, row, 1, 1);
            grid.attach(&stiff, 4, row, 1, 1);
            grid.attach(&damp, 5, row, 1, 1);
            grid.attach(&tear, 6, row, 1, 1);
            grid.attach(&snap, 7, row, 1, 1);
            let spring_spins = [rest, stiff, damp];
            // Spring parameters only mean something while the row
            // picks `Elastic` - the kind buttons drive sensitivity.
            for spin in &spring_spins {
                spin.set_sensitive(matches!(cfg.kind, LinkKind::Elastic(..)));
            }
            for (kind, button) in kind_buttons {
                let spins = spring_spins.clone();
                let is_elastic = matches!(kind, LinkKind::Elastic(..));
                button.connect_toggled(move |button| {
                    if button.is_active() {
                        for spin in &spins {
                            spin.set_sensitive(is_elastic);
                        }
                    }
                });
            }
        }
        shapes_page.append(&grid);
    }
    shapes_page.append(&explain(
        "Per-shape spawn config: accent color applies live to spawned\ncards; link kind + coupling parameters land on the next spawn.\nRest/Stiff/Damp tune the Elastic spring; Tear/Snap are radii in px.",
    ));
    settings_tabs.append_page(&shapes_page, Some(&Label::new(Some("Shapes"))));
    // Folds into a single round burger-menu button.
    let settings_folded = Button::from_icon_name("open-menu-symbolic");
    settings_folded.add_css_class("round-button");
    settings_folded.set_tooltip_text(Some("Settings"));
    let settings_id = board.add_card(
        &settings_card,
        CardConfig {
            title: Some("Settings".to_string()),
            position: CardAnchor::TopRight,
            sticky: true,
            foldable: true,
            folded_content: Some(settings_folded.clone().upcast()),
            ..Default::default()
        },
    );
    if let Ok(card) = board.card(&settings_id) {
        settings_folded.connect_clicked(move |_| card.set_folded(false));
    }

    // Opt-in view control: pan/zoom/rotate on empty space, corner
    // buttons - both off by default, toggled live by the checks.
    {
        let board = board.clone();
        gestures_toggle.connect_toggled(move |check| board.set_view_gestures(check.is_active()));
    }
    {
        let board = board.clone();
        buttons_toggle.connect_toggled(move |check| {
            let _ = board.set_card_visible(&view_card_id, check.is_active());
        });
    }
    {
        let board = board.clone();
        seat_anchor_toggle.connect_toggled(move |check| {
            board.set_seat_anchor(if check.is_active() { SeatAnchor::View } else { SeatAnchor::Workspace });
        });
    }
    {
        let board = board.clone();
        sim_enabled_toggle.connect_toggled(move |check| board.set_sim_enabled(check.is_active()));
    }
    {
        let board = board.clone();
        group_overlay_toggle.connect_toggled(move |check| board.set_group_overlay(check.is_active()));
    }
    {
        let board = board.clone();
        debug_colliders_toggle.connect_toggled(move |check| board.set_debug_colliders(check.is_active()));
    }
    {
        let board = board.clone();
        sim_walls_toggle.connect_toggled(move |check| {
            let mut config = board.sim_config();
            config.walls = check.is_active();
            board.set_sim_config(&config);
        });
    }
    {
        let board = board.clone();
        sim_throw_toggle.connect_toggled(move |check| {
            let mut config = board.sim_config();
            config.throw = check.is_active();
            board.set_sim_config(&config);
        });
    }

    content.append(&board);
    content.append(&status);

    // Card 1: "controls" - interactive controls stay usable, dragged via the
    // header. Foldable and closable chrome enabled.
    let controls = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    controls.set_margin_top(4);
    controls.set_margin_bottom(4);
    controls.set_margin_start(4);
    controls.set_margin_end(4);
    controls.append(&Label::new(Some("Volume")));
    controls.append(&Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0));
    let controls_badge = Label::new(None);
    controls_badge.set_markup(&seat_badge_markup(Some(USERS[0].0), &users.borrow()));
    controls_badge.set_halign(Align::End);
    controls.append(&controls_badge);
    let controls_buttons = gtk4::Box::new(Orientation::Horizontal, 8);
    let play_button = Button::with_label("Play");
    play_button.connect_clicked(|_| info!("play clicked"));
    controls_buttons.append(&play_button);
    controls_buttons.append(&Button::with_label("Stop"));
    controls.append(&controls_buttons);
    let controls_id = board
        .add_card_with_id(
            "controls",
            &controls,
            CardConfig {
                title: Some("Controls".to_string()),
                position: CardAnchor::Explicit(CardPosition::new(Vec2::<Pixels>::new(320.0, 540.0))),
                content_padding: Pixels::new(16.0),
                scale_limits: ScaleBounds::new(0.75, 4.0),
                seat: Some(Seat::new(TableSide::Bottom)),
                chrome_style: ChromeStyle::Adwaita,
                // The explicit list reproduces the legacy flags
                // (foldable/closable/resizable/rotate_grip). The
                // rotate/pass actions flank the titlebar ends via
                // `InlineStart`/`InlineEnd`, directionally consistent:
                // the left pair counter-rotates/passes, the right pair
                // rotates/passes the other way.
                chrome: Some(vec![
                    ChromeSlot::inline_start(ChromeElement::RotateCounterClockwise),
                    ChromeSlot::inline_start(ChromeElement::NextSeat),
                    ChromeSlot::inline(ChromeElement::Title),
                    ChromeSlot::inline(ChromeElement::Minimize),
                    ChromeSlot::inline(ChromeElement::Close),
                    ChromeSlot::inline_end(ChromeElement::PreviousSeat),
                    ChromeSlot::inline_end(ChromeElement::RotateClockwise),
                    ChromeSlot::inline(ChromeElement::ResizeGrip),
                    ChromeSlot::inline(ChromeElement::RotateGrip),
                ]),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| CardId::new("controls"));

    // Card 2: "info" - readable from the other side of the table (rotated
    // 90 degrees), dragged by its dedicated grip handle, light-themed via
    // a per-card palette.
    let info = gtk4::Box::new(Orientation::Vertical, 4);
    info.append(&Label::new(Some("This card is readable\nfrom the other side\nof the table.")));
    let info_badge = Label::new(None);
    info_badge.set_markup(&seat_badge_markup(Some(USERS[1].0), &users.borrow()));
    info_badge.set_halign(Align::End);
    info.append(&info_badge);
    let mut info_palette = CardPalette::new();
    info_palette.insert(CardColor::Background, Color::<f64>::new(0.93, 0.94, 0.96));
    info_palette.insert(CardColor::Foreground, Color::<f64>::new(0.18, 0.20, 0.24));
    info_palette.insert(CardColor::Header, Color::<f64>::new(0.80, 0.83, 0.88));
    let info_id = board
        .add_card_with_id(
            "info",
            &info,
            CardConfig {
                title: Some("Info".to_string()),
                position: CardAnchor::Explicit(CardPosition::new(Vec2::<Pixels>::new(640.0, 540.0))),
                drag_handle: DragHandle::Handle,
                min_visible: MinVisible::new(60.0),
                palette: Some(info_palette),
                seat: Some(Seat::new(TableSide::Right)),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| CardId::new("info"));
    if let Ok(card) = board.card(&info_id) {
        card.set_rotation(Rotation::from_degrees(90.0));
    }

    // Card 3: "display" - pure view, headerless; the whole card is the drag
    // affordance.
    let display = gtk4::Box::new(Orientation::Vertical, 4);
    display.append(&Label::new(Some("Display card\n(drag anywhere)")));
    let display_badge = Label::new(None);
    display_badge.set_markup(&seat_badge_markup(Some(USERS[2].0), &users.borrow()));
    display_badge.set_halign(Align::End);
    display.append(&display_badge);
    let display_id = board
        .add_card_with_id(
            "display",
            &display,
            CardConfig {
                title: None,
                headerless: true,
                position: CardAnchor::Explicit(CardPosition::new(Vec2::<Pixels>::new(960.0, 540.0))),
                drag_handle: DragHandle::WholeCard,
                seat: Some(Seat::at(TableSide::Top, Fraction::new(0.25))),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| CardId::new("display"));

    // Card 4: "parameters" - second foldable card for multi-user testing.
    let parameters = gtk4::Box::new(Orientation::Vertical, 8);
    parameters.append(&Label::new(Some("Edge margin")));
    parameters.append(&Scale::with_range(Orientation::Horizontal, 0.0, 40.0, 1.0));
    parameters.append(&gtk4::CheckButton::with_label("Legacy mode"));
    let parameters_badge = Label::new(None);
    parameters_badge.set_markup(&seat_badge_markup(Some(USERS[3].0), &users.borrow()));
    parameters_badge.set_halign(Align::End);
    parameters.append(&parameters_badge);
    let parameters_id = board
        .add_card_with_id(
            "parameters",
            &parameters,
            CardConfig {
                title: Some("Parameters".to_string()),
                position: CardAnchor::Explicit(CardPosition::new(Vec2::<Pixels>::new(1260.0, 540.0))),
                foldable: true,
                max_width: Some(Pixels::new(300.0)),
                seat: Some(Seat::at(TableSide::Top, Fraction::new(0.75))),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| CardId::new("parameters"));

    // Card 5: "chrome" - Phase-1 showcase for `CardConfig::chrome`: an
    // explicit slot list overrides the legacy flags entirely. `closable`
    // keeps its default `false`, yet the explicit `Close` slot renders a
    // working close button; the explicit `Minimize` slot folds the card.
    let chrome = gtk4::Box::new(Orientation::Vertical, 8);
    chrome.append(&Label::new(Some(
        "Explicit chrome + satellites:
minimize docked below, star = custom
(closable flag is ignored)",
    )));
    // Interactive content exercises hit-testing inside the card: widget
    // input (clicks, slider drags, text selection) must not be eaten by
    // the card's own gestures.
    chrome.append(&Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0));
    let entry = gtk4::Entry::new();
    entry.set_placeholder_text(Some("Type here"));
    chrome.append(&entry);
    let switch_row = gtk4::Box::new(Orientation::Horizontal, 8);
    switch_row.append(&Label::new(Some("Toggle:")));
    let chrome_switch = Switch::new();
    switch_row.append(&chrome_switch);
    chrome.append(&switch_row);
    let counter = Label::new(Some("Clicked: 0"));
    let click_button = Button::with_label("Click me");
    chrome.append(&click_button);
    chrome.append(&counter);
    let clicks = Rc::new(Cell::new(0u32));
    click_button.connect_clicked(move |_| {
        let count = clicks.get() + 1;
        clicks.set(count);
        counter.set_label(&format!("Clicked: {count}"));
    });
    // A custom satellite: the consumer owns the widget and its wiring,
    // the board owns placement and lifetime.
    let star = Button::with_label("\u{2605}");
    // `0°` stays a custom satellite (board-zero is dev semantics); the
    // quarter-step buttons are standard chrome below.
    let rotate_zero = Button::with_label("0\u{b0}");
    let chrome_id = board
        .add_card_with_id(
            "chrome",
            &chrome,
            CardConfig {
                title: Some("Chrome".to_string()),
                position: CardAnchor::Explicit(CardPosition::new(Vec2::<Pixels>::new(1600.0, 540.0))),
                foldable: true,
                max_width: Some(Pixels::new(300.0)),
                chrome: Some(vec![
                    ChromeSlot::inline(ChromeElement::Title),
                    ChromeSlot::inline(ChromeElement::Minimize),
                    ChromeSlot::inline(ChromeElement::Close),
                    ChromeSlot::inline(ChromeElement::RotateGrip),
                    ChromeSlot::inline(ChromeElement::ResizeGrip),
                    // Phase-2 showcase: `Minimize` docked as a satellite
                    // on the default sidebar below the card, plus the
                    // standard quarter-step rotate actions.
                    ChromeSlot::satellite(ChromeElement::Minimize),
                    ChromeSlot::satellite(ChromeElement::RotateClockwise),
                    ChromeSlot::satellite(ChromeElement::RotateCounterClockwise),
                ]),
                chrome_style: ChromeStyle::Adwaita,
                satellites: Some(CardSatellites {
                    satellites: vec![
                        SatelliteConfig::custom("star", star.clone()),
                        SatelliteConfig::custom("rotate-zero", rotate_zero.clone()),
                    ],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| CardId::new("chrome"));
    if let Ok(card) = board.card(&chrome_id) {
        star.connect_clicked({
            let card = card.clone();
            move |_| card.fold()
        });
        rotate_zero.connect_clicked(move |_| card.rotate_to_zero());
    }

    // Shared pass helper used by the toolbar button and the Prev/Next
    // buttons on dynamic cards: in "Seats" mode the card hops to the
    // next occupied roster seat, otherwise it steps one table side.
    let pass_card = {
        let board = board.clone();
        let users = users.clone();
        let mode_toggle = mode_toggle.clone();
        let status = status.clone();
        Rc::new(move |id: &CardId, direction: TurnDirection| {
            let result = if mode_toggle.is_active() {
                let roster: Vec<Seat> = users.borrow().iter().map(|(seat, _, _)| *seat).collect();
                board.rotate_to_next_occupied_seat(id, &roster, direction, true)
            } else {
                board.rotate_to_next_user(id, direction, true)
            };
            match result {
                Ok(()) => status.set_text("Passed on."),
                Err(error) => status.set_text(&format!("Pass failed: {error}")),
            }
        }) as Rc<dyn Fn(&CardId, TurnDirection)>
    };

    // Shared goto helper used by the toolbar button and the Goto
    // buttons on dynamic cards: the camera flies onto the card,
    // optionally Prezi-style and with the card turned upright.
    let goto_card = {
        let board = board.clone();
        let prezi_toggle = prezi_toggle.clone();
        let upright_toggle = upright_toggle.clone();
        let status = status.clone();
        Rc::new(move |id: &CardId| {
            let transition = if prezi_toggle.is_active() {
                GotoTransition::Transit
            } else {
                GotoTransition::Glide
            };
            let rotation = if upright_toggle.is_active() {
                GotoRotation::Upright
            } else {
                GotoRotation::Keep
            };
            match board.goto_card(id, transition, rotation) {
                Ok(()) => status.set_text("Flying to card."),
                Err(error) => status.set_text(&format!("Goto failed: {error}")),
            }
        }) as Rc<dyn Fn(&CardId)>
    };

    // --- Dynamic cards ------------------------------------------------------
    let counter = Cell::new(0_u32);
    let video_counter = counter.clone();
    let add_dynamic_card = {
        let board = board.clone();
        let pass_card = pass_card.clone();
        let goto_card = goto_card.clone();
        let users = users.clone();
        let spawns = spawns.clone();
        let spawned = spawned.clone();
        Rc::new(move |shape: CardShape| {
            let number = counter.get() + 1;
            counter.set(number);
            // Shaped cards use their edge bands for chrome - pass and
            // rotate live on the bottom band, so the content only
            // carries label, goto and sticky. `Annulus` is the
            // exception: centered content would vanish into the
            // see-through hole, so its label rides the upper rim band
            // and goto/sticky orbit as satellites instead.
            let centered = matches!(shape, CardShape::Hexagon | CardShape::Octagon | CardShape::Circle);
            let annulus = matches!(shape, CardShape::Annulus);
            let body = gtk4::Box::new(Orientation::Vertical, 4);
            let label = Label::new(Some(&format!("Dynamic {shape:?} card {number}")));
            if centered {
                label.set_vexpand(true);
                label.set_halign(Align::Center);
                label.set_valign(Align::Center);
            } else if annulus {
                label.set_halign(Align::Center);
                label.set_valign(Align::Start);
            }
            body.append(&label);
            let goto_button = Button::with_label("Goto");
            let sticky_button = CheckButton::with_label("Sticky");
            sticky_button.set_tooltip_text(Some("Pin to the screen - stays put while the view moves"));
            let shaped = matches!(shape, CardShape::Circle | CardShape::Annulus | CardShape::Hexagon | CardShape::Octagon);
            let prev_button = (!shaped).then(|| Button::with_label("Prev →"));
            let next_button = (!shaped).then(|| Button::with_label("← Next"));
            let badge = (!shaped).then(|| Label::new(None));
            if !annulus {
                let row = gtk4::Box::new(Orientation::Horizontal, 4);
                row.set_halign(Align::Center);
                if let (Some(next_button), Some(prev_button)) = (&next_button, &prev_button) {
                    row.append(next_button);
                    row.append(prev_button);
                }
                row.append(&goto_button);
                row.append(&sticky_button);
                if let Some(badge) = &badge {
                    row.append(badge);
                }
                body.append(&row);
            }
            // Shaped cards fold into a mini of their own silhouette
            // (tile-look face + rim) - the click-unfold affordance
            // comes from `unfold_on_click`.
            let folded_mini = shaped.then(|| {
                drawing_target(Some(Size::new(64, 64)), move |target| {
                    let face = Color::<f64>::new(0.85, 0.71, 0.40);
                    let rim = Color::<f64>::new(0.42, 0.30, 0.12);
                    draw_shape_silhouette(target, shape, face, rim);
                })
                .upcast::<gtk4::Widget>()
            });
            let id = board.add_card(
                &body,
                CardConfig {
                    title: Some(format!("{shape:?} card {number}")),
                    position: CardAnchor::Center,
                    shape,
                    chrome_style: ChromeStyle::Adwaita,
                    // Explicit chrome replaces the foldable/closable
                    // flags. Shaped cards put title + end-packed
                    // minimize/close on the top band (straight bar on
                    // Hexagon/Octagon, arc band on Circle/Annulus) and
                    // rotate/pass on the bottom band - `BarStart`
                    // packs from screen-right inward, `BarEnd` from
                    // screen-left, so the end zone carries the left
                    // pair (CW, Next) and the start zone the right
                    // pair (CCW, Prev). Rectangles use the titlebar
                    // row with the quarter-step rotate actions at the
                    // ends (CCW left, CW right).
                    chrome: Some(match shape {
                        CardShape::Circle | CardShape::Annulus => vec![
                            ChromeSlot::arc_top_start(ChromeElement::Minimize),
                            ChromeSlot::arc_top(ChromeElement::Title),
                            ChromeSlot::arc_top_end(ChromeElement::Close),
                            ChromeSlot::bar_end(ChromeElement::RotateClockwise),
                            ChromeSlot::bar_end(ChromeElement::NextSeat),
                            ChromeSlot::bar_start(ChromeElement::RotateCounterClockwise),
                            ChromeSlot::bar_start(ChromeElement::PreviousSeat),
                        ],
                        CardShape::Hexagon | CardShape::Octagon => vec![
                            ChromeSlot::inline_start(ChromeElement::Minimize),
                            ChromeSlot::inline(ChromeElement::Title),
                            ChromeSlot::inline_end(ChromeElement::Close),
                            ChromeSlot::bar_end(ChromeElement::RotateClockwise),
                            ChromeSlot::bar_end(ChromeElement::NextSeat),
                            ChromeSlot::bar_start(ChromeElement::RotateCounterClockwise),
                            ChromeSlot::bar_start(ChromeElement::PreviousSeat),
                        ],
                        _ => vec![
                            ChromeSlot::inline_start(ChromeElement::RotateCounterClockwise),
                            ChromeSlot::inline(ChromeElement::Title),
                            ChromeSlot::inline(ChromeElement::Minimize),
                            ChromeSlot::inline(ChromeElement::Close),
                            ChromeSlot::inline_end(ChromeElement::RotateClockwise),
                        ],
                    }),
                    // The ring's controls cannot sit in the content
                    // (display-only and over the hole) - they orbit
                    // the card as custom satellites instead.
                    satellites: annulus.then(|| CardSatellites {
                        satellites: vec![
                            SatelliteConfig::custom("goto", goto_button.clone()),
                            SatelliteConfig::custom("sticky", sticky_button.clone()),
                        ],
                        ..Default::default()
                    }),
                    folded_content: folded_mini,
                    unfold_on_click: shaped,
                    fold_animation: if shaped { CardFoldAnimation::Shrink } else { CardFoldAnimation::default() },
                    // Only `Background`: header/footer bars keep the
                    // themed chrome, the silhouette clip lets the
                    // accent show as the card's own face.
                    palette: Some({
                        let mut palette = CardPalette::new();
                        palette.insert(CardColor::Background, shape_color(shape, &spawns.borrow()));
                        palette
                    }),
                    // Couple slots: every edge (rim points on the
                    // curved shapes) docks, alternating polarity so
                    // neighbouring anchors match. Link kind and
                    // coupling parameters come from the Shapes tab.
                    slots: SlotSet::Custom(shape_slots(shape, &spawns.borrow())),
                    couple_ops: {
                        let cfg = spawn_cfg(&spawns.borrow(), shape).clone();
                        CoupleOps {
                            tear_off_radius: Pixels::new(cfg.tear_off_radius),
                            snap: floating_board::domain::SnapConfig {
                                radius: Pixels::new(cfg.snap_radius),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    },
                    ..Default::default()
                },
            );
            {
                let mut spawned = spawned.borrow_mut();
                match spawned.iter_mut().find(|(candidate, _)| *candidate == shape) {
                    Some((_, ids)) => ids.push(id.clone()),
                    None => spawned.push((shape, vec![id.clone()])),
                }
            }
            if let Some(badge) = &badge {
                badge.set_markup(&seat_badge_markup(None, &users.borrow()));
                if let Ok(card) = board.card(&id) {
                    let badge = badge.clone();
                    let users = users.clone();
                    card.connect_closure(
                        "card-seat-changed",
                        false,
                        closure_local!(move |card: Card| {
                            badge.set_markup(&seat_badge_markup(card.seat(), &users.borrow()));
                        }),
                    );
                }
            }
            if let Some(prev_button) = &prev_button {
                let pass_card = pass_card.clone();
                let id = id.clone();
                prev_button.connect_clicked(move |_| pass_card(&id, TurnDirection::CounterClockwise));
            }
            if let Some(next_button) = &next_button {
                let pass_card = pass_card.clone();
                let id = id.clone();
                next_button.connect_clicked(move |_| pass_card(&id, TurnDirection::Clockwise));
            }
            {
                let goto_card = goto_card.clone();
                let id = id.clone();
                goto_button.connect_clicked(move |_| goto_card(&id));
            }
            {
                let board = board.clone();
                let id = id.clone();
                sticky_button.connect_toggled(move |button| {
                    let _ = board.set_card_sticky(&id, button.is_active());
                });
            }
            debug!(card = %id, shape = ?shape, "dynamic card added");
        }) as Rc<dyn Fn(CardShape)>
    };
    for (button, shape) in [
        (&add_button, CardShape::Rectangle),
        (&add_circle_button, CardShape::Circle),
        (&add_semicircle_button, CardShape::Semicircle),
        (&add_annulus_button, CardShape::Annulus),
        (&add_hexagon_button, CardShape::Hexagon),
        (&add_octagon_button, CardShape::Octagon),
    ] {
        let add_dynamic_card = add_dynamic_card.clone();
        button.connect_clicked(move |_| add_dynamic_card(shape));
    }

    // A rectangle card hosting `gtk4::Video` - the file comes from a
    // `FileDialog` at runtime, so no media asset ships with the demo.
    add_video_button.connect_clicked({
        let board = board.clone();
        move |button| {
            let number = video_counter.get() + 1;
            video_counter.set(number);
            let body = gtk4::Box::new(Orientation::Vertical, 4);
            let video = gtk4::Video::new();
            // A modest request only - once a file is opened the
            // stream's natural size takes over and the card resizes
            // with it.
            video.set_size_request(320, 240);
            video.set_hexpand(true);
            video.set_vexpand(true);
            video.set_loop(true);
            let open_button = Button::with_label("Open video…");
            open_button.set_halign(Align::Center);
            body.append(&video);
            body.append(&open_button);
            let open_video = video.clone();
            open_button.connect_clicked(move |button| {
                let dialog = gtk4::FileDialog::new();
                let filter = gtk4::FileFilter::new();
                filter.add_mime_type("video/*");
                dialog.set_default_filter(Some(&filter));
                let video = open_video.clone();
                let window = button.root().and_then(|root| root.downcast::<gtk4::Window>().ok());
                gtk4::glib::MainContext::default().spawn_local(async move {
                    if let Ok(file) = dialog.open_future(window.as_ref()).await {
                        debug!(file = ?file.path(), "video file chosen");
                        video.set_file(Some(&file));
                    }
                });
            });
            // The folded mini is a FAB-style round button carrying
            // the same video icon as the spawn button; a click
            // unfolds again.
            // Cap the card at a quarter of the screen's width and
            // height - a 4K clip would otherwise request its full
            // pixel size. `monitor_at_surface` fails before the window
            // maps onto a monitor, so fall back to the first one.
            let screen_cap = button
                .native()
                .and_then(|native| native.surface())
                .and_then(|surface| {
                    surface
                        .display()
                        .monitor_at_surface(&surface)
                        .or_else(|| surface.display().monitors().item(0).and_downcast::<gtk4::gdk::Monitor>())
                })
                .map(|monitor| {
                    let geometry = monitor.geometry();
                    (geometry.width() as f64 * 0.25, geometry.height() as f64 * 0.25)
                });
            let folded_fab = Button::new();
            folded_fab.set_child(Some(&video_icon(32)));
            folded_fab.add_css_class("round-button");
            folded_fab.add_css_class("suggested-action");
            folded_fab.set_size_request(56, 56);
            folded_fab.connect_clicked(|button| {
                // The button claims the click sequence before the
                // card's own `unfold_on_click` gesture can see the
                // release - unfold explicitly instead.
                if let Some(card) = button.ancestor(Card::static_type()).and_downcast::<Card>() {
                    card.fold();
                }
            });
            let id = board.add_card(
                &body,
                CardConfig {
                    title: Some(format!("Video card {number}")),
                    position: CardAnchor::Center,
                    chrome_style: ChromeStyle::Adwaita,
                    // Headerbar like the controls card: rotate/pass
                    // pairs flanking title + window actions, both
                    // grips mount at the bottom corners by their own
                    // mount semantics.
                    chrome: Some(vec![
                        ChromeSlot::inline_start(ChromeElement::RotateCounterClockwise),
                        ChromeSlot::inline_start(ChromeElement::NextSeat),
                        ChromeSlot::inline(ChromeElement::Title),
                        ChromeSlot::inline(ChromeElement::Minimize),
                        ChromeSlot::inline(ChromeElement::Close),
                        ChromeSlot::inline_end(ChromeElement::PreviousSeat),
                        ChromeSlot::inline_end(ChromeElement::RotateClockwise),
                        ChromeSlot::inline(ChromeElement::ResizeGrip),
                        ChromeSlot::inline(ChromeElement::RotateGrip),
                    ]),
                    folded_content: Some(folded_fab.upcast::<gtk4::Widget>()),
                    max_width: screen_cap.map(|(width, _)| Pixels::new(width)),
                    max_height: screen_cap.map(|(_, height)| Pixels::new(height)),
                    unfold_on_click: true,
                    fold_animation: CardFoldAnimation::Shrink,
                    ..Default::default()
                },
            );
            // `unrealize` cannot guard the stream's lifetime: the
            // z-restack re-parents the stack on every click, which
            // would unload the video. `card-removed` is the real
            // end-of-life - the `open_button` closure keeps `video`
            // referenced, so it must be dropped explicitly or the
            // stream keeps playing in the background.
            board.connect_local("card-removed", false, {
                let video = video.clone();
                let id = id.clone();
                move |values| {
                    if let Ok(removed) = values[1].get::<Card>()
                        && removed.id() == id
                    {
                        if let Some(stream) = video.media_stream() {
                            stream.set_playing(false);
                        }
                        video.set_media_stream(None::<&gtk4::MediaStream>);
                    }
                    None
                }
            });
            info!(card = %id, "video card added");
        }
    });

    // Rotates every card by ±90 degrees or back upright with the
    // zoom-snap animation (`CardConfig::animation_speed_ms`, 500 ms).
    let rotate_all = {
        let board = board.clone();
        Rc::new(move |degrees: f64| {
            for card in board.cards() {
                let next = card.rotation().degrees() + degrees;
                card.set_rotation_with_animation(Rotation::Free(RotationRad::from_degrees(next)));
            }
        }) as Rc<dyn Fn(f64)>
    };
    {
        let rotate_all = rotate_all.clone();
        rotate_plus_button.connect_clicked(move |_| rotate_all(90.0));
    }
    {
        let rotate_all = rotate_all.clone();
        rotate_minus_button.connect_clicked(move |_| rotate_all(-90.0));
    }
    {
        let board = board.clone();
        rotate_zero_button.connect_clicked(move |_| {
            for card in board.cards() {
                card.rotate_to_zero();
            }
        });
    }

    // Arranges all visible cards with a layout strategy, gliding each
    // card on the frame clock (`animation_speed_ms` per card).
    let arrange = {
        let board = board.clone();
        let status = status.clone();
        Rc::new(
            move |strategy: &dyn smearor_commons_layout::LayoutStrategy<Pixels>| match board.apply_layout(strategy, None, true) {
                Ok(()) => status.set_text("Arranged."),
                Err(error) => status.set_text(&format!("Arrange failed: {error}")),
            },
        ) as Rc<dyn Fn(&dyn smearor_commons_layout::LayoutStrategy<Pixels>)>
    };
    {
        let arrange = arrange.clone();
        arrange_center_button.connect_clicked(move |_| {
            arrange(&FlowLayout {
                anchor: AnchorWeights::CENTER,
                ..FlowLayout::default()
            })
        });
    }
    {
        let arrange = arrange.clone();
        arrange_seat_button.connect_clicked(move |_| arrange(&SeatLayout::default()));
    }
    {
        let arrange = arrange.clone();
        arrange_side_button.connect_clicked(move |_| arrange(&EdgeStripLayout::default()));
    }

    // Passes the controls card to the previous/next user: it glides in
    // front of their seat edge and rotates to their reading
    // orientation; its seat assignment advances with it.
    {
        let controls_id = controls_id.clone();
        let pass_card = pass_card.clone();
        pass_left_button.connect_clicked(move |_| pass_card(&controls_id, TurnDirection::CounterClockwise));
    }
    {
        let controls_id = controls_id.clone();
        let pass_card = pass_card.clone();
        pass_right_button.connect_clicked(move |_| pass_card(&controls_id, TurnDirection::Clockwise));
    }

    // Flies the camera onto a card - centered, slightly inset and
    // upright unless the toggles pick the transit or the
    // keep-rotation mode.
    {
        let controls_id = controls_id.clone();
        let goto_card = goto_card.clone();
        goto_controls_button.connect_clicked(move |_| goto_card(&controls_id));
    }
    {
        let parameters_id = parameters_id.clone();
        let goto_card = goto_card.clone();
        goto_parameters_button.connect_clicked(move |_| goto_card(&parameters_id));
    }
    {
        let chrome_id = chrome_id.clone();
        let goto_card = goto_card.clone();
        goto_chrome_button.connect_clicked(move |_| goto_card(&chrome_id));
    }

    // --- Snapshot / restore (in-memory; persistence is consumer-side) -------
    let snapshot: Rc<RefCell<Option<BoardLayout>>> = Rc::new(RefCell::new(None));
    {
        let board = board.clone();
        let snapshot = snapshot.clone();
        let restore_button = restore_button.clone();
        let status = status.clone();
        snapshot_button.connect_clicked(move |_| {
            let layout = board.layout_snapshot();
            match serde_json::to_string_pretty(&layout) {
                Ok(json) => {
                    debug!("layout snapshot:\n{json}");
                    status.set_text(&format!("Snapshot saved ({} cards).", layout.len()));
                }
                Err(error) => status.set_text(&format!("Snapshot failed: {error}")),
            }
            *snapshot.borrow_mut() = Some(layout);
            restore_button.set_sensitive(true);
        });
    }
    {
        let board = board.clone();
        let status = status.clone();
        restore_button.connect_clicked(move |_| {
            let layout = snapshot.borrow().clone();
            if let Some(layout) = layout {
                board.restore_layout(&layout);
                status.set_text(&format!("Layout restored ({} cards).", layout.len()));
            } else {
                status.set_text("No snapshot yet.");
            }
        });
    }

    content_button.connect_clicked(|_| debug!("content button clicked - the gesture fell through the card layer"));

    // --- Live signal feedback ------------------------------------------------
    {
        let status = status.clone();
        board.connect_closure(
            "geometry-changed",
            false,
            closure_local!(move |board: FloatingBoard| {
                let layout = board.layout_snapshot();
                status.set_text(&format!("geometry-changed: {} cards", layout.len()));
            }),
        );
    }
    {
        let status = status.clone();
        board.connect_closure(
            "card-added",
            false,
            closure_local!(move |_: FloatingBoard, card: floating_board::Card| {
                status.set_text(&format!("card-added: {}", card.id()));
                wire_sim_signals(&card);
            }),
        );
    }
    for card in board.cards() {
        wire_sim_signals(&card);
    }
    {
        let status = status.clone();
        board.connect_closure(
            "card-removed",
            false,
            closure_local!(move |_: FloatingBoard, card: floating_board::Card| {
                status.set_text(&format!("card-removed: {}", card.id()));
            }),
        );
    }
    // Refresh every badge from the live roster - shared by
    // `card-seat-changed` (a card travelled) and marker drags (a user
    // moved to another seat).
    let badges: Rc<Vec<(CardId, Label)>> = Rc::new(vec![
        (controls_id.clone(), controls_badge),
        (info_id.clone(), info_badge),
        (display_id.clone(), display_badge),
        (parameters_id.clone(), parameters_badge),
    ]);
    let refresh_badges = {
        let board = board.clone();
        let users = users.clone();
        let badges = badges.clone();
        Rc::new(move || {
            for (id, badge) in badges.iter() {
                if let Ok(card) = board.card(id) {
                    badge.set_markup(&seat_badge_markup(card.seat(), &users.borrow()));
                }
            }
        }) as Rc<dyn Fn()>
    };
    for (id, _) in badges.iter() {
        if let Ok(card) = board.card(id) {
            let refresh_badges = refresh_badges.clone();
            card.connect_closure(
                "card-seat-changed",
                false,
                closure_local!(move |_: floating_board::Card| {
                    refresh_badges();
                }),
            );
        }
    }

    // Drag user markers along the table edge (seat mode only): grab a
    // marker, the pointer snaps to the nearest edge and rewrites that
    // user's side+offset; badges and the pass roster follow live.
    {
        let dragged: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
        let drag = GestureDrag::new();
        {
            let users = users.clone();
            let mode_toggle = mode_toggle.clone();
            let dragged = dragged.clone();
            let face = face.clone();
            drag.connect_drag_begin(move |gesture, x, y| {
                if !mode_toggle.is_active() {
                    gesture.set_state(EventSequenceState::Denied);
                    return;
                }
                let face_size = face.allocated_size().to_f64().with_unit::<Pixels>();
                for (index, (seat, _, _)) in users.borrow().iter().enumerate() {
                    let at = marker_position(*seat, face_size);
                    if Vec2::<Pixels>::new(x, y).distance(&at) <= MARKER_RADIUS + Pixels::new(8.0) {
                        dragged.set(Some(index));
                        return;
                    }
                }
                gesture.set_state(EventSequenceState::Denied);
            });
        }
        {
            let users = users.clone();
            let dragged = dragged.clone();
            let face = face.clone();
            let refresh_badges = refresh_badges.clone();
            drag.connect_drag_update(move |gesture, offset_x, offset_y| {
                let Some(index) = dragged.get() else { return };
                let Some((start_x, start_y)) = gesture.start_point() else { return };
                let seat = seat_for_point(Vec2::new(start_x + offset_x, start_y + offset_y), face.allocated_size().to_f64().with_unit::<Pixels>());
                if let Some(user) = users.borrow_mut().get_mut(index) {
                    user.0 = seat;
                }
                face.queue_draw();
                refresh_badges();
            });
        }
        {
            let dragged = dragged.clone();
            drag.connect_drag_end(move |_, _, _| dragged.set(None));
        }
        face.add_controller(drag);
    }

    // Add/remove demo users. New users take the next free letter on the
    // least crowded edge at a free offset; removing pops the last added
    // (LIFO, like "Add card"). An empty roster exercises
    // BoardError::NoNextSeat on "Pass card".
    {
        let users = users.clone();
        let face = face.clone();
        let refresh_badges = refresh_badges.clone();
        let status = status.clone();
        add_user_button.connect_clicked(move |_| {
            let mut roster = users.borrow_mut();
            match next_user(&roster) {
                Some((letter, color)) => {
                    let side = least_crowded_side(&roster);
                    let seat = Seat::at(side, free_edge_offset(&roster, side));
                    roster.push((seat, letter, color));
                    status.set_text(&format!("User {letter} joined the {side:?} edge."));
                }
                None => status.set_text("All 26 user letters are taken."),
            }
            drop(roster);
            face.queue_draw();
            refresh_badges();
        });
    }
    {
        let users = users.clone();
        let face = face.clone();
        let refresh_badges = refresh_badges.clone();
        let status = status.clone();
        remove_user_button.connect_clicked(move |_| {
            let message = match users.borrow_mut().pop() {
                Some((_, letter, _)) => format!("User {letter} left."),
                None => "No users left to remove.".to_string(),
            };
            status.set_text(&message);
            face.queue_draw();
            refresh_badges();
        });
    }
    for id in [controls_id, info_id, display_id, parameters_id] {
        if let Ok(card) = board.card(&id) {
            card.connect_closure("card-moved", false, closure_local!(move |card: floating_board::Card| debug!(card = %card.id(), "card-moved")));
            card.connect_closure(
                "card-rotated",
                false,
                closure_local!(move |card: floating_board::Card| debug!(card = %card.id(), "card-rotated")),
            );
            card.connect_closure(
                "card-folded",
                false,
                closure_local!(move |card: floating_board::Card| debug!(card = %card.id(), folded = card.folded(), "card-folded")),
            );
        }
    }

    window.set_child(Some(&content));
    window.present();
}

/// The accent color of a spawnable card shape, picked from the demo's
/// marker palette (`table::USERS` colors): the Cards-tab buttons show
/// a silhouette swatch in it, and the spawned card reuses it as its
/// content background.
/// Free couple slots for a spawned shape card: one per polygon edge
/// (rim points on circle/annulus). The first half of the slots is
/// `Positive`, the second `Negative` - opposite edges always pair with
/// opposite polarity, so top docks bottom and left docks right.
/// Per-shape spawn configuration edited live in the Settings/Shapes
/// tab: accent color, the link kind its slots declare and the
/// coupling parameters the next spawned card carries.
#[derive(Clone)]
struct SpawnShape {
    /// Accent color - card palette background and button swatches.
    color: Color<f64>,
    /// The `LinkKind` slots of the shape declare.
    kind: LinkKind,
    /// Spring rest gap in workspace pixels (`Elastic` only).
    rest_length: f64,
    /// Spring stiffness (`Elastic` only).
    stiffness: f64,
    /// Spring damping coefficient (`Elastic` only).
    damping: f64,
    /// `CoupleOps::tear_off_radius` for spawned cards.
    tear_off_radius: f64,
    /// `SnapConfig::radius` for spawned cards - the magnet reach.
    snap_radius: f64,
}

/// A `SpawnShape` field writer for the Shapes-tab spin buttons.
type SpawnFieldWrite = Rc<dyn Fn(&mut SpawnShape, f64)>;

/// The `LinkKind` `cfg` resolves to for a spawned card: `Elastic`
/// re-wraps the live spring parameters, the fixed kinds pass through.
fn resolved_kind(cfg: &SpawnShape) -> LinkKind {
    match cfg.kind {
        LinkKind::Elastic(..) => LinkKind::Elastic(smearor_commons_physics::SpringConfig::new(
            smearor_commons_physics::Stiffness::new(cfg.stiffness),
            smearor_commons_physics::SpringDamping::new(cfg.damping),
            smearor_commons_geometry::Distance::new(cfg.rest_length),
        )),
        kind => kind,
    }
}

/// The `SpawnShape` of `shape` - the map covers every `CardShape`;
/// an unknown shape falls back to the first entry.
fn spawn_cfg(spawns: &[(CardShape, SpawnShape)], shape: CardShape) -> &SpawnShape {
    spawns
        .iter()
        .find(|(candidate, _)| *candidate == shape)
        .map(|(_, cfg)| cfg)
        .unwrap_or(&spawns[0].1)
}

/// The default spawn table: curved shapes dock wobbling (`Elastic`),
/// polygons rigidly - matching `CARD_COUPLING.md`'s shape defaults.
fn shape_spawns() -> Vec<(CardShape, SpawnShape)> {
    let spring = match LinkKind::elastic(smearor_commons_geometry::Distance::new(24.0)) {
        LinkKind::Elastic(config) => config,
        _ => unreachable!(),
    };
    let cfg = |shape, kind| SpawnShape {
        color: default_shape_color(shape),
        kind,
        rest_length: spring.rest_length.as_f64(),
        stiffness: spring.stiffness.as_f64(),
        damping: spring.damping.as_f64(),
        tear_off_radius: 128.0,
        snap_radius: 48.0,
    };
    vec![
        (CardShape::Rectangle, cfg(CardShape::Rectangle, LinkKind::Rigid)),
        (CardShape::Circle, cfg(CardShape::Circle, LinkKind::Elastic(spring))),
        (CardShape::Annulus, cfg(CardShape::Annulus, LinkKind::Elastic(spring))),
        (CardShape::Semicircle, cfg(CardShape::Semicircle, LinkKind::Elastic(spring))),
        (CardShape::Hexagon, cfg(CardShape::Hexagon, LinkKind::Rigid)),
        (CardShape::Octagon, cfg(CardShape::Octagon, LinkKind::Rigid)),
    ]
}

fn shape_slots(shape: CardShape, spawns: &[(CardShape, SpawnShape)]) -> Vec<SlotConfig> {
    let kind = resolved_kind(spawn_cfg(spawns, shape));
    let edge_count = match shape {
        CardShape::Rectangle => 4,
        CardShape::Hexagon => 6,
        CardShape::Octagon => 8,
        CardShape::Circle | CardShape::Annulus | CardShape::Semicircle => 0,
    };
    let polarity = |index: usize, count: usize| match index < count / 2 {
        true => SlotPolarity::Positive,
        false => SlotPolarity::Negative,
    };
    match edge_count {
        // Rim couplings on the curved shapes link as `Elastic` springs -
        // the wobbling satellite coupling. Both slots must declare the
        // same kind, so circle-to-circle docks wobble while a rim slot
        // meeting a polygon edge falls back to `Rigid`.
        0 => (0..6)
            .map(|index| SlotConfig {
                placement: SlotPlacement::Rim(smearor_commons_geometry::RotationRad::from_degrees(index as f64 * 60.0)),
                polarity: polarity(index, 6),
                kind,
            })
            .collect(),
        count => (0..count)
            .map(|index| SlotConfig {
                placement: SlotPlacement::Edge(index as u8),
                polarity: polarity(index, count),
                kind,
            })
            .collect(),
    }
}

/// The palette color the Shapes tab currently assigns `shape`.
fn shape_color(shape: CardShape, spawns: &[(CardShape, SpawnShape)]) -> Color<f64> {
    spawn_cfg(spawns, shape).color
}

/// The built-in accent palette - the initial table values.
fn default_shape_color(shape: CardShape) -> Color<f64> {
    Color::<f64>::from(match shape {
        CardShape::Rectangle => Color::<u8>::new(0x35, 0x84, 0xe4),
        CardShape::Circle => Color::<u8>::new(0x33, 0xd1, 0x7a),
        CardShape::Annulus => Color::<u8>::new(0xe6, 0x61, 0x00),
        CardShape::Hexagon => Color::<u8>::new(0xf6, 0xd3, 0x2d),
        CardShape::Octagon => Color::<u8>::new(0x91, 0x41, 0xac),
        CardShape::Semicircle => Color::<u8>::new(0x86, 0x5e, 0x3c),
    })
}

/// `color` dimmed to a rim/outline shade for silhouette drawings.
fn rim_shade(color: Color<f64>) -> Color<f64> {
    Color::<f64>::new(color.r * 0.55, color.g * 0.55, color.b * 0.55)
}

/// Draws `shape`'s silhouette into `target`: `face` fill plus a `rim`
/// stroke. Shared by the Cards-tab button swatches and the fold minis.
fn draw_shape_silhouette(target: &mut CairoTarget, shape: CardShape, face: Color<f64>, rim: Color<f64>) {
    let bounds = Rect::<Pixels>::from_size(target.size().to_f64().with_unit::<Pixels>()).inset(Pixels::new(3.0));
    match shape {
        CardShape::Circle => {
            let radius = bounds.size.x.min(bounds.size.y) / 2.0;
            let disc = Circle::new(bounds.center(), radius);
            let _ = target.fill_circle(FillCircle::new(disc, face, 1.0));
            let _ = target.stroke_circle(StrokeCircle::new(disc, rim, Pixels::new(3.0), 1.0));
        }
        CardShape::Annulus => {
            let radius = bounds.size.x.min(bounds.size.y) / 2.0;
            let ring = Annulus::new(bounds.center(), radius * 0.5, radius);
            let _ = target.fill_sector(FillSector::new(ring, Arc::FULL, face, 1.0));
            let _ = target.stroke_sector(StrokeSector::new(ring, Arc::FULL, rim, Pixels::new(3.0), 1.0));
        }
        CardShape::Semicircle => {
            // The dome inscribed in `bounds`: flat chord at the
            // bottom, half-arc sampled above.
            let dome = Semicircle::inscribed_in(&bounds);
            let polygon = Polygon::new(
                (0..=8)
                    .map(|segment| {
                        dome.center + Vec2::from_polar(dome.radius, RotationRad::new(std::f64::consts::PI + segment as f64 * std::f64::consts::PI / 8.0))
                    })
                    .collect(),
            );
            let _ = target.fill_polygon(FillPolygon::new(polygon.clone(), face, 1.0));
            let _ = target.stroke_polygon(StrokePolygon::new(polygon, rim, Pixels::new(3.0), 1.0));
        }
        CardShape::Rectangle => {
            let _ = target.fill_rect(FillRect::new(bounds, face, 1.0));
            let _ = target.stroke_rect(StrokeRect::new(bounds, rim, Pixels::new(3.0), 1.0));
        }
        _ => {
            let polygon = if matches!(shape, CardShape::Octagon) {
                Octagon::inscribed_in(&bounds, PolygonOrientation::FlatTop).to_polygon()
            } else {
                Hexagon::inscribed_in(&bounds, PolygonOrientation::FlatTop).to_polygon()
            };
            let _ = target.fill_polygon(FillPolygon::new(polygon.clone(), face, 1.0));
            let _ = target.stroke_polygon(StrokePolygon::new(polygon, rim, Pixels::new(3.0), 1.0));
        }
    }
}

/// The spawn-button icon: the shape's silhouette in `color` - rebuilt
/// whenever the Shapes tab recolors a shape.
/// Themed video glyph shared by the "Add Video Card" spawn button
/// and the folded FAB of the video cards.
fn video_icon(pixel_size: i32) -> gtk4::Image {
    let icon = gtk4::Image::from_icon_name("camera-video-symbolic");
    icon.set_pixel_size(pixel_size);
    icon
}

fn shape_icon(shape: CardShape, color: Color<f64>) -> gtk4::Widget {
    let rim = rim_shade(color);
    drawing_target(Some(Size::new(48, 48)), move |target| draw_shape_silhouette(target, shape, color, rim)).upcast()
}

/// A Cards-tab spawn button: the shape's silhouette drawn large in
/// its accent color - the label moves to the tooltip.
fn shape_button(shape: CardShape, label: &str, spawns: &[(CardShape, SpawnShape)]) -> Button {
    let button = Button::new();
    button.set_child(Some(&shape_icon(shape, shape_color(shape, spawns))));
    button.set_tooltip_text(Some(label));
    button
}

/// Wires the sim-driven card signals: `card-bumped` flashes the card
/// via the `floating-card-bumped` class for a beat, `card-settled`
/// logs the rest edge (the persistence trigger of consumers).
fn wire_sim_signals(card: &floating_board::Card) {
    card.connect_closure(
        "card-bumped",
        false,
        closure_local!(|card: floating_board::Card| {
            debug!(card = %card.id(), "card-bumped");
            card.add_css_class("floating-card-bumped");
            gtk4::glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
                card.remove_css_class("floating-card-bumped");
            });
        }),
    );
    card.connect_closure("card-settled", false, closure_local!(|card: floating_board::Card| info!(card = %card.id(), "card-settled")));
}
