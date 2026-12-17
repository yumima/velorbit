//! The rider's power across rides (R62): the best power held over every duration among the
//! rides of a period, compared with all rides or the period before, and the records it sets;
//! the power profile against a typical keen rider (R414) and what each ride took (R415); fitness, fatigue and form and
//! the weekly totals (R64); the best efforts and FTP week by week or month by month (R65),
//! and with them the power the rider gets out of a heartbeat (R413).

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use orqwa_domain::profile::{CalorieSex, Profile};
use orqwa_domain::recording::{CURVE_DURATIONS, RECORD_DURATIONS};
use orqwa_domain::units::{BeatsPerMinute, Kilograms, Meters, Watts};
use orqwa_session::fitness::{self, Load};
use orqwa_storage::rides::RideRecord;

use crate::HistoryEntry;

/// What a period's power curve is compared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    /// All of the rider's rides.
    AllTime,
    /// The rides of the period just before, as long as the period.
    PreviousPeriod,
}

/// The best effort over one duration among a set of rides.
#[derive(Debug, Clone, PartialEq)]
pub struct BestEffort {
    /// How long the effort lasted.
    pub duration: Duration,
    /// Its average power.
    pub power: Watts,
    /// Its average power per kilogram of the rider's body mass on that ride.
    pub watts_per_kg: f64,
    /// The FIT file of the ride.
    pub fit: PathBuf,
    /// When the ride started.
    pub start: SystemTime,
}

/// A period's power curve and the one it is compared with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PowerCurves {
    /// The best efforts among the period's rides, shortest first.
    pub period: Vec<BestEffort>,
    /// The best efforts among the rides compared with, shortest first.
    pub compare: Vec<BestEffort>,
}

/// The median best efforts, in watts per kilogram, of the women and of the men who analyse their
/// power on Cycling Analytics, "serious cyclists" in its words: 5 s, 1, 5 and 20 minutes
/// (<https://www.cyclinganalytics.com/blog/2018/06/how-does-your-cycling-power-output-compare>,
/// 2018). It has none for an hour.
const MEDIAN_EFFORTS: [(Duration, f64, f64); 4] = [
    (Duration::from_secs(5), 10.03, 12.14),
    (Duration::from_mins(1), 5.91, 6.49),
    (Duration::from_mins(5), 4.29, 4.48),
    (Duration::from_mins(20), 3.80, 3.80),
];

/// How much stronger the strongest duration must be than the weakest to say so: less is within
/// what the best efforts vary by from day to day.
const UNEVEN_FROM: f64 = 1.15;

/// One axis of the power profile (R414): the rider's best power per kilogram over one duration
/// against that of a typical keen rider.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileAxis {
    /// How long the efforts lasted.
    pub duration: Duration,
    /// What a typical keen rider holds that long, in watts per kilogram.
    pub typical: f64,
    /// The period's best effort, if a ride of it lasted that long.
    pub period: Option<BestEffort>,
    /// The rider's best effort of all rides.
    pub best: Option<BestEffort>,
}

impl ProfileAxis {
    /// `effort` as a share of the typical rider's: 1 is as strong.
    #[must_use]
    pub fn share(&self, effort: &BestEffort) -> f64 {
        effort.watts_per_kg / self.typical
    }
}

/// The power profile of the rides in `history` that started within `period` before `now`, and of
/// all of them (R414). The best efforts are those per kilogram, `mass` as for [`power_curves`].
/// The typical rider is of the given `sex`, between the two where the rider did not say.
#[must_use]
pub fn power_profile(
    history: &[HistoryEntry],
    period: Option<Duration>,
    now: SystemTime,
    mass: Kilograms,
    sex: Option<CalorieSex>,
) -> Vec<ProfileAxis> {
    let curves = power_curves(history, period, Comparison::AllTime, now, mass, true);
    let at = |efforts: &[BestEffort], duration: Duration| {
        efforts
            .iter()
            .find(|e| e.duration == duration && e.watts_per_kg > 0.0)
            .cloned()
    };
    MEDIAN_EFFORTS
        .into_iter()
        .map(|(duration, women, men)| ProfileAxis {
            duration,
            typical: match sex {
                Some(CalorieSex::Female) => women,
                Some(CalorieSex::Male) => men,
                None => f64::midpoint(women, men),
            },
            period: at(&curves.period, duration),
            best: at(&curves.compare, duration),
        })
        .collect()
}

/// The durations over which the period of `profile` is strongest and weakest against the typical
/// rider; `None` for an even profile, and for one missing a duration, which may be the strongest.
#[must_use]
pub fn strongest_and_weakest(profile: &[ProfileAxis]) -> Option<(Duration, Duration)> {
    let shares: Vec<(Duration, f64)> = profile
        .iter()
        .map(|axis| Some((axis.duration, axis.share(axis.period.as_ref()?))))
        .collect::<Option<_>>()?;
    let strongest = shares.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let weakest = shares.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    (strongest.1 >= weakest.1 * UNEVEN_FROM).then_some((strongest.0, weakest.0))
}

/// The shortest ride whose powers are compared with others' (R415): normalized power says little
/// of a few minutes.
pub const COMPARED_FROM: Duration = Duration::from_mins(10);

