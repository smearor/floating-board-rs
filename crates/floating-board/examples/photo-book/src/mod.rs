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
pub mod prefetch;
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
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Application entry point: tracing, the GTK application object and the
/// activation handler building the scene, the controls card and the
/// tick driver.
pub fn run() {
    // Console logs follow RUST_LOG; the chrome trace always captures
    // debug spans - open /tmp/photo-book-trace.json in
    // chrome://tracing or Perfetto.
    let (chrome_layer, chrome_guard) = tracing_chrome::ChromeLayerBuilder::new()
        .file("/tmp/photo-book-trace.json")
        .include_args(true)
        .build();
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_filter(EnvFilter::from_default_env()))
        .with(chrome_layer.with_filter(tracing::level_filters::LevelFilter::DEBUG))
        .init();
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
        // `PHOTO_BOOK_QUIT_AFTER=<secs>` exits gracefully - needed so
        // profiling runs return through `run_with_args` and the chrome
        // trace guard can flush (a killed process never flushes).
        if let Ok(secs) = std::env::var("PHOTO_BOOK_QUIT_AFTER").map(|value| value.parse::<u32>())
            && let Ok(secs) = secs
        {
            let application = application.clone();
            gtk4::glib::timeout_add_seconds_local_once(secs, move || application.quit());
        }
    });
    // `run` would feed the raw argv to GApplication, which rejects
    // unknown arguments - clap already consumed them, so GTK sees
    // just the program name.
    let program = std::env::args().next().unwrap_or_default();
    application.run_with_args(&[program]);
    // The guard lives for the whole `run_with_args` - dropping it
    // flushes the trace file on exit.
    drop(chrome_guard);
}
