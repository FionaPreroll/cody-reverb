//! What the about window lists besides its texts: the libraries Cody Kick is built with, and the
//! research its oscillator and its distortion rest on. Names and titles, the same in every
//! language.

pub use cody_model::about::Library;

/// The libraries the plugin is built with, the larger ones; the full list with every license is
/// in the plugin's repository, as cargo deny checks it.
pub const LIBRARIES: [Library; 5] = [
    Library {
        name: "nice-plug",
        license: "ISC",
        url: "https://codeberg.org/RustAudio/nice-plug",
    },
    Library {
        name: "vst3",
        license: "MIT OR Apache-2.0",
        url: "https://github.com/coupler-rs/vst3-rs",
    },
    Library {
        name: "egui",
        license: "MIT OR Apache-2.0",
        url: "https://github.com/emilk/egui",
    },
    Library {
        name: "baseview",
        license: "MIT OR Apache-2.0",
        url: "https://github.com/RustAudio/baseview",
    },
    Library {
        name: "sys-locale",
        license: "MIT OR Apache-2.0",
        url: "https://github.com/1Password/sys-locale",
    },
];

/// The research the oscillator and the distortion rest on, as the documentation of the code cites
/// it.
pub const SOURCES: [&str; 6] = [
    "V. Välimäki and A. Huovilainen: Antialiasing oscillators in subtractive synthesis (IEEE Signal Processing Magazine 24, 2007)",
    "V. Välimäki, J. Pekonen and J. Nam: Perceptually informed synthesis of bandlimited classical waveforms using integrated polynomial interpolation (JASA 131, 2012)",
    "F. Esqueda, V. Välimäki and S. Bilbao: Rounding corners with BLAMP (DAFx 2016)",
    "J. D. Parker, V. Zavalishin and E. Le Bivic: Reducing the aliasing of nonlinear waveshaping using continuous-time convolution (DAFx 2016)",
    "S. Bilbao, F. Esqueda, J. Parker and V. Välimäki: Antiderivative antialiasing for memoryless nonlinearities (IEEE SPL 24, 2017)",
    "L. de Soras: HIIR, polyphase IIR halfband filters",
];

#[cfg(test)]
mod tests {
    use super::{LIBRARIES, SOURCES};

    #[test]
    fn every_entry_has_its_parts() {
        for library in LIBRARIES {
            assert!(!library.name.is_empty() && !library.license.is_empty());
            assert!(library.url.starts_with("https://"));
        }
        assert!(SOURCES.iter().all(|source| source.contains(':')));
    }
}