/// The share of a ride that must have power for its variability: the average leaves out seconds
/// without, normalized power counts them as 0 W, so with gaps the two do not compare.
const STEADY_COVERAGE: f64 = 0.98;

/// What one ride took (R415), in watts or watts per kilogram.
#[derive(Debug, Clone, PartialEq)]
pub struct RidePower {
    /// When it started.
    pub start: SystemTime,
    /// The rider's name for it, else its route.
    pub name: String,
    /// How long it took.
    pub elapsed: Duration,
    /// Its average power.
    pub average: f64,
    /// Its normalized power.
    pub normalized: f64,
    /// Normalized over average power, the variability index: 1 for a perfectly steady ride.
    /// `None` if power was missing for some of it.
    pub variability: Option<f64>,
    /// The FTP it was saved with; `None` if the rider had none.
    pub ftp: Option<f64>,
    /// Its training stress (TSS).
    pub stress: Option<f64>,
}

impl RidePower {
    /// Normalized power over FTP, the intensity factor.
    #[must_use]
    pub fn intensity(&self) -> Option<f64> {
        self.ftp.map(|ftp| self.normalized / ftp)
    }
}

/// The rides of `history` with power from local day `first` to `last`, oldest first, but for
/// simulated ones and those under [`COMPARED_FROM`] (R415); `mass` and `per_kg` as for
/// [`progress`].
#[must_use]
pub fn ride_powers(
    history: &[HistoryEntry],
    first: i64,
    last: i64,
    utc_offset_s: i64,
    mass: Kilograms,
    per_kg: bool,
) -> Vec<RidePower> {
    let mut rides: Vec<RidePower> = history
        .iter()
        .map(|entry| &entry.record)
        .filter(|record| !record.simulated && record.summary.elapsed >= COMPARED_FROM)
        .filter(|record| (first..=last).contains(&local_day(record.start, utc_offset_s)))
        .filter_map(|record| {
            let summary = &record.summary;
            let mass = record.rider_mass.unwrap_or(mass).0;
            let scale = if per_kg { mass } else { 1.0 };
            let average = summary.avg_power.filter(|power| power.0 > 0.0)?;
            let normalized = summary.normalized_power?;
            // Work adds up the seconds with power only.
            let covered = summary.work.is_some_and(|work| {
                work.0 >= STEADY_COVERAGE * average.0 * summary.elapsed.as_secs_f64()
            });
            (scale > 0.0).then(|| RidePower {
                start: record.start,
                name: record.name.clone().unwrap_or_else(|| record.route.clone()),
                elapsed: summary.elapsed,
                average: average.0 / scale,
                normalized: normalized.0 / scale,
                variability: covered.then(|| normalized.0 / average.0),
                ftp: (summary.ftp.0 > 0.0).then_some(summary.ftp.0 / scale),
                stress: summary.training_stress,
            })
        })
        .collect();
    rides.sort_by_key(|ride| ride.start);
    rides
}

/// The training load of one local day (R64).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DayLoad {
    /// The day, counted from 1970-01-01.
    pub day: i64,
    /// Its stress, and the fitness, fatigue and form it leaves.
    pub load: Load,
}

/// Fitness, fatigue and form for every local day from `first` to `last` (R64), from the TSS
/// of the rides in `history`, local time `utc_offset_s` ahead of UTC. The model runs from the
/// rider's first ride, so a period starting later starts from the load built up before it.
#[must_use]
pub fn day_loads(
    history: &[HistoryEntry],
    first: i64,
    last: i64,
    utc_offset_s: i64,
) -> Vec<DayLoad> {
    let rides: Vec<(i64, f64)> = history
        .iter()
        .filter(|entry| !entry.record.simulated)
        .map(|entry| {
            let day = fitness::day_of(unix_seconds(entry.record.start), utc_offset_s);
            (day, entry.record.summary.training_stress.unwrap_or(0.0))
        })
        .collect();
    let start = rides
        .iter()
        .map(|(day, _)| *day)
        .min()
        .unwrap_or(first)
        .min(first);
    let length = usize::try_from(last - start + 1).unwrap_or(0);
    let mut stress = vec![0.0; length];
    for (day, tss) in rides {
        if let Some(total) = usize::try_from(day - start)
            .ok()
            .and_then(|i| stress.get_mut(i))
        {
            *total += tss;
        }
    }
    fitness::loads(&stress)
        .into_iter()
        .zip(start..)
        .filter(|(_, day)| *day >= first)
        .map(|(load, day)| DayLoad { day, load })
        .collect()
}

/// The durations whose best the progress follows (R65): anaerobic capacity, maximal aerobic
/// power and threshold.
pub const PROGRESS_DURATIONS: [Duration; 3] = [
    Duration::from_mins(1),
    Duration::from_mins(5),
    Duration::from_mins(20),
];

/// The best efforts the FTP estimate looks at (R65): recent enough to be the rider's form now,
/// long enough to hold some maximal ones.
pub const FTP_ESTIMATE_PERIOD: Duration = Duration::from_hours(90 * 24);

/// Periods up to this many days are followed week by week, longer ones month by month.
const WEEKS_UP_TO_DAYS: i64 = 91;

