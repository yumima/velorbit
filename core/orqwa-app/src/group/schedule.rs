//! Group rides planned ahead (R425, ADR 0037): the list of them, the codes exchanged about them
//! and their timer. Nothing here opens a connection; a due ride is told by
//! [`AppEvent::PlannedRideDue`].

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use orqwa_net::activity::CourseKey;
use orqwa_net::code::{CodeError, ConnectionMode, Setup};
use orqwa_net::crypto::random;
use orqwa_net::plan::{ANSWER_PREFIX, Answer, MAX_FRIENDS, PLAN_PREFIX, RidePlan};
use orqwa_storage::planned_rides::{self as stored, Answered, Friend, PlannedRide as Kept, Side};
use orqwa_storage::profiles::ProfileError;
use tracing::warn;

use super::planned_lobby::Lobby;
use super::preview::shown_name;
use super::runtime::course_key;
use crate::{App, AppEvent};

/// How long before the start the lobby opens.
pub const LOBBY_BEFORE: Duration = Duration::from_mins(15);
/// How long before the start the countdown begins.
pub const COUNTDOWN: Duration = Duration::from_mins(1);
/// How far ahead a ride can be planned.
pub const FURTHEST: Duration = Duration::from_hours(366 * 24);
/// How long a friend's ride, or a cancelled one, stays listed after its start.
const KEPT_AFTER: Duration = Duration::from_hours(24);
/// The most answers kept for one ride, so that pasting cannot grow the file without bound.
const MAX_ANSWERS: usize = 32;

/// Where a planned ride stands on its way to the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Its lobby is not due yet.
    Planned,
    /// The lobby is due.
    Lobby,
    /// The countdown is due.
    Countdown,
    /// The start has passed.
    Past,
}

impl Stage {
    /// The stage at `now` of a ride starting at `start`.
    #[must_use]
    pub fn at(start: SystemTime, now: SystemTime) -> Self {
        match start.duration_since(now) {
            Ok(left) if left > LOBBY_BEFORE => Self::Planned,
            Ok(left) if left > COUNTDOWN => Self::Lobby,
            Ok(left) if !left.is_zero() => Self::Countdown,
            _ => Self::Past,
        }
    }

    /// A stable key for presentation.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Lobby => "lobby",
            Self::Countdown => "countdown",
            Self::Past => "past",
        }
    }
}

/// Why a planned ride was not made, changed or read.
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    /// The start has passed or is over a year away.
    #[error("Choose a start within the next year.")]
    Start,
    /// Another ride of the rider's own starts within a quarter of an hour of it.
    #[error("Another ride you organize starts at about that time.")]
    Overlap,
    /// Neither a course nor a workout was chosen.
    #[error("Choose a course or a workout.")]
    Nothing,
    /// The course cannot be read.
    #[error("The course cannot be read: {0}")]
    Course(#[from] orqwa_storage::course::CourseError),
    /// No such ride, or not one the rider may do this with.
    #[error("The ride is not in your list.")]
    Unknown,
    /// Its lobby is open, where the ride is changed for everyone in it.
    #[error("The ride's lobby is open: change it there.")]
    Open,
    /// The ride was cancelled.
    #[error("The ride was cancelled.")]
    Cancelled,
    /// The pasted plan is the rider's own.
    #[error("This is a ride you organize.")]
    Own,
    /// A later version of the plan is in the list already.
    #[error("You have a newer version of this plan.")]
    Outdated,
    /// The answer is for a start the ride no longer has.
    #[error("The answer is for an earlier start: ask your friend again.")]
    OtherStart,
    /// The group is full.
    #[error("The group is full.")]
    Full,
    /// The pasted text holds no usable code.
    #[error("{0}")]
    Code(#[from] CodeError),
    /// No secure random numbers.
    #[error("{0}")]
    Random(#[from] orqwa_net::crypto::RandomError),
    /// The list cannot be read or saved.
    #[error("The planned rides cannot be read or saved: {0}")]
    Storage(#[from] ProfileError),
}

impl PlanError {
    /// A stable key for presentation.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Overlap => "overlap",
            Self::Nothing => "nothing",
            Self::Course(_) => "course",
            Self::Unknown => "unknown",
            Self::Open => "open",
            Self::Cancelled => "cancelled",
            Self::Own => "own",
            Self::Outdated => "outdated",
            Self::OtherStart => "other_start",
            Self::Full => "full",
            Self::Code(CodeError::Newer) => "newer",
            Self::Code(_) => "code",
            Self::Random(_) | Self::Storage(_) => "storage",
        }
    }
}

/// Which code of a planned ride a paste holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanCode {
    /// The organizer's plan.
    Plan,
    /// A friend's answer.
    Answer,
}

