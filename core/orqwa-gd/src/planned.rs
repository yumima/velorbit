//! Planned group rides (R425) as Godot dictionaries; the rules are in the app core.
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use godot::prelude::*;
use orqwa_app::App;
use orqwa_app::group::connection::{ConnectionMode, Setup};
use orqwa_app::group::schedule::{PlanCode, PlanError, PlanRequest, plan_code_kind};
use orqwa_app::local_time::LocalTime;

fn unix(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .unwrap_or(0)
}

fn time(unix_s: i64) -> Option<SystemTime> {
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(u64::try_from(unix_s).ok()?))
}

const fn answer(going: Option<bool>) -> &'static str {
    match going {
        Some(true) => "yes",
        Some(false) => "no",
        None => "",
    }
}

pub(super) fn rides(app: &mut App) -> VarDictionary {
    let now = SystemTime::now();
    let rides = match app.planned_rides(now) {
        Ok(rides) => rides,
        Err(error) => return vdict! {"rides" => &VarArray::new(), "error" => error.to_string()},
    };
    let mut listed = VarArray::new();
    for ride in rides {
        let mut joining = VarArray::new();
        for rider in &ride.riders {
            joining.push(
                &vdict! {"name" => rider.name.as_str(), "going" => answer(rider.going)}
                    .to_variant(),
            );
        }
        let course = ride.course.map(|course| course.display().to_string());
        listed.push(
            &vdict! {
                "id" => ride.id.as_str(),
                "start_unix" => unix(ride.start),
                "left_s" => ride.start.duration_since(now).map_or(0.0, |left| left.as_secs_f64()),
                "stage" => ride.stage.key(),
                "cancelled" => ride.cancelled,
                "organizing" => ride.organizing,
                "organizer" => ride.organizer.as_str(),
                "activity" => ride.activity.as_str(),
                "course" => course.unwrap_or_default().as_str(),
                "workout" => ride.workout.unwrap_or_default().as_str(),
                "mode" => ride.setup.map_or("", |setup| setup.mode().key()),
                "lookup" => ride.setup.is_some_and(Setup::lookup),
                "riders" => &joining,
                "going" => answer(ride.going),
                "code" => ride.code.as_str(),
            }
            .to_variant(),
        );
    }
    vdict! {"rides" => &listed, "error" => ""}
}

pub(super) fn plan(app: &mut App, id: &str, plan: &VarDictionary) -> Result<String, PlanError> {
    let text = |key: &str| {
        plan.get(key)
            .and_then(|value| value.try_to::<GString>().ok())
            .map(|value| value.to_string())
            .filter(|value| !value.is_empty())
    };
    let start = plan
        .get("start_unix")
        .and_then(|value| value.try_to::<i64>().ok())
        .and_then(time)
        .ok_or(PlanError::Start)?;
    let mode = text("mode").and_then(|mode| ConnectionMode::from_key(&mode));
    let lookup = plan
        .get("lookup")
        .and_then(|value| value.try_to::<bool>().ok())
        .unwrap_or(true);
    let request = PlanRequest {
        start,
        activity: text("activity").unwrap_or_default(),
        course: text("course").map(PathBuf::from),
        workout: text("workout"),
        setup: Setup::new(mode.unwrap_or_default(), lookup),
    };
    let now = SystemTime::now();
    if id.is_empty() {
        return app.plan_group_ride(request, now);
    }
    app.change_planned_ride(id, request, now)
        .map(|()| id.to_owned())
}

pub(super) fn take(app: &mut App, text: &str) -> Result<String, PlanError> {
    let now = SystemTime::now();
    match plan_code_kind(text) {
        Some(PlanCode::Answer) => app.take_answer(text, now),
        Some(PlanCode::Plan) | None => app.take_plan(text, now),
    }
}

pub(super) fn local_time(unix_s: i64) -> VarDictionary {
    time(unix_s)
        .and_then(LocalTime::at)
        .map_or_else(VarDictionary::new, |local| {
            vdict! {
                "year" => i64::from(local.year),
                "month" => i64::from(local.month),
                "day" => i64::from(local.day),
                "hour" => i64::from(local.hour),
                "minute" => i64::from(local.minute),
            }
        })
}

/// `fields` are month, day, hour and minute.
pub(super) fn unix_time(fields: [i64; 4], year: i64) -> i64 {
    let local = || {
        let [month, day, hour, minute] = fields.map(u8::try_from);
        LocalTime {
            year: i32::try_from(year).ok()?,
            month: month.ok()?,
            day: day.ok()?,
            hour: hour.ok()?,
            minute: minute.ok()?,
        }
        .time()
    };
    local().map_or(-1, unix)
}