/// One week or month of the rider's progress (R65), in watts or watts per kilogram.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProgressPoint {
    /// Its first day, counted from 1970-01-01.
    pub start: i64,
    /// The best power over each of the [`PROGRESS_DURATIONS`] among its rides.
    pub bests: [Option<f64>; 3],
    /// The FTP of its last ride, as the ride was saved with.
    pub ftp: Option<f64>,
    /// The highest FTP an FTP test of it showed.
    pub test: Option<f64>,
    /// Watts of normalized power per heartbeat a minute on its endurance rides (R413), longer
    /// rides counting for more. Never per kilogram.
    pub efficiency: Option<f64>,
}

/// The longest intensity (normalized power over FTP) of an endurance ride: above it, power and
/// heart rate no longer rise together.
const ENDURANCE_INTENSITY: f64 = 0.8;
/// The shortest endurance ride whose heart rate has settled.
const ENDURANCE_TIME: Duration = Duration::from_mins(30);

/// The share of an endurance ride its heart rate must be known for: the average of a strap that
/// dropped out early is the warm-up's, not the ride's.
const HEART_RATE_COVERAGE: f64 = 0.9;

/// The watts of normalized power per heartbeat a minute of an endurance ride; `None` for other
/// rides, which compare with neither it nor each other, and without heart rate for most of it.
fn efficiency(record: &RideRecord) -> Option<f64> {
    let summary = &record.summary;
    if summary.elapsed < ENDURANCE_TIME || summary.intensity_factor? > ENDURANCE_INTENSITY {
        return None;
    }
    let known: f64 = record
        .analysis
        .as_ref()?
        .heart_rate_histogram
        .0
        .values()
        .sum();
    if known < summary.elapsed.as_secs_f64() * HEART_RATE_COVERAGE {
        return None;
    }
    let heart_rate = summary.avg_heart_rate.filter(|bpm| bpm.0 > 0.0)?;
    Some(summary.normalized_power?.0 / heart_rate.0)
}

/// The rider's progress over a period of local days.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Progress {
    /// Whether the points are months (else weeks).
    pub monthly: bool,
    /// Every week or month from the one holding the first day to the one holding the last.
    pub points: Vec<ProgressPoint>,
}

/// The rides of `history` from local day `first` to `last` week by week, or month by month for
/// a period longer than 13 weeks (R65): their best 1, 5 and 20 minutes, the FTP they were saved
/// with and the FTP tests. With `per_kg` everything is per kilogram of the rider's mass on each
/// ride (`mass` where a ride did not keep it). Simulated rides are left out.
#[must_use]
pub fn progress(
    history: &[HistoryEntry],
    first: i64,
    last: i64,
    utc_offset_s: i64,
    mass: Kilograms,
    per_kg: bool,
) -> Progress {
    let monthly = last - first + 1 > WEEKS_UP_TO_DAYS;
    let bucket_start = |day: i64| {
        if monthly {
            fitness::month_start(day)
        } else {
            fitness::week_start(day)
        }
    };
    let mut points: Vec<ProgressPoint> = Vec::new();
    let mut start = bucket_start(first);
    while start <= last {
        points.push(ProgressPoint {
            start,
            ..ProgressPoint::default()
        });
        start = if monthly {
            fitness::month_start(start + 31)
        } else {
            start + 7
        };
    }
    // Oldest first, so each point's FTP ends up the one of its last ride.
    let mut rides: Vec<&HistoryEntry> = history
        .iter()
        .filter(|entry| !entry.record.simulated)
        .collect();
    rides.sort_by_key(|entry| entry.record.start);
    // Per point, the endurance rides' seconds and their efficiency times those.
    let mut endurance = vec![(0.0, 0.0); points.len()];
    for entry in rides {
        let record = &entry.record;
        let day = fitness::day_of(unix_seconds(record.start), utc_offset_s);
        let Some((point, (seconds, weighted))) = points
            .iter_mut()
            .zip(&mut endurance)
            .find(|(point, _)| point.start == bucket_start(day))
            .filter(|_| (first..=last).contains(&day))
        else {
            continue;
        };
        let rider_mass = record.rider_mass.unwrap_or(mass).0;
        let value = |watts: Watts| {
            if !per_kg {
                watts.0
            } else if rider_mass > 0.0 {
                watts.0 / rider_mass
            } else {
                0.0
            }
        };
        if let Some(analysis) = &record.analysis {
            for (best, duration) in point.bests.iter_mut().zip(PROGRESS_DURATIONS) {
                if let Some(power) = analysis.power_curve.at(duration).map(value)
                    && best.is_none_or(|held| power > held)
                {
                    *best = Some(power);
                }
            }
        }
        point.ftp = Some(value(record.summary.ftp));
        if let Some(test) = record.ftp_estimate.map(value)
            && point.test.is_none_or(|held| test > held)
        {
            point.test = Some(test);
        }
        if let Some(efficiency) = efficiency(record) {
            let time = record.summary.elapsed.as_secs_f64();
            *seconds += time;
            *weighted += efficiency * time;
            point.efficiency = Some(*weighted / *seconds);
        }
    }
    Progress { monthly, points }
}