/// Which code of a planned ride `text` holds, by what it starts with, so that even a damaged
/// one or one of a later version is told apart from a group's own codes.
#[must_use]
pub fn plan_code_kind(text: &str) -> Option<PlanCode> {
    [
        (PLAN_PREFIX, PlanCode::Plan),
        (ANSWER_PREFIX, PlanCode::Answer),
    ]
    .into_iter()
    .filter_map(|(prefix, kind)| Some((text.find(prefix)?, kind)))
    .min_by_key(|(at, _)| *at)
    .map(|(_, kind)| kind)
}

/// What the organizer chooses for a planned ride.
#[derive(Clone, Debug)]
pub struct PlanRequest {
    /// When it starts.
    pub start: SystemTime,
    /// The name shown for the course, the workout or both.
    pub activity: String,
    /// The course's file.
    pub course: Option<PathBuf>,
    /// The workout's id in the library.
    pub workout: Option<String>,
    /// Where everyone rides.
    pub setup: Setup,
}

/// A friend in the list of a planned ride.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invited {
    /// Their name.
    pub name: String,
    /// Whether they join; `None` if they answered for another start and must be asked again.
    pub going: Option<bool>,
}

/// A planned ride, as Group Rides lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedRide {
    /// Identifies it in every call.
    pub id: String,
    /// When it starts.
    pub start: SystemTime,
    /// Where it stands.
    pub stage: Stage,
    /// The organizer called it off.
    pub cancelled: bool,
    /// Whether this rider organizes it.
    pub organizing: bool,
    /// The organizer's name.
    pub organizer: String,
    /// The course's or workout's name.
    pub activity: String,
    /// The organizer's own course file, for its map and figures.
    pub course: Option<PathBuf>,
    /// The organizer's workout, by its id in the library.
    pub workout: Option<String>,
    /// Where everyone rides, for the organizer.
    pub setup: Option<Setup>,
    /// The friends who answered, for the organizer; those who join, for a friend.
    pub riders: Vec<Invited>,
    /// A friend's own answer for the current start.
    pub going: Option<bool>,
    /// The code to share: the plan for the organizer, the answer given for a friend.
    pub code: String,
}

/// What the app holds of the planned rides.
#[derive(Default)]
pub(crate) struct Planned {
    /// The list, once read.
    rides: Option<Vec<Kept>>,
    /// Reading it for the timer failed.
    unreadable: bool,
    /// The start and stage last told for each ride, so that each is told once.
    told: HashMap<String, (u64, Stage)>,
    /// The open lobby of one of the rider's own rides.
    pub(super) lobby: Option<Lobby>,
    /// Rides, by id and start, whose lobby the rider left: it is not opened again by itself.
    pub(super) left: HashSet<(String, u64)>,
    /// A solo ride is being prepared: nothing opens or is told until it has begun or was given
    /// up.
    pub(super) held: bool,
    /// The folder of the list; that of `computer.toml` if not chosen.
    folder: Option<PathBuf>,
    /// The planned ride the joined group is for.
    pub(super) joined: Option<String>,
    /// How far tests moved the clock on.
    #[cfg(test)]
    pub(super) ahead: Duration,
    /// How tests connect.
    #[cfg(test)]
    pub(super) options: Option<super::ConnectOptions>,
}

