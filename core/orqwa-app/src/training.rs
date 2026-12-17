//! What a period's training amounted to (R412): its totals against the period before, how its
//! time splits into easy, moderate and hard riding, and how fast fitness is rising.

use std::time::Duration;

use orqwa_domain::profile::Profile;
use orqwa_domain::units::{Joules, Meters, Watts};

use crate::HistoryEntry;
use crate::analysis::{day_loads, local_day};

/// The polarization index above which training counts as polarized (Treff et al. 2019).
const POLARIZED_ABOVE: f64 = 2.0;
/// The share of easy riding from which the rest is too little to call a pattern.
const BASE_FROM: f64 = 0.95;
/// Days over which the ramp of fitness is taken.
const RAMP_DAYS: i64 = 7;

/// The rides of some days added up; simulated ones are left out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Totals {
    /// How many rides.
    pub rides: u32,
    /// Their riding time.
    pub time: Duration,
    /// Their distance.
    pub distance: Meters,
    /// Their climbing.
    pub climbing: Meters,
    /// Their training stress (TSS).
    pub stress: f64,
    /// Their mechanical work.
    pub work: Joules,
    /// Time in each power zone of the rider's zones today.
    pub power_zones: [Duration; 7],
}

/// How training time spreads over intensities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// Nearly all of it easy.
    Base,
    /// Mostly easy, more moderate than hard.
    Pyramidal,
    /// Mostly easy, the rest hard rather than moderate.
    Polarized,
    /// More moderate than easy or hard.
    Threshold,
    /// More hard than easy or moderate.
    HighIntensity,
    /// Mostly easy, with no clear lean in the rest.
    Mixed,
}

/// The shares of easy (power zones 1–2), moderate (3–4) and hard (5–7) riding, adding up to 1,
/// and the pattern they make.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Intensity {
    /// Easy, moderate and hard.
    pub shares: [f64; 3],
    /// What such a split is called.
    pub pattern: Pattern,
}

/// A period's training at a glance.
#[derive(Debug, Clone, PartialEq)]
pub struct Overview {
    /// The period's rides.
    pub period: Totals,
    /// Those of as many days just before; `None` if the rider had not ridden by then.
    pub before: Option<Totals>,
    /// The split of its time; `None` without power.
    pub intensity: Option<Intensity>,
    /// How much fitness changed over the last seven days.
    pub ramp: f64,
}

/// The training from local day `first` to `last`, time in zones by `profile`'s zones today;
/// local time is `utc_offset_s` ahead of UTC.
#[must_use]
pub fn overview(
    history: &[HistoryEntry],
    profile: &Profile,
    first: i64,
    last: i64,
    utc_offset_s: i64,
) -> Overview {
    let between = |from, to| totals(history, profile, from, to, utc_offset_s);
    let period = between(first, last);
    let before = between(first - (last - first + 1), first - 1);
    let loads = day_loads(history, last - RAMP_DAYS, last, utc_offset_s);
    let ramp = loads
        .first()
        .zip(loads.last())
        .map_or(0.0, |(then, now)| now.load.fitness - then.load.fitness);
    Overview {
        intensity: intensity(&period.power_zones),
        before: (before.rides > 0).then_some(before),
        period,
        ramp,
    }
}

fn totals(
    history: &[HistoryEntry],
    profile: &Profile,
    first: i64,
    last: i64,
    utc_offset_s: i64,
) -> Totals {
    let mut totals = Totals::default();
    let rides = history
        .iter()
        .map(|entry| &entry.record)
        .filter(|record| !record.simulated)
        .filter(|record| (first..=last).contains(&local_day(record.start, utc_offset_s)));
    for record in rides {
        let summary = &record.summary;
        totals.rides += 1;
        totals.time += summary.elapsed;
        totals.distance.0 += summary.distance.0;
        totals.climbing.0 += summary.elevation_gain.0;
        totals.stress += summary.training_stress.unwrap_or(0.0);
        totals.work.0 += summary.work.map_or(0.0, |work| work.0);
        if let Some(analysis) = &record.analysis {
            let zones: [Duration; 7] = analysis
                .power_histogram
                .zones(|watts| profile.power_zone(Watts(watts)));
            for (total, zone) in totals.power_zones.iter_mut().zip(zones) {
                *total += zone;
            }
        }
    }
    totals
}

/// The split of time in the seven power zones; `None` without any.
#[must_use]
pub fn intensity(power_zones: &[Duration; 7]) -> Option<Intensity> {
    let seconds = |zones: &[Duration]| zones.iter().map(Duration::as_secs_f64).sum::<f64>();
    let total = seconds(power_zones);
    (total > 0.0).then(|| {
        let shares = [
            seconds(&power_zones[..2]) / total,
            seconds(&power_zones[2..4]) / total,
            seconds(&power_zones[4..]) / total,
        ];
        Intensity {
            shares,
            pattern: pattern(shares),
        }
    })
}

