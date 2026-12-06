//! A plugin's curves as a field of its host parameters, which the project saves: the lock-free
//! store of `cody_model::curve`, which nice-plug saves and restores as the curves written.

use cody_model::curve::{SavedCurves, Store};
use cody_model::model::Model;
use nice_plug::params::persist::PersistentField;

/// A plugin's curves, which the window and a restored project write and the audio thread reads
/// without locks, see [`Store`]. nice-plug saves them with the project as [`SavedCurves`].
pub struct Curves(Store);

impl Curves {
    /// The curves of a model, at their defaults.
    #[must_use]
    pub fn new(model: &dyn Model) -> Self {
        Self(Store::new(model.curves()))
    }

    /// The store of the curves.
    #[must_use]
    pub const fn store(&self) -> &Store {
        &self.0
    }
}

impl PersistentField<'_, SavedCurves> for Curves {
    /// Restores the curves from a project, each within its spec.
    fn set(&self, saved: SavedCurves) {
        self.0.restore(&saved);
    }

    /// The curves as the project saves them.
    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&SavedCurves) -> R,
    {
        f(&self.0.save())
    }
}