/// The local days `(first, last)` of the `period` before `now`, or for `None` from the first
/// of the rides in `history` (today without rides); local time `utc_offset_s` ahead of UTC.
#[must_use]
pub fn period_days(
    history: &[HistoryEntry],
    period: Option<Duration>,
    now: SystemTime,
    utc_offset_s: i64,
) -> (i64, i64) {
    let today = fitness::day_of(unix_seconds(now), utc_offset_s);
    let first = match period {
        Some(length) => {
            let days = i64::try_from(length.as_secs() / 86_400).unwrap_or(i64::MAX);
            today.saturating_sub(days) + 1
        }
        None => history
            .iter()
            .filter(|entry| !entry.record.simulated)
            .map(|entry| fitness::day_of(unix_seconds(entry.record.start), utc_offset_s))
            .min()
            .unwrap_or(today),
    };
    (first.min(today), today)
}

/// What the rider rode in one week, Monday to Sunday (R64).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeekTotals {
    /// The Monday the week starts on, counted from 1970-01-01.
    pub start: i64,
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
    /// Time in each power zone of the rider's zones today.
    pub power_zones: [Duration; 7],
    /// Time in each heart-rate zone of the rider's zones today.
    pub heart_rate_zones: [Duration; 5],
}

/// Every week from the one holding local day `first` to the one holding `last`, with the
/// rides of `history` that fall in it (R64); time in zones uses `profile`'s zones, as the
/// summary does. Local time is `utc_offset_s` ahead of UTC; simulated rides are left out.
#[must_use]
pub fn weekly(
    history: &[HistoryEntry],
    profile: &Profile,
    first: i64,
    last: i64,
    utc_offset_s: i64,
) -> Vec<WeekTotals> {
    let first_week = fitness::week_start(first);
    let mut weeks: Vec<WeekTotals> = (first_week..=last)
        .step_by(7)
        .map(|start| WeekTotals {
            start,
            ..WeekTotals::default()
        })
        .collect();
    for entry in history.iter().filter(|entry| !entry.record.simulated) {
        let record = &entry.record;
        let day = fitness::day_of(unix_seconds(record.start), utc_offset_s);
        let Some(week) = usize::try_from((fitness::week_start(day) - first_week) / 7)
            .ok()
            .filter(|_| day <= last)
            .and_then(|i| weeks.get_mut(i))
        else {
            continue;
        };
        let summary = &record.summary;
        week.rides += 1;
        week.time += summary.elapsed;
        week.distance.0 += summary.distance.0;
        week.climbing.0 += summary.elevation_gain.0;
        week.stress += summary.training_stress.unwrap_or(0.0);
        if let Some(analysis) = &record.analysis {
            let power: [Duration; 7] = analysis
                .power_histogram
                .zones(|watts| profile.power_zone(Watts(watts)));
            let heart: [Duration; 5] = analysis
                .heart_rate_histogram
                .zones(|bpm| profile.heart_rate_zone(BeatsPerMinute(bpm)));
            for (total, zone) in week.power_zones.iter_mut().zip(power) {
                *total += zone;
            }
            for (total, zone) in week.heart_rate_zones.iter_mut().zip(heart) {
                *total += zone;
            }
        }
    }
    weeks
}

/// The local day of `time`, counted from 1970-01-01, local time `utc_offset_s` ahead of UTC.
pub(crate) fn local_day(time: SystemTime, utc_offset_s: i64) -> i64 {
    fitness::day_of(unix_seconds(time), utc_offset_s)
}

fn unix_seconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The power curves of the rides in `history` that started within `period` before `now` (all
/// rides for `None`), and of the rides `comparison` names. With `per_kg`, each duration's best
/// effort is the one with the most power per kilogram, rides that did not keep the rider's mass
/// counting with `mass`.
#[must_use]
pub fn power_curves(
    history: &[HistoryEntry],
    period: Option<Duration>,
    comparison: Comparison,
    now: SystemTime,
    mass: Kilograms,
    per_kg: bool,
) -> PowerCurves {
    let ago = |length: Duration| now.checked_sub(length).unwrap_or(SystemTime::UNIX_EPOCH);
    let between = |from: Option<SystemTime>, until: Option<SystemTime>| {
        history.iter().filter(move |entry| {
            from.is_none_or(|from| entry.record.start >= from)
                && until.is_none_or(|until| entry.record.start < until)
        })
    };
    let period_start = period.map(ago);
    let compare = match (comparison, period) {
        (Comparison::AllTime, _) => best_efforts(history, mass, per_kg),
        (Comparison::PreviousPeriod, Some(length)) => best_efforts(
            between(Some(ago(length.saturating_mul(2))), period_start),
            mass,
            per_kg,
        ),
        (Comparison::PreviousPeriod, None) => Vec::new(),
    };
    PowerCurves {
        period: best_efforts(between(period_start, None), mass, per_kg),
        compare,
    }
}

/// The best effort over each of the [`CURVE_DURATIONS`] among `rides`, leaving out simulated
/// ones; see [`power_curves`] for `mass` and `per_kg`.
pub fn best_efforts<'a>(
    rides: impl IntoIterator<Item = &'a HistoryEntry>,
    mass: Kilograms,
    per_kg: bool,
) -> Vec<BestEffort> {
    let mut best: Vec<Option<BestEffort>> = vec![None; CURVE_DURATIONS.len()];
    for entry in rides {
        let record = &entry.record;
        let Some(analysis) = record.analysis.as_ref().filter(|_| !record.simulated) else {
            continue;
        };
        let mass = record.rider_mass.unwrap_or(mass);
        for &(duration, power) in &analysis.power_curve.0 {
            let Some(slot) = CURVE_DURATIONS
                .iter()
                .position(|d| *d == duration)
                .and_then(|i| best.get_mut(i))
            else {
                continue;
            };
            let effort = BestEffort {
                duration,
                power,
                watts_per_kg: if mass.0 > 0.0 { power.0 / mass.0 } else { 0.0 },
                fit: entry.fit.clone(),
                start: record.start,
            };
            let value = |e: &BestEffort| if per_kg { e.watts_per_kg } else { e.power.0 };
            if slot
                .as_ref()
                .is_none_or(|held| value(&effort) > value(held))
            {
                *slot = Some(effort);
            }
        }
    }
    best.into_iter().flatten().collect()
}

