use crate::domain::CardGroup;
use crate::domain::CardPlacement;
use crate::domain::Link;
use crate::domain::SeatAnchor;
use smearor_commons_geometry::Pixels;
use smearor_commons_layout::View;
use smearor_commons_layout::WorkspaceSize;

/// Serializable snapshot of every card's geometry on the board.
///
/// Persistence is consumer-side: `FloatingBoard::layout_snapshot` produces this
/// value and `FloatingBoard::restore_layout` consumes it; the application
/// decides where and in which format it is stored (e.g. `gui-cards.toml`).
/// `version` is reserved for future migrations.
///
/// Card positions are workspace coordinates. `workspace`, `view` and
/// `seat_anchor` were added to the format later and default for older
/// files (`serde(default)`): `FollowWidget` plus the default view,
/// which is exactly the pre-workspace behavior, plus view-anchored
/// seats.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BoardLayout {
    /// Layout format version; currently `1`.
    pub version: u8,
    /// Extent mode of the virtual workspace (`FollowWidget` default).
    #[cfg_attr(feature = "serde", serde(default))]
    pub workspace: WorkspaceSize<Pixels>,
    /// The configured camera; `None` resolves to the default view
    /// covering the workspace extent.
    #[cfg_attr(feature = "serde", serde(default))]
    pub view: Option<View<Pixels>>,
    /// Where pass-to-seat operations anchor seat edges (`View`
    /// default - the screen edge where the users sit).
    #[cfg_attr(feature = "serde", serde(default))]
    pub seat_anchor: SeatAnchor,
    /// Per-card placements in stable (id-sorted) order.
    pub cards: Vec<CardPlacement>,
    /// Couple links between cards, in stable (id-sorted) order.
    /// Restored after the placements - a link whose slots are already
    /// occupied fails soft (logged, skipped), never a panic.
    #[cfg_attr(feature = "serde", serde(default))]
    pub links: Vec<Link>,
    /// Couple groups, carried so `locked`/`master` survive a restore;
    /// membership is implied by the links and recomputed.
    #[cfg_attr(feature = "serde", serde(default))]
    pub groups: Vec<CardGroup>,
}

/// Current layout format version.
pub const LAYOUT_VERSION: u8 = 1;

impl BoardLayout {
    /// Creates an empty layout at the current version.
    pub fn empty() -> Self {
        Self {
            version: LAYOUT_VERSION,
            workspace: WorkspaceSize::default(),
            view: None,
            seat_anchor: SeatAnchor::default(),
            cards: Vec::new(),
            links: Vec::new(),
            groups: Vec::new(),
        }
    }

    /// Creates a layout from placements at the current version.
    pub fn new(cards: Vec<CardPlacement>) -> Self {
        Self {
            version: LAYOUT_VERSION,
            workspace: WorkspaceSize::default(),
            view: None,
            seat_anchor: SeatAnchor::default(),
            cards,
            links: Vec::new(),
            groups: Vec::new(),
        }
    }

    /// Returns whether the layout contains no cards.
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Number of card placements in the layout.
    pub fn len(&self) -> usize {
        self.cards.len()
    }
}

impl Default for BoardLayout {
    fn default() -> Self {
        Self::empty()
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;
    use crate::domain::CardGeometry;
    use crate::domain::CardId;
    use crate::domain::CardPosition;
    use crate::domain::ScaleFactor;
    use smearor_commons_geometry::Rotation;
    use smearor_commons_geometry::Vec2;

    #[test]
    fn layout_toml_roundtrip_matches_concept_format() {
        let source = r#"
version = 1

[[cards]]
id = "controls"
position = [480.0, 660.0]
rotation = 180.0
scale = 1.0
"#;
        let layout: BoardLayout = toml::from_str(source).unwrap();
        assert_eq!(layout.version, 1);
        assert_eq!(layout.len(), 1);
        let placement = &layout.cards[0];
        assert_eq!(placement.id, CardId::new("controls"));
        assert_eq!(placement.geometry.position, CardPosition::from(Vec2::new(480.0, 660.0)));
        assert_eq!(placement.geometry.rotation.degrees(), 180.0);
        assert_eq!(placement.geometry.scale, ScaleFactor::new(1.0));

        let serialized = toml::to_string_pretty(&layout).unwrap();
        let reparsed: BoardLayout = toml::from_str(&serialized).unwrap();
        assert_eq!(reparsed.len(), layout.len());
        assert_eq!(reparsed.cards[0].geometry.rotation.degrees(), 180.0);
    }

    /// Layouts saved before the workspace/view fields existed parse
    /// with the pre-workspace defaults (`FollowWidget`, default view).
    #[test]
    fn legacy_layout_without_workspace_defaults() {
        let source = r#"
version = 1

[[cards]]
id = "controls"
position = [480.0, 660.0]
rotation = 180.0
scale = 1.0
"#;
        let layout: BoardLayout = toml::from_str(source).unwrap();
        assert_eq!(layout.workspace, smearor_commons_layout::WorkspaceSize::FollowWidget);
        assert_eq!(layout.view, None);
        assert_eq!(layout.seat_anchor, SeatAnchor::View);
    }

    /// A stored view round-trips through TOML.
    #[test]
    fn layout_view_roundtrip() {
        let mut layout = BoardLayout::empty();
        layout.view = Some(smearor_commons_layout::View::covering(smearor_commons_geometry::Rect::new(
            Vec2::new(10.0, 20.0),
            Vec2::new(300.0, 200.0),
        )));
        let parsed: BoardLayout = toml::from_str(&toml::to_string_pretty(&layout).unwrap()).unwrap();
        assert_eq!(parsed.view, layout.view);
    }

    #[test]
    fn layout_json_roundtrip() {
        let layout = BoardLayout::new(vec![CardPlacement::new(
            CardId::new("a"),
            CardGeometry {
                position: CardPosition::from(Vec2::new(1.0, 2.0)),
                rotation: Rotation::from_degrees(90.0),
                scale: ScaleFactor::new(1.5),
            },
            true,
        )]);
        let parsed: BoardLayout = serde_json::from_str(&serde_json::to_string(&layout).unwrap()).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed.cards[0].geometry.scale, ScaleFactor::new(1.5));
    }
}
