//! How much of their anaerobic reserve (W′) a rider had left through a ride (R417): the work
//! they can still do above critical power. It empties by the work done above critical power and
//! refills below it, faster the further below and the emptier it is: the differential form
//! `GoldenCheetah` offers (Froncioni and Clarke), `dW/dt = (CP − P) · (W′ − W) / W′`.

use std::time::Duration;

use orqwa_domain::recording::Sample;
use orqwa_domain::units::{Joules, Watts};

use crate::analysis::MAX_HOLD_S;

/// What a rider can hold: critical power for long, and the work above it once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capacity {
    /// The power held without drawing on the reserve.
    pub critical_power: Watts,
    /// The full reserve.
    pub w_prime: Joules,
}

/// The reserve left at each sample, starting full. It falls below zero where the rider did more
/// than `capacity` allows, which shows `capacity` is too low. Seconds without power and pauses
/// refill it as rest does. Empty without power or a usable capacity.
#[must_use]
pub fn balance(samples: &[Sample], capacity: Capacity) -> Vec<(Duration, Joules)> {
    let (critical_power, full) = (capacity.critical_power.0, capacity.w_prime.0);
    if critical_power <= 0.0 || full <= 0.0 || samples.iter().all(|s| s.power.is_none()) {
        return Vec::new();
    }
    let mut left = full;
    let mut previous = samples.first().map_or(Duration::ZERO, |s| s.elapsed);
    samples
        .iter()
        .map(|sample| {
            let time = sample.elapsed.saturating_sub(previous);
            previous = sample.elapsed;
            let power = if time.as_secs() > MAX_HOLD_S {
                0.0
            } else {
                sample.power.map_or(0.0, |p| p.0)
            };
            let above = power - critical_power;
            let seconds = time.as_secs_f64();
            if above > 0.0 {
                left -= above * seconds;
            } else {
                // The equation solved over the interval, so a long pause refills it no further
                // than full.
                left = full - (full - left) * (above / full * seconds).exp();
            }
            (sample.elapsed, Joules(left))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use orqwa_domain::units::{Meters, MetersPerSecond};

    use super::*;

    const RIDER: Capacity = Capacity {
        critical_power: Watts(250.0),
        w_prime: Joules(20_000.0),
    };

    /// One sample per second, `stretches` of seconds at a power.
    fn ride(stretches: &[(u64, f64)]) -> Vec<Sample> {
        let powers = stretches
            .iter()
            .flat_map(|&(seconds, power)| (0..seconds).map(move |_| power));
        // The first sample has no time before it.
        std::iter::once(0.0)
            .chain(powers)
            .zip(0..)
            .map(|(power, second)| sample(second, power))
            .collect()
    }

    fn sample(second: u64, power: f64) -> Sample {
        Sample {
            elapsed: Duration::from_secs(second),
            location: None,
            distance: Meters(0.0),
            speed: MetersPerSecond(8.0),
            power: Some(Watts(power)),
            cadence: None,
            heart_rate: None,
        }
    }

    fn last(samples: &[Sample]) -> f64 {
        balance(samples, RIDER).last().unwrap().1.0
    }

    #[test]
    fn work_above_critical_power_empties_the_reserve() {
        // 100 W above for 200 s is all of 20 kJ.
        assert!(last(&ride(&[(200, 350.0)])).abs() < 1e-6);
        assert!((last(&ride(&[(100, 350.0)])) - 10_000.0).abs() < 1e-6);
        // Beyond what the rider should have: shown, not hidden.
        assert!(last(&ride(&[(210, 350.0)])) < 0.0);
    }

    #[test]
    fn riding_at_critical_power_costs_nothing_and_easier_refills() {
        assert!((last(&ride(&[(3600, 250.0)])) - 20_000.0).abs() < 1e-6);
        let emptied = (150, 350.0);
        let easy = last(&ride(&[emptied, (120, 200.0)]));
        let easier = last(&ride(&[emptied, (120, 100.0)]));
        assert!(5_000.0 < easy && easy < easier && easier < 20_000.0);
    }

    #[test]
    fn a_pause_refills_like_rest_and_never_beyond_full() {
        let mut samples = ride(&[(150, 350.0)]);
        samples.push(sample(150 + 3 * 3600, 350.0));

        let left = last(&samples);

        assert!((19_900.0..=20_000.0).contains(&left), "{left}");
    }

    #[test]
    fn nothing_without_power_or_capacity() {
        let mut silent = ride(&[(60, 200.0)]);
        for sample in &mut silent {
            sample.power = None;
        }
        assert_eq!(balance(&silent, RIDER), []);
        let none = Capacity {
            critical_power: Watts(0.0),
            ..RIDER
        };
        assert_eq!(balance(&ride(&[(60, 200.0)]), none), []);
    }
}
