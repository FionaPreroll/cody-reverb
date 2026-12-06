//! What the shared code needs to know of a plugin: its name, its parameters, by their index in a
//! fixed order, its curves beside them, the format of its preset files, its factory presets, and
//! what its randomizer draws.
//!
//! Each plugin's core implements [`Model`] once, for its own parameters, and hands it to the
//! shared code as a trait object, so the code is the same for every plugin and its tests reach all
//! of it.

use std::collections::BTreeMap;

use cody_dsp::curve::Curve;
use cody_dsp::lfo::Rng;

use crate::curve::CurveSpec;
use crate::i18n::Lang;
use crate::preset::Preset;
use crate::spec::Spec;

/// A plugin's parameters and presets, as the shared code sees them.
pub trait Model: Sync {
    /// The plugin's name, as texts name it, e.g. "Cody Reverb".
    fn name(&self) -> &'static str;

    /// The number of parameters, at the indices from 0 to one below it.
    fn count(&self) -> usize;

    /// The spec of the parameter at an index, or None past the last one.
    fn spec(&self, index: usize) -> Option<Spec>;

    /// Whether the parameter at an index belongs in presets; a bypass doesn't, which is the
    /// host's.
    fn in_presets(&self, index: usize) -> bool;

    /// What the field `format` of the plugin's preset files says, e.g. `cody-reverb-preset`.
    fn preset_format(&self) -> &'static str;

    /// The version of the format of preset files that the plugin writes, from 1.
    fn preset_version(&self) -> u32;

    /// Brings the values of a preset file of a version of the format up to
    /// [`Model::preset_version`], by their IDs, e.g. when the meaning of a parameter's value
    /// changed. Called for every file that is read, also of the current version, for which there
    /// is nothing to do; never for a version of 0 or a newer one, which are refused before.
    fn migrate(&self, version: u32, values: &mut BTreeMap<String, f32>);

    /// The factory presets, with their names in a language, in the order of their list. The first
    /// is that of the defaults, whose name a new instance of the plugin shows.
    fn factory(&self, lang: Lang) -> Vec<Preset>;

    /// The range, in its units, that the randomizer draws the parameter at an index from, or
    /// None if it never randomizes it, e.g. a level. A switch with a range is switched on with
    /// the chance [`crate::random::SWITCH_ON`].
    fn random_range(&self, index: usize) -> Option<(f32, f32)>;

    /// The plugin's curves beside its parameters, by their index in a fixed order, see
    /// [`crate::curve`]; none by default.
    fn curves(&self) -> &'static [CurveSpec] {
        &[]
    }

    /// A random curve for the curve at an index, drawn from a generator, or None if the randomizer
    /// leaves it alone, as by default.
    fn random_curve(&self, index: usize, rng: &mut Rng) -> Option<Curve> {
        let _ = (index, rng);
        None
    }
}

/// The index of the parameter with an ID, e.g. of a preset file or of saved locks; the curves
/// follow the parameters, the first at [`Model::count`].
#[must_use]
pub fn index_of(model: &dyn Model, id: &str) -> Option<usize> {
    (0..model.count())
        .find(|index| model.spec(*index).is_some_and(|spec| spec.id == id))
        .or_else(|| {
            let curve = model.curves().iter().position(|spec| spec.id == id)?;
            Some(model.count() + curve)
        })
}

