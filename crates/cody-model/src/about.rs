//! What the about window of a plugin lists besides its texts: the libraries it is built with.
//! Names, the same in every language.

/// A library a plugin is built with: its name, its license and its home.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Library {
    /// The library's name.
    pub name: &'static str,
    /// Its license, as an SPDX expression.
    pub license: &'static str,
    /// Where it lives.
    pub url: &'static str,
}
