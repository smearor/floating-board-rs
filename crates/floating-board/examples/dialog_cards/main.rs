//! Standalone dialog-cards demo: a `FloatingBoard` with a single
//! "Pickers" card; each button opens its smearor-dialog picker as a
//! separate non-modal board card via `FloatingBoard::add_dialog_card`
//! (`show-header` is switched off, the card's title bar replaces the
//! picker header, `activated`/`cancelled` close the card). Results
//! play back into the demo: a picked color tints the board backdrop
//! and the color button, a picked font restyles the application, and
//! file/folder picks put the chosen name on their buttons.
//!
//! Run with `cargo run --example dialog_cards` (add
//! `--features adwaita` for the Adwaita chrome).

use floating_board::CardAnchor;
use floating_board::CardColor;
use floating_board::CardConfig;
use floating_board::CardId;
use floating_board::CardPalette;
use floating_board::CardPosition;
use floating_board::ChromeStyle;
use floating_board::FloatingBoard;
use glib::UserDirectory;
use glib::home_dir;
use glib::user_special_dir;
use gtk4::Align;
use gtk4::Application;
use gtk4::ApplicationWindow;
use gtk4::Button;
use gtk4::CssProvider;
use gtk4::DrawingArea;
use gtk4::FileChooserAction;
use gtk4::Image;
use gtk4::Label;
use gtk4::Orientation;
use gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION;
use gtk4::Separator;
use gtk4::gdk::Display;
use gtk4::gio::File;
use gtk4::pango::EllipsizeMode;
use gtk4::pango::FontDescription;
use gtk4::prelude::*;
use gtk4::style_context_add_provider_for_display;
use smearor_commons_color::Color;
use smearor_commons_geometry::Pixels;
use smearor_commons_geometry::Vec2;
use smearor_dialog::SmearorColorPicker;
use smearor_dialog::SmearorFilePicker;
use smearor_dialog::SmearorFontPicker;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use tracing::debug;
use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();
    #[cfg(feature = "adwaita")]
    if let Err(error) = floating_board::adw::init() {
        panic!("libadwaita init failed: {error}");
    }
    let application = Application::new(Some("io.smearor.floating-board.dialog-cards"), Default::default());
    application.connect_activate(build_ui);
    application.run();
}

/// The card chrome every dialog card spawns with; the staggered
/// explicit position keeps successive dialogs from stacking exactly
/// on top of each other. The position is the card's *center* -
/// the band (x 600-720, y 340-460) keeps even the tallest picker
/// (file dialog) fully on the board, title bar included.
fn dialog_card_config(title: &str, spawn_index: u32) -> CardConfig {
    let offset = f64::from(spawn_index % 4) * 40.0;
    CardConfig {
        title: Some(title.to_string()),
        position: CardAnchor::Explicit(CardPosition::new(Vec2::<Pixels>::new(600.0 + offset, 340.0 + offset))),
        chrome_style: ChromeStyle::Adwaita,
        foldable: true,
        ..Default::default()
    }
}

/// A picker button: symbolic icon + label. The label is handed back
/// so the picker's result can replace it (file name, font name).
fn picker_button(icon_name: &str, text: &str) -> (Button, Label) {
    let content = gtk4::Box::new(Orientation::Horizontal, 6);
    content.set_halign(Align::Center);
    content.append(&Image::from_icon_name(icon_name));
    let label = Label::new(Some(text));
    label.set_ellipsize(EllipsizeMode::End);
    label.set_max_width_chars(18);
    content.append(&label);
    let button = Button::new();
    button.set_child(Some(&content));
    (button, label)
}

/// sRGB-ish relative luminance - picks the readable foreground for
/// the tinted color button.
fn luminance(color: &Color<f32>) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