/// `efforts` as the power model is fitted to them: in watts or, for a curve per kilogram, in what
/// each effort's watts per kilogram are at `mass`. Divided by `mass`, the model then lies on that
/// curve whatever the rider weighed on each ride.
#[must_use]
pub fn model_efforts(
    efforts: &[BestEffort],
    per_kg_at: Option<Kilograms>,
) -> Vec<(Duration, Watts)> {
    efforts
        .iter()
        .map(|effort| {
            let power = per_kg_at.map_or(effort.power, |mass| Watts(effort.watts_per_kg * mass.0));
            (effort.duration, power)
        })
        .collect()
}

/// The rider's best power over each of the [`RECORD_DURATIONS`] among `rides`, leaving out
/// simulated ones.
pub(crate) fn record_powers<'a>(
    rides: impl IntoIterator<Item = &'a RideRecord>,
) -> [Option<Watts>; RECORD_DURATIONS.len()] {
    let mut best = [None; RECORD_DURATIONS.len()];
    for record in rides.into_iter().filter(|r| !r.simulated) {
        let Some(analysis) = &record.analysis else {
            continue;
        };
        for (held, duration) in best.iter_mut().zip(RECORD_DURATIONS) {
            if let Some(power) = analysis.power_curve.at(duration)
                && held.is_none_or(|h: Watts| power.0 > h.0)
            {
                *held = Some(power);
            }
        }
    }
    best
}

/// The [`RECORD_DURATIONS`] over which `record` holds the rider's best power, `records` as
/// [`record_powers`] found them.
pub(crate) fn power_records(
    record: &RideRecord,
    records: &[Option<Watts>; RECORD_DURATIONS.len()],
) -> Vec<Duration> {
    let Some(analysis) = record.analysis.as_ref().filter(|_| !record.simulated) else {
        return Vec::new();
    };
    RECORD_DURATIONS
        .into_iter()
        .zip(records)
        .filter(|(duration, best)| best.is_some() && analysis.power_curve.at(*duration) == **best)
        .map(|(duration, _)| duration)
        .collect()
}

#[cfg(test)]
mod tests {
    use orqwa_domain::recording::{PowerCurve, RideAnalysis, RideSummary};
    use orqwa_domain::units::Joules;

    use super::*;