impl Planned {
    /// The system clock as tests moved it on.
    #[cfg(test)]
    pub(crate) fn now(&self) -> SystemTime {
        SystemTime::now() + self.ahead
    }
    pub(super) fn kept(&self) -> &[Kept] {
        self.rides.as_deref().unwrap_or_default()
    }
    /// The name of what is ridden on a listed ride, empty for another.
    pub(super) fn activity(&self, id: &str) -> String {
        self.kept()
            .iter()
            .find(|ride| ride.id == id)
            .map_or_else(String::new, |ride| ride.activity.clone())
    }
}

pub(super) fn unix(at: SystemTime) -> u64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The time `seconds` after the epoch; the epoch itself, long past, if out of range.
pub(super) fn time(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(seconds))
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

pub(super) fn unhex<const N: usize>(text: &str) -> Result<[u8; N], CodeError> {
    let digits: Vec<u8> = text
        .chars()
        .map(|c| c.to_digit(16).and_then(|digit| u8::try_from(digit).ok()))
        .collect::<Option<_>>()
        .ok_or(CodeError::Invalid)?;
    let bytes: Vec<u8> = digits
        .chunks(2)
        .map(|pair| pair.iter().fold(0, |byte, digit| (byte << 4) | digit))
        .collect();
    if digits.len() != 2 * N {
        return Err(CodeError::Invalid);
    }
    bytes.try_into().map_err(|_| CodeError::Invalid)
}

/// Reads the code in a paste with `read`: the whole text, or from `prefix` to the next space.
/// A one-line field drops a message's line breaks, which joins the code to the words before it.
/// The error is the code's own rather than the message around it.
fn pasted<T>(
    text: &str,
    prefix: &str,
    read: impl Fn(&str) -> Result<T, CodeError>,
) -> Result<T, CodeError> {
    let whole = read(text.trim());
    if whole.is_ok() {
        return whole;
    }
    text.match_indices(prefix)
        .filter_map(|(at, _)| text[at..].split_whitespace().next())
        .map(read)
        .reduce(|found, next| if found.is_ok() { found } else { next })
        .unwrap_or(whole)
}

fn within_reach(start: SystemTime, now: SystemTime) -> bool {
    start
        .duration_since(now)
        .is_ok_and(|left| !left.is_zero() && left <= FURTHEST)
}

fn going(answer: Answered, start: u64) -> Option<bool> {
    (answer.start_unix_s == start).then_some(answer.going)
}

fn plan_code(ride: &Kept) -> Result<String, CodeError> {
    let Side::Organizer { friends, .. } = &ride.side else {
        return Err(CodeError::WrongKind);
    };
    RidePlan {
        id: unhex(&ride.id)?,
        revision: ride.revision,
        start: ride.start_unix_s,
        organizer: ride.organizer.clone(),
        activity: ride.activity.clone(),
        course: ride
            .course_key
            .as_deref()
            .map(unhex)
            .transpose()?
            .map(CourseKey),
        cancelled: ride.cancelled,
        riders: friends
            .iter()
            .filter(|friend| going(friend.answer, ride.start_unix_s) == Some(true))
            .map(|friend| friend.name.clone())
            .take(MAX_FRIENDS)
            .collect(),
    }
    .to_code()
}

/// The code to send the organizer, once this rider answered for the ride's current start.
fn answer_code(ride: &Kept, name: &str) -> Result<Option<String>, CodeError> {
    let Side::Friend { rider, answer, .. } = &ride.side else {
        return Ok(None);
    };
    let Some(going) = answer.and_then(|answer| going(answer, ride.start_unix_s)) else {
        return Ok(None);
    };
    Answer {
        plan: unhex(&ride.id)?,
        start: ride.start_unix_s,
        rider: unhex(rider)?,
        name: name.to_owned(),
        going,
    }
    .to_code()
    .map(Some)
}

