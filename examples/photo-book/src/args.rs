use clap::Parser;
use smearor_commons_layer::SmearorLayer;

/// Command-line arguments of the photo-book example.
///
/// Parsed before `Application::run` sees `argv` (GApplication
/// rejects unknown arguments), the same wiring the demo uses.
#[derive(Parser)]
#[command(version, about = "Physics-driven photo book")]
pub struct PhotoBookArgs {
    /// Run as a full-surface layer-shell surface on this layer instead
    /// of a regular window: background, bottom, top or overlay.
    ///
    /// `FromStr` is pinned explicitly - the auto-inferred parser would
    /// prefer `SmearorLayer`'s lenient `From<&str>` and silently fall
    /// back to `Top` on typos.
    #[arg(long, value_name = "LAYER", value_parser = |s: &str| s.parse::<SmearorLayer>())]
    pub layer: Option<SmearorLayer>,

    /// Transparent mode: the background picture is not rendered and
    /// input falls through to whatever sits below wherever no card
    /// (or satellite) claims it.
    #[arg(long)]
    pub transparent: bool,
}
