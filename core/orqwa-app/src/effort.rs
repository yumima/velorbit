//! What one ride asked of the rider (R417): the anaerobic reserve (W′) they had left along it
//! and its hard efforts, from its samples.

use std::time::{Duration, SystemTime};

use orqwa_domain::recording::Sample;
use orqwa_domain::units::{Joules, Kilograms, Watts};
use orqwa_session::ftp_estimate::estimate_ftp;
use orqwa_session::intervals::{Interval, intervals};
use orqwa_session::w_prime::{Capacity, balance};
use orqwa_storage::rides::RideRecord;

use crate::HistoryEntry;
use crate::analysis::{FTP_ESTIMATE_PERIOD, best_efforts, model_efforts};

/// The reserve taken for a rider whose best efforts do not show one: the usual assumption, as in
/// `GoldenCheetah`.
const ASSUMED_W_PRIME: Joules = Joules(20_000.0);
/// How far the critical power of the rider's best efforts may be from their FTP for its W′ to be
/// taken: further off, the efforts were not all-out or the FTP is out of date.
const MODEL_WITHIN: f64 = 0.1;
/// The least reserve taken from the best efforts. A rider who only rides steadily has a power
/// curve so flat that the model gives them next to none, and every climb would empty it.
const LEAST_W_PRIME: Joules = Joules(8_000.0);

/// What a ride asked of the rider.
#[derive(Debug, Clone, PartialEq)]
pub struct RideEffort {
    /// The FTP it is held against; see [`ftp_for`].
    pub ftp: Watts,
    /// What the rider could hold at the time.
    pub capacity: Capacity,
    /// Whether the reserve is assumed rather than shown by their best efforts.
    pub assumed: bool,
    /// The reserve left at each moment; empty without power.
    pub balance: Vec<(Duration, Joules)>,
    /// The hard efforts, in order.
    pub intervals: Vec<Interval>,
}

/// The FTP to hold the ride `record` against: that of `today` for a ride of the 90 days before
/// `now`, which a rider who corrects their FTP means too, and the one it was saved with for an
/// older ride, when the rider was another.
#[must_use]
pub fn ftp_for(record: &RideRecord, today: Watts, now: SystemTime) -> Watts {
    let recent = now
        .duration_since(record.start)
        .is_ok_and(|age| age <= FTP_ESTIMATE_PERIOD);
    if recent { today } else { record.summary.ftp }
}

/// The effort of the ride `record` with `samples` among the rider's `history`, for a rider of
/// `ftp`; `None` without one.
#[must_use]
pub fn ride_effort(
    samples: &[Sample],
    record: &RideRecord,
    history: &[HistoryEntry],
    ftp: Watts,
) -> Option<RideEffort> {
    if ftp.0 <= 0.0 {
        return None;
    }
    let shown = shown_capacity(record, history, ftp);
    let capacity = shown.unwrap_or(Capacity {
        critical_power: ftp,
        w_prime: ASSUMED_W_PRIME,
    });
    Some(RideEffort {
        ftp,
        capacity,
        assumed: shown.is_none(),
        balance: balance(samples, capacity),
        intervals: intervals(samples, ftp),
    })
}

