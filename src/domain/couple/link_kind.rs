/// The degrees of freedom a [`Link`](crate::domain::Link) leaves between the
/// coupled cards.
///
/// `Rigid` is the only kind with a uniquely determined target pose - the
/// reason it is the default and currently the only supported kind. `Hinge`,
/// `Elastic`, `Stack` and `Slide` are planned constraint kinds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "kebab-case"))]
pub enum LinkKind {
    /// Slot positions coincide and normals stand antiparallel - the cards
    /// hold a fixed relative pose.
    #[default]
    Rigid,
}
