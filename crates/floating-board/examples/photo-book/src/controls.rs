use crate::photo_book::ControlsHandles;
use crate::photo_book::PhotoBookConfig;
use crate::photo_book::Range;
use crate::photo_book::RotationMode;
use crate::photo_book::Scene;
use crate::photo_book::Seconds;
use crate::photo_book::config::sanitize_name;
use crate::photo_book::image_pool::image_files;
use crate::photo_book::range_slider::range_slider;
use crate::photo_book::scaled_texture::scaled_cover_texture;
use crate::photo_book::scene::DEFAULT_FPS;
use floating_board::BoundsMode;
use floating_board::Card;
use floating_board::CardAnchor;
use floating_board::CardConfig;
use floating_board::CardFoldAnimation;
use floating_board::CardId;
use floating_board::CardShape;
use floating_board::ChromeStyle;
use floating_board::DragHandle;
use gtk4::Align;
use gtk4::Button;
use gtk4::Entry;
use gtk4::FileChooserAction;
use gtk4::FlowBox;
use gtk4::FlowBoxChild;
use gtk4::Image;
use gtk4::Label;
use gtk4::Orientation;
use gtk4::Overlay;
use gtk4::Scale;
use gtk4::ScrolledWindow;
use gtk4::ToggleButton;
use gtk4::gio::File;
use gtk4::prelude::*;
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
use smearor_commons_geometry::Factor;
use smearor_commons_geometry::Hexagon;
use smearor_commons_geometry::Octagon;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Polygon;
use smearor_commons_geometry::PolygonOrientation;
use smearor_commons_geometry::Rect;
use smearor_commons_geometry::RotationRad;
use smearor_commons_geometry::Semicircle;
use smearor_commons_geometry::Size;
use smearor_commons_geometry::Vec2;
use smearor_dialog::SmearorFilePicker;
use std::cell::Cell;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;
use tracing::debug;
use tracing::warn;

/// Every spawnable card shape - the toggle row's order. The enabled
/// subset lives in the config; `Annulus` and `Semicircle` start off.
const ALL_SHAPES: [CardShape; 6] = [
    CardShape::Rectangle,
    CardShape::Circle,
    CardShape::Annulus,
    CardShape::Semicircle,
    CardShape::Hexagon,
    CardShape::Octagon,
];

/// A release after a card drag of more than this many pixels is a
/// move, not a click - the folded button must not unfold then.
const DRAG_THRESHOLD: f64 = 5.0;