fn pattern([easy, moderate, hard]: [f64; 3]) -> Pattern {
    if easy >= BASE_FROM {
        Pattern::Base
    } else if moderate >= easy && moderate >= hard {
        Pattern::Threshold
    } else if hard >= easy {
        Pattern::HighIntensity
    } else if moderate > hard {
        Pattern::Pyramidal
    // The polarization index, log10(easy / moderate · hard · 100); endless without moderate.
    } else if moderate <= 0.0 || (easy / moderate * hard * 100.0).log10() > POLARIZED_ABOVE {
        Pattern::Polarized
    } else {
        Pattern::Mixed
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::time::SystemTime;

    use orqwa_domain::recording::{Histogram, RideAnalysis, RideSummary};
    use orqwa_storage::rides::RideRecord;

    use super::*;

    const TODAY: i64 = 20_000;

    /// An hour at `watts`, `days_ago`, worth 50 TSS.
    fn ride(days_ago: u32, watts: u32) -> HistoryEntry {
        let start = SystemTime::UNIX_EPOCH
            + Duration::from_hours(24) * (u32::try_from(TODAY).unwrap() - days_ago);
        HistoryEntry {
            fit: PathBuf::from(format!("{days_ago}.fit")),
            record: RideRecord {
                route: "Gurten".to_owned(),
                start,
                summary: RideSummary {
                    elapsed: Duration::from_hours(1),
                    distance: Meters(30_000.0),
                    training_stress: Some(50.0),
                    work: Some(Joules(700_000.0)),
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
                uploads: BTreeMap::new(),
                analysis: Some(RideAnalysis {
                    power_histogram: Histogram(BTreeMap::from([(watts, 3600.0)])),
                    ..RideAnalysis::default()
                }),
            },
            route_record: false,
            climb_records: Vec::new(),
            segment_records: Vec::new(),
            power_records: Vec::new(),
        }
    }

    fn rider() -> Profile {
        Profile {
            ftp: Watts(200.0),
            ..Profile::default()
        }
    }

    #[test]
    fn a_period_is_set_against_as_many_days_before_it() {
        let mut simulated = ride(1, 130);
        simulated.record.simulated = true;
        // A week: today and six days ago are in it, seven and thirteen before, fourteen older.
        let history = [
            ride(0, 130),
            ride(6, 130),
            ride(7, 130),
            ride(14, 130),
            simulated,
        ];

        let week = overview(&history, &rider(), TODAY - 6, TODAY, 0);

        assert_eq!(week.period.rides, 2);
        assert_eq!(week.period.time, Duration::from_hours(2));
        assert_eq!(week.period.work, Joules(1_400_000.0));
        assert!((week.period.stress - 100.0).abs() < 1e-9);
        assert_eq!(week.before.unwrap().rides, 1);
    }

    #[test]
    fn nothing_is_compared_with_days_before_the_first_ride() {
        let week = overview(&[ride(2, 130)], &rider(), TODAY - 6, TODAY, 0);

        assert_eq!(week.before, None);
    }

    #[test]
    fn fitness_ramps_up_with_training_and_down_with_rest() {
        let training: Vec<HistoryEntry> = (0..20).map(|ago| ride(ago, 130)).collect();
        let resting: Vec<HistoryEntry> = (10..30).map(|ago| ride(ago, 130)).collect();
        let ramp =
            |history: &[HistoryEntry]| overview(history, &rider(), TODAY - 41, TODAY, 0).ramp;

        assert!(ramp(&training) > 0.0);
        assert!(ramp(&resting) < 0.0);
        assert!(ramp(&[]).abs() < 1e-9);
    }

    #[test]
    fn zones_group_into_easy_moderate_and_hard() {
        let minutes = [10, 50, 15, 5, 10, 6, 4].map(Duration::from_mins);

        let split = intensity(&minutes).unwrap();

        for (share, expected) in split.shares.into_iter().zip([0.6, 0.2, 0.2]) {
            assert!((share - expected).abs() < 1e-9, "{split:?}");
        }
        assert_eq!(intensity(&[Duration::ZERO; 7]), None);
    }

    #[test]
    fn splits_are_named_as_in_the_literature() {
        // The typical splits of Treff et al. 2019, and the edges around them.
        assert_eq!(pattern([0.80, 0.05, 0.15]), Pattern::Polarized);
        assert_eq!(pattern([0.60, 0.14, 0.26]), Pattern::Polarized);
        assert_eq!(pattern([0.80, 0.0, 0.20]), Pattern::Polarized);
        assert_eq!(pattern([0.70, 0.20, 0.10]), Pattern::Pyramidal);
        assert_eq!(pattern([0.40, 0.50, 0.10]), Pattern::Threshold);
        assert_eq!(pattern([0.30, 0.20, 0.50]), Pattern::HighIntensity);
        assert_eq!(pattern([0.98, 0.01, 0.01]), Pattern::Base);
        assert_eq!(
            pattern([0.50, 0.24, 0.26]),
            Pattern::Mixed,
            "an index of 1.7"
        );
    }
}