/// The ID of the parameter at an index, or of the curve past them, see [`index_of`].
#[must_use]
pub fn id_of(model: &dyn Model, index: usize) -> Option<&'static str> {
    model.spec(index).map(|spec| spec.id).or_else(|| {
        let curve = index.checked_sub(model.count())?;
        model.curves().get(curve).map(|spec| spec.id)
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeMap;

    use cody_dsp::curve::{Curve, Point};
    use cody_dsp::lfo::Rng;

    use super::{Model, id_of, index_of};
    use crate::curve::CurveSpec;
    use crate::curve::tests::SPECS as CURVES;
    use crate::i18n::Lang;
    use crate::preset::Preset;
    use crate::spec::tests::SHAPE;
    use crate::spec::{Scale, Spec, Unit};

    /// The parameters of [`TestModel`]: a level, a bypass, a time, a switch and a shape.
    const SPECS: [Spec; 5] = [
        Spec::new("level", -24.0, 12.0, 0.0, Unit::Decibels, Scale::Linear),
        Spec::new("bypass", 0.0, 1.0, 0.0, Unit::Toggle, Scale::Linear),
        Spec::new("time", 0.1, 30.0, 2.5, Unit::Seconds, Scale::Logarithmic),
        Spec::new("on", 0.0, 1.0, 0.0, Unit::Toggle, Scale::Linear),
        Spec::new("shape", 0.0, 2.0, 0.0, SHAPE, Scale::Linear),
    ];

    /// A plugin for the tests, at version 2 of its preset files; version 1 named the time
    /// `old_time` and gave it in milliseconds.
    pub(crate) struct TestModel;

    /// The model of the tests.
    pub(crate) const MODEL: &dyn Model = &TestModel;

    /// The indices of the parameters of [`TestModel`].
    pub(crate) const LEVEL: usize = 0;
    pub(crate) const BYPASS: usize = 1;
    pub(crate) const TIME: usize = 2;
    pub(crate) const ON: usize = 3;
    pub(crate) const SHAPE_INDEX: usize = 4;

    impl Model for TestModel {
        fn name(&self) -> &'static str {
            "Test Plugin"
        }

        fn count(&self) -> usize {
            SPECS.len()
        }

        fn spec(&self, index: usize) -> Option<Spec> {
            SPECS.get(index).copied()
        }

        fn in_presets(&self, index: usize) -> bool {
            index != BYPASS
        }

        fn preset_format(&self) -> &'static str {
            "test-preset"
        }

        fn preset_version(&self) -> u32 {
            2
        }

        fn migrate(&self, version: u32, values: &mut BTreeMap<String, f32>) {
            if version < 2
                && let Some(ms) = values.remove("old_time")
            {
                values.insert(String::from("time"), ms / 1_000.0);
            }
        }

        fn factory(&self, lang: Lang) -> Vec<Preset> {
            let name = match lang {
                Lang::En => "Default",
                Lang::De => "Standard",
            };
            vec![Preset::capture(MODEL, name, &|index| {
                self.spec(index).map_or(0.0, |spec| spec.default)
            })]
        }

        fn random_range(&self, index: usize) -> Option<(f32, f32)> {
            match index {
                TIME => Some((0.3, 8.0)),
                ON => Some((0.0, 1.0)),
                SHAPE_INDEX => Some((0.0, 2.0)),
                _ => None,
            }
        }

        fn curves(&self) -> &'static [CurveSpec] {
            &CURVES
        }

        /// The pitch draws its start; the level is left alone.
        fn random_curve(&self, index: usize, rng: &mut Rng) -> Option<Curve> {
            (index == PITCH).then(|| {
                Curve::new(
                    36.0 + 12.0 * rng.next_bipolar(),
                    &[Point {
                        seconds: 0.05,
                        value: 0.0,
                        bend: 0.0,
                    }],
                )
            })
        }
    }

    /// The indices of the curves of [`TestModel`].
    pub(crate) const PITCH: usize = 0;
    pub(crate) const LEVEL_CURVE: usize = 1;

    /// A model without curves, as most plugins are.
    struct Plain;

    impl Model for Plain {
        fn name(&self) -> &'static str {
            "Plain"
        }

        fn count(&self) -> usize {
            1
        }

        fn spec(&self, index: usize) -> Option<Spec> {
            SPECS.get(index).filter(|_| index == 0).copied()
        }

        fn in_presets(&self, _index: usize) -> bool {
            true
        }

        fn preset_format(&self) -> &'static str {
            "plain"
        }

        fn preset_version(&self) -> u32 {
            1
        }

        fn migrate(&self, _version: u32, _values: &mut BTreeMap<String, f32>) {}

        fn factory(&self, _lang: Lang) -> Vec<Preset> {
            Vec::new()
        }

        fn random_range(&self, _index: usize) -> Option<(f32, f32)> {
            None
        }
    }

    #[test]
    fn curves_follow_the_parameters() {
        assert_eq!(index_of(MODEL, "level"), Some(LEVEL));
        assert_eq!(index_of(MODEL, "pitch"), Some(SPECS.len() + PITCH));
        assert_eq!(id_of(MODEL, SPECS.len() + LEVEL_CURVE), Some("level"));
        assert_eq!(id_of(MODEL, SPECS.len() + 2), None);
        // A plugin without curves.
        let plain = Plain;
        assert_eq!(plain.curves().len(), 0);
        assert_eq!(plain.random_curve(0, &mut Rng::new(1)), None);
        assert_eq!(index_of(&plain, "pitch"), None);
        assert_eq!(id_of(&plain, 1), None);
        assert_eq!(plain.name(), "Plain");
        assert!(plain.in_presets(0));
        assert_eq!(plain.preset_format(), "plain");
        assert_eq!(plain.preset_version(), 1);
        plain.migrate(1, &mut BTreeMap::new());
        assert_eq!(plain.factory(Lang::En), []);
        assert_eq!(plain.random_range(0), None);
        assert_eq!(plain.spec(1), None);
    }

    #[test]
    fn parameters_by_their_ids() {
        assert_eq!(index_of(MODEL, "time"), Some(TIME));
        assert_eq!(index_of(MODEL, "no such parameter"), None);
        assert_eq!(id_of(MODEL, LEVEL), Some("level"));
        assert_eq!(id_of(MODEL, 99), None);
        assert_eq!(MODEL.name(), "Test Plugin");
        let factory = MODEL.factory(Lang::De);
        assert_eq!(factory.len(), 1);
        assert!(factory.iter().all(|preset| preset.name() == "Standard"));
        assert_eq!(
            MODEL.factory(Lang::En).first().map(Preset::name),
            Some("Default")
        );
    }
}