    const DAY: Duration = Duration::from_hours(24);

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + DAY * 20_000
    }

    /// A ride `days_ago` with the given best powers per duration in seconds.
    fn ride(days_ago: u32, curve: &[(u64, f64)], mass: Option<f64>) -> HistoryEntry {
        HistoryEntry {
            fit: PathBuf::from(format!("{days_ago}.fit")),
            record: RideRecord {
                route: "Gurten".to_owned(),
                start: now() - DAY * days_ago,
                summary: RideSummary::default(),
                route_key: None,
                route_time: None,
                climbs: Vec::new(),
                segments: Vec::new(),
                name: None,
                ftp_estimate: None,
                rider_mass: mass.map(Kilograms),
                simulated: false,
                assisted: false,
                speed_from_gears: false,
                trainer_short: false,
                trainer: None,
                shifter: None,
                uploads: std::collections::BTreeMap::new(),
                analysis: Some(RideAnalysis {
                    power_curve: PowerCurve(
                        curve
                            .iter()
                            .map(|&(s, w)| (Duration::from_secs(s), Watts(w)))
                            .collect(),
                    ),
                    ..RideAnalysis::default()
                }),
            },
            route_record: false,
            climb_records: Vec::new(),
            segment_records: Vec::new(),
            power_records: Vec::new(),
        }
    }

    fn powers(efforts: &[BestEffort]) -> Vec<(u64, f64)> {
        efforts
            .iter()
            .map(|e| (e.duration.as_secs(), e.power.0))
            .collect()
    }

    #[test]
    fn each_duration_keeps_its_own_best_ride() {
        let history = [
            ride(2, &[(5, 700.0), (300, 280.0)], None),
            ride(9, &[(5, 820.0), (300, 260.0), (1200, 240.0)], None),
        ];

        let curves = power_curves(
            &history,
            None,
            Comparison::AllTime,
            now(),
            Kilograms(70.0),
            false,
        );

        assert_eq!(
            powers(&curves.period),
            [(5, 820.0), (300, 280.0), (1200, 240.0)]
        );
        assert_eq!(curves.period[0].fit, PathBuf::from("9.fit"));
        assert_eq!(curves.period[1].fit, PathBuf::from("2.fit"));
    }

    #[test]
    fn a_period_is_compared_with_all_rides_or_the_period_before() {
        let history = [
            ride(10, &[(60, 400.0)], None),
            ride(50, &[(60, 450.0)], None),
            ride(100, &[(60, 500.0)], None),
        ];
        let six_weeks = Some(DAY * 42);
        let curves = |comparison| {
            power_curves(
                &history,
                six_weeks,
                comparison,
                now(),
                Kilograms(70.0),
                false,
            )
        };

        let all_time = curves(Comparison::AllTime);
        let previous = curves(Comparison::PreviousPeriod);

        assert_eq!(powers(&all_time.period), [(60, 400.0)]);
        assert_eq!(powers(&all_time.compare), [(60, 500.0)]);
        assert_eq!(
            powers(&previous.compare),
            [(60, 450.0)],
            "42 to 84 days ago"
        );
        let whole = power_curves(
            &history,
            None,
            Comparison::PreviousPeriod,
            now(),
            Kilograms(70.0),
            false,
        );
        assert_eq!(whole.compare, [], "nothing before all time");
    }

    #[test]
    fn per_kilogram_the_lighter_rider_can_hold_the_best() {
        // 300 W at 60 kg beats 320 W at 80 kg; a ride without a mass counts with today's.
        let history = [
            ride(1, &[(1200, 300.0)], Some(60.0)),
            ride(2, &[(1200, 320.0)], Some(80.0)),
            ride(3, &[(1200, 290.0)], None),
        ];
        let best = |per_kg| best_efforts(&history, Kilograms(50.0), per_kg);

        assert_eq!(powers(&best(false)), [(1200, 320.0)]);
        let per_kg = best(true);
        assert_eq!(powers(&per_kg), [(1200, 290.0)]);
        assert!((per_kg[0].watts_per_kg - 5.8).abs() < 1e-9);
    }

    #[test]
    fn the_profile_sets_the_rider_against_a_typical_one() {
        // At 100 kg: half a typical man over 5 s, three quarters over 20 min this month; the 5 s
        // were better two months ago, and no ride held a minute.
        let mass = Some(100.0);
        let history = [
            ride(3, &[(5, 607.0), (300, 224.0), (1200, 285.0)], mass),
            ride(60, &[(5, 1214.0), (300, 200.0)], mass),
        ];
        let profile = |sex| power_profile(&history, Some(DAY * 42), now(), Kilograms(70.0), sex);

        let men = profile(Some(CalorieSex::Male));

        let shares: Vec<(u64, Option<f64>, Option<f64>)> = men
            .iter()
            .map(|axis| {
                let share = |effort: &Option<BestEffort>| {
                    effort
                        .as_ref()
                        .map(|e| (axis.share(e) * 100.0).round() / 100.0)
                };
                (
                    axis.duration.as_secs(),
                    share(&axis.period),
                    share(&axis.best),
                )
            })
            .collect();
        assert_eq!(
            shares,
            [
                (5, Some(0.5), Some(1.0)),
                (60, None, None),
                (300, Some(0.5), Some(0.5)),
                (1200, Some(0.75), Some(0.75)),
            ]
        );
        let sprint = |sex| profile(sex)[0].typical;
        assert!(sprint(Some(CalorieSex::Female)) < sprint(None));
        assert!(sprint(None) < sprint(Some(CalorieSex::Male)));
    }

    #[test]
    fn the_profile_names_strengths_only_where_they_stand_out() {
        let strengths = |curve: &[(u64, f64)]| {
            let history = [ride(1, curve, Some(100.0))];
            strongest_and_weakest(&power_profile(
                &history,
                None,
                now(),
                Kilograms(70.0),
                Some(CalorieSex::Male),
            ))
        };
        let secs = Duration::from_secs;

        // 30, 35, 45 and 55 % of a typical man.
        assert_eq!(
            strengths(&[(5, 364.0), (60, 227.0), (300, 202.0), (1200, 209.0)]),
            Some((secs(1200), secs(5)))
        );
        // Half of one throughout, then without a minute.
        assert_eq!(
            strengths(&[(5, 607.0), (60, 325.0), (300, 224.0), (1200, 190.0)]),
            None
        );
        assert_eq!(strengths(&[(5, 364.0), (300, 202.0), (1200, 209.0)]), None);
    }

    #[test]
    fn rides_are_compared_by_what_they_took() {
        let power = |days_ago, minutes, average: f64, normalized: f64| {
            let mut entry = ride(days_ago, &[], Some(80.0));
            let summary = &mut entry.record.summary;
            summary.elapsed = Duration::from_mins(minutes);
            summary.avg_power = Some(Watts(average));
            summary.normalized_power = Some(Watts(normalized));
            summary.work = Some(Joules(average * summary.elapsed.as_secs_f64()));
            summary.ftp = Watts(200.0);
            entry
        };
        let mut simulated = power(1, 60, 300.0, 300.0);
        simulated.record.simulated = true;
        let mut evening = power(0, 52, 160.0, 160.0);
        evening.record.name = Some("Evening".to_owned());
        // Half an hour of it without the power meter.
        let mut gap = power(4, 60, 200.0, 168.0);
        gap.record.summary.work = Some(Joules(200.0 * 1800.0));
        // Newest first, as the history is: a steady ride, a spin of five minutes, a surgy ride.
        let history = [
            evening,
            simulated,
            power(2, 5, 100.0, 150.0),
            power(3, 61, 120.0, 150.0),
            gap,
            power(30, 60, 150.0, 150.0),
        ];
        let today = fitness::day_of(unix_seconds(now()), 0);
        let rides = |per_kg| ride_powers(&history, today - 6, today, 0, Kilograms(70.0), per_kg);

        let watts = rides(false);

        let names: Vec<&str> = watts.iter().map(|ride| ride.name.as_str()).collect();
        assert_eq!(
            names,
            ["Gurten", "Gurten", "Evening"],
            "oldest first, this week's"
        );
        assert_eq!(watts[0].variability, None, "power was missing");
        assert!((watts[1].variability.unwrap() - 1.25).abs() < 1e-9);
        assert!((watts[1].intensity().unwrap() - 0.75).abs() < 1e-9);
        assert!((watts[2].variability.unwrap() - 1.0).abs() < 1e-9);
        let per_kg = rides(true);
        assert!(
            (per_kg[2].average - 2.0).abs() < 1e-9,
            "at the ride's 80 kg"
        );
        assert!((per_kg[1].intensity().unwrap() - 0.75).abs() < 1e-9);
    }

    #[test]
    fn a_period_starts_from_the_load_built_up_before_it() {
        // A ride of 100 TSS a day for two weeks, then two days off.
        let today = fitness::day_of(unix_seconds(now()), 0);
        let mut history: Vec<HistoryEntry> = (2..16).map(|ago| ride(ago, &[], None)).collect();
        for entry in &mut history {
            entry.record.summary.training_stress = Some(100.0);
        }

        let all = day_loads(&history, today - 15, today, 0);
        let last_week = day_loads(&history, today - 6, today, 0);

        assert_eq!(all.len(), 16);
        assert_eq!(last_week.len(), 7);
        assert_eq!(
            last_week.first(),
            all.get(9),
            "the same model, only the last days shown"
        );
        assert_eq!(all[0].load.form, 0.0, "rested before the first ride");
        let rested = last_week.last().unwrap().load;
        assert_eq!(rested.stress, 0.0);
        assert!(rested.form > all[13].load.form, "two days off: fresher");
    }

    #[test]
    fn weeks_add_up_their_rides_in_the_riders_zones_today() {
        use orqwa_domain::recording::Histogram;
        use std::collections::BTreeMap;

        // Today is a Friday: two rides this week, one last week, none the week before.
        let today = fitness::day_of(unix_seconds(now()), 0);
        assert_eq!(today - fitness::week_start(today), 4, "a Friday");
        let mut history = vec![ride(0, &[], None), ride(1, &[], None), ride(9, &[], None)];
        for entry in &mut history {
            let record = &mut entry.record;
            record.summary.elapsed = Duration::from_hours(1);
            record.summary.distance = Meters(30_000.0);
            record.summary.training_stress = Some(60.0);
            if let Some(analysis) = record.analysis.as_mut() {
                // Half an hour at 130 W, half an hour at 230 W.
                analysis.power_histogram =
                    Histogram(BTreeMap::from([(130, 1800.0), (230, 1800.0)]));
            }
        }
        let zones_at = |ftp: f64| Profile {
            ftp: Watts(ftp),
            ..Profile::default()
        };

        let weeks = weekly(&history, &zones_at(200.0), today - 13, today, 0);

        let rides: Vec<u32> = weeks.iter().map(|week| week.rides).collect();
        assert_eq!(rides, [0, 1, 2]);
        let this_week = &weeks[2];
        assert_eq!(this_week.time, Duration::from_hours(2));
        assert_eq!(this_week.distance, Meters(60_000.0));
        assert!((this_week.stress - 120.0).abs() < 1e-9);
        // 130 W is endurance and 230 W VO2max at an FTP of 200 W (65 % and 115 %) ...
        assert_eq!(this_week.power_zones[1], Duration::from_hours(1));
        assert_eq!(this_week.power_zones[4], Duration::from_hours(1));
        // ... but recovery and threshold at 250 W (52 % and 92 %).
        let fitter = weekly(&history, &zones_at(250.0), today - 13, today, 0);
        assert_eq!(fitter[2].power_zones[0], Duration::from_hours(1));
        assert_eq!(fitter[2].power_zones[3], Duration::from_hours(1));
    }

    #[test]
    fn progress_goes_week_by_week_and_month_by_month_for_long_periods() {
        let today = fitness::day_of(unix_seconds(now()), 0);
        let mut history = vec![
            ride(1, &[(60, 400.0), (300, 300.0)], Some(80.0)),
            ride(3, &[(60, 420.0), (1200, 250.0)], None),
            ride(20, &[(300, 280.0)], None),
            ride(120, &[(1200, 230.0)], None),
        ];
        for (entry, ftp) in history.iter_mut().zip([240.0, 235.0, 230.0, 220.0]) {
            entry.record.summary.ftp = Watts(ftp);
        }
        history[0].record.ftp_estimate = Some(Watts(245.0));

        let weeks = progress(&history, today - 41, today, 0, Kilograms(70.0), false);
        let months = progress(&history, today - 364, today, 0, Kilograms(70.0), false);

        assert!(!weeks.monthly && months.monthly);
        assert_eq!(weeks.points.len(), 7, "six weeks and the one begun");
        let this_week = weeks.points.last().unwrap();
        assert_eq!(this_week.bests, [Some(420.0), Some(300.0), Some(250.0)]);
        assert_eq!(this_week.ftp, Some(240.0), "the last ride's");
        assert_eq!(this_week.test, Some(245.0));
        assert_eq!(months.points.len(), 13, "twelve months and the one begun");
        assert!(
            months
                .points
                .iter()
                .all(|p| fitness::civil_date(p.start).2 == 1)
        );
        let four_months_ago = months.points.iter().find(|p| p.ftp == Some(220.0));
        assert_eq!(four_months_ago.unwrap().bests[2], Some(230.0));

        let per_kg = progress(&history, today - 41, today, 0, Kilograms(70.0), true);
        let this_week = per_kg.points.last().unwrap();
        assert!(
            (this_week.bests[1].unwrap() - 3.75).abs() < 1e-9,
            "300 W at 80 kg"
        );
        assert!(
            (this_week.bests[0].unwrap() - 6.0).abs() < 1e-9,
            "420 W at 70 kg today"
        );
    }

    #[test]
    fn the_model_per_kilogram_follows_the_mass_on_each_ride() {
        // 280 W at 80 kg is 3.5 W/kg, also for a rider who weighs 70 kg today.
        let history = [ride(90, &[(300, 280.0)], Some(80.0))];
        let today = Kilograms(70.0);
        let efforts = best_efforts(&history, today, true);

        let (_, scaled) = model_efforts(&efforts, Some(today))[0];

        assert!((scaled.0 / today.0 - 3.5).abs() < 1e-9, "{scaled:?}");
        assert_eq!(model_efforts(&efforts, None)[0].1, Watts(280.0));
    }

    #[test]
    fn efficiency_compares_endurance_rides_only() {
        use orqwa_domain::recording::Histogram;
        use std::collections::BTreeMap;

        let today = fitness::day_of(unix_seconds(now()), 0);
        // (hours, normalized power, intensity, heart rate, seconds it was known): two endurance
        // rides, then intervals, a short spin, a ride without a heart-rate strap and one whose
        // strap dropped out after the warm-up.
        let rides = [
            (3, 150.0, 0.65, Some(125.0), 10_800.0),
            (1, 160.0, 0.70, Some(160.0), 3600.0),
            (1, 230.0, 0.95, Some(160.0), 3600.0),
            (0, 100.0, 0.45, Some(100.0), 0.0),
            (2, 150.0, 0.65, None, 0.0),
            (2, 150.0, 0.65, Some(100.0), 600.0),
        ];
        let history: Vec<HistoryEntry> = rides
            .into_iter()
            .map(|(hours, power, intensity, heart_rate, known)| {
                let mut entry = ride(0, &[], Some(70.0));
                let summary = &mut entry.record.summary;
                summary.elapsed = Duration::from_hours(hours);
                summary.normalized_power = Some(Watts(power));
                summary.intensity_factor = Some(intensity);
                summary.avg_heart_rate = heart_rate.map(BeatsPerMinute);
                entry.record.analysis = Some(RideAnalysis {
                    heart_rate_histogram: Histogram(BTreeMap::from([(120, known)])),
                    ..RideAnalysis::default()
                });
                entry
            })
            .collect();

        let of = |per_kg| {
            let weeks = progress(&history, today - 6, today, 0, Kilograms(70.0), per_kg);
            weeks.points.last().unwrap().efficiency.unwrap()
        };

        // 1.2 W/bpm for three hours and 1.0 for one.
        assert!((of(false) - 1.15).abs() < 1e-9);
        assert!((of(true) - 1.15).abs() < 1e-9, "not per kilogram");
    }

    #[test]
    fn records_belong_to_the_best_ride_and_simulated_rides_hold_none() {
        let mut simulated = ride(1, &[(5, 1500.0), (300, 400.0)], None);
        simulated.record.simulated = true;
        let older = ride(20, &[(5, 900.0), (300, 300.0)], None);
        let newer = ride(2, &[(5, 850.0), (300, 320.0), (1200, 280.0)], None);
        let records = record_powers([&simulated.record, &older.record, &newer.record]);

        assert_eq!(
            records,
            [
                Some(Watts(900.0)),
                None,
                Some(Watts(320.0)),
                Some(Watts(280.0)),
                None
            ]
        );
        assert_eq!(
            power_records(&older.record, &records),
            [Duration::from_secs(5)]
        );
        assert_eq!(
            power_records(&newer.record, &records),
            [Duration::from_mins(5), Duration::from_mins(20)]
        );
        assert_eq!(
            power_records(&simulated.record, &records),
            [Duration::ZERO; 0]
        );
        assert_eq!(
            best_efforts([&simulated], Kilograms(70.0), false),
            [],
            "not the rider's own effort"
        );
    }
}
