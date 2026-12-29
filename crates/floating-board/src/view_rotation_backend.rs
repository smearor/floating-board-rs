//! `RotationBackend` over the board camera: `io.smearor.Rotation1`
//! maps onto `FloatingBoard::view`/`set_view` and the view-gesture flag.

use crate::FloatingBoard;
use glib::WeakRef;
use glib::prelude::*;
use smearor_commons_geometry::RotationRad;
use smearor_commons_layout::View;
use smearor_rotation_model::RotationCapabilities;
use smearor_wrot_rotation::RotationBackend;
use smearor_wrot_rotation::WatchCallback;
use smearor_wrot_rotation::property_name;
use std::fmt::Debug;
use std::fmt::Formatter;

/// `io.smearor.Rotation1` semantics on the board's camera view:
/// `Rotation` is `view.rotation` (writes pin an explicit view through
/// `set_view`), `GestureRotation` is the empty-space
/// `view_gestures` flag. `caps = ROTATION | GESTURE_ROTATION` - the
/// filtered XML drops every card-level member (`Fill`, animation
/// parameters, `InputRegion`), keeping `Rotation`/`GestureRotation`
/// and their accessors plus `RotateBy`, `RotationChanged` and the
/// always-declared `SupportedProperties`.
///
/// The board is held weakly: teardown makes every accessor fall back
/// to the trait default.
pub struct ViewRotationBackend {
    /// The board whose view this backend drives (`WeakRef`).
    board: WeakRef<FloatingBoard>,
}

impl Debug for ViewRotationBackend {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewRotationBackend").finish()
    }
}

impl ViewRotationBackend {
    /// A backend bound to `board`'s camera.
    pub fn new(board: &FloatingBoard) -> Self {
        Self { board: board.downgrade() }
    }
}

impl RotationBackend for ViewRotationBackend {
    fn rotation(&self) -> RotationRad {
        self.board.upgrade().map(|board| board.view().rotation).unwrap_or(RotationRad::ZERO)
    }

    /// Echoed writes must no-op: the report/forward loop
    /// (`PropertiesChanged` -> report -> forwarded `Set`) stays closed
    /// only when an unchanged value produces no signal - `set_view`
    /// and `set_view_gestures` emit `view-changed` unconditionally.
    fn set_rotation(&self, rotation: RotationRad) {
        if let Some(board) = self.board.upgrade()
            && board.view().rotation.signed_delta_to(rotation).abs() > RotationRad::from_degrees(0.0001)
        {
            board.set_view(View { rotation, ..board.view() });
        }
    }

    fn gesture_rotation(&self) -> bool {
        self.board.upgrade().is_some_and(|board| board.view_gestures())
    }

    fn set_gesture_rotation(&self, enabled: bool) {
        if let Some(board) = self.board.upgrade()
            && board.view_gestures() != enabled
        {
            board.set_view_gestures(enabled);
        }
    }

    fn capabilities(&self) -> RotationCapabilities {
        RotationCapabilities::ROTATION.union(RotationCapabilities::GESTURE_ROTATION)
    }

    /// `view-changed` covers camera and gesture-flag changes; the
    /// callback fires both pspecs (the forwarding re-reads the values,
    /// so an unchanged property costs nothing beyond the debounced
    /// signal). The handler disconnects when the returned closure runs.
    fn watch(&self, callback: WatchCallback) -> Option<Box<dyn FnOnce()>> {
        let board = self.board.upgrade()?;
        let handler = board.connect_view_changed(move |_| {
            callback(property_name::ROTATION);
            callback(property_name::GESTURE_ROTATION_ENABLED);
        });
        Some(Box::new(move || board.disconnect(handler)))
    }
}

#[cfg(test)]
mod tests {
    use super::ViewRotationBackend;
    use crate::FloatingBoard;
    use crate::gtk_test::gtk_test;
    use gtk4::Label;
    use smearor_commons_geometry::RotationRad;
    use smearor_commons_geometry::Vec2;
    use smearor_rotation_model::RotationCapabilities;
    use smearor_wrot_rotation::RotationBackend;
    use smearor_wrot_rotation::property_name;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// `Rotation` pins the camera's rotation via `set_view`,
    /// `GestureRotation` toggles `view_gestures`, and `view-changed`
    /// feeds `watch` for both.
    #[test]
    fn view_backend_drives_the_camera_and_gesture_flag() {
        gtk_test(|| {
            let board = FloatingBoard::new(&Label::new(None));
            let backend = ViewRotationBackend::new(&board);

            assert_eq!(backend.capabilities(), RotationCapabilities::ROTATION.union(RotationCapabilities::GESTURE_ROTATION));
            assert_eq!(backend.rotation(), RotationRad::ZERO);
            assert!(!backend.gesture_rotation());

            backend.set_rotation(RotationRad::HALF_TURN);
            assert_eq!(board.view().rotation, RotationRad::HALF_TURN);

            backend.set_gesture_rotation(true);
            assert!(board.view_gestures());

            // `watch` sees both properties on `view-changed`.
            let names = Rc::new(RefCell::new(Vec::new()));
            let record = names.clone();
            let _unwatch = backend.watch(Box::new(move |name| record.borrow_mut().push(name))).expect("watch arms");

            // Echoed writes no-op - the report/forward loop stays
            // closed (no `view-changed` on an unchanged value).
            backend.set_rotation(RotationRad::HALF_TURN);
            backend.set_gesture_rotation(true);
            assert!(names.borrow().is_empty());

            board.rotate_view(Vec2::ZERO, RotationRad::QUARTER_TURN);
            assert_eq!(names.borrow().as_slice(), &[property_name::ROTATION, property_name::GESTURE_ROTATION_ENABLED]);
            assert_eq!(backend.rotation(), RotationRad::QUARTER_TURN + RotationRad::HALF_TURN);
        });
    }
}
