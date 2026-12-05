//! The chain: the reverb and the four effects, one after the other, in an order of the user's
//! choice. A new order fades the chain's output to its input over [`ORDER_FADE_SECONDS`], switches,
//! and fades back, so it doesn't click.
//!
//! ```
//! use cody_reverb_core::chain::Order;
//! use cody_reverb_core::i18n::Slot;
//!
//! let order = Order::from_index(119);
//! assert_eq!(order.slots()[0], Slot::Distortion);
//! assert_eq!(order.index(), 119);
//! ```

use crate::effects::{Effect, FromParams as _};
use crate::effects::{chorus::Chorus, degrade::Degrade, distortion::Distortion, flanger::Flanger};
use crate::i18n::{Param, Slot};
use crate::reverb::Reverb;
use cody_dsp::gain::Ramp;

/// How long each half of the change of the order takes, in seconds.
pub const ORDER_FADE_SECONDS: f32 = 0.01;

/// The number of places in the chain.
pub const SLOTS: usize = Slot::ALL.len();

/// An order of the places, one of the 120 permutations of [`Slot::ALL`], which a parameter holds
/// as its index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Order([Slot; SLOTS]);

impl Default for Order {
    fn default() -> Self {
        Self(Slot::ALL)
    }
}

impl Order {
    /// The number of orders.
    pub const COUNT: usize = 120;

    /// The order of an index from 0 to 119, in the order of its Lehmer code: 0 is
    /// [`Slot::ALL`], 119 its reverse. Larger indices are 119. It doesn't allocate, so the audio
    /// thread can call it.
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        let mut rest = index.min(Self::COUNT - 1);
        let mut used = [false; SLOTS];
        let mut slots = Slot::ALL;
        for (place, slot) in slots.iter_mut().enumerate() {
            let radix = (1..SLOTS - place).product::<usize>();
            let mut pick = rest / radix;
            rest %= radix;
            // The pick-th of the places not used yet.
            for (candidate, taken) in Slot::ALL.iter().zip(used.iter_mut()) {
                if !*taken {
                    if pick == 0 {
                        *slot = *candidate;
                        *taken = true;
                        break;
                    }
                    pick -= 1;
                }
            }
        }
        Self(slots)
    }

    /// The order of places given in a list, if each of them is there once.
    #[must_use]
    pub fn from_slots(slots: [Slot; SLOTS]) -> Option<Self> {
        let complete = Slot::ALL
            .iter()
            .all(|slot| slots.iter().filter(|s| *s == slot).count() == 1);
        complete.then_some(Self(slots))
    }

    /// The order of a parameter's value: its index, rounded, and 0 for NaN.
    #[must_use]
    pub fn from_value(value: f32) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to the indices before"
        )]
        let index = if value.is_nan() {
            0
        } else {
            value.round().clamp(0.0, 119.0) as usize
        };
        Self::from_index(index)
    }

    /// The order's index, from 0 to 119.
    #[must_use]
    pub fn index(&self) -> usize {
        let mut used = [false; SLOTS];
        let mut index = 0;
        for (place, slot) in self.0.iter().enumerate() {
            let radix = (1..SLOTS - place).product::<usize>();
            let position = Slot::ALL.iter().position(|s| s == slot).unwrap_or(0);
            let pick = used.iter().take(position).filter(|taken| !**taken).count();
            for taken in used.iter_mut().skip(position).take(1) {
                *taken = true;
            }
            index += pick * radix;
        }
        index
    }

    /// The order with the place at a position moved one earlier, or one later; at the start or
    /// the end it stays.
    #[must_use]
    pub fn moved(&self, position: usize, earlier: bool) -> Self {
        let other = if earlier {
            position.checked_sub(1)
        } else {
            Some(position + 1).filter(|p| *p < SLOTS)
        };
        let mut slots = self.0;
        if let Some(other) = other
            && position < SLOTS
        {
            slots.swap(position, other);
        }
        Self(slots)
    }

    /// The places, from first to last.
    #[must_use]
    pub fn slots(&self) -> [Slot; SLOTS] {
        self.0
    }
}

/// The settings of the chain's effects and its order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// The order of the places.
    pub order: Order,
    /// The degrade's settings.
    pub degrade: crate::effects::degrade::Settings,
    /// The flanger's settings.
    pub flanger: crate::effects::flanger::Settings,
    /// The chorus's settings.
    pub chorus: crate::effects::chorus::Settings,
    /// The distortion's settings.
    pub distortion: crate::effects::distortion::Settings,
}