/// Builds the sticky controls card - folded at start into a round
/// button - and wires every control into the scene's shared state:
/// play/stop, speed, the three dual-handle ranges, the shape toggles,
/// the config save/load row and the folder/background pickers.
pub fn build_controls_card(scene: &Scene) {
    let body = gtk4::Box::new(Orientation::Vertical, 6);
    body.set_margin_top(10);
    body.set_margin_bottom(10);
    body.set_margin_start(10);
    body.set_margin_end(10);

    // --- Play/Stop: the book runs on start -----------------------------
    let run_toggle = ToggleButton::with_label("Pause");
    run_toggle.set_tooltip_text(Some("Pause/Run the photo book patrol"));
    run_toggle.set_active(true);
    run_toggle.connect_toggled({
        let patrol = scene.patrol.clone();
        move |toggle| {
            let active = toggle.is_active();
            toggle.set_label(if active { "Pause" } else { "Play" });
            let mut patrol = patrol.borrow_mut();
            patrol.enabled = active;
            if !active {
                patrol.release_all();
            }
            debug!(enabled = active, "patrol toggled");
        }
    });

    // --- Speed: label before the slider like the range rows ------------
    let speed_row = gtk4::Box::new(Orientation::Horizontal, 6);
    let speed_label = Label::new(Some("Speed"));
    speed_label.set_width_chars(10);
    speed_label.set_xalign(0.0);
    speed_row.append(&speed_label);
    let speed_scale = Scale::with_range(Orientation::Horizontal, 0.5, 10.0, 0.25);
    speed_scale.set_hexpand(true);
    speed_scale.set_draw_value(true);
    speed_scale.set_digits(2);
    speed_scale.set_value_pos(gtk4::PositionType::Top);
    speed_scale.set_value(scene.patrol.borrow().speed.as_f64());
    speed_scale.add_mark(0.5, gtk4::PositionType::Bottom, Some("×0.5"));
    for mark in [1.0, 2.0, 5.0, 10.0] {
        speed_scale.add_mark(mark, gtk4::PositionType::Bottom, Some(&format!("×{mark}")));
    }
    speed_scale.connect_value_changed({
        let patrol = scene.patrol.clone();
        move |scale| patrol.borrow_mut().speed = Factor::new(scale.value())
    });
    speed_row.append(&speed_scale);
    body.append(&speed_row);

    // --- The dual-handle ranges -----------------------------------------
    let (count_row, count_slider) = range_slider("Photos", 2.0, 20.0, 5.0, 10.0, &[2.0, 5.0, 10.0, 15.0, 20.0]);
    count_slider.connect_changed({
        let (lower, upper) = (count_slider.lower.clone(), count_slider.upper.clone());
        let population = scene.population.clone();
        move || {
            population.borrow_mut().count = Range::new(lower.get().round() as usize, upper.get().round() as usize);
        }
    });
    body.append(&count_row);
    let card_size = scene.population.borrow().card_size;
    let (size_row, size_slider) = range_slider(
        "Size px",
        60.0,
        1200.0,
        card_size.min().as_raw(),
        card_size.max().as_raw(),
        &[120.0, 240.0, 480.0, 720.0, 960.0],
    );
    size_slider.connect_changed({
        let (lower, upper) = (size_slider.lower.clone(), size_slider.upper.clone());
        let population = scene.population.clone();
        move || population.borrow_mut().card_size = Range::new(Pixels::new(lower.get()), Pixels::new(upper.get()))
    });
    body.append(&size_row);
    let (lifetime_row, lifetime_slider) = range_slider("Lifetime s", 1.0, 120.0, 20.0, 40.0, &[1.0, 10.0, 30.0, 60.0, 120.0]);
    lifetime_slider.connect_changed({
        let (lower, upper) = (lifetime_slider.lower.clone(), lifetime_slider.upper.clone());
        let population = scene.population.clone();
        move || population.borrow_mut().lifetime = Range::new(Seconds::new(lower.get()), Seconds::new(upper.get()))
    });
    body.append(&lifetime_row);
    let (rest_row, rest_slider) = range_slider("Rest s", 0.0, 60.0, 10.0, 20.0, &[0.0, 5.0, 10.0, 20.0, 30.0, 60.0]);
    rest_slider.connect_changed({
        let (lower, upper) = (rest_slider.lower.clone(), rest_slider.upper.clone());
        let population = scene.population.clone();
        move || population.borrow_mut().rest = Range::new(Seconds::new(lower.get()), Seconds::new(upper.get()))
    });
    body.append(&rest_row);
    let (tumble, kick) = {
        let patrol = scene.patrol.borrow();
        (patrol.spin_seconds, patrol.kick_boost)
    };
    let (tumble_row, tumble_slider) = range_slider("Tumble s", 1.0, 30.0, tumble.min().as_f64(), tumble.max().as_f64(), &[1.0, 5.0, 10.0, 15.0, 20.0, 30.0]);
    tumble_slider.connect_changed({
        let (lower, upper) = (tumble_slider.lower.clone(), tumble_slider.upper.clone());
        let patrol = scene.patrol.clone();
        move || patrol.borrow_mut().spin_seconds = Range::new(Seconds::new(lower.get()), Seconds::new(upper.get()))
    });
    body.append(&tumble_row);
    let (kick_row, kick_slider) = range_slider("Kick x", 0.5, 20.0, kick.min().as_f64(), kick.max().as_f64(), &[0.5, 2.0, 5.0, 10.0, 15.0, 20.0]);
    kick_slider.connect_changed({
        let (lower, upper) = (kick_slider.lower.clone(), kick_slider.upper.clone());
        let patrol = scene.patrol.clone();
        move || patrol.borrow_mut().kick_boost = Range::new(Factor::new(lower.get()), Factor::new(upper.get()))
    });
    body.append(&kick_row);

    // --- Shape toggles: one per CardShape, at least one stays active ----
    let shape_row = gtk4::Box::new(Orientation::Horizontal, 4);
    shape_row.set_halign(Align::Center);
    // `set_active` during a config load must not trip the non-empty
    // guard - `suppress` skips the handler entirely.
    let suppress = Rc::new(Cell::new(false));
    let shape_toggles: Rc<RefCell<Vec<(CardShape, ToggleButton)>>> = Rc::new(RefCell::new(Vec::new()));
    suppress.set(true);
    for shape in ALL_SHAPES {
        let toggle = ToggleButton::new();
        toggle.set_child(Some(&shape_icon(shape)));
        toggle.set_tooltip_text(Some(&format!("{shape:?} photo cards")));
        toggle.set_active(scene.shapes.borrow().contains(&shape));
        {
            let scene_shapes = scene.shapes.clone();
            let shape_toggles = shape_toggles.clone();
            let suppress = suppress.clone();
            toggle.connect_toggled(move |button| {
                if suppress.get() {
                    return;
                }
                // At least one shape must stay active: turning off the
                // last enabled toggle re-engages it instead.
                if !button.is_active() && !shape_toggles.borrow().iter().any(|(_, toggle)| toggle.is_active()) {
                    button.set_active(true);
                    return;
                }
                *scene_shapes.borrow_mut() = shape_toggles
                    .borrow()
                    .iter()
                    .filter(|(_, toggle)| toggle.is_active())
                    .map(|(shape, _)| *shape)
                    .collect();
            });
        }
        shape_row.append(&toggle);
        shape_toggles.borrow_mut().push((shape, toggle));
    }
    suppress.set(false);
    body.append(&shape_row);

    // --- Config: name entry + Save - profiles switch in the
    // Select tab, not a Load button. The entry is created before the
    // pickers: a chosen folder autofills it with the folder name.
    let name_entry = Entry::new();
    name_entry.set_text(&scene.config.borrow().name);
    name_entry.set_placeholder_text(Some("config name"));
    name_entry.set_hexpand(true);

    // --- Folder + background pickers ------------------------------------
    let pick_row = gtk4::Box::new(Orientation::Horizontal, 4);
    let folder_button = Button::with_label("Photo folder…");
    folder_button.set_tooltip_text(Some("Choose the folder the photo pool is drawn from"));
    folder_button.connect_clicked({
        let scene = scene.clone();
        let name_entry = name_entry.clone();
        move |_| {
            let picker = SmearorFilePicker::new(FileChooserAction::SelectFolder);
            // The chooser restarts where the pool currently draws from.
            if let Some(folder) = scene.config.borrow().image_folder.as_ref().map(File::for_path) {
                picker.set_initial_folder(Some(&folder));
            }
            picker.connect_activated({
                let scene = scene.clone();
                let name_entry = name_entry.clone();
                move |picker| {
                    let Some(folder) = picker.file() else { return };
                    let Some(path) = folder.path() else { return };
                    scene.pool.borrow_mut().load(path.clone());
                    // Prefetched textures belong to the old pool.
                    scene.prefetch.borrow_mut().clear();
                    debug!(folder = ?path, images = scene.pool.borrow().images.len(), "photo pool loaded");
                    scene.config.borrow_mut().image_folder = Some(path.clone());
                    // A fresh pick names the profile after the folder's
                    // basename.
                    if let Some(folder_name) = path.file_name().and_then(|name| name.to_str()) {
                        name_entry.set_text(folder_name);
                    }
                }
            });
            scene.board.add_dialog_card(
                &picker,
                CardConfig {
                    title: Some("Photo folder".to_string()),
                    position: CardAnchor::Center,
                    chrome_style: ChromeStyle::Adwaita,
                    foldable: true,
                    ..Default::default()
                },
            );
        }
    });
    pick_row.append(&folder_button);
    let background_button = Button::with_label("Background…");
    background_button.set_tooltip_text(Some("Choose the background image under the card layer"));
    background_button.connect_clicked({
        let scene = scene.clone();
        move |_| {
            let picker = SmearorFilePicker::new(FileChooserAction::Open);
            let filter = gtk4::FileFilter::new();
            filter.set_name(Some("Images"));
            filter.add_mime_type("image/*");
            let filters = gtk4::gio::ListStore::new::<gtk4::FileFilter>();
            filters.append(&filter);
            picker.set_filters(Some(filters.upcast_ref::<gtk4::gio::ListModel>()));
            picker.set_default_filter(Some(&filter));
            // The chooser restarts next to the current background image.
            if let Some(folder) = scene.config.borrow().background.as_ref().and_then(|path| path.parent().map(File::for_path)) {
                picker.set_initial_folder(Some(&folder));
            }
            picker.connect_activated({
                let scene = scene.clone();
                move |picker| {
                    let Some(file) = picker.file() else { return };
                    let Some(path) = file.path() else { return };
                    scene.set_background(Some(&path));
                    scene.config.borrow_mut().background = Some(path);
                }
            });
            scene.board.add_dialog_card(
                &picker,
                CardConfig {
                    title: Some("Background".to_string()),
                    position: CardAnchor::Center,
                    chrome_style: ChromeStyle::Adwaita,
                    foldable: true,
                    ..Default::default()
                },
            );
        }
    });
    pick_row.append(&background_button);
    let clear_background_button = Button::from_icon_name("edit-clear-symbolic");
    clear_background_button.set_tooltip_text(Some("Remove the background image"));
    clear_background_button.connect_clicked({
        let scene = scene.clone();
        move |_| {
            scene.set_background(None);
            scene.config.borrow_mut().background = None;
        }
    });
    pick_row.append(&clear_background_button);
    body.append(&pick_row);
    let handles = ControlsHandles {
        name_entry: name_entry.clone(),
        speed_scale: speed_scale.clone(),
        count_slider: count_slider.clone(),
        size_slider: size_slider.clone(),
        lifetime_slider: lifetime_slider.clone(),
        rest_slider: rest_slider.clone(),
        tumble_slider: tumble_slider.clone(),
        kick_slider: kick_slider.clone(),
        shape_toggles: shape_toggles.clone(),
        suppress: suppress.clone(),
    };

    // --- Select tab: run toggle on top, then one picture button per
    // stored profile in a wrapping flow. The scrolled window does not
    // propagate its natural height - many profiles scroll inside the
    // card instead of growing it.
    let select_page = gtk4::Box::new(Orientation::Vertical, 6);
    select_page.set_margin_top(10);
    select_page.set_margin_bottom(10);
    select_page.set_margin_start(10);
    select_page.set_margin_end(10);
    select_page.append(&run_toggle);
    let select_grid = FlowBox::new();
    select_grid.set_homogeneous(true);
    // Both bounds pinned: the previews' natural size is the image's
    // pixel size, which would never fit two per line.
    select_grid.set_min_children_per_line(2);
    select_grid.set_max_children_per_line(2);
    select_grid.set_column_spacing(6);
    select_grid.set_row_spacing(6);
    rebuild_select_grid(&select_grid, scene, &handles);
    let select_scroll = ScrolledWindow::new();
    select_scroll.set_child(Some(&select_grid));
    select_scroll.set_propagate_natural_height(false);
    select_scroll.set_vexpand(true);
    select_page.append(&select_scroll);
    // The rotation timer fires the same switch the buttons run.
    *scene.profile_switch.borrow_mut() = {
        let scene = scene.clone();
        let handles = handles.clone();
        let grid = select_grid.clone();
        Some(Rc::new(move |name: &str| switch_profile(&scene, name, &handles, &grid)) as Rc<dyn Fn(&str)>)
    };

    let config_row = gtk4::Box::new(Orientation::Horizontal, 4);
    config_row.append(&name_entry);
    let save_button = Button::with_label("Save");
    save_button.connect_clicked({
        let scene = scene.clone();
        let name_entry = name_entry.clone();
        let select_grid = select_grid.clone();
        let handles = handles.clone();
        move |_| {
            let text = name_entry.text();
            let name = if text.trim().is_empty() { "default".to_string() } else { text.to_string() };
            let config = {
                let population = scene.population.borrow();
                let patrol = scene.patrol.borrow();
                PhotoBookConfig {
                    name: name.clone(),
                    image_folder: scene.pool.borrow().folder.clone(),
                    background: scene.background_path.borrow().clone(),
                    speed: patrol.speed,
                    tumble_seconds: patrol.spin_seconds,
                    kick_boost: patrol.kick_boost,
                    photo_count: population.count,
                    lifetime_seconds: population.lifetime,
                    rest_seconds: population.rest,
                    card_size: population.card_size,
                    shapes: scene.shapes.borrow().clone(),
                }
            };
            match config.save() {
                Ok(path) => {
                    debug!(?path, "config saved");
                    scene.config.borrow_mut().name = name.clone();
                    if let Err(error) = PhotoBookConfig::save_current_name(&name) {
                        warn!("current profile save failed: {error}");
                    }
                    rebuild_select_grid(&select_grid, &scene, &handles);
                }
                Err(error) => warn!("config save failed: {error}"),
            }
        }
    });
    config_row.append(&save_button);
    body.append(&config_row);

    // --- Rotation tab: automatic profile switching ----------------------
    let rotation_page = gtk4::Box::new(Orientation::Vertical, 6);
    rotation_page.set_margin_top(10);
    rotation_page.set_margin_bottom(10);
    rotation_page.set_margin_start(10);
    rotation_page.set_margin_end(10);
    let rotation_toggle = ToggleButton::with_label("Rotation");
    rotation_toggle.set_tooltip_text(Some("Automatically switch profiles on a timer"));
    rotation_toggle.set_active(scene.rotation.borrow().enabled);
    rotation_toggle.connect_toggled({
        let scene = scene.clone();
        move |toggle| scene.rotation.borrow_mut().set_enabled(toggle.is_active(), Instant::now())
    });
    rotation_page.append(&rotation_toggle);

    // The pick mode: a linked toggle group - exactly one is active.
    let mode_row = gtk4::Box::new(Orientation::Horizontal, 0);
    mode_row.add_css_class("linked");
    let random_button = ToggleButton::with_label("Random");
    let next_button = ToggleButton::with_label("Next");
    random_button.set_hexpand(true);
    next_button.set_hexpand(true);
    random_button.set_group(Some(&next_button));
    mode_row.append(&random_button);
    mode_row.append(&next_button);
    match scene.rotation.borrow().mode {
        RotationMode::Random => random_button.set_active(true),
        RotationMode::Next => next_button.set_active(true),
    }
    random_button.connect_toggled({
        let scene = scene.clone();
        move |toggle| {
            if toggle.is_active() {
                scene.rotation.borrow_mut().set_mode(RotationMode::Random);
            }
        }
    });
    next_button.connect_toggled({
        let scene = scene.clone();
        move |toggle| {
            if toggle.is_active() {
                scene.rotation.borrow_mut().set_mode(RotationMode::Next);
            }
        }
    });
    rotation_page.append(&mode_row);

    // The switch interval in minutes - 5 min to 24 h.
    let interval_row = gtk4::Box::new(Orientation::Horizontal, 6);
    let interval_label = Label::new(Some("Every min"));
    interval_label.set_width_chars(10);
    interval_label.set_xalign(0.0);
    interval_row.append(&interval_label);
    let interval_scale = Scale::with_range(Orientation::Horizontal, 5.0, 1440.0, 5.0);
    interval_scale.set_hexpand(true);
    interval_scale.set_draw_value(true);
    interval_scale.set_digits(0);
    interval_scale.set_value_pos(gtk4::PositionType::Top);
    interval_scale.set_value(scene.rotation.borrow().interval.as_secs_f64() / 60.0);
    for mark in [60.0, 240.0, 480.0, 720.0, 1440.0] {
        interval_scale.add_mark(mark, gtk4::PositionType::Bottom, Some(&format!("{mark:.0}m")));
    }
    interval_scale.connect_value_changed({
        let scene = scene.clone();
        move |scale| {
            scene
                .rotation
                .borrow_mut()
                .set_interval(Duration::from_secs_f64(scale.value() * 60.0), Instant::now())
        }
    });
    interval_row.append(&interval_scale);
    rotation_page.append(&interval_row);

    // --- Debug tab: display/diagnostic toggles --------------------------
    let debug_page = gtk4::Box::new(Orientation::Vertical, 6);
    debug_page.set_margin_top(10);
    debug_page.set_margin_bottom(10);
    debug_page.set_margin_start(10);
    debug_page.set_margin_end(10);
    let satellites_toggle = ToggleButton::with_label("Satellites");
    satellites_toggle.set_tooltip_text(Some("Show or hide the photo cards' satellite buttons"));
    satellites_toggle.set_active(scene.satellites_open.get());
    satellites_toggle.connect_toggled({
        let scene = scene.clone();
        move |toggle| {
            let open = toggle.is_active();
            scene.satellites_open.set(open);
            for id in scene.photos.borrow().keys() {
                let _ = scene.board.set_satellites_open(id, open);
            }
        }
    });
    debug_page.append(&satellites_toggle);
    let colliders_toggle = ToggleButton::with_label("Colliders");
    colliders_toggle.set_tooltip_text(Some(
        "Red: sim collider. Green: predicted rendered footprint. Blue: actual stack allocation - all three should coincide.",
    ));
    colliders_toggle.set_active(scene.board.debug_colliders());
    colliders_toggle.connect_toggled({
        let board = scene.board.clone();
        move |toggle| board.set_debug_colliders(toggle.is_active())
    });
    debug_page.append(&colliders_toggle);
    // FPS ceiling: retunes the scene tick and the board sim's
    // `min_frame_dt` live - the repaints quantize to the same cap.
    let fps_row = gtk4::Box::new(Orientation::Horizontal, 6);
    let fps_label = Label::new(Some("FPS"));
    fps_label.set_width_chars(10);
    fps_label.set_xalign(0.0);
    fps_row.append(&fps_label);
    let fps_scale = Scale::with_range(Orientation::Horizontal, 10.0, 120.0, 5.0);
    fps_scale.set_hexpand(true);
    fps_scale.set_draw_value(true);
    fps_scale.set_digits(0);
    fps_scale.set_value_pos(gtk4::PositionType::Top);
    fps_scale.set_value(DEFAULT_FPS);
    for mark in [15.0, 30.0, 60.0, 120.0] {
        fps_scale.add_mark(mark, gtk4::PositionType::Bottom, Some(&format!("{mark}")));
    }
    fps_scale.connect_value_changed({
        let scene = scene.clone();
        move |scale| scene.set_fps(scale.value())
    });
    fps_row.append(&fps_scale);
    debug_page.append(&fps_row);

    // The card body: a notebook - "Select" switches stored profiles,
    // "Profil" holds the book's controls, "Rotation" the automatic
    // switch, "Debug" the toggles.
    let notebook = gtk4::Notebook::new();
    notebook.append_page(&select_page, Some(&Label::new(Some("Select"))));
    notebook.append_page(&body, Some(&Label::new(Some("Profil"))));
    notebook.append_page(&rotation_page, Some(&Label::new(Some("Rotation"))));
    notebook.append_page(&debug_page, Some(&Label::new(Some("Debug"))));

    // The card: sticky, header drag, folded at start into the round
    // button.
    let controls_id = scene
        .board
        .add_card_with_id(
            "controls",
            &notebook,
            CardConfig {
                title: Some("Photo Book".to_string()),
                // The libadwaita chrome: `adw::HeaderBar` + window
                // controls instead of the builtin chrome.
                chrome_style: ChromeStyle::Adwaita,
                position: CardAnchor::TopLeft,
                sticky: true,
                foldable: true,
                folded_content: Some(folded_button().upcast::<gtk4::Widget>()),
                // Folded, the whole FAB is the drag source; unfolded,
                // the mode falls back to the header strip.
                drag_handle: DragHandle::WholeCardFolded,
                // The card morphs through a zoom dip into the FAB and
                // back - `unfold_animation` None replays it mirrored.
                fold_animation: CardFoldAnimation::Shrink,
                // The bottom-corner chrome grips: resize (end) and
                // rotate (start), plus the window close - its card
                // removal quits the app (`on_card_removed`).
                resizable: true,
                rotate_grip: true,
                closable: true,
                // The card - folded button or unfolded body, satellites
                // included - may never leave the window: a sticky card's
                // clamp bounds are the widget rect itself.
                bounds_mode: BoundsMode::Contained,
                max_width: Some(Pixels::new(420.0)),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| CardId::new("controls"));
    if let Ok(card) = scene.board.card(&controls_id) {
        card.set_folded(true);
        *scene.controls_card.borrow_mut() = Some(card);
    }

    // Session restore: re-apply the profile the last session left
    // active, before `Scene::start` begins spawning from it.
    if let Some(config) = PhotoBookConfig::load_current() {
        debug!(name = %config.name, "restoring last profile");
        apply_config(scene, &config, &handles);
    }
}

/// Applies a loaded config to the live state and the controls
/// widgets: the ranges land in the governor via the slider listeners,
/// the speed in the patrol, the shape set in the toggles and
/// folder/background in pool and picture.
fn apply_config(scene: &Scene, config: &PhotoBookConfig, handles: &ControlsHandles) {
    handles.name_entry.set_text(&config.name);
    // `set_value` fires the change listener which writes the speed.
    handles.speed_scale.set_value(config.speed.as_f64().clamp(0.5, 10.0));
    // `set` fires the slider listeners which write the governor.
    handles.count_slider.set(config.photo_count.min() as f64, config.photo_count.max() as f64);
    handles.size_slider.set(config.card_size.min().as_raw(), config.card_size.max().as_raw());
    handles
        .lifetime_slider
        .set(config.lifetime_seconds.min().as_f64(), config.lifetime_seconds.max().as_f64());
    handles.rest_slider.set(config.rest_seconds.min().as_f64(), config.rest_seconds.max().as_f64());
    handles
        .tumble_slider
        .set(config.tumble_seconds.min().as_f64(), config.tumble_seconds.max().as_f64());
    handles.kick_slider.set(config.kick_boost.min().as_f64(), config.kick_boost.max().as_f64());
    handles.suppress.set(true);
    for (shape, toggle) in handles.shape_toggles.borrow().iter() {
        toggle.set_active(config.shapes.contains(shape));
    }
    handles.suppress.set(false);
    *scene.shapes.borrow_mut() = config.shapes.clone();
    if let Some(folder) = &config.image_folder {
        scene.pool.borrow_mut().load(folder.clone());
        // Prefetched textures belong to the old pool.
        scene.prefetch.borrow_mut().clear();
    }
    scene.set_background(config.background.as_ref());
    *scene.config.borrow_mut() = config.clone();
    debug!(name = %config.name, "config applied");
}

/// The Select-tab button's preview image: the profile's background,
/// or the first photo in its folder - `None` when it has neither.
fn profile_preview(config: &PhotoBookConfig) -> Option<PathBuf> {
    if let Some(background) = &config.background {
        return Some(background.clone());
    }
    config.image_folder.as_deref().and_then(|folder| image_files(folder).into_iter().next())
}

/// Twice the 160×96 button request, so scale-2 displays stay sharp.
const PREVIEW_WIDTH: i32 = 320;
/// See `PREVIEW_WIDTH`.
const PREVIEW_HEIGHT: i32 = 192;

/// A Select-tab profile button: the profile's preview image fills it
/// (a missing-image icon is the fallback) and the profile name sits
/// centered on top - as text for the user and on the tooltip for
/// `mark_active` to find the button again.
fn profile_button(name: &str) -> Button {
    let button = Button::new();
    button.add_css_class("pb-profile");
    button.set_tooltip_text(Some(name));
    let preview = PhotoBookConfig::load(&PhotoBookConfig::file_for(name))
        .ok()
        .and_then(|config| profile_preview(&config));
    let content: gtk4::Widget = match preview {
        Some(path) => {
            // Empty picture first: a `for_filename` decode pins the
            // image's full pixel size as a texture (~100 MB for a
            // 24 MP photo) per profile button. The scaled decode lands
            // async at preview cover size instead.
            let picture = gtk4::Picture::new();
            picture.set_content_fit(gtk4::ContentFit::Cover);
            picture.set_can_shrink(true);
            picture.set_size_request(160, 96);
            gtk4::glib::MainContext::default().spawn_local({
                let picture = picture.clone();
                async move {
                    let Some(texture) = scaled_cover_texture(&path, PREVIEW_WIDTH, PREVIEW_HEIGHT).await else {
                        return;
                    };
                    picture.set_paintable(Some(&texture));
                }
            });
            picture.upcast()
        }
        None => {
            let image = Image::from_icon_name("image-missing-symbolic");
            image.set_size_request(160, 96);
            image.set_pixel_size(32);
            image.upcast()
        }
    };
    let overlay = Overlay::new();
    overlay.set_child(Some(&content));
    let name_label = Label::new(Some(name));
    name_label.set_halign(Align::Center);
    name_label.set_valign(Align::Center);
    name_label.add_css_class("pb-profile-name");
    overlay.add_overlay(&name_label);
    button.set_child(Some(&overlay));
    button
}

/// Rebuilds the Select flow: one `profile_button` per stored profile,
/// wrapped by the flow box, the active profile highlighted. Called at
/// build and after every save - a new profile appears immediately.
fn rebuild_select_grid(grid: &FlowBox, scene: &Scene, handles: &ControlsHandles) {
    while let Some(child) = grid.first_child() {
        grid.remove(&child);
    }
    let active = sanitize_name(&scene.config.borrow().name);
    for name in PhotoBookConfig::stored_names() {
        let button = profile_button(&name);
        if name == active {
            button.add_css_class("pb-active");
        }
        button.connect_clicked({
            let scene = scene.clone();
            let handles = handles.clone();
            let grid = grid.clone();
            move |_| switch_profile(&scene, &name, &handles, &grid)
        });
        grid.insert(&button, -1);
    }
}

/// Switches to the stored profile `name`: quickens the old cards'
/// expiry, applies the config, remembers it as `current` and updates
/// the Select highlight. The Select buttons and the rotation timer
/// share this path.
fn switch_profile(scene: &Scene, name: &str, handles: &ControlsHandles, grid: &FlowBox) {
    let path = PhotoBookConfig::file_for(name);
    let config = match PhotoBookConfig::load(&path) {
        Ok(config) => config,
        Err(error) => {
            warn!(?path, "config load failed: {error}");
            return;
        }
    };
    hasten_expiry(scene);
    apply_config(scene, &config, handles);
    if let Err(error) = PhotoBookConfig::save_current_name(&config.name) {
        warn!("current profile save failed: {error}");
    }
    mark_active(grid, name);
}

/// Highlights the `name` profile's Select button and clears the
/// marker off the rest - the profile name rides on the tooltip.
fn mark_active(grid: &FlowBox, name: &str) {
    let mut child = grid.first_child();
    while let Some(widget) = child {
        let next = widget.next_sibling();
        // The flow box wraps each button in a `FlowBoxChild`.
        let button = widget
            .downcast_ref::<FlowBoxChild>()
            .and_then(|wrap| wrap.child())
            .and_then(|child| child.downcast::<Button>().ok());
        if let Some(button) = button {
            if button.tooltip_text().is_some_and(|text| text == name) {
                button.add_css_class("pb-active");
            } else {
                button.remove_css_class("pb-active");
            }
        }
        child = next;
    }
}

/// Shortens the remaining lifetime of every unpinned photo card to a
/// small random delay: a profile switch should feel quick, so the old
/// profile's cards drift out one after another instead of living out
/// their drawn lifetimes. `lifetime` shortens too - a suspended
/// card's resume restarts `expires_at` from it.
fn hasten_expiry(scene: &Scene) {
    let now = Instant::now();
    for photo in scene.photos.borrow_mut().values_mut() {
        if photo.card.sticky() {
            continue;
        }
        photo.lifetime = photo.lifetime.min(Duration::from_secs_f64(gtk4::glib::random_double_range(1.0, 4.0)));
        photo.expires_at = photo.expires_at.min(now + photo.lifetime);
    }
}

/// The round button the folded controls card collapses into; a click
/// unfolds the card again.
fn folded_button() -> Button {
    let button = Button::from_icon_name("open-menu-symbolic");
    button.add_css_class("pb-round");
    button.set_tooltip_text(Some("Photo book controls"));
    // A card drag and a click share the release: where the card sat at
    // press time decides - a release after a real move must not unfold.
    let press_position = Rc::new(Cell::new(None::<(f64, f64)>));
    let click = gtk4::GestureClick::new();
    click.set_button(0);
    click.connect_pressed({
        let press_position = press_position.clone();
        let button = button.clone();
        move |_, _, _, _| {
            let position = button
                .ancestor(Card::static_type())
                .and_downcast::<Card>()
                .map(|card| (card.geometry().position.0.x, card.geometry().position.0.y));
            press_position.set(position);
        }
    });
    button.add_controller(click);
    button.connect_clicked(move |button| {
        let Some(card) = button.ancestor(Card::static_type()).and_downcast::<Card>() else {
            return;
        };
        let position = card.geometry().position.0;
        let moved = press_position
            .take()
            .is_some_and(|(x, y)| (position.x - x).hypot(position.y - y) > DRAG_THRESHOLD);
        if !moved {
            card.set_folded(false);
        }
    });
    button
}

/// `color` dimmed to a rim/outline shade for silhouette drawings.
fn rim_shade(color: Color<f64>) -> Color<f64> {
    Color::<f64>::new(color.r * 0.55, color.g * 0.55, color.b * 0.55)
}

/// The accent color of a card shape - the demo's marker palette.
fn shape_color(shape: CardShape) -> Color<f64> {
    Color::<f64>::from(match shape {
        CardShape::Rectangle => Color::<u8>::new(0x35, 0x84, 0xe4),
        CardShape::Circle => Color::<u8>::new(0x33, 0xd1, 0x7a),
        CardShape::Annulus => Color::<u8>::new(0xe6, 0x61, 0x00),
        CardShape::Hexagon => Color::<u8>::new(0xf6, 0xd3, 0x2d),
        CardShape::Octagon => Color::<u8>::new(0x91, 0x41, 0xac),
        CardShape::Semicircle => Color::<u8>::new(0x86, 0x5e, 0x3c),
    })
}

/// The shape-toggle icon: the shape's silhouette drawn in its accent
/// color. Ported from the demo's `shape_icon`.
fn shape_icon(shape: CardShape) -> gtk4::Widget {
    let color = shape_color(shape);
    let rim = rim_shade(color);
    drawing_target(Some(Size::new(40, 40)), move |target| draw_shape_silhouette(target, shape, color, rim)).upcast()
}

/// Draws `shape`'s silhouette into `target`: `face` fill plus a `rim`
/// stroke. Ported from the demo's `draw_shape_silhouette`.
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
