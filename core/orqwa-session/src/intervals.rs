//! The hard efforts of a ride found in its power (R417), planned or not: a climb, a sprint or
//! the repeats of a workout, so they can be compared without marking laps.

use std::time::Duration;

use orqwa_domain::recording::Sample;
use orqwa_domain::units::{BeatsPerMinute, Rpm, Watts};

use crate::analysis::MAX_HOLD_S;

/// The share of FTP an effort starts at; it lasts while power stays above [`EASES_BELOW`].
const STARTS_FROM: f64 = 0.9;
const EASES_BELOW: f64 = 0.8;
/// Power is averaged over this many seconds to tell whether the rider is in an effort.
const SMOOTH_S: usize = 5;
/// How long power may ease without ending an effort: a tenth of the effort so far, within these
/// seconds. Freewheeling through a bend does not cut a climb in two, and the rest between
/// short repeats still does.
const EASE_S: (usize, usize) = (10, 30);
/// An effort counts from 30 s, at this share of FTP or more on average.
const LONG_S: usize = 30;
const LONG_FROM: f64 = 0.88;
/// Sprints count from 10 s, if they are as hard as this share of FTP.
const SPRINT_S: usize = 10;
const SPRINT_FROM: f64 = 1.5;
/// Longer recordings than a week hold a broken clock, not a ride.
const LONGEST_S: usize = 7 * 86_400;

/// One hard effort.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    /// When it started, from the start of the ride.
    pub start: Duration,
    /// How long it lasted.
    pub duration: Duration,
    /// Its average power.
    pub avg_power: Watts,
    /// Its average heart rate, where known.
    pub avg_heart_rate: Option<BeatsPerMinute>,
    /// Its highest heart rate, where known.
    pub max_heart_rate: Option<BeatsPerMinute>,
    /// Its average cadence while pedalling, where known.
    pub avg_cadence: Option<Rpm>,
}

/// The hard efforts of a ride for a rider of `ftp`, in order.
#[must_use]
pub fn intervals(samples: &[Sample], ftp: Watts) -> Vec<Interval> {
    let Some(powers) = by_second(samples).filter(|_| ftp.0 > 0.0) else {
        return Vec::new();
    };
    let smooth = smoothed(&powers);
    efforts(&powers, &smooth, ftp, EASES_BELOW)
        .into_iter()
        .map(|(start, stop)| interval(samples, &powers, start, stop))
        .collect()
}

/// The first second of each effort and the one after its last, for efforts that last while
/// power stays above `eases_below` of FTP.
fn efforts(powers: &[f64], smooth: &[f64], ftp: Watts, eases_below: f64) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut second = 0;
    while second < smooth.len() {
        if smooth[second] < STARTS_FROM * ftp.0 {
            second += 1;
            continue;
        }
        let end = effort_end(smooth, second, eases_below * ftp.0);
        let effort = trimmed(&powers[second..end], ftp, eases_below)
            .map(|(from, to)| (second + from, second + to))
            .filter(|&(from, to)| counts(&powers[from..to], ftp));
        if let Some(effort) = effort {
            found.push(effort);
        } else if eases_below < STARTS_FROM {
            // Not hard enough as a whole, but a sprint or a hard block may lead into tempo.
            let within = efforts(&powers[second..end], &smooth[second..end], ftp, STARTS_FROM);
            found.extend(within.iter().map(|(from, to)| (second + from, second + to)));
        }
        second = end;
    }
    found
}

/// Power at each whole second from the start of the ride: short gaps hold the power before
/// them, longer ones are a pause without any. `None` without power.
fn by_second(samples: &[Sample]) -> Option<Vec<f64>> {
    let seconds = |s: &Sample| usize::try_from(s.elapsed.as_secs()).unwrap_or(usize::MAX);
    let last = seconds(samples.last()?);
    if last > LONGEST_S || samples.iter().all(|s| s.power.is_none()) {
        return None;
    }
    let hold = usize::try_from(MAX_HOLD_S).unwrap_or(0);
    let mut powers = vec![0.0; last + 1];
    for (i, sample) in samples.iter().enumerate() {
        let at = seconds(sample);
        let next = samples.get(i + 1).map_or(at + 1, seconds);
        let until = if next > at + hold {
            at + 1
        } else {
            next.max(at + 1)
        };
        let power = sample.power.map_or(0.0, |p| p.0);
        for held in powers.iter_mut().take(until).skip(at) {
            *held = power;
        }
    }
    Some(powers)
}