impl Settings {
    /// The settings from the parameters' values, each clamped to its range.
    #[must_use]
    pub fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        Self {
            order: Order::from_value(Param::Order.spec().clamp(value(Param::Order))),
            degrade: crate::effects::degrade::Settings::from_params(value),
            flanger: crate::effects::flanger::Settings::from_params(value),
            chorus: crate::effects::chorus::Settings::from_params(value),
            distortion: crate::effects::distortion::Settings::from_params(value),
        }
    }
}

/// The chain.
#[derive(Debug, Clone, PartialEq)]
pub struct Chain {
    /// The reverb.
    pub reverb: Reverb,
    degrade: Degrade,
    flanger: Flanger,
    chorus: Chorus,
    distortion: Distortion,
    order: Order,
    /// The order to change to once the output has faded to the input.
    next: Option<Order>,
    /// The share of the chain's output, against its input.
    fade: Ramp,
}

impl Chain {
    /// A chain in the first order, with the effects off, at a sample rate in Hz. It allocates.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let length = cody_dsp::samples(ORDER_FADE_SECONDS, sample_rate)
            .round()
            .clamp(1.0, f32::from(u16::MAX));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to u16 before"
        )]
        let length = length as u16;
        Self {
            reverb: Reverb::new(sample_rate),
            degrade: Degrade::new(sample_rate),
            flanger: Flanger::new(sample_rate),
            chorus: Chorus::new(sample_rate),
            distortion: Distortion::new(sample_rate),
            order: Order::default(),
            next: None,
            fade: Ramp::new(1.0, length),
        }
    }

    /// Sets the effects' settings and the order, which it fades to.
    pub fn set(&mut self, settings: &Settings) {
        self.degrade.set(&settings.degrade);
        self.flanger.set(&settings.flanger);
        self.chorus.set(&settings.chorus);
        self.distortion.set(&settings.distortion);
        let pending = self.next.unwrap_or(self.order);
        if settings.order != pending {
            self.next = Some(settings.order);
            self.fade.set_target(0.0);
        }
    }

    /// The order the chain runs in now.
    #[must_use]
    pub fn order(&self) -> Order {
        self.order
    }

    /// Empties the reverb and the effects and ends all fades, with a pending order taken at once.
    pub fn reset(&mut self) {
        if let Some(order) = self.next.take() {
            self.order = order;
        }
        self.fade.set_target(1.0);
        self.fade.finish();
        self.reverb.reset();
        self.degrade.reset();
        self.flanger.reset();
        self.chorus.reset();
        self.distortion.reset();
    }

    /// How long the chain's output goes on after its input stopped, in seconds: the reverb's tail,
    /// and a tenth of a second for the effects. None while the reverb is frozen.
    #[must_use]
    pub fn tail_seconds(&self) -> Option<f32> {
        self.reverb.tail_seconds().map(|seconds| seconds + 0.1)
    }

    /// Processes one stereo sample through the places in their order.
    pub fn process(&mut self, left: f32, right: f32) -> (f32, f32) {
        let mut out = (left, right);
        for slot in self.order.slots() {
            out = match slot {
                Slot::Reverb => self.reverb.process(out.0, out.1),
                Slot::Degrade => self.degrade.process(out.0, out.1),
                Slot::Flanger => self.flanger.process(out.0, out.1),
                Slot::Chorus => self.chorus.process(out.0, out.1),
                Slot::Distortion => self.distortion.process(out.0, out.1),
            };
        }
        let share = self.fade.next_value();
        if share <= 0.0
            && let Some(order) = self.next.take()
        {
            self.order = order;
            self.fade.set_target(1.0);
        }
        (
            left + share * (out.0 - left),
            right + share * (out.1 - right),
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "test signals, counts and indices"
    )]

    use super::{Chain, Order, Settings};
    use crate::effects::{chorus, degrade, distortion, flanger};
    use crate::i18n::Slot;
    use crate::reverb::Settings as ReverbSettings;
    use std::collections::HashSet;

    #[test]
    fn the_indices_name_every_order_once() {
        let orders: HashSet<Order> = (0..Order::COUNT).map(Order::from_index).collect();
        assert_eq!(orders.len(), Order::COUNT);
        for index in 0..Order::COUNT {
            assert_eq!(Order::from_index(index).index(), index);
        }
        assert_eq!(Order::from_index(0), Order::default());
        assert_eq!(Order::from_index(1_000), Order::from_index(119));
        let mut reverse = Slot::ALL;
        reverse.reverse();
        assert_eq!(Order::from_index(119).slots(), reverse);
        assert_eq!(Order::from_value(f32::NAN), Order::default());
        assert_eq!(Order::from_value(7.4), Order::from_index(7));
        assert_eq!(Order::from_value(-3.0), Order::default());
    }

    /// Settings with every effect off, in an order.
    pub(crate) fn off(order: Order) -> Settings {
        Settings {
            order,
            degrade: degrade::Settings {
                on: false,
                mix: 1.0,
                rate: 8_000.0,
                bits: 4.0,
            },
            flanger: flanger::Settings {
                on: false,
                mix: 0.5,
                rate: 0.3,
                depth: 0.5,
                feedback: 0.0,
            },
            chorus: chorus::Settings {
                on: false,
                mix: 0.5,
                rate: 0.5,
                depth: 3.0,
            },
            distortion: distortion::Settings {
                on: false,
                mix: 1.0,
                drive: 24.0,
                hardness: 1.0,
                low_cut: 20.0,
                high_cut: 20_000.0,
            },
        }
    }

    #[test]
    fn orders_from_lists_of_places() {
        let mut slots = Slot::ALL;
        slots.reverse();
        assert_eq!(Order::from_slots(slots), Some(Order::from_index(119)));
        assert_eq!(Order::from_slots([Slot::Reverb; super::SLOTS]), None);
    }

    #[test]
    fn places_move_within_the_order() {
        let order = Order::default();
        let later = order.moved(0, false);
        assert_eq!(later.slots()[..2], [Slot::Degrade, Slot::Reverb]);
        assert_eq!(later.moved(1, true), order);
        // At the ends, and beyond them, it stays.
        assert_eq!(order.moved(0, true), order);
        assert_eq!(order.moved(4, false), order);
        assert_eq!(order.moved(9, true), order);
    }

    #[test]
    fn the_order_changes_what_comes_first() {
        let rate = 48_000.0;
        let mut chain = Chain::new(rate);
        chain.reverb.set(&ReverbSettings {
            mix: 0.0,
            ..ReverbSettings::default()
        });
        // Degrade at 2 bits, then distortion, or the other way round, give different signals.
        let mut settings = off(Order::default());
        settings.degrade.on = true;
        settings.distortion.on = true;
        chain.set(&settings);
        chain.reset();
        let first: Vec<f32> = (0..64_u8)
            .map(|n| chain.process(0.01 * f32::from(n), 0.0).0)
            .collect();
        let degrade_last = Order::from_index(
            (0..Order::COUNT)
                .find(|i| Order::from_index(*i).slots()[4] == Slot::Degrade)
                .unwrap(),
        );
        settings.order = degrade_last;
        chain.set(&settings);
        chain.reset();
        assert_eq!(chain.order(), degrade_last);
        let second: Vec<f32> = (0..64_u8)
            .map(|n| chain.process(0.01 * f32::from(n), 0.0).0)
            .collect();
        assert_ne!(first, second);
    }

    #[test]
    fn a_new_order_fades_through_the_input() {
        let rate = 1_000.0; // 10 samples per half of the fade
        let mut chain = Chain::new(rate);
        chain.reverb.set(&ReverbSettings {
            mix: 0.0,
            ..ReverbSettings::default()
        });
        let mut settings = off(Order::default());
        settings.degrade.on = true;
        settings.degrade.bits = 2.0;
        chain.set(&settings);
        chain.reset();
        // 2 bits round 0.3 to 0.5.
        assert!((chain.process(0.3, 0.3).0 - 0.5).abs() < 1e-6);
        settings.order = Order::from_index(5);
        chain.set(&settings);
        // The same order again doesn't restart the fade.
        chain.set(&settings);
        let fade: Vec<f32> = (0..25).map(|_| chain.process(0.3, 0.3).0).collect();
        // Down to the input, 0.3, the switch, and back up to the degraded 0.5.
        assert!((fade[0] - 0.48).abs() < 1e-3, "{fade:?}");
        assert!(fade.iter().any(|x| (x - 0.3).abs() < 1e-6), "{fade:?}");
        assert!((fade[24] - 0.5).abs() < 1e-6, "{fade:?}");
        assert_eq!(chain.order(), Order::from_index(5));
        assert!(chain.tail_seconds().unwrap() > 0.1);
    }
}
