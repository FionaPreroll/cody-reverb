//! The translation between nice-plug and the model of a plugin of the suite: its host parameters,
//! which the macro [`params!`] makes from the plugin's parameter table, nice-plug's parameters for
//! the parameters of the model ([`HostParam`]), its curves, which the project saves ([`Curves`]),
//! what the shared window needs of them ([`Host`]),
//! where the host's transport stands, for the window ([`Playhead`]), and the language of the
//! system ([`system_lang`]).
//!
//! A plugin lists each parameter once, with its ID, its field and its kind, in the order hosts
//! show them; the macro makes the struct that nice-plug's `#[derive(Params)]` needs, with the IDs
//! as the literals nice-plug reads, and everything that reads it by the core's parameters: the
//! `match`es it makes have an arm for every parameter, so a parameter without a field doesn't
//! compile. Like the plugin crates, it only translates: the core decides.

use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use cody_model::i18n::Lang;
use cody_model::model::Model;

mod curves;
mod host;
mod param;
mod playhead;

pub use curves::Curves;
pub use host::Host;
pub use param::{HostParam, host_param};
pub use playhead::Playhead;

/// What the code that [`params!`] makes needs, under paths that don't depend on the crates of the
/// plugin that uses it.
#[doc(hidden)]
pub mod __private {
    pub use cody_dsp::curve::Curve;
    pub use cody_model::i18n::Lang;
    pub use cody_model::model::Model;
    pub use cody_model::random::Locks;
    pub use nice_plug::editor::dpi::LogicalSize;
    pub use nice_plug::prelude::{BoolParam, FloatParam, IntParam};
    pub use nice_plug_egui::EguiEditorState;
}

/// The language of the operating system's locale, English if it reports none.
#[must_use]
pub fn system_lang() -> Lang {
    sys_locale::get_locale()
        .as_deref()
        .map_or(Lang::En, Lang::from_locale)
}

/// The name a new instance of a plugin shows as its preset's: that of the first factory preset,
/// the defaults.
#[must_use]
pub fn default_preset_name(model: &dyn Model, lang: Lang) -> String {
    model
        .factory(lang)
        .first()
        .map_or_else(String::new, |preset| preset.name().to_owned())
}

/// Reads what a lock guards, also when a thread left it poisoned: the window's state is plain
/// values, which a panic can't leave half written.
pub fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

/// Writes what a lock guards, also when a thread left it poisoned, see [`read`].
pub fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}