/// The capacity the rider's best efforts of the 90 days up to and with this ride show, if it
/// agrees with `ftp`.
fn shown_capacity(record: &RideRecord, history: &[HistoryEntry], ftp: Watts) -> Option<Capacity> {
    let from = record.start.checked_sub(FTP_ESTIMATE_PERIOD);
    let recent = history.iter().filter(|entry| {
        entry.record.start <= record.start && from.is_none_or(|from| entry.record.start >= from)
    });
    // In watts, whatever the rider weighed.
    let efforts = best_efforts(recent, Kilograms(0.0), false);
    let estimate = estimate_ftp(&model_efforts(&efforts, None))?;
    let close = (estimate.ftp.0 - ftp.0).abs() <= MODEL_WITHIN * ftp.0;
    let w_prime = estimate
        .w_prime
        .filter(|w| close && w.0 >= LEAST_W_PRIME.0)?;
    Some(Capacity {
        critical_power: estimate.ftp,
        w_prime,
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use orqwa_domain::recording::{PowerCurve, RideAnalysis, RideSummary};
    use orqwa_domain::units::{Meters, MetersPerSecond};

    use super::*;

    const DAY: Duration = Duration::from_hours(24);
    const FTP: Watts = Watts(250.0);

    /// A ride `day` days after 1970 at an FTP of 250 W, its best efforts following critical
    /// power and 18 kJ of reserve.
    fn ride(day: u32, critical_power: f64) -> HistoryEntry {
        ride_with(day, critical_power, 18_000.0)
    }

    fn ride_with(day: u32, critical_power: f64, w_prime: f64) -> HistoryEntry {
        let curve = [120, 180, 300, 480, 720, 1200]
            .into_iter()
            .map(|s: u32| {
                let power = critical_power + w_prime / (f64::from(s) + 25.0);
                (Duration::from_secs(u64::from(s)), Watts(power))
            })
            .collect();
        HistoryEntry {
            fit: PathBuf::from(format!("{day}.fit")),
            route_record: false,
            climb_records: Vec::new(),
            segment_records: Vec::new(),
            power_records: Vec::new(),
            record: RideRecord {
                route: "Gurten".to_owned(),
                start: SystemTime::UNIX_EPOCH + DAY * day,
                summary: RideSummary {
                    ftp: FTP,
                    ..RideSummary::default()
                },
                route_key: None,
                route_time: None,
                climbs: Vec::new(),
                segments: Vec::new(),
                name: None,
                ftp_estimate: None,
                rider_mass: None,
                simulated: false,
                assisted: false,
                speed_from_gears: false,
                trainer_short: false,
                trainer: None,
                shifter: None,
                analysis: Some(RideAnalysis {
                    power_curve: PowerCurve(curve),
                    ..RideAnalysis::default()
                }),
                uploads: std::collections::BTreeMap::new(),
            },
        }
    }

    fn samples(power: f64) -> Vec<Sample> {
        (0..120)
            .map(|s| Sample {
                elapsed: Duration::from_secs(s),
                location: None,
                distance: Meters(0.0),
                speed: MetersPerSecond(8.0),
                power: Some(Watts(power)),
                cadence: None,
                heart_rate: None,
            })
            .collect()
    }

    #[test]
    fn the_reserve_comes_from_the_best_efforts_up_to_the_ride() {
        let history = [ride(200, 290.0), ride(100, 252.0), ride(5, 250.0)];

        let effort = ride_effort(&samples(300.0), &history[1].record, &history, FTP).unwrap();

        assert!(!effort.assumed, "the later ride and the old one stay out");
        assert!((effort.capacity.critical_power.0 - 252.0).abs() <= 3.0);
        assert!((effort.capacity.w_prime.0 - 18_000.0).abs() < 1_500.0);
        assert_eq!(effort.balance.len(), 120);
        assert_eq!(effort.intervals.len(), 1);
    }

    #[test]
    fn efforts_far_from_the_ftp_do_not_show_the_reserve() {
        let history = [ride(100, 190.0)];

        let effort = ride_effort(&samples(200.0), &history[0].record, &history, FTP).unwrap();

        assert!(effort.assumed);
        assert_eq!(effort.capacity.critical_power, Watts(250.0));
        assert_eq!(effort.capacity.w_prime, ASSUMED_W_PRIME);
    }

    #[test]
    fn a_rider_who_only_rides_steadily_keeps_a_plausible_reserve() {
        let history = [ride_with(100, 250.0, 5_200.0)];

        let effort = ride_effort(&samples(255.0), &history[0].record, &history, FTP).unwrap();

        assert!(effort.assumed);
        assert_eq!(effort.capacity.w_prime, ASSUMED_W_PRIME);
    }

    #[test]
    fn no_effort_without_an_ftp() {
        let record = ride(100, 250.0).record;
        assert_eq!(ride_effort(&samples(200.0), &record, &[], Watts(0.0)), None);
    }

    #[test]
    fn a_corrected_ftp_counts_for_recent_rides_only() {
        let record = ride(100, 250.0).record;
        let days_later = |days| ftp_for(&record, Watts(171.0), record.start + DAY * days);
        assert_eq!(days_later(2), Watts(171.0));
        assert_eq!(days_later(200), FTP);
    }
}
