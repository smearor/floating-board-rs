/// How the automatic profile rotation picks the next profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationMode {
    /// A random stored profile - the current one is never re-picked
    /// while others exist.
    Random,
    /// The next stored profile in `stored_names` order, wrapping to
    /// the first after the last.
    Next,
}