/// Makes a plugin's host parameters from its parameter table: a struct for nice-plug's
/// `#[derive(Params)]`, with the size of the window, the language, the locks of the randomizer,
/// the name of the last preset and the curves of the model, if it has any, which the project
/// saves, and a field per parameter, with its ID;
/// the functions `new`, `float`, `switch`, `choice` and `value` by the core's parameters; and
/// [`Host`] for the shared window.
///
/// ```ignore
/// cody_glue::params! {
///     /// Cody Reverb's host parameters.
///     pub struct CodyReverbParams for Param {
///         model: MODEL,
///         locks: Locks,
///         window: editor::SIZE,
///         bypass: Bypass,
///         saved: {
///             /// Where the sample is, a field the project saves besides the parameters.
///             sample: String = "sample",
///         },
///     }
///     #[id = "output"] output: FloatParam = Output,
///     #[id = "bypass"] bypass: BoolParam = Bypass,
///     #[id = "fx_order"] order: IntParam = Order,
/// }
/// ```
///
/// - The parameters' enum (after `for`) has `spec(self) -> Spec`, `name(self, Lang) -> &str` and
///   `from_index(usize) -> Option<Self>`, by the indices of `model`, and compares with `==`.
/// - `model` is the core's `&'static dyn Model`; `window` the window's size in logical pixels.
/// - The locks' type is `Default` and saves itself with serde; `shared()` and `shared_mut()` give
///   the shared `cody_model::random::Locks` in it.
/// - `bypass` is the parameter that hosts show as their bypass, a switch.
/// - `saved`, which a plugin may leave out, lists further fields that the project saves, each in
///   a lock, with its type, which is `Default` and saves itself with serde, and its key in the
///   saved state, which never changes; they start at their defaults.
/// - Each parameter has its ID, which never changes, a field, a kind (`FloatParam`, `BoolParam`
///   for a switch or `IntParam` for a choice) and its variant; hosts list them in this order.
/// - The plugin depends on nice-plug, whose derive the struct uses; the macro imports the trait
///   `Params` where it is used, which must not import it by name too.
#[macro_export]
macro_rules! params {
    (
        $(#[$attr:meta])*
        $vis:vis struct $name:ident for $param:ident {
            model: $model:expr,
            locks: $locks:ty,
            window: $size:expr,
            bypass: $bypass:ident
            $(, saved: {
                $( $(#[$saved_attr:meta])* $saved:ident : $saved_ty:ty = $saved_key:tt ),* $(,)?
            })? $(,)?
        }
        $( #[id = $id:tt] $field:ident : $kind:ident = $variant:ident ),+ $(,)?
    ) => {
        // nice-plug's derive names the trait without a path, so it must be in scope where the
        // struct is.
        use ::nice_plug::prelude::Params;

        $(#[$attr])*
        #[derive(Params)]
        $vis struct $name {
            /// The size of the window, which doesn't change, and whether it is open; not saved,
            /// as there is nothing to restore.
            pub editor_state: ::std::sync::Arc<$crate::__private::EguiEditorState>,
            /// The language of the names and values, the system's when the plugin was made.
            pub lang: $crate::__private::Lang,
            /// The parameters the randomizer leaves alone.
            #[persist = "locks"]
            pub locks: ::std::sync::RwLock<$locks>,
            /// The name of the preset last loaded, saved or randomized, which the window shows.
            #[persist = "preset-name"]
            pub preset_name: ::std::sync::RwLock<::std::string::String>,
            /// The curves of the model, which the audio thread reads without locks.
            #[persist = "curves"]
            pub curves: $crate::Curves,
            $($(
                $(#[$saved_attr])*
                #[persist = $saved_key]
                pub $saved: ::std::sync::RwLock<$saved_ty>,
            )*)?
            $(
                #[id = $id]
                pub $field: $crate::__private::$kind,
            )+
        }

        impl $name {
            /// The parameters with their names and values in a language.
            #[must_use]
            pub fn new(lang: $crate::__private::Lang) -> Self {
                Self {
                    editor_state: $crate::__private::EguiEditorState::from_size(
                        $crate::__private::LogicalSize::new(
                            ::std::primitive::f64::from($size.0),
                            ::std::primitive::f64::from($size.1),
                        ),
                        1.0,
                    ),
                    lang,
                    locks: ::std::sync::RwLock::new(<$locks as ::std::default::Default>::default()),
                    preset_name: ::std::sync::RwLock::new($crate::default_preset_name($model, lang)),
                    curves: $crate::Curves::new($model),
                    $($(
                        $saved: ::std::sync::RwLock::new(
                            <$saved_ty as ::std::default::Default>::default(),
                        ),
                    )*)?
                    $(
                        $field: $crate::host_param(
                            $param::$variant.name(lang),
                            $param::$variant.spec(),
                            lang,
                            $param::$variant == $param::$bypass,
                        ),
                    )+
                }
            }

            /// The host parameter of a continuous parameter, if it is one.
            #[must_use]
            pub fn float(&self, param: $param) -> ::std::option::Option<&$crate::__private::FloatParam> {
                match param {
                    $( $param::$variant => $crate::HostParam::as_float(&self.$field), )+
                }
            }

            /// The host parameter of a switch, if it is one.
            #[must_use]
            pub fn switch(&self, param: $param) -> ::std::option::Option<&$crate::__private::BoolParam> {
                match param {
                    $( $param::$variant => $crate::HostParam::as_switch(&self.$field), )+
                }
            }

            /// The host parameter of a choice, if it is one.
            #[must_use]
            pub fn choice(&self, param: $param) -> ::std::option::Option<&$crate::__private::IntParam> {
                match param {
                    $( $param::$variant => $crate::HostParam::as_choice(&self.$field), )+
                }
            }

            /// The current value of a parameter, in the units of the core; 0 or 1 for a switch,
            /// the index of a choice.
            #[must_use]
            pub fn value(&self, param: $param) -> f32 {
                match param {
                    $( $param::$variant => $crate::HostParam::plain(&self.$field), )+
                }
            }
        }

        /// The parameters as the shared window sees them: by their indices in the core's model.
        impl $crate::Host for $name {
            fn model(&self) -> &'static dyn $crate::__private::Model {
                $model
            }

            fn lang(&self) -> $crate::__private::Lang {
                self.lang
            }

            fn float(&self, index: usize) -> ::std::option::Option<&$crate::__private::FloatParam> {
                $param::from_index(index).and_then(|param| Self::float(self, param))
            }

            fn switch(&self, index: usize) -> ::std::option::Option<&$crate::__private::BoolParam> {
                $param::from_index(index).and_then(|param| Self::switch(self, param))
            }

            fn choice(&self, index: usize) -> ::std::option::Option<&$crate::__private::IntParam> {
                $param::from_index(index).and_then(|param| Self::choice(self, param))
            }

            fn bypass(&self) -> ::std::option::Option<&$crate::__private::BoolParam> {
                Self::switch(self, $param::$bypass)
            }

            fn is_locked(&self, index: usize) -> bool {
                $crate::read(&self.locks).shared().is_locked(index)
            }

            fn set_locked(&self, index: usize, locked: bool) {
                $crate::write(&self.locks).shared_mut().set(index, locked);
            }

            fn locks(&self) -> $crate::__private::Locks {
                $crate::read(&self.locks).shared().clone()
            }

            fn preset_name(&self) -> &::std::sync::RwLock<::std::string::String> {
                &self.preset_name
            }

            fn curve(&self, index: usize) -> $crate::__private::Curve {
                self.curves.store().get(index)
            }

            fn set_curve(&self, index: usize, curve: &$crate::__private::Curve) {
                self.curves.store().set(index, curve);
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use cody_dsp::curve::{Curve, Point};
    use cody_model::curve::CurveSpec;
    use cody_model::i18n::Lang;
    use cody_model::model::Model;
    use cody_model::preset::Preset;
    use cody_model::random::Locks;
    use cody_model::spec::{Scale, Spec, Unit};
    use nice_plug::prelude::{
        BoolParam, FloatParam, IntParam, Param as _, ParamFlags, Params as _,
    };
    use serde::{Deserialize, Serialize};

    use super::{Host, default_preset_name, host_param, read, system_lang, write};

    /// The parameters of a plugin for the tests: a level, a bypass, a switch, a choice and a time
    /// on a logarithmic scale.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TestParam {
        Level,
        Bypass,
        On,
        Steps,
        Time,
    }

    impl TestParam {
        const ALL: [Self; 5] = [Self::Level, Self::Bypass, Self::On, Self::Steps, Self::Time];

        const fn spec(self) -> Spec {
            match self {
                Self::Level => Spec::new("level", -24.0, 12.0, -6.0, Unit::Decibels, Scale::Linear),
                Self::Bypass => Spec::new("bypass", 0.0, 1.0, 0.0, Unit::Toggle, Scale::Linear),
                Self::On => Spec::new("on", 0.0, 1.0, 1.0, Unit::Toggle, Scale::Linear),
                Self::Steps => Spec::new("steps", 0.0, 7.0, 3.0, Unit::Factor, Scale::Linear),
                Self::Time => Spec::new("time", 0.1, 30.0, 2.5, Unit::Seconds, Scale::Logarithmic),
            }
        }

        fn name(self, lang: Lang) -> &'static str {
            match (self, lang) {
                (Self::Level, Lang::En) => "Level",
                (Self::Level, Lang::De) => "Pegel",
                (Self::Bypass, _) => "Bypass",
                (Self::On, _) => "On",
                (Self::Steps, _) => "Steps",
                (Self::Time, Lang::En) => "Time",
                (Self::Time, Lang::De) => "Zeit",
            }
        }

        fn from_index(index: usize) -> Option<Self> {
            Self::ALL.get(index).copied()
        }
    }

    /// The model of the plugin for the tests.
    struct TestModel;

    const MODEL: &dyn Model = &TestModel;

    impl Model for TestModel {
        fn name(&self) -> &'static str {
            "Test Plugin"
        }

        fn count(&self) -> usize {
            TestParam::ALL.len()
        }

        fn spec(&self, index: usize) -> Option<Spec> {
            TestParam::from_index(index).map(TestParam::spec)
        }

        fn in_presets(&self, index: usize) -> bool {
            index != 1
        }

        fn preset_format(&self) -> &'static str {
            "test-preset"
        }

        fn preset_version(&self) -> u32 {
            1
        }

        fn migrate(&self, _version: u32, _values: &mut BTreeMap<String, f32>) {}

        fn factory(&self, lang: Lang) -> Vec<Preset> {
            vec![Preset::capture(MODEL, TestParam::Level.name(lang), &|_| {
                0.0
            })]
        }

        fn random_range(&self, _index: usize) -> Option<(f32, f32)> {
            None
        }

        fn curves(&self) -> &'static [CurveSpec] {
            &CURVES
        }
    }

    /// The curve of the plugin for the tests: a level, from silence to silence.
    const CURVES: [CurveSpec; 1] = [CurveSpec {
        id: "level",
        min: 0.0,
        max: 1.0,
        unit: Unit::Percent,
        step: 0.25,
        fixed_start: Some(0.0),
        fixed_end: Some(0.0),
        min_seconds: 0.0,
        max_seconds: 1.0,
        min_points: 1,
        start: 0.0,
        points: &[Point {
            seconds: 0.1,
            value: 0.0,
            bend: 0.0,
        }],
    }];

    /// Locks that save themselves, as a core's do.
    #[derive(Debug, Clone, Default, Serialize, Deserialize)]
    #[serde(from = "Vec<usize>", into = "Vec<usize>")]
    struct TestLocks(Locks);

    impl From<Vec<usize>> for TestLocks {
        fn from(indices: Vec<usize>) -> Self {
            let mut locks = Locks::default();
            for index in indices {
                locks.set(index, true);
            }
            Self(locks)
        }
    }

    impl From<TestLocks> for Vec<usize> {
        fn from(locks: TestLocks) -> Self {
            locks.0.locked().to_vec()
        }
    }

    impl TestLocks {
        fn shared(&self) -> &Locks {
            &self.0
        }

        fn shared_mut(&mut self) -> &mut Locks {
            &mut self.0
        }
    }

    crate::params! {
        /// The host parameters of the plugin for the tests.
        struct TestParams for TestParam {
            model: MODEL,
            locks: TestLocks,
            window: (300, 200),
            bypass: Bypass,
            saved: {
                /// A file the test plugin remembers.
                file: String = "file",
                count: u32 = "count",
            },
        }
        #[id = "level"] level: FloatParam = Level,
        #[id = "bypass"] bypass: BoolParam = Bypass,
        #[id = "on"] on: BoolParam = On,
        #[id = "steps"] steps: IntParam = Steps,
        #[id = "time"] time: FloatParam = Time,
    }

    #[test]
    fn the_host_parameters_follow_the_table() {
        let params = TestParams::new(Lang::De);
        let ids: Vec<String> = params.param_map().into_iter().map(|(id, ..)| id).collect();
        let expected: Vec<&str> = TestParam::ALL.iter().map(|p| p.spec().id).collect();
        assert_eq!(ids, expected);
        assert_eq!(params.level.name(), "Pegel");
        assert_eq!(params.level.to_string(), "-6,0 dB");
        assert_eq!(params.on.to_string(), "An");
        assert!(params.bypass.flags().contains(ParamFlags::BYPASS));
        assert!(!params.on.flags().contains(ParamFlags::BYPASS));
        let size = params.editor_state.logical_size();
        assert_eq!((size.width, size.height), (300.0, 200.0));
        assert_eq!(*read(&params.preset_name), "Pegel");
        // The values, in the units of the core, start at the defaults.
        for param in TestParam::ALL {
            assert!(
                (params.value(param) - param.spec().default).abs() < 1e-6,
                "{param:?}"
            );
        }
        // Each parameter is of one kind.
        let kinds: Vec<(bool, bool, bool)> = TestParam::ALL
            .iter()
            .map(|param| {
                (
                    params.float(*param).is_some(),
                    params.switch(*param).is_some(),
                    params.choice(*param).is_some(),
                )
            })
            .collect();
        let (float, switch, choice) = (
            (true, false, false),
            (false, true, false),
            (false, false, true),
        );
        assert_eq!(kinds, [float, switch, switch, choice, float]);
        // The middle of a logarithmic range is its geometric mean.
        let middle = params.time.preview_plain(0.5);
        assert!((middle - (0.1_f32 * 30.0).sqrt()).abs() < 1e-3, "{middle}");
        // Texts typed in a host are read in the language.
        let steps = &params.steps;
        assert_eq!(steps.string_to_normalized_value("5"), Some(5.0 / 7.0));
        assert_eq!(params.on.string_to_normalized_value("Aus"), Some(0.0));
        assert_eq!(
            params.level.string_to_normalized_value("0 dB"),
            Some(24.0 / 36.0)
        );
        assert_eq!(steps.normalized_value_to_string(1.0, true), "7,00\u{d7}");
    }

    #[test]
    fn the_window_sees_the_parameters_by_their_indices() {
        let params = TestParams::new(Lang::En);
        let host: &dyn Host = &params;
        assert_eq!(host.model().name(), "Test Plugin");
        assert_eq!(host.lang(), Lang::En);
        assert_eq!(host.name(0), "Level");
        assert_eq!(host.name(2), "On");
        assert_eq!(host.name(3), "Steps");
        assert_eq!(host.name(9), "");
        assert!((host.value(0) + 6.0).abs() < 1e-6);
        assert!((host.value(2) - 1.0).abs() < 1e-6);
        assert!((host.value(3) - 3.0).abs() < 1e-6);
        assert!(host.value(9).abs() < 1e-6);
        assert!(host.float(9).is_none() && host.switch(9).is_none() && host.choice(9).is_none());
        assert_eq!(host.bypass().map(BoolParam::name), Some("Bypass"));
        host.set_locked(3, true);
        assert!(host.is_locked(3) && !host.is_locked(0));
        assert_eq!(host.locks().locked(), [3]);
        // The locks and the name of the preset are saved with the project.
        write(host.preset_name()).push_str(" 2");
        let saved = params.serialize_fields();
        assert_eq!(saved.get("locks").map(String::as_str), Some("[3]"));
        assert_eq!(
            saved.get("preset-name").map(String::as_str),
            Some("\"Level 2\"")
        );
        // So are the plugin's own fields.
        assert_eq!(*read(&params.file), "");
        write(&params.file).push_str("kick.wav");
        *write(&params.count) = 2;
        let saved = params.serialize_fields();
        assert_eq!(saved.get("file").map(String::as_str), Some("\"kick.wav\""));
        assert_eq!(saved.get("count").map(String::as_str), Some("2"));
        let other = TestParams::new(Lang::En);
        other.deserialize_fields(&saved);
        assert!(Host::is_locked(&other, 3));
        assert_eq!(*read(&other.preset_name), "Level 2");
        assert_eq!(*read(&other.file), "kick.wav");
        assert_eq!(*read(&other.count), 2);
    }

    #[test]
    fn the_curves_are_saved_with_the_project() {
        let params = TestParams::new(Lang::En);
        let host: &dyn Host = &params;
        assert_eq!(host.curve(0), CURVES[0].default_curve());
        assert_eq!(host.curve(3), Curve::default());
        let curve = Curve::new(
            0.0,
            &[
                Point {
                    seconds: 0.01,
                    value: 1.0,
                    bend: 0.0,
                },
                Point {
                    seconds: 0.2,
                    value: 0.0,
                    bend: 0.5,
                },
            ],
        );
        host.set_curve(0, &curve);
        let saved = params.serialize_fields();
        let other = TestParams::new(Lang::En);
        assert_ne!(Host::curve(&other, 0), curve);
        other.deserialize_fields(&saved);
        assert_eq!(Host::curve(&other, 0), curve);
        // The audio thread takes it from the store.
        let mut taken = Curve::default();
        let mut seen = u32::MAX;
        assert!(other.curves.store().take(0, &mut taken, &mut seen));
        assert_eq!(taken, curve);
    }

    #[test]
    fn the_test_model_and_the_system() {
        assert_eq!(MODEL.count(), 5);
        assert_eq!(MODEL.spec(5), None);
        assert!(!MODEL.in_presets(1) && MODEL.in_presets(0));
        assert_eq!(
            (MODEL.preset_format(), MODEL.preset_version()),
            ("test-preset", 1)
        );
        let mut values = BTreeMap::new();
        MODEL.migrate(1, &mut values);
        assert!(values.is_empty());
        assert_eq!(MODEL.random_range(0), None);
        assert_eq!(default_preset_name(MODEL, Lang::De), "Pegel");
        assert!(Lang::ALL.contains(&system_lang()));
        // Only a switch can be the plugin's bypass: other kinds stay as they are.
        let level: FloatParam = host_param("Level", TestParam::Level.spec(), Lang::En, true);
        assert!(!level.flags().contains(ParamFlags::BYPASS));
        let steps: IntParam = host_param("Steps", TestParam::Steps.spec(), Lang::En, true);
        assert!(!steps.flags().contains(ParamFlags::BYPASS));
        // Poisoned locks are read all the same.
        let lock = std::sync::Arc::new(std::sync::RwLock::new(1));
        let poisoner = lock.clone();
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.write().unwrap();
            panic!("poisons the lock");
        })
        .join();
        assert!(lock.is_poisoned());
        *write(&lock) += 1;
        assert_eq!(*read(&lock), 2);
    }
}