fn listed(ride: &Kept, name: &str, now: SystemTime) -> PlannedRide {
    let at = ride.start_unix_s;
    let start = time(at);
    let setup = match &ride.side {
        Side::Organizer { mode, lookup, .. } => {
            ConnectionMode::from_key(mode).map(|mode| Setup::new(mode, *lookup))
        }
        Side::Friend { .. } => None,
    };
    let (code, organizing, course, workout, riders, own) = match &ride.side {
        Side::Organizer {
            course,
            workout,
            friends,
            ..
        } => (
            plan_code(ride),
            true,
            course.clone(),
            workout.clone(),
            friends
                .iter()
                .map(|friend| Invited {
                    name: friend.name.clone(),
                    going: going(friend.answer, at),
                })
                .collect(),
            None,
        ),
        Side::Friend { answer, riders, .. } => (
            answer_code(ride, name).map(Option::unwrap_or_default),
            false,
            None,
            None,
            riders
                .iter()
                .map(|name| Invited {
                    name: name.clone(),
                    going: Some(true),
                })
                .collect(),
            answer.and_then(|answer| going(answer, at)),
        ),
    };
    PlannedRide {
        id: ride.id.clone(),
        start,
        stage: Stage::at(start, now),
        cancelled: ride.cancelled,
        organizing,
        organizer: ride.organizer.clone(),
        activity: ride.activity.clone(),
        course,
        workout,
        setup,
        riders,
        going: own,
        code: code.unwrap_or_else(|error| {
            warn!(%error, "cannot make the code of a planned ride");
            String::new()
        }),
    }
}

impl App {
    fn planned_file(&self) -> PathBuf {
        self.planned.folder.as_ref().map_or_else(
            || self.computer.with_file_name(stored::FILE),
            |folder| folder.join(stored::FILE),
        )
    }

    /// Keeps the planned rides in `folder`, which is this computer's own and not a cache: a
    /// cleared cache costs a download, but the plans and friends' answers exist only here.
    pub fn keep_planned_rides_in(&mut self, folder: PathBuf) {
        self.planned.folder = Some(folder);
        self.planned.rides = None;
    }

    /// Holds due rides back while the rider's solo ride is being prepared.
    pub fn hold_planned_rides(&mut self, held: bool) {
        self.planned.held = held;
    }

    /// Drops the planned rides of a deleted rider, which nobody could see or remove any more
    /// while they kept their times taken.
    pub(crate) fn forget_planned_rides(&mut self, profile: &str) {
        let forgotten = self.kept_rides().and_then(|mut rides| {
            rides.retain(|ride| ride.profile != profile);
            self.keep_rides(rides, SystemTime::now())
        });
        if let Err(error) = forgotten {
            warn!(%error, "cannot remove the deleted rider's planned rides");
        }
    }

    fn lobby_open(&self, id: &str) -> bool {
        self.group.is_some() && self.planned.lobby.as_ref().map(Lobby::id) == Some(id)
    }

    pub(super) fn kept_rides(&mut self) -> Result<Vec<Kept>, PlanError> {
        if let Some(rides) = &self.planned.rides {
            return Ok(rides.clone());
        }
        let rides = stored::load(&self.planned_file())?;
        self.planned.rides = Some(rides.clone());
        Ok(rides)
    }

    /// Saves the list, without the rides that are over and need no decision.
    fn keep_rides(&mut self, mut rides: Vec<Kept>, now: SystemTime) -> Result<(), PlanError> {
        rides.retain(|ride| {
            let decided = ride.cancelled || matches!(ride.side, Side::Friend { .. });
            !decided || !over(ride, now)
        });
        stored::save(&self.planned_file(), &rides)?;
        self.planned.rides = Some(rides);
        Ok(())
    }

