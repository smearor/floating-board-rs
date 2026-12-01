//! The photo-book example: module declarations and re-exports for a
//! clean API - every type is importable as `photo_book::Type`.

pub mod args;
pub mod config;
pub mod controls;
pub mod controls_handles;
pub mod frame_color;
pub mod frame_style;
pub mod image_pool;
pub mod patrol;
pub mod patrol_run;
pub mod photo_card;
pub mod population;
pub mod range;
pub mod range_slider;
pub mod rotation;
pub mod rotation_mode;
pub mod scaled_texture;
pub mod scene;
pub mod seconds;

pub use args::PhotoBookArgs;
pub use config::PhotoBookConfig;
pub use controls_handles::ControlsHandles;
pub use frame_color::FrameColor;
pub use frame_style::FrameStyle;
pub use image_pool::ImagePool;
pub use patrol::Patrol;
pub use patrol_run::PatrolRun;
pub use photo_card::PhotoCard;
pub use population::Population;
pub use range::Range;
pub use range_slider::RangeSlider;
pub use rotation::ProfileRotation;
pub use rotation_mode::RotationMode;
pub use scene::Scene;
pub use seconds::Seconds;

use clap::Parser;
use gtk4::prelude::*;
use tracing::warn;
use tracing_subscriber::EnvFilter;

/// Application entry point: tracing, the GTK application object and the
/// activation handler building the scene, the controls card and the
/// tick driver.
pub fn run() {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env()).init();
    let args = PhotoBookArgs::parse();
    // libadwaita must be initialized before the controls card's
    // `ChromeStyle::Adwaita` builds its `adw::HeaderBar` chrome.
    if let Err(error) = floating_board::adw::init() {
        warn!(%error, "libadwaita init failed - adwaita chrome falls back");
    }
    let application = gtk4::Application::new(Some("io.smearor.floating-board.photo-book"), Default::default());
    application.connect_activate(move |application| {
        let scene = Scene::build(application, &args);
        controls::build_controls_card(&scene);
        scene.start();
    });
    // `run` would feed the raw argv to GApplication, which rejects
    // unknown arguments - clap already consumed them, so GTK sees
    // just the program name.
    let program = std::env::args().next().unwrap_or_default();
    application.run_with_args(&[program]);
}
