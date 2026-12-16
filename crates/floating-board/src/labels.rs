//! `Labels` - every i18n key used in the UI, as typed variants
//! resolving through `HasL10nKey`.

smearor_commons_i18n::l10n_keys! {
    /// The i18n message keys of the card/board chrome strings
    /// (see `i18n/en/main.ftl`).
    pub(crate) enum Labels {
        CardClose = "card-close",
        CardFold = "card-fold",
        CardHandle = "card-handle",
        CardNextSeat = "card-next-seat",
        CardPreviousSeat = "card-previous-seat",
        CardResize = "card-resize",
        CardRotate = "card-rotate",
        CardRotateClockwise = "card-rotate-clockwise",
        CardRotateCounterClockwise = "card-rotate-counter-clockwise",
        CardUnfold = "card-unfold",
        CardUntitled = "card-untitled",
        ViewReset = "view-reset",
        ViewZoomIn = "view-zoom-in",
        ViewZoomOut = "view-zoom-out",
    }
}