    pub(super) fn change_ride<T>(
        &mut self,
        id: &str,
        now: SystemTime,
        change: impl FnOnce(&mut Kept) -> Result<T, PlanError>,
    ) -> Result<T, PlanError> {
        let mut rides = self.kept_rides()?;
        let ride = rides
            .iter_mut()
            .find(|ride| ride.id == id && ride.profile == self.profile.id)
            .ok_or(PlanError::Unknown)?;
        let changed = change(ride)?;
        self.keep_rides(rides, now)?;
        Ok(changed)
    }

    /// The rider's planned group rides, their own and friends', the earliest first.
    ///
    /// # Errors
    /// Returns [`PlanError::Storage`] if the list cannot be read.
    pub fn planned_rides(&mut self, now: SystemTime) -> Result<Vec<PlannedRide>, PlanError> {
        let mut rides = self.kept_rides()?;
        rides.retain(|ride| ride.profile == self.profile.id);
        rides.retain(|ride| matches!(ride.side, Side::Organizer { .. }) || !over(ride, now));
        rides.sort_by_key(|ride| ride.start_unix_s);
        let name = shown_name(&self.profile.profile.name);
        Ok(rides.iter().map(|ride| listed(ride, &name, now)).collect())
    }

    /// Plans a group ride the rider organizes; its id in [`Self::planned_rides`].
    ///
    /// # Errors
    /// Returns [`PlanError`] for an unsuitable start or activity, or if it cannot be saved.
    pub fn plan_group_ride(
        &mut self,
        request: PlanRequest,
        now: SystemTime,
    ) -> Result<String, PlanError> {
        let mut rides = self.kept_rides()?;
        let id = hex(&random::<16>()?);
        let mut ride = Kept {
            id: id.clone(),
            profile: self.profile.id.clone(),
            revision: 0,
            start_unix_s: 0,
            organizer: shown_name(&self.profile.profile.name),
            activity: String::new(),
            course_key: None,
            cancelled: false,
            side: Side::Organizer {
                course: None,
                workout: None,
                mode: String::new(),
                lookup: false,
                friends: Vec::new(),
            },
        };
        apply(&mut ride, request, &rides, now)?;
        rides.push(ride);
        self.keep_rides(rides, now)?;
        Ok(id)
    }

    /// Changes a ride the rider organizes. The plan's code changes with it, to be sent again.
    ///
    /// # Errors
    /// As [`Self::plan_group_ride`]; [`PlanError::Unknown`] or [`PlanError::Cancelled`] for a
    /// ride that cannot be changed.
    pub fn change_planned_ride(
        &mut self,
        id: &str,
        request: PlanRequest,
        now: SystemTime,
    ) -> Result<(), PlanError> {
        if self.lobby_open(id) {
            return Err(PlanError::Open);
        }
        let others = self.kept_rides()?;
        self.change_ride(id, now, |ride| {
            if ride.cancelled {
                return Err(PlanError::Cancelled);
            }
            apply(ride, request, &others, now)
        })
    }

    /// Calls off a ride the rider organizes. It stays listed, with a code that tells friends.
    /// If its lobby is open, the group ends.
    ///
    /// # Errors
    /// Returns [`PlanError::Unknown`] unless the rider organizes it, or if it cannot be saved.
    pub fn cancel_planned_ride(&mut self, id: &str, now: SystemTime) -> Result<(), PlanError> {
        self.change_ride(id, now, |ride| {
            if !matches!(ride.side, Side::Organizer { .. }) {
                return Err(PlanError::Unknown);
            }
            if !ride.cancelled {
                ride.cancelled = true;
                ride.revision = ride.revision.saturating_add(1);
            }
            Ok(())
        })?;
        if self.lobby_open(id) {
            self.group_leave();
        }
        Ok(())
    }

    /// Takes a ride off the rider's own list; friends are told nothing.
    ///
    /// # Errors
    /// Returns [`PlanError::Unknown`] if it is not listed, [`PlanError::Open`] while its lobby
    /// is open, or if the list cannot be saved.
    pub fn remove_planned_ride(&mut self, id: &str, now: SystemTime) -> Result<(), PlanError> {
        if self.lobby_open(id) {
            return Err(PlanError::Open);
        }
        self.take_off_list(id, now)
    }