/// Each second averaged with those around it.
fn smoothed(powers: &[f64]) -> Vec<f64> {
    let reach = SMOOTH_S / 2;
    (0..powers.len())
        .map(|i| mean(&powers[i.saturating_sub(reach)..(i + reach + 1).min(powers.len())]))
        .collect()
}

/// Where the effort starting at `start` ends: the first second of an easing too long for it.
fn effort_end(smooth: &[f64], start: usize, eases_below: f64) -> usize {
    let mut eased: Option<usize> = None;
    for (i, &power) in smooth.iter().enumerate().skip(start) {
        if power >= eases_below {
            eased = None;
            continue;
        }
        let since = *eased.get_or_insert(i);
        if i - since >= ((since - start) / 10).clamp(EASE_S.0, EASE_S.1) {
            return since;
        }
    }
    eased.unwrap_or(smooth.len())
}

/// `powers` without the seconds at either end that only averaging made part of the effort.
fn trimmed(powers: &[f64], ftp: Watts, eases_below: f64) -> Option<(usize, usize)> {
    let from = powers.iter().position(|&p| p >= STARTS_FROM * ftp.0)?;
    let to = powers.iter().rposition(|&p| p >= eases_below * ftp.0)?;
    (from <= to).then_some((from, to + 1))
}

fn counts(powers: &[f64], ftp: Watts) -> bool {
    let average = mean(powers);
    (powers.len() >= LONG_S && average >= LONG_FROM * ftp.0)
        || (powers.len() >= SPRINT_S && average >= SPRINT_FROM * ftp.0)
}

fn interval(samples: &[Sample], powers: &[f64], start: usize, stop: usize) -> Interval {
    let within: Vec<&Sample> = samples
        .iter()
        .filter(|s| (start as u64..stop as u64).contains(&s.elapsed.as_secs()))
        .collect();
    let heart_rates: Vec<f64> = within
        .iter()
        .filter_map(|s| s.heart_rate.map(|h| h.0))
        .collect();
    let cadences: Vec<f64> = within
        .iter()
        .filter_map(|s| s.cadence.map(|c| c.0))
        .filter(|&c| c > 0.0)
        .collect();
    let known = |values: &[f64]| (!values.is_empty()).then(|| mean(values));
    Interval {
        start: Duration::from_secs(start as u64),
        duration: Duration::from_secs((stop - start) as u64),
        avg_power: Watts(mean(&powers[start..stop])),
        avg_heart_rate: known(&heart_rates).map(BeatsPerMinute),
        max_heart_rate: heart_rates
            .iter()
            .copied()
            .reduce(f64::max)
            .map(BeatsPerMinute),
        avg_cadence: known(&cadences).map(Rpm),
    }
}

fn mean(values: &[f64]) -> f64 {
    #[allow(clippy::cast_precision_loss)] // seconds of a ride
    let count = values.len().max(1) as f64;
    values.iter().sum::<f64>() / count
}

#[cfg(test)]
mod tests {
    use orqwa_domain::units::{Meters, MetersPerSecond};

    use super::*;

    const FTP: Watts = Watts(250.0);

    /// One sample per second, `stretches` of seconds at a share of FTP; power a little uneven,
    /// as a trainer holds it.
    fn ride(stretches: &[(u64, f64)]) -> Vec<Sample> {
        stretches
            .iter()
            .flat_map(|&(seconds, share)| (0..seconds).map(move |_| share))
            .zip(0_u64..)
            .map(|(share, second)| {
                let uneven = [0.96, 1.03, 1.0, 1.04, 0.97][usize::try_from(second % 5).unwrap()];
                Sample {
                    elapsed: Duration::from_secs(second),
                    location: None,
                    distance: Meters(0.0),
                    speed: MetersPerSecond(8.0),
                    power: Some(Watts(FTP.0 * share * uneven)),
                    cadence: Some(Rpm(if share > 0.0 { 90.0 } else { 0.0 })),
                    heart_rate: Some(BeatsPerMinute(100.0 + 60.0 * share)),
                }
            })
            .collect()
    }

