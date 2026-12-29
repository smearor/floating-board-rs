//! # floating-board
//!
//! A GTK4 widget that renders freely movable, rotatable and scalable cards on
//! top of an application's content - designed for table-top multitouch surfaces
//! where there is no "up" or "down".
//!
//! ## Layers
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │ Consumer application                                            │
//! ├─────────────────────────────────────────────────────────────────┤
//! │ widget/   - thin GTK glue (gestures, layout, transforms)         │
//! ├─────────────────────────────────────────────────────────────────┤
//! │ domain/   - pure Rust: newtypes, geometry math, layout serde     │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Quick start
//!
//! ```rust,no_run
//! use floating_board::CardAnchor;
//! use floating_board::CardConfig;
//! use floating_board::FloatingBoard;
//!
//! # fn build(content: &gtk4::Widget, controls: &gtk4::Widget) {
//! let board = FloatingBoard::new(content);
//! let id = board.add_card(
//!     controls,
//!     CardConfig {
//!         title: Some("Controls".into()),
//!         position: CardAnchor::BottomCenter,
//!         ..Default::default()
//!     },
//! );
//! let layout = board.layout_snapshot();
//! board.restore_layout(&layout);
//! # let _ = id;
//! # }
//! ```

/// Re-exported pure domain core (`floating-board-model`).
pub use floating_board_model as domain;
#[cfg(feature = "translucency-adapter")]
mod backend_state;
#[cfg(feature = "translucency-adapter")]
mod board_surface_backend;
mod card_rotation_backend;
#[cfg(test)]
mod gtk_test;
mod view_rotation_backend;
pub mod widget;

mod l10n;
mod labels;

/// libadwaita, re-exported for consumers of `ChromeStyle::Adwaita` so
/// they can call `adw::init()` without depending on the exact
/// libadwaita version this crate builds against.
#[cfg(feature = "adwaita")]
pub use libadwaita as adw;

#[cfg(feature = "translucency-adapter")]
pub use board_surface_backend::BoardSurfaceBackend;
pub use card_rotation_backend::CardRotationBackend;
pub use domain::BoardError;
pub use domain::BoardLayout;
pub use domain::BoundsMode;
pub use domain::CardAnchor;
pub use domain::CardColor;
pub use domain::CardContent;
pub use domain::CardFoldAnimation;
pub use domain::CardFoldTiming;
pub use domain::CardGeometry;
pub use domain::CardGroup;
pub use domain::CardGroupId;
pub use domain::CardId;
pub use domain::CardPalette;
pub use domain::CardPlacement;
pub use domain::CardPosition;
pub use domain::CardShape;
pub use domain::ChromeElement;
pub use domain::ChromePlacement;
pub use domain::ChromeSlot;
pub use domain::ChromeStyle;
pub use domain::CircleContent;
pub use domain::CoupleError;
pub use domain::CoupleOps;
pub use domain::DragHandle;
pub use domain::GotoRotation;
pub use domain::GotoTransition;
pub use domain::GroupEvent;
pub use domain::Link;
pub use domain::LinkId;
pub use domain::LinkKind;
pub use domain::MinVisible;
pub use domain::OpScope;
pub use domain::RadialConfig;
pub use domain::SatelliteCollisionMode;
pub use domain::SatelliteDistribution;
pub use domain::SatelliteId;
pub use domain::SatelliteItem;
pub use domain::SatelliteKind;
pub use domain::SatelliteLayout;
pub use domain::SatellitePlacement;
pub use domain::SatelliteRotationMode;
pub use domain::ScaleBounds;
pub use domain::ScaleFactor;
pub use domain::SeatAnchor;
pub use domain::SequenceNumber;
pub use domain::SimConfig;
pub use domain::SlotConfig;
pub use domain::SlotIndex;
pub use domain::SlotPlacement;
pub use domain::SlotPolarity;
pub use domain::SlotRef;
pub use domain::SlotSet;
pub use domain::SnapConfig;
pub use domain::TurnDirection;
pub use smearor_rotation_model::AllowedRotations;
pub use view_rotation_backend::ViewRotationBackend;
pub use widget::Card;
pub use widget::CardAlignment;
pub use widget::CardCloseAction;
pub use widget::CardConfig;
pub use widget::CardSatellites;
pub use widget::FloatingBoard;
pub use widget::SatelliteConfig;
pub use widget::ScalingWidget;
