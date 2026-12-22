//! The app's pick, drawn from `packaging/icon-source/logo.svg` at twice the size it shows at.

use std::sync::LazyLock;

use rune::image::png_rgba_bytes;
use rune::{El, Pixels};

/// The logo beside the app's name in the top bar.
pub fn small_logo() -> El {
    static PIXELS: LazyLock<Pixels> =
        LazyLock::new(|| decoded(include_bytes!("../../assets/logo.png")));
    logo(&PIXELS, 26.0)
}

/// The logo in the About box.
pub fn large_logo() -> El {
    static PIXELS: LazyLock<Pixels> =
        LazyLock::new(|| decoded(include_bytes!("../../assets/logo-large.png")));
    logo(&PIXELS, 96.0)
}

fn logo(pixels: &Pixels, size: f32) -> El {
    rune::el().size(size, size).shrink_by(0.0).pixels(pixels)
}

fn decoded(png: &[u8]) -> Pixels {
    let (width, height, rgba) = png_rgba_bytes(png).expect("a bundled logo is a PNG");
    Pixels::from_rgba(width, height, rgba)
}
