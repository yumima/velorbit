//! The lobby of a planned group ride (R425, ADR 0037): opened by itself before the start, told
//! the start, and started with the riders who are ready. All of it is the organizer's side; a
//! friend's app only recognises which planned ride the lobby is for.

use std::time::{Duration, Instant, SystemTime};

use orqwa_net::code::{ConnectionMode, Setup};
use orqwa_storage::planned_rides::{PlannedRide as Kept, Side};

use super::runtime::Command;
use super::schedule::{COUNTDOWN, PlanError, Stage, hex, time, unhex, unix};
use super::{Phase, Snapshot, error};
use crate::{App, AppError, AppEvent, Failure};

/// How much later each press of Delay makes the start.
pub const DELAY: Duration = Duration::from_mins(5);
/// The countdown once the start has come or is chosen: that of an ordinary ride.
const SHORTEST: Duration = Duration::from_secs(5);
/// How far this computer's two clocks may drift apart before friends are told the start anew,
/// as after a suspend or a corrected clock.
const DRIFT: Duration = Duration::from_secs(1);

/// The open lobby of one of the rider's own planned rides.
pub(crate) struct Lobby {
    id: String,
    /// When it starts by itself; `None` once the countdown was cancelled, or if the lobby was
    /// opened after the start.
    start: Option<SystemTime>,
    /// The start the group was last told.
    told: Option<Instant>,
    /// The planned course and workout were shared.
    shared: bool,
    /// The countdown began, or the group rides.
    begun: bool,
    /// When the start was last asked for, until the group follows.
    asked: Option<Instant>,
}

impl Lobby {
    /// The ride's id in the list.
    pub(super) fn id(&self) -> &str {
        &self.id
    }

    /// The organizer cancelled the countdown, perhaps before an update saw it begin: the ride
    /// must not start by itself again.
    pub(super) fn cancel_countdown(&mut self) {
        self.begun = true;
    }
}

/// What the group's lobby knows of the planned ride it is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedLobby {
    /// The ride's id in [`App::planned_rides`]; empty if a friend never took the plan.
    pub id: String,
    /// The course's or workout's name in the plan; empty as above.
    pub activity: String,
    /// The time left until the start, if one is set.
    pub left: Option<Duration>,
    /// The start has come, and the organizer, this rider, is not ready: the group waits.
    pub overdue: bool,
    /// The organizer can start now with the riders who are ready.
    pub can_start: bool,
    /// The organizer can delay the start.
    pub can_delay: bool,
}

impl App {
    fn own_ride(&mut self, id: &str) -> Result<Kept, PlanError> {
        let profile = self.profile.id.clone();
        self.kept_rides()?
            .into_iter()
            .find(|ride| ride.id == id && ride.profile == profile)
            .filter(|ride| matches!(ride.side, Side::Organizer { .. }))
            .ok_or(PlanError::Unknown)
    }

    /// Opens the lobby of a planned ride the rider organizes, which is otherwise done by itself
    /// fifteen minutes before. After the start, the ride waits for [`Self::start_planned_now`].
    ///
    /// # Errors
    /// Returns [`AppError`] for an unknown or cancelled ride, or while riding or in a group.
    pub fn open_planned_lobby(&mut self, id: &str, now: SystemTime) -> Result<(), AppError> {
        let ride = self.own_ride(id).map_err(error)?;
        if ride.cancelled {
            return Err(error(PlanError::Cancelled));
        }
        let Side::Organizer { mode, lookup, .. } = &ride.side else {
            return Err(error(PlanError::Unknown));
        };
        let mode = ConnectionMode::from_key(mode).ok_or_else(|| error(PlanError::Unknown))?;
        let mut options = self.connect_options(Setup::new(mode, *lookup));
        #[cfg(test)]
        if let Some(chosen) = &self.planned.options {
            options.clone_from(chosen);
        }
        options.plan = Some(unhex(&ride.id).map_err(error)?);
        self.group_open(None, options)?;
        let start = time(ride.start_unix_s);
        self.planned.lobby = Some(Lobby {
            id: ride.id,
            start: (start > now).then_some(start),
            told: None,
            shared: false,
            begun: false,
            asked: None,
        });
        Ok(())
    }