fn build_ui(application: &Application) {
    let window = ApplicationWindow::new(application);
    window.set_title(Some("Dialog cards"));
    window.set_default_size(1280, 800);

    // Two display-wide providers the pickers restyle live:
    // `color_css` paints the board backdrop + the color button,
    // `font_css` rewrites the application font.
    let color_css = CssProvider::new();
    let font_css = CssProvider::new();
    if let Some(display) = Display::default() {
        style_context_add_provider_for_display(&display, &color_css, STYLE_PROVIDER_PRIORITY_APPLICATION);
        style_context_add_provider_for_display(&display, &font_css, STYLE_PROVIDER_PRIORITY_APPLICATION);
    }

    let content = gtk4::Box::new(Orientation::Vertical, 0);
    let filler = DrawingArea::new();
    filler.set_vexpand(true);
    filler.add_css_class("board-backdrop");
    content.append(&filler);
    let board = FloatingBoard::new(&content);

    // The pickers card carries one button per picker type plus a
    // status line reporting what the dialog cards resolved to.
    let pickers_box = gtk4::Box::new(Orientation::Vertical, 8);
    pickers_box.set_margin_top(12);
    pickers_box.set_margin_bottom(12);
    pickers_box.set_margin_start(12);
    pickers_box.set_margin_end(12);
    let status = Label::new(Some("no picker opened yet"));
    status.add_css_class("dim-label");
    status.set_wrap(true);
    status.set_max_width_chars(32);

    let spawn_index = Rc::new(Cell::new(0_u32));
    let next_spawn = {
        let spawn_index = spawn_index.clone();
        move || {
            let index = spawn_index.get();
            spawn_index.set(index + 1);
            index
        }
    };

    let (color_button, _color_label) = picker_button("color-select-symbolic", "Color…");
    color_button.add_css_class("picker-color");
    color_button.connect_clicked({
        let board = board.clone();
        let status = status.clone();
        let next_spawn = next_spawn.clone();
        move |_| {
            let picker = SmearorColorPicker::with_color(&Color::<f32>::new_rgba(0.3, 0.5, 0.9, 1.0));
            let id = board.add_dialog_card(&picker, dialog_card_config("ColorDialog", next_spawn()));
            // `rgba` mirrors the live selection - the dialog card
            // tints itself while the user picks.
            let board = board.clone();
            picker.connect_rgba_notify(move |picker| {
                if let Ok(card) = board.card(&id) {
                    let mut palette = CardPalette::new();
                    palette.insert(CardColor::Background, picker.color().into());
                    card.set_palette(&palette);
                }
            });
            picker.connect_activated({
                let status = status.clone();
                let color_css = color_css.clone();
                move |picker| {
                    let color = picker.color();
                    debug!(color = %color, "color dialog card");
                    let fg = if luminance(&color) > 0.6 { "#000" } else { "#fff" };
                    color_css.load_from_string(&format!(
                        ".board-backdrop {{ background-color: {color}; }}\nbutton.picker-color {{ background-color: {color}; color: {fg}; }}"
                    ));
                    status.set_label(&format!("Color: {color}"));
                }
            });
            picker.connect_cancelled({
                let status = status.clone();
                move |_| status.set_label("Color: cancelled")
            });
        }
    });
    pickers_box.append(&color_button);

    let (font_button, font_label) = picker_button("font-select-symbolic", "Font…");
    font_button.connect_clicked({
        let board = board.clone();
        let status = status.clone();
        let next_spawn = next_spawn.clone();
        move |_| {
            let picker = SmearorFontPicker::new(&FontDescription::from_string("Sans 11"));
            picker.connect_activated({
                let status = status.clone();
                let font_css = font_css.clone();
                let font_label = font_label.clone();
                move |picker| {
                    let font = picker.font_desc();
                    debug!(font = %font, "font dialog card");
                    // Restyle the whole application: family + size go
                    // display-wide; nodes without a size keep theirs.
                    let mut css = String::new();
                    if let Some(family) = font.family() {
                        css.push_str(&format!("* {{ font-family: \"{family}\"; }}\n"));
                    }
                    let size_pt = font.size() / gtk4::pango::SCALE;
                    if size_pt > 0 {
                        css.push_str(&format!("* {{ font-size: {size_pt}pt; }}\n"));
                    }
                    font_css.load_from_string(&css);
                    font_label.set_label(&font.to_string());
                    status.set_label(&format!("Font: {font}"));
                }
            });
            picker.connect_cancelled({
                let status = status.clone();
                move |_| status.set_label("Font: cancelled")
            });
            board.add_dialog_card(&picker, dialog_card_config("FontDialog", next_spawn()));
        }
    });
    pickers_box.append(&font_button);

    let (file_button, file_label) = picker_button("document-open-symbolic", "Open File…");
    file_button.connect_clicked({
        let board = board.clone();
        let status = status.clone();
        let next_spawn = next_spawn.clone();
        move |_| {
            let picker = SmearorFilePicker::new(FileChooserAction::Open);
            picker.set_show_count(true);
            let pictures = user_special_dir(UserDirectory::Pictures).unwrap_or_else(home_dir);
            picker.set_initial_folder(Some(&File::for_path(&pictures)));
            picker.connect_activated({
                let status = status.clone();
                let file_label = file_label.clone();
                move |picker| {
                    let names: Vec<String> = picker
                        .files()
                        .iter()
                        .map(|file| {
                            file.basename()
                                .map(|path| path.display().to_string())
                                .unwrap_or_else(|| file.parse_name().to_string())
                        })
                        .collect();
                    debug!(files = ?names, "file dialog card");
                    if let Some(first) = names.first() {
                        file_label.set_label(first);
                    }
                    status.set_label(&format!("File: {}", names.join(", ")));
                }
            });
            picker.connect_cancelled({
                let status = status.clone();
                move |_| status.set_label("File: cancelled")
            });
            board.add_dialog_card(&picker, dialog_card_config("FileDialog", next_spawn()));
        }
    });
    pickers_box.append(&file_button);

    let (folder_button, folder_label) = picker_button("folder-open-symbolic", "Select Folder…");
    // The browsed-folder memory: `current_folder` read when the card
    // closes becomes the next open's `initial_folder` - cancel
    // included. The stable `add_dialog_card_with_id` id lets a
    // re-open replace a still-open card first.
    let browsed_folder = Rc::new(RefCell::new(Option::<File>::None));
    folder_button.connect_clicked({
        let board = board.clone();
        let status = status.clone();
        let next_spawn = next_spawn.clone();
        let browsed_folder = browsed_folder.clone();
        move |_| {
            let picker = SmearorFilePicker::new(FileChooserAction::SelectFolder);
            picker.set_show_count(true);
            let start = browsed_folder.borrow().clone().or_else(|| {
                let pictures = user_special_dir(UserDirectory::Pictures).unwrap_or_else(home_dir);
                Some(File::for_path(pictures))
            });
            picker.set_initial_folder(start.as_ref());
            picker.connect_activated({
                let status = status.clone();
                let folder_label = folder_label.clone();
                let browsed_folder = browsed_folder.clone();
                move |picker| {
                    *browsed_folder.borrow_mut() = picker.current_folder();
                    let names: Vec<String> = picker
                        .files()
                        .iter()
                        .map(|file| {
                            file.basename()
                                .map(|path| path.display().to_string())
                                .unwrap_or_else(|| file.parse_name().to_string())
                        })
                        .collect();
                    debug!(folders = ?names, "folder dialog card");
                    if let Some(first) = names.first() {
                        folder_label.set_label(first);
                    }
                    status.set_label(&format!("Folder: {}", names.join(", ")));
                }
            });
            picker.connect_cancelled({
                let status = status.clone();
                let browsed_folder = browsed_folder.clone();
                move |picker| {
                    *browsed_folder.borrow_mut() = picker.current_folder();
                    status.set_label("Folder: cancelled")
                }
            });
            let _ = board.remove_card(&CardId::new("folder-dialog"));
            if let Err(error) = board.add_dialog_card_with_id("folder-dialog", &picker, dialog_card_config("FolderDialog", next_spawn())) {
                status.set_label(&format!("FolderDialog: {error}"));
            }
        }
    });
    pickers_box.append(&folder_button);

    pickers_box.append(&Separator::new(Orientation::Horizontal));
    pickers_box.append(&status);

    board.add_card(
        &pickers_box,
        CardConfig {
            title: Some("Pickers".to_string()),
            position: CardAnchor::CenterLeft,
            chrome_style: ChromeStyle::Adwaita,
            closable: false,
            foldable: true,
            ..Default::default()
        },
    );

    window.set_child(Some(&board));
    window.present();
}
