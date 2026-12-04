//! Pure, GTK-free domain core: card identity/geometry, board layout and
//! bounds math. Everything in this module is serializable or pure
//! value/method code and free of `gtk4` imports.

pub(crate) mod board;
pub(crate) mod card;
pub(crate) mod couple;
pub(crate) mod satellite;

pub use board::BoardError;
pub use board::BoardLayout;
pub use board::FrameStamp;
pub use board::GenerationCounter;
pub use board::GotoRotation;
pub use board::GotoTransition;
pub use board::SeatAnchor;
pub use board::SegmentCount;
pub use board::SequenceNumber;
pub use board::SimConfig;
pub use card::ANCHOR_MARGIN;
pub use card::BoundsMode;
pub use card::CardAnchor;
pub use card::CardColor;
pub use card::CardContent;
pub use card::CardFoldAnimation;
pub use card::CardFoldTiming;
pub use card::CardGeometry;
pub use card::CardId;
pub use card::CardOutline;
pub use card::CardPalette;
pub use card::CardPlacement;
pub use card::CardPosition;
pub use card::CardShape;
pub use card::ChromeElement;
pub use card::ChromePlacement;
pub use card::ChromeSlot;
pub use card::ChromeStyle;
pub use card::CircleContent;
pub use card::DomeInsets;
pub use card::DragHandle;
pub use card::FoldAxis;
pub use card::FoldPose;
pub use card::GroupContext;
pub use card::MinVisible;
pub use card::ScaleBounds;
pub use card::ScaleFactor;
pub use card::SlotCondition;
pub use card::TurnDirection;
pub use card::hexagon_content_for;
pub use card::hexagon_fill_extent;
pub use card::hexagon_fill_radius_for;
pub use card::hexagon_radius_for;
pub use card::octagon_content_for;
pub use card::octagon_fill_extent;
pub use card::octagon_fill_inradius_for;
pub use card::octagon_inradius_for;
pub use couple::CardGroup;
pub use couple::CardGroupId;
pub use couple::CoupleError;
pub use couple::CoupleGraph;
pub use couple::CoupleOps;
pub(crate) use couple::CoupleOutcome;
pub(crate) use couple::DecoupleOutcome;
pub use couple::GroupEvent;
pub use couple::Link;
pub use couple::LinkId;
pub use couple::LinkKind;
pub use couple::OpScope;
pub use couple::SlotConfig;
pub use couple::SlotIndex;
pub use couple::SlotPlacement;
pub use couple::SlotPolarity;
pub use couple::SlotRef;
pub use couple::SlotSet;
pub use couple::SnapConfig;
pub use couple::UnregisterOutcome;
pub use satellite::RadialConfig;
pub use satellite::SatelliteCollisionMode;
pub use satellite::SatelliteDistribution;
pub use satellite::SatelliteId;
pub use satellite::SatelliteItem;
pub use satellite::SatelliteKind;
pub use satellite::SatelliteLayout;
pub use satellite::SatellitePlacement;
pub use satellite::SatelliteRotationMode;
pub use satellite::collapsed_seed;
pub use satellite::resolve;

#[cfg(all(test, feature = "async-graphql"))]
mod graphql_schema_tests {
    use crate::BoardLayout;
    use async_graphql::EmptyMutation;
    use async_graphql::EmptySubscription;
    use async_graphql::Schema;

    struct Query;

    #[async_graphql::Object]
    impl Query {
        /// The board layout is the deepest aggregate - its SDL
        /// registration drags every member type along.
        async fn layout(&self) -> BoardLayout {
            BoardLayout::default()
        }

        /// The card-config-side vocabulary the layout does not
        /// reach - anchors, slot sets, satellites, tuning.
        async fn anchor(&self) -> crate::CardAnchor {
            crate::CardAnchor::Center
        }

        /// Slot configuration vocabulary.
        async fn slots(&self) -> crate::SlotSet {
            crate::SlotSet::None
        }

        /// Satellite item vocabulary (`SimpleObject` output side).
        async fn satellite(&self) -> crate::SatelliteItem {
            crate::SatelliteItem::new(crate::SatelliteId::new("pie"), smearor_commons_geometry::Vec2::new(24.0, 24.0))
        }

        /// `SlotConfig` is orphaned behind the opaque `SlotSet`
        /// scalar - resolving it pulls `SlotPlacement`/`SlotPolarity`
        /// into the schema.
        async fn slot_config(&self) -> crate::SlotConfig {
            crate::SlotConfig::new(crate::SlotPlacement::Edge(0))
        }

        /// `RadialConfig` hides behind the opaque `SatelliteLayout`
        /// scalar - resolve it directly.
        async fn radial(&self) -> crate::RadialConfig {
            crate::RadialConfig::default()
        }

        /// Opaque scalars register only when referenced - pull the
        /// satellite layout vocabulary in.
        async fn layout_mode(&self) -> crate::SatelliteLayout {
            crate::SatelliteLayout::default()
        }

        /// Opaque scalar reference for `SatelliteKind`.
        async fn kind(&self) -> crate::SatelliteKind {
            crate::SatelliteKind::Custom
        }
    }

    /// Every graphql-facing model type registers in the SDL - a
    /// scalar-less field would have failed schema build already, so
    /// name assertions suffice for the surface sweep.
    #[test]
    fn model_types_in_schema_sdl() {
        let schema = Schema::build(Query, EmptyMutation, EmptySubscription).finish();
        let sdl = schema.sdl();
        for name in [
            "BoardLayout",
            "CardPlacement",
            "CardGeometry",
            "CardGroup",
            "Link",
            "SlotRef",
            "CardId",
            "CardAnchor",
            "CardPosition",
            "SeatAnchor",
            "WorkspaceSize",
            "View",
            "LinkKind",
            "SlotPlacement",
            "SlotSet",
            "SatelliteItem",
            "SatelliteLayout",
            "SatelliteKind",
            "SlotConfig",
            "SlotPolarity",
            "RadialConfig",
            "PixelPoint",
        ] {
            assert!(sdl.contains(name), "missing {name} in schema SDL");
        }
    }
}