    /// Makes the open lobby's start five minutes later, or five minutes from now once it has
    /// passed. Everyone in the lobby is told.
    ///
    /// # Errors
    /// Returns [`PlanError`] without such a lobby or from the countdown on, or on saving.
    pub fn delay_planned_ride(&mut self, now: SystemTime) -> Result<(), PlanError> {
        if self.group().start.is_some() {
            return Err(PlanError::Unknown);
        }
        let lobby = self.planned.lobby.as_ref().ok_or(PlanError::Unknown)?;
        let id = lobby.id.clone();
        let from = lobby.start.map_or(now, |start| start.max(now));
        let start = unix(from + DELAY);
        // Kept too, so that the lobby opens for the new start if the app is restarted.
        self.change_ride(&id, now, |ride| {
            ride.start_unix_s = start;
            ride.revision = ride.revision.saturating_add(1);
            Ok(())
        })?;
        if let Some(lobby) = &mut self.planned.lobby {
            lobby.start = Some(time(start));
        }
        Ok(())
    }

    /// Starts the planned ride of the open lobby now, with the riders who are ready.
    ///
    /// # Errors
    /// Returns [`AppError`] without such a lobby, or before the organizer is ready.
    pub fn start_planned_now(&mut self) -> Result<(), AppError> {
        if self.planned.lobby.is_none() || !self.group().can_start_planned() {
            return Err(error("Get ready first."));
        }
        self.group_command(Command::StartPlanned(SHORTEST))
    }

    /// What the group's lobby knows of its planned ride; `None` for a ride without a plan.
    #[must_use]
    pub fn planned_lobby(&self, now: SystemTime) -> Option<PlannedLobby> {
        let snapshot = self.group();
        let lobby = self.planned.lobby.as_ref();
        // Whoever took the group over starts what follows as usual: the plan was another's.
        if snapshot.host && lobby.is_none() {
            return None;
        }
        let id = lobby
            .map(|lobby| lobby.id.clone())
            .or_else(|| self.planned.joined.clone());
        if self.group.is_none() || (id.is_none() && snapshot.planned_start.is_none()) {
            return None;
        }
        let before = snapshot.start.is_none();
        let start = lobby.and_then(|lobby| lobby.start).filter(|_| before);
        let left = match lobby {
            Some(_) => start.and_then(|start| start.duration_since(now).ok()),
            None => snapshot
                .planned_start
                .filter(|_| before)
                .and_then(|at| at.checked_duration_since(Instant::now())),
        };
        let ready = snapshot.ready[usize::from(snapshot.me)];
        let id = id.unwrap_or_default();
        Some(PlannedLobby {
            activity: self.planned.activity(&id),
            id,
            left,
            overdue: start.is_some() && left.is_none_or(|left| left <= COUNTDOWN) && !ready,
            can_start: lobby.is_some() && snapshot.can_start_planned(),
            can_delay: start.is_some() && snapshot.in_lobby(),
        })
    }

    /// Opens the lobby of the rider's ride that is due, and takes the open one to its start.
    pub(crate) fn poll_planned_lobby(&mut self, now: SystemTime, events: &mut Vec<AppEvent>) {
        // A group that is over only waits for its page to be closed.
        if self.ride.is_none()
            && self.group.is_some()
            && self.group().phase == Phase::Ended
            && self.due_lobby(now).is_some_and(|(due, _)| {
                self.planned.lobby.as_ref().map(Lobby::id) != Some(due.as_str())
            })
        {
            self.group_leave();
        }
        if self.group.is_none() {
            self.planned.joined = None;
            // Left on purpose, it is not opened again by itself.
            if let Some(lobby) = self.planned.lobby.take() {
                // By the start in the list: the lobby has none after a cancelled countdown.
                let start = self
                    .planned
                    .kept()
                    .iter()
                    .find(|ride| ride.id == lobby.id)
                    .map(|ride| ride.start_unix_s);
                if let Some(start) = start {
                    self.planned.left.insert((lobby.id, start));
                }
            }
            self.open_due_lobby(now, events);
            return;
        }
        let snapshot = self.group();
        // Ridden, the plan has served its purpose, for the organizer and for friends.
        let over = match &self.planned.lobby {
            Some(lobby) => Some(lobby.id.clone()),
            None => self.planned.joined.clone(),
        };
        // What the group rides next starts as usual.
        if snapshot.phase == Phase::Riding
            && let Some(id) = over
        {
            self.planned.lobby = None;
            self.planned.joined = None;
            if !self.planned.activity(&id).is_empty() {
                let _ = self.take_off_list(&id, now);
            }
            return;
        }
        if let Some(mut lobby) = self.planned.lobby.take() {
            self.follow_planned_lobby(&mut lobby, &snapshot, now, events);
            self.planned.lobby = Some(lobby);
        }
    }

