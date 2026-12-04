//! The photo-book frame palette: named color slots for the picture
//! frame bands - the gold/wood/slate tones come in curated
//! highlight/base/dark steps so a band triple reads as one material.

use smearor_commons_color::Color;
use smearor_commons_color::StaticPalette;
use smearor_commons_color::palette_definition;
use smearor_commons_color::static_palette;

palette_definition! {
    /// The frame band's named colors.
    pub enum FrameColor {
        /// The near-black hairline of the `Thin` frame.
        Black => "black",
        /// The warm white of the Polaroid mat.
        White => "white",
        /// The faint gray mat separator hairline.
        Hairline => "hairline",
        /// The warm mid wood tone.
        Wood => "wood",
        /// The dark inner edge of the wood frame.
        WoodDark => "wood-dark",
        /// The slim dark line of the museum frame.
        FrameDark => "frame-dark",
        /// The warm ivory of the museum mat.
        Ivory => "ivory",
        /// The mid gold leaf tone.
        Gold => "gold",
        /// The dark gold shadow of the inner edge.
        GoldDark => "gold-dark",
        /// The bright gold lip highlight.
        GoldLight => "gold-light",
        /// The dark slate frame body.
        Slate => "slate",
        /// The light slate inner line.
        SlateLight => "slate-light"
    }
}

/// The sRGB values of the [`FrameColor`] slots.
static FRAME_PALETTE: StaticPalette<FrameColor, f64> = static_palette! {
    FrameColor::Black => Color::<f64>::new(0.08, 0.08, 0.08),
    FrameColor::White => Color::<f64>::new(0.99, 0.99, 0.97),
    FrameColor::Hairline => Color::<f64>::new(0.72, 0.71, 0.66),
    FrameColor::Wood => Color::<f64>::new(0.42, 0.29, 0.18),
    FrameColor::WoodDark => Color::<f64>::new(0.31, 0.20, 0.13),
    FrameColor::FrameDark => Color::<f64>::new(0.13, 0.14, 0.16),
    FrameColor::Ivory => Color::<f64>::new(0.95, 0.94, 0.90),
    FrameColor::Gold => Color::<f64>::new(0.78, 0.64, 0.24),
    FrameColor::GoldDark => Color::<f64>::new(0.54, 0.43, 0.11),
    FrameColor::GoldLight => Color::<f64>::new(0.94, 0.85, 0.55),
    FrameColor::Slate => Color::<f64>::new(0.18, 0.20, 0.25),
    FrameColor::SlateLight => Color::<f64>::new(0.30, 0.34, 0.42),
};

/// The color registered under `slot` in the frame palette - black on
/// a miss, unreachable while the definition stays complete.
pub(super) fn frame_color(slot: FrameColor) -> Color<f64> {
    FRAME_PALETTE.get_or(&slot, Color::<f64>::BLACK)
}
