//! `RotationBackend` over a single board card: `io.smearor.Rotation1`
//! maps onto `Card::rotation`/`set_rotation_with_animation`.

use crate::FloatingBoard;
use crate::domain::CardId;
use glib::WeakRef;
use glib::prelude::*;
use smearor_commons_geometry::Rotation;
use smearor_commons_geometry::RotationRad;
use smearor_rotation_model::RotationCapabilities;
use smearor_wrot_rotation::RotationBackend;
use smearor_wrot_rotation::WatchCallback;
use smearor_wrot_rotation::property_name;
use std::fmt::Debug;
use std::fmt::Formatter;

/// `io.smearor.Rotation1` semantics on one card: `Rotation` reads and
/// animates the card's rotation. `caps = ROTATION` - a card has no
/// gesture/animation-parameter surface of its own (`RotateBy` works
/// through `set_rotation(current + delta)`), so the filtered XML
/// declares just `Rotation`, `SetRotation`/`GetRotation`, `RotateBy`,
/// `RotationChanged` and the always-declared `SupportedProperties`.
///
/// The board is held weakly: removal or teardown makes every accessor
/// fall back to the trait default instead of reading a stale card.
pub struct CardRotationBackend {
    /// The board owning the card (`WeakRef`).
    board: WeakRef<FloatingBoard>,
    /// Which card this backend drives.
    card_id: CardId,
}

impl Debug for CardRotationBackend {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardRotationBackend").field("card_id", &self.card_id).finish()
    }
}

impl CardRotationBackend {
    /// A backend bound to `card_id` on `board`.
    pub fn new(board: &FloatingBoard, card_id: &CardId) -> Self {
        Self {
            board: board.downgrade(),
            card_id: card_id.clone(),
        }
    }
}

impl RotationBackend for CardRotationBackend {
    fn rotation(&self) -> RotationRad {
        self.board
            .upgrade()
            .and_then(|board| board.card(&self.card_id).ok())
            .map(|card| card.rotation().to_rotation_rad())
            .unwrap_or(RotationRad::ZERO)
    }

    /// Contract writes run the animated board path: the model
    /// `rotation` lands on the target immediately - a `Get`/`GetAll`
    /// right after `Set` reads the target back and `card-rotated`
    /// fires once - while the rendered pose tweens into it as a pure
    /// render excursion (the model write-back is suppressed for the
    /// duration), so no in-flight frames ever reach the property.
    fn set_rotation(&self, rotation: RotationRad) {
        if let Some(card) = self.board.upgrade().and_then(|board| board.card(&self.card_id).ok()) {
            card.set_rotation_with_animation(Rotation::from(rotation));
        }
    }

    fn capabilities(&self) -> RotationCapabilities {
        RotationCapabilities::ROTATION
    }

    /// `card-rotated` carries every rotation change - gesture and
    /// programmatic alike; the callback fires `rotation`, and the
    /// handler disconnects when the returned closure runs.
    fn watch(&self, callback: WatchCallback) -> Option<Box<dyn FnOnce()>> {
        let card = self.board.upgrade()?.card(&self.card_id).ok()?;
        let handler = card.connect_card_rotated(move |_| callback(property_name::ROTATION));
        Some(Box::new(move || card.disconnect(handler)))
    }
}

#[cfg(test)]
mod tests {
    use super::CardRotationBackend;
    use crate::FloatingBoard;
    use crate::gtk_test::gtk_test;
    use crate::widget::CardConfig;
    use gtk4::Label;
    use smearor_commons_geometry::RotationRad;
    use smearor_rotation_model::RotationCapabilities;
    use smearor_wrot_rotation::RotationBackend;
    use smearor_wrot_rotation::property_name;
    use std::cell::Cell;
    use std::rc::Rc;

    /// `Rotation` reads and writes the card's rotation; `card-rotated`
    /// feeds `watch`; a removed card falls back to the trait default.
    #[test]
    fn card_backend_drives_the_card_rotation() {
        gtk_test(|| {
            let board = FloatingBoard::new(&Label::new(None));
            let id = board.add_card(&Label::new(None), CardConfig::default());
            let backend = CardRotationBackend::new(&board, &id);

            assert_eq!(backend.capabilities(), RotationCapabilities::ROTATION);
            assert_eq!(backend.rotation(), RotationRad::ZERO);

            backend.set_rotation(RotationRad::QUARTER_TURN);
            let card = board.card(&id).expect("card");
            assert_eq!(card.rotation().to_rotation_rad(), RotationRad::QUARTER_TURN);

            // `watch` fires `rotation` on card-rotated and disarms via
            // the returned closure.
            let seen = Rc::new(Cell::new(0_u8));
            let check = seen.clone();
            let unwatch = backend
                .watch(Box::new(move |name| {
                    assert_eq!(name, property_name::ROTATION);
                    check.set(check.get() + 1);
                }))
                .expect("watch arms");
            backend.set_rotation(RotationRad::HALF_TURN);
            assert_eq!(seen.get(), 1);
            unwatch();
            backend.set_rotation(RotationRad::ZERO);
            assert_eq!(seen.get(), 1);
        });
    }
}
