//! What the window shows of the plan of a phrase: each cut as a block across the phrase, with its
//! kind, the step of a bar it plays from and the marks of its effects. The window plans the phrase
//! itself, from the parameters and the phrase's number, as the plan depends on nothing else.
//!
//! ```
//! use cody_cut_core::i18n::Lang;
//! use cody_cut_core::plan::{Plan, Settings};
//! use cody_cut_core::view::blocks;
//!
//! let settings = Settings::default();
//! let mut plan = Plan::new();
//! plan.make(&settings, 0);
//! let blocks = blocks(&plan, &settings, Lang::En);
//! assert_eq!(blocks.first().map(|block| block.from), Some(0.0));
//! assert_eq!(blocks.last().map(|block| block.to), Some(1.0));
//! ```

use crate::i18n::{Lang, Text};
use crate::plan::{Cut, Effects, Filter, Kind, Plan, Settings};

/// A cut as the window shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Where it starts, as a share of the phrase, from 0 to 1.
    pub from: f32,
    /// Where it ends, as a share of the phrase.
    pub to: f32,
    /// How it came about.
    pub kind: Kind,
    /// The step of a bar it plays from, counted from 1; empty for the input as it came in.
    pub source: String,
    /// The marks of its effects, e.g. "Rev +7 LP".
    pub marks: String,
}

/// The name of a kind of cut, for the legend.
#[must_use]
pub fn kind_name(kind: Kind, lang: Lang) -> &'static str {
    match kind {
        Kind::Straight => Text::Straight,
        Kind::Cut => Text::Cut,
        Kind::Repeat => Text::Repeat,
        Kind::Roll => Text::Roll,
    }
    .get(lang)
}

/// The marks of a cut's effects, separated by spaces: backwards, the semitones it plays higher or
/// lower, tape stop, gate, bitcrusher and filter.
#[must_use]
pub fn marks(effects: &Effects, lang: Lang) -> String {
    let semitones = format!("{:+.0}", effects.semitones);
    let filter = match effects.filter {
        Filter::Off => None,
        Filter::LowPass(_) => Some(Text::MarkLowPass.get(lang)),
        Filter::HighPass(_) => Some(Text::MarkHighPass.get(lang)),
    };
    [
        effects.reverse.then(|| Text::MarkReverse.get(lang)),
        (effects.semitones.abs() >= 0.5).then_some(semitones.as_str()),
        effects.tape_stop.then(|| Text::MarkTape.get(lang)),
        (effects.gate < 1.0).then(|| Text::MarkGate.get(lang)),
        effects.crush.then(|| Text::MarkCrush.get(lang)),
        filter,
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}

/// A cut of a phrase of the settings as a block.
#[must_use]
pub fn block(cut: &Cut, settings: &Settings, lang: Lang) -> Block {
    let steps = f64::from(settings.steps());
    let bar = f64::from(settings.steps_per_bar.max(1));
    #[expect(clippy::cast_possible_truncation, reason = "a share of the phrase")]
    let share = |step: f64| (step / steps).clamp(0.0, 1.0) as f32;
    let source = if cut.kind == Kind::Straight {
        String::new()
    } else {
        // Sources lie in the bar of the cut, or bars before it.
        format!("{:.0}", cut.source.rem_euclid(bar).floor() + 1.0)
    };
    Block {
        from: share(cut.start),
        to: share(cut.end()),
        kind: cut.kind,
        source,
        marks: marks(&cut.effects, lang),
    }
}

/// The blocks of a plan of a phrase of the settings, in the order they play.
#[must_use]
pub fn blocks(plan: &Plan, settings: &Settings, lang: Lang) -> Vec<Block> {
    plan.cuts()
        .iter()
        .map(|cut| block(cut, settings, lang))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Block, block, blocks, kind_name, marks};
    use crate::i18n::Lang;
    use crate::plan::{Cut, Effects, Filter, Kind, Plan, Settings};

    #[test]
    fn kinds_have_names() {
        assert_eq!(kind_name(Kind::Straight, Lang::De), "Wie gespielt");
        assert_eq!(kind_name(Kind::Cut, Lang::En), "Cut");
        assert_eq!(kind_name(Kind::Repeat, Lang::De), "Wiederholung");
        assert_eq!(kind_name(Kind::Roll, Lang::En), "Roll");
    }

    #[test]
    fn effects_show_as_marks() {
        assert_eq!(marks(&Effects::NONE, Lang::En), "");
        let all = Effects {
            reverse: true,
            semitones: -7.0,
            tape_stop: true,
            gate: 0.5,
            crush: true,
            filter: Filter::LowPass(800.0),
        };
        assert_eq!(marks(&all, Lang::En), "Rev -7 Tape Gate Crush LP");
        assert_eq!(marks(&all, Lang::De), "Rück -7 Band Gate Crush TP");
        let up = Effects {
            semitones: 5.0,
            filter: Filter::HighPass(1_000.0),
            ..Effects::NONE
        };
        assert_eq!(marks(&up, Lang::En), "+5 HP");
    }

    #[test]
    fn cuts_show_as_blocks_of_the_phrase() {
        // A phrase of one bar of 16 steps.
        let settings = Settings {
            steps_per_bar: 16,
            bars: 1,
            ..Settings::default()
        };
        let cut = Cut {
            start: 8.0,
            length: 4.0,
            source: -14.0,
            kind: Kind::Repeat,
            effects: Effects {
                reverse: true,
                ..Effects::NONE
            },
        };
        assert_eq!(
            block(&cut, &settings, Lang::En),
            Block {
                from: 0.5,
                to: 0.75,
                kind: Kind::Repeat,
                source: "3".to_owned(),
                marks: "Rev".to_owned(),
            }
        );
        let straight = block(&Cut::straight(0.0, 32.0), &settings, Lang::En);
        assert_eq!((straight.from, straight.to), (0.0, 1.0));
        assert_eq!(straight.source, "");
        // Without steps, as one.
        let none = Settings {
            steps_per_bar: 0,
            bars: 0,
            ..settings
        };
        assert!((block(&cut, &none, Lang::En).to - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_plan_shows_as_blocks_that_fill_the_phrase() {
        let settings = Settings::default();
        let mut plan = Plan::new();
        plan.make(&settings, 5);
        let shown = blocks(&plan, &settings, Lang::De);
        assert_eq!(shown.len(), plan.cuts().len());
        assert_eq!(shown.first().map(|block| block.from), Some(0.0));
        assert_eq!(shown.last().map(|block| block.to), Some(1.0));
        for pair in shown.windows(2) {
            assert!((pair[0].to - pair[1].from).abs() < 1e-6);
        }
    }
}
