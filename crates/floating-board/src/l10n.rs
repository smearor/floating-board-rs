//! `L10n` - the crate's few user-facing strings, localized through
//! Fluent (English and German). all card content is owned by the consumer and is not localized here.

smearor_commons_i18n::l10n_catalog! {
    ("en", include_str!("../i18n/en/main.ftl")),
    ("de", include_str!("../i18n/de/main.ftl")),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_message_resolves() {
        let message = l10n().message("card-close");
        assert!(!message.is_empty());
        assert_ne!(message, "card-close");
    }

    #[test]
    fn unknown_message_falls_back_to_id() {
        assert_eq!(l10n().message("no-such-message"), "no-such-message");
    }
}