    /// `(start, duration)` in seconds.
    fn found(stretches: &[(u64, f64)]) -> Vec<(u64, u64)> {
        intervals(&ride(stretches), FTP)
            .iter()
            .map(|i| (i.start.as_secs(), i.duration.as_secs()))
            .collect()
    }

    fn near(found: &[(u64, u64)], expected: &[(u64, u64)]) {
        let close = |a: u64, b: u64| a.abs_diff(b) <= 3;
        assert!(
            found.len() == expected.len()
                && found
                    .iter()
                    .zip(expected)
                    .all(|(f, e)| close(f.0, e.0) && close(f.1, e.1)),
            "{found:?}, not {expected:?}"
        );
    }

    #[test]
    fn the_repeats_of_a_workout_are_found_with_their_figures() {
        let ride = ride(&[(600, 0.6), (300, 1.15), (300, 0.5), (300, 1.15), (600, 0.5)]);

        let found = intervals(&ride, FTP);

        let times: Vec<(u64, u64)> = found
            .iter()
            .map(|i| (i.start.as_secs(), i.duration.as_secs()))
            .collect();
        near(&times, &[(600, 300), (1200, 300)]);
        assert!((found[0].avg_power.0 - 287.5).abs() < 2.0);
        assert!((found[0].avg_heart_rate.unwrap().0 - 169.0).abs() < 1.0);
        assert_eq!(found[0].avg_cadence, Some(Rpm(90.0)));
    }

    #[test]
    fn sprints_and_short_repeats_stay_apart() {
        near(
            &found(&[(300, 0.6), (15, 3.5), (165, 0.5), (15, 3.5), (300, 0.5)]),
            &[(300, 15), (480, 15)],
        );
        near(
            &found(&[(300, 0.6), (40, 1.3), (20, 0.5), (40, 1.3), (300, 0.5)]),
            &[(300, 40), (360, 40)],
        );
    }

    #[test]
    fn a_short_easing_does_not_cut_a_long_effort_in_two() {
        near(
            &found(&[(300, 0.6), (600, 0.97), (15, 0.0), (585, 0.97), (300, 0.5)]),
            &[(300, 1200)],
        );
    }

    #[test]
    fn hard_riding_that_goes_over_into_tempo_is_found() {
        near(&found(&[(300, 0.6), (10, 3.0), (1200, 0.82)]), &[(300, 10)]);
        near(
            &found(&[(300, 0.6), (240, 1.1), (1200, 0.82), (15, 3.0), (600, 0.82)]),
            &[(300, 240), (1740, 15)],
        );
    }

    #[test]
    fn steady_riding_below_threshold_and_short_surges_are_no_efforts() {
        near(&found(&[(600, 0.65), (1200, 0.85), (600, 0.65)]), &[]);
        near(&found(&[(600, 0.65), (12, 1.1), (600, 0.65)]), &[]);
        assert_eq!(intervals(&ride(&[(600, 1.1)]), Watts(0.0)), []);
        assert_eq!(intervals(&[], FTP), []);
    }

    #[test]
    fn an_effort_ends_at_a_pause_and_at_the_end_of_the_ride() {
        let mut samples = ride(&[(120, 1.1)]);
        let after: Vec<Sample> = ride(&[(60, 1.1)])
            .into_iter()
            .map(|s| Sample {
                elapsed: s.elapsed + Duration::from_secs(1000),
                ..s
            })
            .collect();
        samples.extend(after);

        let times: Vec<(u64, u64)> = intervals(&samples, FTP)
            .iter()
            .map(|i| (i.start.as_secs(), i.duration.as_secs()))
            .collect();

        near(&times, &[(0, 120), (1000, 60)]);
    }
}