    pub(super) fn take_off_list(&mut self, id: &str, now: SystemTime) -> Result<(), PlanError> {
        let mut rides = self.kept_rides()?;
        let count = rides.len();
        rides.retain(|ride| ride.id != id || ride.profile != self.profile.id);
        if rides.len() == count {
            return Err(PlanError::Unknown);
        }
        self.keep_rides(rides, now)
    }

    /// Lists the ride of a friend's pasted plan, or brings it up to date; its id.
    ///
    /// # Errors
    /// Returns [`PlanError`] for no plan, the rider's own, an outdated one or a past start.
    pub fn take_plan(&mut self, text: &str, now: SystemTime) -> Result<String, PlanError> {
        let plan = pasted(text, PLAN_PREFIX, RidePlan::from_code)?;
        if !within_reach(time(plan.start), now) {
            return Err(PlanError::Start);
        }
        let id = hex(&plan.id);
        let mut rides = self.kept_rides()?;
        let listed = rides
            .iter()
            .position(|ride| ride.id == id && ride.profile == self.profile.id);
        let (me, answer) = match listed.map(|at| rides.remove(at)) {
            None => (hex(&random::<16>()?), None),
            Some(ride) if plan.revision < ride.revision => return Err(PlanError::Outdated),
            Some(ride) => match ride.side {
                Side::Organizer { .. } => return Err(PlanError::Own),
                Side::Friend { rider, answer, .. } => (rider, answer),
            },
        };
        rides.push(Kept {
            id: id.clone(),
            profile: self.profile.id.clone(),
            revision: plan.revision,
            start_unix_s: plan.start,
            organizer: plan.organizer,
            activity: plan.activity,
            course_key: plan.course.map(|key| hex(&key.0)),
            cancelled: plan.cancelled,
            side: Side::Friend {
                rider: me,
                answer,
                riders: plan.riders,
            },
        });
        self.keep_rides(rides, now)?;
        Ok(id)
    }

    /// Answers a friend's plan; the code to send them.
    ///
    /// # Errors
    /// Returns [`PlanError`] if the ride is not a friend's or was cancelled, or on saving.
    pub fn answer_plan(
        &mut self,
        id: &str,
        going: bool,
        now: SystemTime,
    ) -> Result<String, PlanError> {
        let name = shown_name(&self.profile.profile.name);
        self.change_ride(id, now, |ride| {
            if ride.cancelled {
                return Err(PlanError::Cancelled);
            }
            let start_unix_s = ride.start_unix_s;
            let Side::Friend { answer, .. } = &mut ride.side else {
                return Err(PlanError::Own);
            };
            *answer = Some(Answered {
                going,
                start_unix_s,
            });
            answer_code(ride, &name)?.ok_or(PlanError::Unknown)
        })
    }

    /// Takes a friend's pasted answer into the ride it is for; that ride's id.
    ///
    /// # Errors
    /// Returns [`PlanError`] for no answer, an unknown or cancelled ride, another start or a
    /// full group.
    pub fn take_answer(&mut self, text: &str, now: SystemTime) -> Result<String, PlanError> {
        let answer = pasted(text, ANSWER_PREFIX, Answer::from_code)?;
        let id = hex(&answer.plan);
        self.change_ride(&id, now, |ride| {
            let start = ride.start_unix_s;
            let Side::Organizer { friends, .. } = &mut ride.side else {
                return Err(PlanError::Unknown);
            };
            if ride.cancelled {
                return Err(PlanError::Cancelled);
            }
            if answer.start != start {
                return Err(PlanError::OtherStart);
            }
            let friend = Friend {
                id: hex(&answer.rider),
                name: answer.name,
                answer: Answered {
                    going: answer.going,
                    start_unix_s: start,
                },
            };
            let joining = friends
                .iter()
                .filter(|other| other.id != friend.id && going(other.answer, start) == Some(true))
                .count();
            if answer.going && joining >= MAX_FRIENDS {
                return Err(PlanError::Full);
            }
            match friends.iter().position(|other| other.id == friend.id) {
                Some(known) => friends[known] = friend,
                None if friends.len() >= MAX_ANSWERS => return Err(PlanError::Full),
                None => friends.push(friend),
            }
            Ok(())
        })?;
        Ok(id)
    }

