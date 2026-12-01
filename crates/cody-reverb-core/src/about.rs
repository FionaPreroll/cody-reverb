//! What the about window lists besides its texts: the libraries Cody Reverb is built with, and the
//! research its signal processing rests on. Names and titles, the same in every language.

/// A library the plugin is built with: its name, what it does for the plugin, its license and
/// its home.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Library {
    /// The library's name.
    pub name: &'static str,
    /// Its license, as an SPDX expression.
    pub license: &'static str,
    /// Where it lives.
    pub url: &'static str,
}

/// The libraries the plugin is built with, the larger ones; the full list with every license is
/// in the plugin's repository, as cargo deny checks it.
pub const LIBRARIES: [Library; 5] = [
    Library {
        name: "nih-plug",
        license: "ISC",
        url: "https://github.com/robbert-vdh/nih-plug",
    },
    Library {
        name: "vst3-sys",
        license: "GPL-3.0",
        url: "https://github.com/robbert-vdh/vst3-sys",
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

/// The research the signal processing rests on, as the documentation of the code cites it.
pub const SOURCES: [&str; 8] = [
    "J.-M. Jot and A. Chaigne: Digital delay networks for designing artificial reverberators (AES, 1991)",
    "S. J. Schlecht and E. A. P. Habets: Time-varying feedback matrices in feedback delay networks (JASA 138, 2015)",
    "V. Välimäki, K. Prawda and S. J. Schlecht: Two-stage attenuation filter for artificial reverberation (IEEE SPL 31, 2024)",
    "M. R. Schroeder: New method of measuring reverberation time (JASA 37, 1965)",
    "M. Vicanek: Matched second order digital filters (2016)",
    "A. Simper: Linear trapezoidal integrated state variable filter (Cytomic, 2013)",
    "L. de Soras: HIIR, polyphase IIR halfband filters",
    "J. D. Parker, V. Zavalishin and E. Le Bivic: Reducing the aliasing of nonlinear waveshaping using continuous-time convolution (DAFx, 2016)",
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
        assert!(
            SOURCES
                .iter()
                .all(|source| source.contains('(') || source.contains("HIIR"))
        );
    }
}