    /// The ride whose lobby is to open by itself now, by its id and start.
    fn due_lobby(&self, now: SystemTime) -> Option<(String, u64)> {
        let due = self.planned.kept().iter().find(|ride| {
            ride.profile == self.profile.id
                && !ride.cancelled
                && matches!(ride.side, Side::Organizer { .. })
                && matches!(
                    Stage::at(time(ride.start_unix_s), now),
                    Stage::Lobby | Stage::Countdown
                )
                && !self
                    .planned
                    .left
                    .contains(&(ride.id.clone(), ride.start_unix_s))
        });
        due.map(|ride| (ride.id.clone(), ride.start_unix_s))
    }

    fn open_due_lobby(&mut self, now: SystemTime, events: &mut Vec<AppEvent>) {
        // A ride under way or being prepared is never interrupted: the lobby opens after it.
        if self.ride.is_some() || self.planned.held {
            return;
        }
        let Some((id, start)) = self.due_lobby(now) else {
            return;
        };
        if let Err(failed) = self.open_planned_lobby(&id, now) {
            // Told once, not on every frame; the rider can open it from the list.
            self.planned.left.insert((id, start));
            events.push(AppEvent::Error(Failure::from(failed)));
        }
    }

    fn follow_planned_lobby(
        &mut self,
        lobby: &mut Lobby,
        snapshot: &Snapshot,
        now: SystemTime,
        events: &mut Vec<AppEvent>,
    ) {
        if snapshot.start.is_some() {
            lobby.begun = true;
            return;
        }
        if lobby.begun {
            // The countdown was cancelled: the organizer starts it.
            lobby.begun = false;
            lobby.start = None;
        }
        if !snapshot.host || !snapshot.in_lobby() {
            return;
        }
        if !lobby.shared {
            lobby.shared = true;
            if let Ok(ride) = self.own_ride(&lobby.id)
                && let Side::Organizer {
                    course, workout, ..
                } = ride.side
                && let Err(failed) = self.group_select(course, workout.as_deref())
            {
                // The organizer chooses another in the lobby.
                events.push(AppEvent::Error(Failure::from(failed)));
            }
        }
        let left = lobby.start.map(|start| start.duration_since(now).ok());
        // Once the start has come without the organizer, friends wait without a time.
        let at = left.flatten().map(|left| Instant::now() + left);
        let drifted = match (at, lobby.told) {
            (Some(at), Some(told)) => at.max(told) - at.min(told) > DRIFT,
            (at, told) => at.is_some() != told.is_some(),
        };
        if drifted && self.group_command(Command::Plan(at)).is_ok() {
            lobby.told = at;
        }
        let due = left.is_some_and(|left| left.is_none_or(|left| left <= COUNTDOWN));
        let asked = lobby
            .asked
            .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
        if due && !asked && snapshot.can_start_planned() {
            let countdown = left.flatten().unwrap_or_default().max(SHORTEST);
            if self.group_command(Command::StartPlanned(countdown)).is_ok() {
                lobby.asked = Some(Instant::now());
            }
        }
    }

    /// Remembers which planned ride the group being joined is for.
    pub(super) fn joined_plan(&mut self, plan: Option<[u8; 16]>) {
        self.planned.joined = plan.map(|id| hex(&id));
    }
}

#[cfg(test)]
#[path = "planned_lobby_tests.rs"]
mod tests;