    /// Tells each of the rider's planned rides that came to a new stage since the last call.
    /// The clock is compared anew every time, as the computer may have slept or been set.
    pub(crate) fn poll_planned_rides(&mut self, now: SystemTime, events: &mut Vec<AppEvent>) {
        if self.planned.rides.is_none()
            && !self.planned.unreadable
            && let Err(error) = self.kept_rides()
        {
            // Told where the list is shown; reading it again every frame would not help.
            warn!(%error, "no planned group rides");
            self.planned.unreadable = true;
        }
        if self.planned.held {
            return;
        }
        let Planned {
            rides,
            told,
            lobby,
            joined,
            ..
        } = &mut self.planned;
        // In its lobby, the group is told by the lobby itself.
        let open = lobby.as_ref().map(Lobby::id).or(joined.as_deref());
        let rides = rides.as_deref().unwrap_or_default();
        for ride in rides {
            if ride.cancelled || ride.profile != self.profile.id || open == Some(&ride.id) {
                continue;
            }
            let at = (ride.start_unix_s, Stage::at(time(ride.start_unix_s), now));
            if at.1 != Stage::Planned && told.get(&ride.id) != Some(&at) {
                told.insert(ride.id.clone(), at);
                events.push(AppEvent::PlannedRideDue {
                    id: ride.id.clone(),
                    stage: at.1,
                });
            }
        }
    }
}

/// Whether the ride's start is so long past that nobody looks for it.
fn over(ride: &Kept, now: SystemTime) -> bool {
    now.duration_since(time(ride.start_unix_s))
        .is_ok_and(|since| since > KEPT_AFTER)
}

/// Puts the organizer's choices into `ride` as its next revision.
fn apply(
    ride: &mut Kept,
    request: PlanRequest,
    rides: &[Kept],
    now: SystemTime,
) -> Result<(), PlanError> {
    let Side::Organizer {
        course,
        workout,
        mode,
        lookup,
        ..
    } = &mut ride.side
    else {
        return Err(PlanError::Unknown);
    };
    if request.course.is_none() && request.workout.is_none() {
        return Err(PlanError::Nothing);
    }
    if !within_reach(request.start, now) {
        return Err(PlanError::Start);
    }
    let start = unix(request.start);
    // This computer hosts one lobby at a time, whoever of its riders organizes.
    if rides.iter().any(|other| {
        other.id != ride.id
            && !other.cancelled
            && matches!(other.side, Side::Organizer { .. })
            && other.start_unix_s.abs_diff(start) < LOBBY_BEFORE.as_secs()
    }) {
        return Err(PlanError::Overlap);
    }
    let key = request.course.as_deref().map(key_of).transpose()?;
    let activity = shown_name(&request.activity);
    if activity.is_empty() {
        return Err(PlanError::Nothing);
    }
    *course = request.course;
    *workout = request.workout;
    request.setup.mode().key().clone_into(mode);
    *lookup = request.setup.lookup();
    ride.start_unix_s = start;
    ride.activity = activity;
    ride.course_key = key;
    ride.revision = ride.revision.saturating_add(1);
    Ok(())
}

fn key_of(course: &Path) -> Result<String, orqwa_storage::course::CourseError> {
    course_key(course).map(|key| hex(&key.0))
}

#[cfg(test)]
#[path = "schedule_tests.rs"]
mod tests;
