//! What the about window lists besides its texts: the libraries Cody Cut is built with, and the
//! research its cutting and its onset detection rest on. Names and titles, the same in every language.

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

/// The research the cutting and the onset detection rest on, as the documentation of the code
/// cites it.
pub const SOURCES: [&str; 6] = [
    "N. Collins: Further automatic breakbeat cutting methods (Generative Art, 2001)",
    "N. Collins: Algorithmic composition methods for breakbeat science (Music without Walls, 2001)",
    "N. Collins: BBCut2: Incorporating beat tracking and on-the-fly event analysis (JNMR 35, 2006)",
    "N. Collins and N. Ho: BBCut, a SuperCollider library, its documentation (version 2.2, 2016)",
    "S. Böck and G. Widmer: Maximum filter vibrato suppression for onset detection (DAFx 2013)",
    "S. Böck, F. Krebs and M. Schedl: Evaluating the online capabilities of onset detection methods (ISMIR 2012)",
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
