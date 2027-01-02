//! Uploading rides to training platforms (R29): a rider's accounts, connected with what the
//! platform asks for, and rides uploaded in the background, each remembering where it went.
//! Rides the rider keeps go up by themselves to the accounts set to upload automatically
//! (R60).

use crate::failure::{Failure, Kind};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use orqwa_domain::workout::WorkoutParser as _;
use orqwa_storage::accounts::{self, StoredAccount};
use orqwa_storage::{rides, upload_queue};
pub use orqwa_upload::{
    Activity, ActivityUploader, Browser, Credentials, Field, PlannedWorkout, UploadError, Uploaded,
};
use orqwa_workouts::Entry;

use crate::{App, AppError, AppEvent, JobResult};

/// Every platform rides can be uploaded to, in the order they are offered.
#[must_use]
pub fn platforms() -> Vec<Arc<dyn ActivityUploader>> {
    orqwa_upload::platforms()
}

/// A platform and the rider's account on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStatus {
    /// The platform's id.
    pub platform: &'static str,
    /// Its name.
    pub name: &'static str,
    /// What the rider types in to connect.
    pub fields: &'static [Field],
    /// How to come by it, in English.
    pub help: &'static str,
    /// The page the help refers to.
    pub help_url: &'static str,
    /// Who is connected, if anyone.
    pub label: Option<String>,
    /// Rides the rider keeps go up without asking (R60).
    pub auto_upload: bool,
    /// The platform turned the sign-in down: the rider has to connect again (R336).
    pub needs_reconnect: bool,
}

/// What the page the browser comes back to after logging in to a platform says, in the
/// rider's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginPages {
    /// Once the account is connected.
    pub connected: String,
    /// When the login failed or was declined.
    pub failed: String,
}

/// The platforms and the uploads under way.
pub(crate) struct UploadState {
    pub(crate) platforms: Vec<Arc<dyn ActivityUploader>>,
    /// One upload at a time. Each reads the account's credentials when its turn comes and
    /// stores renewed ones before the next starts: platforms that renew tokens (Strava) take
    /// only the newest, so two renewals of one account must not overlap.
    queue: Arc<tokio::sync::Mutex<()>>,
    /// Held while a rider's accounts file is read, changed and written, by the frame loop and
    /// uploads alike.
    pub(crate) accounts: Arc<Mutex<()>>,
    /// Rides on their way to a platform, so none goes up twice.
    in_flight: HashSet<(PathBuf, &'static str)>,
    /// The account being connected, to give up on when the rider cancels.
    connecting: Option<tokio::task::JoinHandle<()>>,
    /// The workouts planned on each platform holding a rider's plan, as last read (R81).
    planned: Vec<DayPlan>,
    /// The number of the last request for routes at a platform (R335).
    pub(crate) route_request: u64,
}

/// What a platform holding rider `rider`'s plan had planned for `day` (R81).
struct DayPlan {
    rider: String,
    platform: &'static str,
    day: String,
    entries: Vec<Entry>,
}

impl UploadState {
    pub(crate) fn new(platforms: Vec<Arc<dyn ActivityUploader>>) -> Self {
        Self {
            platforms,
            queue: Arc::default(),
            accounts: Arc::default(),
            in_flight: HashSet::new(),
            connecting: None,
            planned: Vec::new(),
            route_request: 0,
        }
    }
}

/// Upload work done in the background, for the frame loop to keep.
pub(crate) enum Done {
    Connected {
        rider: String,
        platform: &'static str,
        result: Result<orqwa_upload::Account, UploadError>,
    },
    Uploaded {
        rider: String,
        platform: &'static str,
        fit: PathBuf,
        result: Result<Uploaded, UploadError>,
    },
    /// A platform's login, to show in the rider's browser.
    OpenUrl(String),
    /// A platform answered a request for routes (R335).
    Routes(crate::remote_routes::Answer),
    /// The workouts planned for `day` were read from rider `rider`'s `platform`, or not.
    Planned {
        rider: String,
        platform: &'static str,
        day: String,
        result: Result<Vec<PlannedWorkout>, UploadError>,
    },
}

/// The ids of planned workouts start with this, then the platform's id and the entry's.
pub const PLANNED: &str = "planned:";

impl App {
    /// Takes `platforms` as those rides can be uploaded to instead of [`platforms`], e.g.
    /// stand-ins in tests.
    pub fn set_upload_platforms(&mut self, platforms: Vec<Arc<dyn ActivityUploader>>) {
        self.uploads.platforms = platforms;
    }

    /// Every platform with rider `rider`'s account on it, in the order they are offered.
    #[must_use]
    pub fn accounts(&self, rider: &str) -> Vec<AccountStatus> {
        let stored = accounts::load(&self.data_dir, rider).unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the rider's accounts");
            accounts::Accounts::new()
        });
        self.uploads
            .platforms
            .iter()
            .map(|uploader| {
                let account = stored.get(uploader.id());
                AccountStatus {
                    platform: uploader.id(),
                    name: uploader.name(),
                    fields: uploader.fields(),
                    help: uploader.help(),
                    help_url: uploader.help_url(),
                    label: account.map(|a| a.label.clone()),
                    auto_upload: account.is_some_and(|a| a.auto_upload),
                    needs_reconnect: account.is_some_and(|a| a.needs_reconnect),
                }
            })
            .collect()
    }

    /// Connects rider `rider`'s account on `platform` with the fields they `entered`, in the
    /// background: reports [`AppEvent::AccountConnected`] or [`AppEvent::AccountFailed`].
    /// Platforms the rider logs in to report [`AppEvent::OpenUrl`] with the login first, and
    /// their page afterwards says `pages`. Connecting another account gives up on this one.
    ///
    /// # Errors
    /// [`AppError::UnknownPlatform`] if there is no such platform.
    pub fn connect_account(
        &mut self,
        rider: &str,
        platform: &str,
        entered: Credentials,
        pages: LoginPages,
    ) -> Result<(), AppError> {
        let uploader = self.uploader(platform)?;
        self.cancel_connect();
        let tx = self.jobs_tx.clone();
        let opener = self.jobs_tx.clone();
        let browser = Browser {
            open: Box::new(move |url| {
                let _ = opener.send(JobResult::Upload(Box::new(Done::OpenUrl(url.to_owned()))));
            }),
            connected_page: pages.connected,
            failed_page: pages.failed,
        };
        let rider = rider.to_owned();
        self.uploads.connecting = Some(self.runtime.spawn(async move {
            let result = uploader.connect(entered, browser).await;
            let _ = tx.send(JobResult::Upload(Box::new(Done::Connected {
                rider,
                platform: uploader.id(),
                result,
            })));
        }));
        Ok(())
    }

    /// Gives up on the account being connected, e.g. a login the rider no longer wants to
    /// finish; nothing is reported for it.
    pub fn cancel_connect(&mut self) {
        if let Some(connecting) = self.uploads.connecting.take() {
            connecting.abort();
        }
    }

    /// Forgets rider `rider`'s account on `platform` and, in the background, withdraws
    /// ORQWA's access where the platform keeps a grant for it.
    ///
    /// # Errors
    /// [`AppError::Reported`] if the accounts cannot be read or written.
    pub fn disconnect_account(&mut self, rider: &str, platform: &str) -> Result<(), AppError> {
        let mut removed = None;
        self.change_accounts(rider, |accounts| {
            removed = accounts.remove(platform);
        })?;
        self.uploads
            .planned
            .retain(|plan| plan.rider != rider || plan.platform != platform);
        if let (Some(account), Ok(uploader)) = (removed, self.uploader(platform)) {
            self.revoke(uploader, account.credentials);
        }
        Ok(())
    }

    /// Withdraws ORQWA's access to all of rider `rider`'s accounts in the background, as the
    /// rider is deleted.
    pub(crate) fn revoke_accounts(&mut self, rider: &str) {
        let stored = accounts::load(&self.data_dir, rider).unwrap_or_default();
        for (platform, account) in stored {
            if let Ok(uploader) = self.uploader(&platform) {
                self.revoke(uploader, account.credentials);
            }
        }
    }

    fn revoke(&self, uploader: Arc<dyn ActivityUploader>, credentials: Credentials) {
        self.runtime.spawn(async move {
            uploader.disconnect(&credentials).await;
        });
    }

    /// Whether rides rider `rider` keeps go up to `platform` without asking (R60).
    ///
    /// # Errors
    /// [`AppError::NotConnected`] if the rider has no account there, [`AppError::Reported`] if
    /// the accounts cannot be read or written.
    pub fn set_auto_upload(
        &mut self,
        rider: &str,
        platform: &str,
        on: bool,
    ) -> Result<(), AppError> {
        let uploader = self.uploader(platform)?;
        let mut connected = false;
        self.change_accounts(rider, |accounts| {
            if let Some(account) = accounts.get_mut(uploader.id()) {
                account.auto_upload = on;
                connected = true;
            }
        })?;
        if connected {
            Ok(())
        } else {
            Err(AppError::NotConnected(uploader.name()))
        }
    }

    /// Uploads the active rider's ride `fit` to `platform` as `title` (R50), in the
    /// background: reports [`AppEvent::UploadFinished`] or [`AppEvent::UploadFailed`]. An
    /// empty title falls back to the ride's name or route. A ride already on its way there is
    /// not sent again.
    ///
    /// # Errors
    /// [`AppError::UnknownPlatform`] if there is no such platform, [`AppError::NotConnected`]
    /// if the rider has no account there, [`AppError::Reported`] if the ride cannot be read.
    pub fn upload_ride(&mut self, fit: &Path, platform: &str, title: &str) -> Result<(), AppError> {
        let uploader = self.uploader(platform)?;
        let connected = accounts::load(&self.data_dir, &self.profile.id)
            .map_err(|e| AppError::Reported(Failure::new(Kind::ReadAccounts, e)))?
            .contains_key(uploader.id());
        if !connected {
            return Err(AppError::NotConnected(uploader.name()));
        }
        if self
            .uploads
            .in_flight
            .contains(&(fit.to_owned(), uploader.id()))
        {
            return Ok(());
        }
        let activity = activity(fit, title)?;
        self.start_upload(uploader, fit, activity);
        Ok(())
    }

    /// The rider keeps the ride `fit` (Done on its summary, R42): it goes up as `title` to
    /// every account of theirs set to upload automatically that does not have it yet (R60).
    /// Returns those platforms.
    pub fn keep_ride(&mut self, fit: &Path, title: &str) -> Vec<&'static str> {
        // Back online, say: what waited goes up too.
        self.resume_uploads();
        let stored = accounts::load(&self.data_dir, &self.profile.id).unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the rider's accounts");
            accounts::Accounts::new()
        });
        let uploaded = rides::load(fit).map(|r| r.uploads).unwrap_or_default();
        let due: Vec<Arc<dyn ActivityUploader>> = self
            .uploads
            .platforms
            .iter()
            .filter(|u| stored.get(u.id()).is_some_and(|a| a.auto_upload))
            .filter(|u| !uploaded.contains_key(u.id()))
            .filter(|u| !self.uploads.in_flight.contains(&(fit.to_owned(), u.id())))
            .cloned()
            .collect();
        if due.is_empty() {
            return Vec::new();
        }
        let activity = match activity(fit, title) {
            Ok(activity) => activity,
            Err(error) => {
                tracing::warn!(%error, "cannot upload the ride");
                return Vec::new();
            }
        };
        let rider = self.profile.id.clone();
        let mut queue = upload_queue::load(&self.data_dir, &rider);
        for uploader in &due {
            let queued = upload_queue::Queued::new(&self.data_dir, fit, uploader.id(), title);
            if !queue.contains(&queued) {
                queue.push(queued);
            }
        }
        if let Err(error) = upload_queue::save(&self.data_dir, &rider, &queue) {
            tracing::warn!(%error, "cannot keep the uploads to try again");
        }
        due.into_iter()
            .map(|uploader| {
                let platform = uploader.id();
                self.start_upload(uploader, fit, activity.clone());
                platform
            })
            .collect()
    }

    /// Starts the active rider's automatic uploads that are still waiting (R336): those that
    /// could not finish before, offline say, also before a restart. One for an account the
    /// rider has since disconnected, a ride that is gone or already there, is dropped; one for
    /// an account that has to be connected again waits for that.
    pub fn resume_uploads(&mut self) {
        let rider = self.profile.id.clone();
        let queue = upload_queue::load(&self.data_dir, &rider);
        if queue.is_empty() {
            return;
        }
        // Unreadable for now (a sync writing it, say): all would look disconnected and be lost.
        let stored = match accounts::load(&self.data_dir, &rider) {
            Ok(stored) => stored,
            Err(error) => {
                tracing::warn!(%error, "cannot read the rider's accounts");
                return;
            }
        };
        let mut kept = Vec::new();
        for queued in queue {
            let fit = queued.fit_in(&self.data_dir);
            let account = stored.get(&queued.platform);
            let uploader = self
                .uploads
                .platforms
                .iter()
                .find(|u| u.id() == queued.platform)
                .cloned();
            // Disconnected, or set to ask first since: the rider decides now.
            let (Some(account), Some(uploader)) = (account.filter(|a| a.auto_upload), uploader)
            else {
                continue;
            };
            let there = rides::load(&fit).is_ok_and(|r| r.uploads.contains_key(uploader.id()));
            if there || !fit.exists() {
                continue;
            }
            let waiting = account.needs_reconnect
                || self
                    .uploads
                    .in_flight
                    .contains(&(fit.clone(), uploader.id()));
            if !waiting {
                match activity(&fit, &queued.title) {
                    Ok(activity) => self.start_upload(uploader, &fit, activity),
                    Err(error) => {
                        tracing::warn!(%error, "cannot upload the waiting ride");
                        continue;
                    }
                }
            }
            kept.push(queued);
        }
        if let Err(error) = upload_queue::save(&self.data_dir, &rider, &kept) {
            tracing::warn!(%error, "cannot keep the uploads to try again");
        }
    }

    /// Remembers that the platform turned rider `rider`'s sign-in down, so the rider is asked
    /// to connect again (R336).
    pub(crate) fn needs_reconnect(&self, rider: &str, platform: &str) {
        if let Err(error) = self.change_accounts(rider, |accounts| {
            if let Some(account) = accounts.get_mut(platform) {
                account.needs_reconnect = true;
            }
        }) {
            tracing::warn!(%error, "cannot remember the account must connect again");
        }
    }

    /// Takes the upload of `fit` to `platform` out of rider `rider`'s queue once it went up or
    /// the platform refused the ride; keeps it for what passes (offline, a sign-in to renew)
    /// and marks an account whose sign-in was turned down (R336).
    fn settle_queued(&self, rider: &str, platform: &str, fit: &Path, error: Option<&UploadError>) {
        match error {
            // Refused, or a switched-off application the rider has to deal with on the site:
            // trying again on its own would only fail again.
            None | Some(UploadError::Rejected(_) | UploadError::InactiveApplication(_)) => {
                let queued = upload_queue::Queued::new(&self.data_dir, fit, platform, "");
                let mut queue = upload_queue::load(&self.data_dir, rider);
                let before = queue.len();
                queue.retain(|q| q.fit != queued.fit || q.platform != queued.platform);
                if queue.len() != before
                    && let Err(error) = upload_queue::save(&self.data_dir, rider, &queue)
                {
                    tracing::warn!(%error, "cannot keep the uploads to try again");
                }
            }
            Some(UploadError::Unauthorized(_)) => self.needs_reconnect(rider, platform),
            Some(UploadError::Unreachable(_)) => {}
        }
    }

    /// The platforms the ride `fit` is on its way to.
    #[must_use]
    pub fn uploading(&self, fit: &Path) -> Vec<&'static str> {
        self.uploads
            .platforms
            .iter()
            .map(|u| u.id())
            .filter(|&id| self.uploads.in_flight.contains(&(fit.to_owned(), id)))
            .collect()
    }

    /// Queues the upload of `activity`, the ride `fit`, to the active rider's account on
    /// `uploader`'s platform.
    fn start_upload(
        &mut self,
        uploader: Arc<dyn ActivityUploader>,
        fit: &Path,
        activity: Activity,
    ) {
        let platform = uploader.id();
        self.uploads.in_flight.insert((fit.to_owned(), platform));
        let tx = self.jobs_tx.clone();
        let queue = Arc::clone(&self.uploads.queue);
        let lock = Arc::clone(&self.uploads.accounts);
        let data_dir = self.data_dir.clone();
        let rider = self.profile.id.clone();
        let fit = fit.to_owned();
        self.runtime.spawn(async move {
            let _turn = queue.lock().await;
            let result = upload_in_turn(&data_dir, &lock, &rider, &*uploader, &activity).await;
            let _ = tx.send(JobResult::Upload(Box::new(Done::Uploaded {
                rider,
                platform,
                fit,
                result,
            })));
        });
    }

    /// Asks every platform that holds the active rider's plan, and has an account, for the
    /// workouts planned for `day` (`YYYY-MM-DD`, the rider's local date), in the background
    /// (R81); [`AppEvent::PlannedWorkouts`] follows per platform, and [`App::workouts`] then
    /// lists them. False if no such account is connected: nothing is asked.
    pub fn fetch_planned_workouts(&mut self, day: &str) -> bool {
        let rider = self.profile.id.clone();
        let stored = accounts::load(&self.data_dir, &rider).unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the rider's accounts");
            accounts::Accounts::new()
        });
        // Another day's plan, or one of a platform the rider has left, is no longer today's.
        self.uploads.planned.retain(|plan| {
            plan.rider == rider && plan.day == day && stored.contains_key(plan.platform)
        });
        let mut asked = false;
        for uploader in self.uploads.platforms.clone() {
            if !uploader.holds_plan() || !stored.contains_key(uploader.id()) {
                continue;
            }
            asked = true;
            let tx = self.jobs_tx.clone();
            let lock = Arc::clone(&self.uploads.accounts);
            let data_dir = self.data_dir.clone();
            let rider = rider.clone();
            let day = day.to_owned();
            self.runtime.spawn(async move {
                let result = with_credentials(&data_dir, &lock, &rider, &*uploader, async |c| {
                    uploader.planned(c, &day).await
                })
                .await;
                let _ = tx.send(JobResult::Upload(Box::new(Done::Planned {
                    rider,
                    platform: uploader.id(),
                    day,
                    result,
                })));
            });
        }
        asked
    }

    /// The workouts planned on the platforms holding the active rider's plan, as last read
    /// (R81), each with its platform's name; ids start with [`PLANNED`].
    #[must_use]
    pub fn planned_workouts(&self) -> Vec<(&'static str, Entry)> {
        self.uploads
            .planned
            .iter()
            .filter(|plan| plan.rider == self.profile.id)
            .flat_map(|plan| {
                let name = self.platform_name(plan.platform);
                plan.entries.iter().map(move |entry| (name, entry.clone()))
            })
            .collect()
    }

    /// The platform's name for the rider; its id if ORQWA does not know it.
    fn platform_name<'a>(&self, platform: &'a str) -> &'a str {
        self.uploader(platform)
            .map_or(platform, |uploader| uploader.name())
    }

    pub(crate) fn uploader(&self, platform: &str) -> Result<Arc<dyn ActivityUploader>, AppError> {
        self.uploads
            .platforms
            .iter()
            .find(|u| u.id() == platform)
            .cloned()
            .ok_or(AppError::UnknownPlatform)
    }

    fn change_accounts(
        &self,
        rider: &str,
        change: impl FnOnce(&mut accounts::Accounts),
    ) -> Result<(), AppError> {
        change_accounts(&self.data_dir, &self.uploads.accounts, rider, change)
    }

    /// Keeps what upload work in the background did, and tells what came of it.
    pub(crate) fn upload_work_done(&mut self, done: Done) -> AppEvent {
        match done {
            Done::Connected {
                rider,
                platform,
                result,
            } => {
                let event = self.account_connected(rider, platform, result);
                if matches!(event, AppEvent::AccountConnected { .. }) {
                    self.resume_uploads();
                }
                event
            }
            Done::Uploaded {
                rider,
                platform,
                fit,
                result,
            } => {
                self.uploads.in_flight.remove(&(fit.clone(), platform));
                self.settle_queued(&rider, platform, &fit, result.as_ref().err());
                self.upload_done(platform, fit, result)
            }
            Done::OpenUrl(url) => AppEvent::OpenUrl(url),
            Done::Planned {
                rider,
                platform,
                day,
                result,
            } => self.planned_read(rider, platform, day, result),
            Done::Routes(answer) => self.routes_answered(answer),
        }
    }

    /// Keeps what a platform planned for the day, as entries [`App::workouts`] lists (R81).
    fn planned_read(
        &mut self,
        rider: String,
        platform: &'static str,
        day: String,
        result: Result<Vec<PlannedWorkout>, UploadError>,
    ) -> AppEvent {
        let workouts = match result {
            Ok(workouts) => workouts,
            Err(error) => {
                return AppEvent::PlannedWorkoutsFailed {
                    platform: platform.to_owned(),
                    message: plan_failure(&error, self.platform_name(platform)),
                };
            }
        };
        let entries: Vec<Entry> = workouts
            .into_iter()
            .filter_map(|workout| planned_entry(platform, workout))
            .collect();
        self.uploads
            .planned
            .retain(|plan| plan.rider != rider || plan.platform != platform);
        self.uploads.planned.push(DayPlan {
            rider,
            platform,
            day: day.clone(),
            entries,
        });
        AppEvent::PlannedWorkouts {
            platform: platform.to_owned(),
            day,
        }
    }

    /// Keeps a connected account; one connected again keeps its setting for automatic uploads,
    /// a new one takes the platform's (R336).
    fn account_connected(
        &self,
        rider: String,
        platform: &'static str,
        result: Result<orqwa_upload::Account, UploadError>,
    ) -> AppEvent {
        let failed = |message: Failure| AppEvent::AccountFailed {
            rider: rider.clone(),
            platform: platform.to_owned(),
            message,
        };
        let account = match result {
            Ok(account) => account,
            Err(error) => {
                return failed(upload_failure(&error, self.platform_name(platform), false));
            }
        };
        let label = account.label.clone();
        let by_default = self
            .uploader(platform)
            .is_ok_and(|uploader| uploader.uploads_by_default());
        match self.change_accounts(&rider, |accounts| {
            let auto_upload = accounts.get(platform).map_or(by_default, |a| a.auto_upload);
            accounts.insert(
                platform.to_owned(),
                StoredAccount {
                    label: account.label,
                    auto_upload,
                    credentials: account.credentials,
                    needs_reconnect: false,
                },
            );
        }) {
            Ok(()) => AppEvent::AccountConnected {
                rider,
                platform: platform.to_owned(),
                label,
            },
            Err(error) => failed(Failure::new(Kind::SaveAccount, error)),
        }
    }

    /// Remembers where the ride went.
    fn upload_done(
        &self,
        platform: &'static str,
        fit: PathBuf,
        result: Result<Uploaded, UploadError>,
    ) -> AppEvent {
        match result {
            Ok(uploaded) => {
                let url = uploaded.url.clone();
                let record = rides::load(&fit).or_else(|_| self.rebuild_metadata(&fit));
                match record {
                    Ok(mut record) => {
                        record.uploads.insert(
                            platform.to_owned(),
                            rides::Upload {
                                id: uploaded.id,
                                url: uploaded.url,
                            },
                        );
                        if let Err(error) = rides::save(&fit, &record) {
                            tracing::warn!(%error, "cannot remember where the ride went");
                        }
                    }
                    Err(error) => tracing::warn!(%error, "cannot remember where the ride went"),
                }
                AppEvent::UploadFinished {
                    fit,
                    platform: platform.to_owned(),
                    url,
                }
            }
            Err(error) => AppEvent::UploadFailed {
                fit,
                platform: platform.to_owned(),
                reconnect: matches!(error, UploadError::Unauthorized(_)),
                message: upload_failure(&error, self.platform_name(platform), true),
            },
        }
    }
}

/// A planned workout as an entry of the workout list, under the calendar's name; one without
/// steps cannot be ridden and is left out.
fn planned_entry(platform: &str, workout: PlannedWorkout) -> Option<Entry> {
    let Some(zwo) = workout.zwo else {
        tracing::info!(name = %workout.name, "planned ride without steps left out");
        return None;
    };
    match orqwa_workouts::ZwoParser.parse(&zwo, &workout.name) {
        Ok(mut plan) => {
            if !workout.name.trim().is_empty() {
                plan.name.clone_from(&workout.name);
            }
            Some(Entry {
                id: format!("{PLANNED}{platform}:{}", workout.id),
                plan,
            })
        }
        Err(error) => {
            tracing::warn!(name = %workout.name, %error, "planned workout left out");
            None
        }
    }
}

/// Why the day's plan could not be read, for the rider.
fn plan_failure(error: &UploadError, name: &str) -> Failure {
    match error {
        UploadError::Unreachable(_) => Failure::new(Kind::Unreachable, error).arg(name),
        UploadError::Unauthorized(_) => Failure::new(Kind::Unauthorized, error).arg(name),
        UploadError::Rejected(why) | UploadError::InactiveApplication(why) => {
            Failure::new(Kind::PlannedWorkouts, error)
                .arg(name)
                .arg(why)
        }
    }
}

/// Classifies the platform's answer by its type. The platform's own explanation stays in the
/// summary as a value: it often says what to do next (wait, tick a box, copy the key again).
fn upload_failure(error: &UploadError, name: &str, uploading: bool) -> Failure {
    let failure = |kind| Failure::new(kind, error).arg(name);
    match error {
        UploadError::Unreachable(_) => failure(Kind::Unreachable),
        // Uploading asks to connect again; connecting shows why the login was refused.
        UploadError::Unauthorized(_) if uploading => failure(Kind::Unauthorized),
        UploadError::InactiveApplication(_) => Failure::new(Kind::InactiveApplication, error),
        UploadError::Rejected(why) if uploading => failure(Kind::Upload).arg(why),
        UploadError::Unauthorized(why) | UploadError::Rejected(why) => {
            failure(Kind::ConnectAccount).arg(why)
        }
    }
}

/// The line under an uploaded ride's equipment that says where it was ridden, with a link
/// (R356, R364).
pub const VELORBIT_LINE: &str =
    "velo^orbit, free open-source indoor cycling: https://hanlexon.github.io/velorbit/";

/// The ride `fit` to upload as `title`, the rider's own name for it. Without one it goes up as
/// the app's name and its route, "velo^orbit - Furka" (R371, R383): the platform shows the date
/// itself.
fn activity(fit: &Path, title: &str) -> Result<Activity, AppError> {
    let bytes = std::fs::read(fit)
        .map_err(|e| AppError::Reported(Failure::new(Kind::ReadFile, e).arg(fit.display())))?;
    let record = rides::load(fit).ok();
    let title = title.trim();
    let name = if title.is_empty() {
        match record
            .as_ref()
            .and_then(|r| r.name.as_deref())
            .map(str::trim)
        {
            Some(own) if !own.is_empty() => own.to_owned(),
            _ => untitled(record.as_ref().map(|r| r.route.as_str())),
        }
    } else {
        title.to_owned()
    };
    // From the file rather than its metadata: platforms go by the positions they are sent.
    let along_route = orqwa_storage::decode_fit(&bytes)
        .is_ok_and(|(_, samples)| samples.iter().any(|s| s.location.is_some()));
    Ok(Activity {
        fit: bytes,
        name,
        description: description(
            record.as_ref().and_then(|r| r.trainer.as_deref()),
            record.as_ref().and_then(|r| r.shifter.as_deref()),
        ),
        external_id: fit
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        along_route,
    })
}

/// What an uploaded ride says under its name (R364): what it was ridden on, "Elite SUITO-T ·
/// Zwift Ride", then where, with a link. Without either device only the second line.
fn description(trainer: Option<&str>, shifter: Option<&str>) -> String {
    let equipment: Vec<&str> = [trainer, shifter]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if equipment.is_empty() {
        VELORBIT_LINE.to_owned()
    } else {
        format!("{}\n{VELORBIT_LINE}", equipment.join(" · "))
    }
}

/// Velorbit as an uploaded ride's title writes it, with a bicycle for its "o" as the wordmark
/// draws it: plain characters, so every platform's feed shows it (R383).
const UPLOAD_NAME: &str = "velo^orbit";

/// The name of a ride the rider did not name: the app's name and its route, or the workout.
fn untitled(route: Option<&str>) -> String {
    match route.map(str::trim) {
        Some(route) if !route.is_empty() => format!("{UPLOAD_NAME} - {route}"),
        _ => format!("{UPLOAD_NAME} ride"),
    }
}

/// Uploads `activity` with the account's credentials as they are now, and stores them again
/// if the platform renewed them on the way. Runs in the upload's turn.
async fn upload_in_turn(
    data_dir: &Path,
    lock: &Mutex<()>,
    rider: &str,
    uploader: &dyn ActivityUploader,
    activity: &Activity,
) -> Result<Uploaded, UploadError> {
    with_credentials(data_dir, lock, rider, uploader, async |credentials| {
        uploader.upload(credentials, activity).await
    })
    .await
}

/// Runs `operation` with rider `rider`'s credentials for `uploader`'s platform, and keeps
/// them if the platform renewed them on the way (as Strava does with every call).
pub(crate) async fn with_credentials<T>(
    data_dir: &Path,
    lock: &Mutex<()>,
    rider: &str,
    uploader: &dyn ActivityUploader,
    operation: impl AsyncFnOnce(&mut Credentials) -> Result<T, UploadError>,
) -> Result<T, UploadError> {
    let stored = {
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        accounts::load(data_dir, rider)
    };
    let mut credentials = stored
        .map_err(|e| UploadError::Rejected(format!("Cannot read the accounts: {e}")))?
        .remove(uploader.id())
        .ok_or_else(|| UploadError::Unauthorized(format!("Connect {} again.", uploader.name())))?
        .credentials;
    let before = credentials.clone();
    let result = operation(&mut credentials).await;
    if credentials != before
        && let Err(error) = change_accounts(data_dir, lock, rider, |accounts| {
            if let Some(account) = accounts.get_mut(uploader.id()) {
                account.credentials = credentials;
            }
        })
    {
        tracing::warn!(%error, "cannot keep the renewed credentials");
    }
    result
}

/// Reads rider `rider`'s accounts, applies `change` and writes them, holding `lock`.
fn change_accounts(
    data_dir: &Path,
    lock: &Mutex<()>,
    rider: &str,
    change: impl FnOnce(&mut accounts::Accounts),
) -> Result<(), AppError> {
    let storage = |e: orqwa_storage::profiles::ProfileError| {
        AppError::Reported(Failure::new(Kind::SaveAccount, e))
    };
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let mut stored = accounts::load(data_dir, rider).map_err(storage)?;
    change(&mut stored);
    accounts::save(data_dir, rider, &stored).map_err(storage)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::{Duration, UNIX_EPOCH};

    use orqwa_domain::recording::{Location, RideSummary, Sample};
    use orqwa_domain::units::{GradePercent, Meters, MetersPerSecond, Watts};
    use orqwa_domain::upload::BoxFuture;
    use orqwa_storage::profiles;
    use orqwa_storage::rides::RideRecord;
    use orqwa_upload::Account;

    use super::*;
    use crate::tests::{run_until, temp_dir};

    /// A platform that takes the key `good` and keeps what it is sent. Like Strava, it
    /// renews a token with every upload and from then on takes only the new one; and it takes
    /// its time. The key `login` logs in through the browser first; with `never` the login
    /// never ends.
    struct Fake {
        id: &'static str,
        name: &'static str,
        received: Mutex<Vec<Activity>>,
        /// The token it gave out last.
        token: Mutex<Option<String>>,
        /// The credentials of the accounts disconnected.
        revoked: Mutex<Vec<Credentials>>,
        /// Cannot be reached while set.
        offline: std::sync::atomic::AtomicBool,
        /// Whether a new account uploads by itself (R336).
        by_default: bool,
    }

    impl Fake {
        fn new(id: &'static str, name: &'static str) -> Arc<Self> {
            Arc::new(Self {
                id,
                name,
                received: Mutex::default(),
                token: Mutex::default(),
                revoked: Mutex::default(),
                offline: std::sync::atomic::AtomicBool::new(false),
                by_default: true,
            })
        }

        /// A platform riders connect for something else than uploads.
        fn asked_first(id: &'static str, name: &'static str) -> Arc<Self> {
            let mut fake = Arc::into_inner(Self::new(id, name)).unwrap();
            fake.by_default = false;
            Arc::new(fake)
        }

        fn go_offline(&self, offline: bool) {
            self.offline
                .store(offline, std::sync::atomic::Ordering::SeqCst);
        }

        /// Waits a little for `count` accounts to be disconnected, as that happens in the
        /// background; their credentials.
        fn revoked(&self, count: usize) -> Vec<Credentials> {
            for _ in 0..100 {
                if self.revoked.lock().unwrap().len() >= count {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            self.revoked.lock().unwrap().clone()
        }

        fn received(&self) -> Vec<Activity> {
            self.received.lock().unwrap().clone()
        }
    }

    impl ActivityUploader for Fake {
        fn id(&self) -> &'static str {
            self.id
        }

        fn name(&self) -> &'static str {
            self.name
        }

        fn fields(&self) -> &'static [Field] {
            &[Field {
                key: "key",
                label: "Key",
                secret: true,
            }]
        }

        fn help(&self) -> &'static str {
            "Ask Fake."
        }

        fn uploads_by_default(&self) -> bool {
            self.by_default
        }

        fn help_url(&self) -> &'static str {
            "https://fake.example"
        }

        fn connect(
            &self,
            entered: Credentials,
            browser: Browser,
        ) -> BoxFuture<'_, Result<Account, UploadError>> {
            Box::pin(async move {
                match entered.get("key").map(String::as_str) {
                    Some("never") => std::future::pending::<()>().await,
                    Some("login") => (browser.open)("https://fake.example/login"),
                    _ => {}
                }
                if entered
                    .get("key")
                    .is_some_and(|k| k == "good" || k == "login")
                {
                    Ok(Account {
                        label: "Ann on Fake".to_owned(),
                        credentials: entered,
                    })
                } else {
                    Err(UploadError::Unauthorized(
                        "Fake does not know this key.".to_owned(),
                    ))
                }
            })
        }

        fn upload<'a>(
            &'a self,
            credentials: &'a mut Credentials,
            activity: &'a Activity,
        ) -> BoxFuture<'a, Result<Uploaded, UploadError>> {
            Box::pin(async move {
                if self.offline.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(UploadError::Unreachable("Fake is offline.".to_owned()));
                }
                if credentials.get("key").is_none_or(|k| k != "good") {
                    return Err(UploadError::Unauthorized("Connect Fake again.".to_owned()));
                }
                let presented = credentials.get("token").cloned();
                tokio::time::sleep(Duration::from_millis(20)).await;
                let mut token = self.token.lock().unwrap();
                if token.is_some() && presented != *token {
                    return Err(UploadError::Unauthorized(
                        "Fake renewed that token already.".to_owned(),
                    ));
                }
                let mut received = self.received.lock().unwrap();
                received.push(activity.clone());
                let renewed = format!("renewed {}", received.len());
                *token = Some(renewed.clone());
                credentials.insert("token".to_owned(), renewed);
                Ok(Uploaded {
                    id: "a1".to_owned(),
                    url: "https://fake.example/a1".to_owned(),
                })
            })
        }

        fn disconnect<'a>(&'a self, credentials: &'a Credentials) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                self.revoked.lock().unwrap().push(credentials.clone());
            })
        }

        fn holds_plan(&self) -> bool {
            true
        }

        /// One structured workout and one ride by feel on the 16th, nothing on other days.
        fn planned<'a>(
            &'a self,
            credentials: &'a mut Credentials,
            day: &'a str,
        ) -> BoxFuture<'a, Result<Vec<PlannedWorkout>, UploadError>> {
            Box::pin(async move {
                if credentials.get("key").is_none_or(|k| k != "good") {
                    return Err(UploadError::Unauthorized("Connect Fake again.".to_owned()));
                }
                if day != "2026-10-16" {
                    return Ok(Vec::new());
                }
                Ok(vec![
                    PlannedWorkout {
                        id: "e1".to_owned(),
                        name: "Sweet spot".to_owned(),
                        zwo: Some(
                            br#"<workout_file><name>SS</name><workout><SteadyState Duration="600" Power="0.9"/></workout></workout_file>"#.to_vec(),
                        ),
                    },
                    PlannedWorkout {
                        id: "e2".to_owned(),
                        name: "Easy spin".to_owned(),
                        zwo: None,
                    },
                ])
            })
        }
    }

    fn app(name: &str) -> (App, Arc<Fake>, PathBuf) {
        let dir = temp_dir(name);
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        let fake = Fake::new("fake", "Fake");
        app.set_upload_platforms(vec![fake.clone()]);
        (app, fake, dir)
    }

    /// A ride of the active rider, named `name`.
    fn ride(app: &App, name: Option<&str>) -> PathBuf {
        ride_at(app, "orqwa-20261012-071500", name)
    }

    /// A ride of the active rider in `stem.fit`, named `name`.
    fn ride_at(app: &App, stem: &str, name: Option<&str>) -> PathBuf {
        let dir = profiles::rides_dir(&app.data_dir, &app.profile().id);
        std::fs::create_dir_all(&dir).unwrap();
        let fit = dir.join(format!("{stem}.fit"));
        std::fs::write(&fit, b"FIT activity").unwrap();
        let record = RideRecord {
            route: "Gurten".to_owned(),
            start: UNIX_EPOCH,
            summary: RideSummary::default(),
            route_key: None,
            route_time: None,
            climbs: Vec::new(),
            segments: Vec::new(),
            name: name.map(ToOwned::to_owned),
            ftp_estimate: None,
            rider_mass: None,
            simulated: false,
            assisted: false,
            speed_from_gears: false,
            trainer_short: false,
            trainer: None,
            shifter: None,
            analysis: None,
            uploads: BTreeMap::new(),
        };
        rides::save(&fit, &record).unwrap();
        fit
    }

    fn connect(app: &mut App, key: &str) -> AppEvent {
        connect_to(app, "fake", key)
    }

    fn connect_to(app: &mut App, platform: &str, key: &str) -> AppEvent {
        start_connecting(app, platform, key);
        run_until(app, |e| {
            matches!(
                e,
                AppEvent::AccountConnected { .. } | AppEvent::AccountFailed { .. }
            )
        })
        .pop()
        .unwrap()
    }

    fn start_connecting(app: &mut App, platform: &str, key: &str) {
        let rider = app.profile().id.clone();
        let entered = Credentials::from([("key".to_owned(), key.to_owned())]);
        let pages = LoginPages {
            connected: "Connected.".to_owned(),
            failed: "Not connected.".to_owned(),
        };
        app.connect_account(&rider, platform, entered, pages)
            .unwrap();
    }

    fn upload(app: &mut App, fit: &Path, title: &str) -> AppEvent {
        app.upload_ride(fit, "fake", title).unwrap();
        uploads_done(app, 1).pop().unwrap()
    }

    /// Runs the app until `count` uploads have finished or failed; those events.
    fn uploads_done(app: &mut App, count: usize) -> Vec<AppEvent> {
        let done = |e: &AppEvent| {
            matches!(
                e,
                AppEvent::UploadFinished { .. } | AppEvent::UploadFailed { .. }
            )
        };
        let mut seen = 0;
        let events = run_until(app, |e| {
            seen += usize::from(done(e));
            seen == count
        });
        events.into_iter().filter(done).collect()
    }

    fn label(app: &App, rider: &str) -> Option<String> {
        app.accounts(rider).remove(0).label
    }

    #[test]
    fn the_days_planned_workouts_are_listed_under_their_calendar_names_and_ridden_as_they_are() {
        let (mut app, _, dir) = app("planned");
        // Without an account holding the plan, nothing is asked.
        assert!(!app.fetch_planned_workouts("2026-10-16"));
        assert_eq!(app.planned_workouts(), []);
        connect(&mut app, "good");

        assert!(app.fetch_planned_workouts("2026-10-16"));
        let events = run_until(&mut app, |e| matches!(e, AppEvent::PlannedWorkouts { .. }));
        assert!(events.contains(&AppEvent::PlannedWorkouts {
            platform: "fake".to_owned(),
            day: "2026-10-16".to_owned(),
        }));
        // The ride by feel has no steps to ride: left out.
        let planned = app.planned_workouts();
        assert_eq!(planned.len(), 1);
        assert_eq!(planned[0].0, "Fake");
        assert_eq!(planned[0].1.id, "planned:fake:e1");
        assert_eq!(planned[0].1.plan.name, "Sweet spot");
        // Listed before the library, and ridden by its id like any other (R81).
        let workouts = app.workouts();
        assert_eq!(workouts[0].id, "planned:fake:e1");
        assert!(workouts.len() > 1, "the built-in workouts follow");
        let workout = app.structured_workout("planned:fake:e1").unwrap();
        assert!(
            matches!(&workout, orqwa_session::workout::Workout::Structured { plan, .. } if plan.name == "Sweet spot"),
            "{workout:?}"
        );

        // Another day replaces the list.
        assert!(app.fetch_planned_workouts("2026-10-17"));
        run_until(&mut app, |e| matches!(e, AppEvent::PlannedWorkouts { .. }));
        assert_eq!(app.planned_workouts(), []);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_plan_is_listed_only_for_its_rider_and_only_while_connected() {
        let (mut app, _, dir) = app("planned-rider");
        let planner = app.profile().id.clone();
        connect(&mut app, "good");
        assert!(app.fetch_planned_workouts("2026-10-16"));
        run_until(&mut app, |e| matches!(e, AppEvent::PlannedWorkouts { .. }));
        assert_eq!(app.planned_workouts().len(), 1);

        let other = orqwa_domain::profile::Profile {
            name: "Bob".to_owned(),
            ..orqwa_domain::profile::Profile::default()
        };
        app.save_profile(None, other).unwrap();
        assert_eq!(app.planned_workouts(), [], "not another rider's plan");
        assert!(app.workouts().iter().all(|w| !w.id.starts_with(PLANNED)));

        app.select_profile(&planner).unwrap();
        assert_eq!(
            app.planned_workouts().len(),
            1,
            "the rider's own plan again"
        );
        app.disconnect_account(&planner, "fake").unwrap();
        assert_eq!(app.planned_workouts(), [], "not without the account");
        assert!(!app.fetch_planned_workouts("2026-10-16"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_platform_is_offered_with_what_it_asks_for() {
        let (app, _, dir) = app("platforms");

        let accounts = app.accounts(&app.profile().id);

        assert_eq!(accounts.len(), 1);
        let fake = &accounts[0];
        assert_eq!((fake.platform, fake.name), ("fake", "Fake"));
        assert_eq!(fake.fields[0].key, "key");
        assert_eq!(fake.label, None);
        assert!(!fake.auto_upload);
        assert_eq!(
            platforms().iter().map(|p| p.id()).collect::<Vec<_>>(),
            ["intervals", "strava", "rwgps"],
            "intervals.icu, Strava and Ride with GPS are offered in the app"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_connected_account_belongs_to_its_rider_alone() {
        let (mut app, _, dir) = app("connect");
        let rider = app.profile().id.clone();

        let event = connect(&mut app, "good");

        assert_eq!(
            event,
            AppEvent::AccountConnected {
                rider: rider.clone(),
                platform: "fake".to_owned(),
                label: "Ann on Fake".to_owned(),
            }
        );
        assert_eq!(label(&app, &rider).as_deref(), Some("Ann on Fake"));
        assert_eq!(label(&app, "someone-else"), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_refused_connection_keeps_nothing() {
        let (mut app, _, dir) = app("refused");
        let rider = app.profile().id.clone();

        let event = connect(&mut app, "wrong");

        assert!(
            matches!(&event, AppEvent::AccountFailed { message, .. } if message.contains("key")),
            "{event:?}"
        );
        assert_eq!(label(&app, &rider), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_ride_goes_up_under_its_title_and_links_its_activity() {
        let (mut app, fake, dir) = app("upload");
        connect(&mut app, "good");
        let fit = ride(&app, None);

        let event = upload(&mut app, &fit, "Gurten · Mon 12 Oct");

        assert_eq!(
            event,
            AppEvent::UploadFinished {
                fit: fit.clone(),
                platform: "fake".to_owned(),
                url: "https://fake.example/a1".to_owned(),
            }
        );
        let sent = fake.received()[0].clone();
        assert_eq!(sent.name, "Gurten · Mon 12 Oct");
        assert_eq!(sent.fit, b"FIT activity");
        assert_eq!(sent.external_id, "orqwa-20261012-071500");
        let uploads = &app.history()[0].record.uploads;
        assert_eq!(uploads["fake"].url, "https://fake.example/a1");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_ride_without_a_title_goes_up_under_its_name() {
        let (mut app, fake, dir) = app("untitled");
        connect(&mut app, "good");
        let fit = ride(&app, Some("Morning loop"));

        upload(&mut app, &fit, " ");

        assert_eq!(fake.received()[0].name, "Morning loop");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unnamed_ride_goes_up_as_velorbit_and_its_route_with_a_link_below() {
        let (mut app, fake, dir) = app("unnamed");
        connect(&mut app, "good");
        let fit = ride(&app, None);

        upload(&mut app, &fit, "");

        let sent = &fake.received()[0];
        // No date: the platform shows when it was ridden (R371); the bicycle for the "o" (R383).
        assert_eq!(sent.name, "velo^orbit - Gurten");
        assert_eq!(
            sent.description, VELORBIT_LINE,
            "no devices known: the link alone"
        );
        assert_eq!(untitled(Some("  ")), "velo^orbit ride");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_description_says_what_the_ride_was_ridden_on_then_links_velorbit() {
        assert_eq!(
            description(Some("Elite SUITO-T"), Some("Zwift Ride")),
            format!("Elite SUITO-T · Zwift Ride\n{VELORBIT_LINE}")
        );
        assert_eq!(
            description(Some("Wahoo KICKR CORE"), None),
            format!("Wahoo KICKR CORE\n{VELORBIT_LINE}"),
            "shifting from the keyboard names no shifter"
        );
        assert_eq!(description(None, Some(" ")), VELORBIT_LINE);
        assert!(!VELORBIT_LINE.contains("Ridden indoors"));
    }

    #[test]
    fn a_ride_keeps_its_equipment_for_its_upload() {
        let (mut app, fake, dir) = app("equipment");
        connect(&mut app, "good");
        let fit = ride(&app, None);
        let mut record = rides::load(&fit).unwrap();
        record.trainer = Some("Elite SUITO-T".to_owned());
        record.shifter = Some("Zwift Ride".to_owned());
        rides::save(&fit, &record).unwrap();

        upload(&mut app, &fit, "");

        assert_eq!(
            fake.received()[0].description,
            format!("Elite SUITO-T · Zwift Ride\n{VELORBIT_LINE}")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rides_whose_file_has_positions_go_up_as_along_a_route() {
        let (mut app, fake, dir) = app("along-route");
        connect(&mut app, "good");
        let at = |location| Sample {
            elapsed: Duration::ZERO,
            location,
            distance: Meters(0.0),
            speed: MetersPerSecond(8.0),
            power: Some(Watts(200.0)),
            cadence: None,
            heart_rate: None,
        };
        let on_course = Location {
            lat: 46.9,
            lon: 7.4,
            elevation: Meters(540.0),
            grade: GradePercent(2.0),
        };
        // FIT's time starts in 1990.
        let start = UNIX_EPOCH + Duration::from_secs(1_790_000_000);
        for (stem, location) in [
            ("orqwa-20261012-071500", Some(on_course)),
            ("orqwa-20261013-071500", None),
        ] {
            let fit = ride_at(&app, stem, None);
            let bytes = orqwa_storage::encode_fit(start, &[at(location)]).unwrap();
            std::fs::write(&fit, bytes).unwrap();
            upload(&mut app, &fit, "Ride");
        }

        let sent = fake.received();
        assert!(sent[0].along_route, "a ride along a route keeps its map");
        assert!(!sent[1].along_route, "a workout without a route has none");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn credentials_renewed_on_the_way_are_kept() {
        let (mut app, _, dir) = app("renewed");
        connect(&mut app, "good");
        let fit = ride(&app, None);

        upload(&mut app, &fit, "Ride");
        upload(&mut app, &fit, "Ride");

        let stored = accounts::load(&app.data_dir, &app.profile().id).unwrap();
        assert_eq!(stored["fake"].credentials["token"], "renewed 2");
        assert_eq!(stored["fake"].credentials["key"], "good");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rides_go_up_to_connected_accounts_only() {
        let (mut app, _, dir) = app("unconnected");
        let fit = ride(&app, None);

        assert!(matches!(
            app.upload_ride(&fit, "fake", "Ride"),
            Err(AppError::NotConnected("Fake"))
        ));
        assert!(matches!(
            app.upload_ride(&fit, "elsewhere", "Ride"),
            Err(AppError::UnknownPlatform)
        ));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_account_the_platform_no_longer_accepts_asks_to_connect_again() {
        let (mut app, _, dir) = app("revoked");
        let rider = app.profile().id.clone();
        let revoked = StoredAccount {
            label: "Ann on Fake".to_owned(),
            auto_upload: false,
            credentials: Credentials::from([("key".to_owned(), "revoked".to_owned())]),
            needs_reconnect: false,
        };
        accounts::save(
            &app.data_dir,
            &rider,
            &accounts::Accounts::from([("fake".to_owned(), revoked)]),
        )
        .unwrap();
        let fit = ride(&app, None);

        let event = upload(&mut app, &fit, "Ride");

        assert!(
            matches!(
                event,
                AppEvent::UploadFailed {
                    reconnect: true,
                    ..
                }
            ),
            "{event:?}"
        );
        assert!(app.history()[0].record.uploads.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_disconnected_account_is_forgotten() {
        let (mut app, _, dir) = app("disconnect");
        let rider = app.profile().id.clone();
        connect(&mut app, "good");

        app.disconnect_account(&rider, "fake").unwrap();

        assert_eq!(label(&app, &rider), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn kept_rides_go_up_to_the_accounts_set_to_upload_them_automatically() {
        let dir = temp_dir("keep");
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        let (auto, asked, unconnected) = (
            Fake::new("fake", "Fake"),
            Fake::new("asked", "Asked"),
            Fake::new("unconnected", "Unconnected"),
        );
        app.set_upload_platforms(vec![auto.clone(), asked.clone(), unconnected.clone()]);
        let rider = app.profile().id.clone();
        connect_to(&mut app, "fake", "good");
        connect_to(&mut app, "asked", "good");
        app.set_auto_upload(&rider, "asked", false).unwrap();
        let fit = ride(&app, None);

        let started = app.keep_ride(&fit, "Morning loop");
        let event = uploads_done(&mut app, 1).pop().unwrap();

        assert_eq!(started, ["fake"]);
        assert!(
            matches!(event, AppEvent::UploadFinished { .. }),
            "{event:?}"
        );
        assert_eq!(auto.received()[0].name, "Morning loop");
        assert!(asked.received().is_empty() && unconnected.received().is_empty());
        let accounts = app.accounts(&rider);
        assert_eq!(
            accounts.iter().map(|a| a.auto_upload).collect::<Vec<_>>(),
            [true, false, false]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_account_uploads_by_itself_unless_its_platform_is_connected_for_something_else() {
        // R336.
        let dir = temp_dir("by-default");
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        app.set_upload_platforms(vec![
            Fake::new("fake", "Fake"),
            Fake::asked_first("routes", "Routes"),
        ]);
        let rider = app.profile().id.clone();
        connect_to(&mut app, "fake", "good");
        connect_to(&mut app, "routes", "good");
        let settings = |app: &App| {
            app.accounts(&rider)
                .iter()
                .map(|a| (a.platform, a.auto_upload))
                .collect::<Vec<_>>()
        };
        assert_eq!(settings(&app), [("fake", true), ("routes", false)]);
        app.set_auto_upload(&rider, "fake", false).unwrap();

        connect_to(&mut app, "fake", "good");

        assert_eq!(
            settings(&app),
            [("fake", false), ("routes", false)],
            "connected again, an account keeps the rider's choice"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_kept_ride_that_could_not_go_up_offline_goes_up_after_a_restart() {
        // R336.
        let dir = temp_dir("offline");
        let fake = Fake::new("fake", "Fake");
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        app.set_upload_platforms(vec![fake.clone()]);
        connect_to(&mut app, "fake", "good");
        let fit = ride(&app, None);
        fake.go_offline(true);

        app.keep_ride(&fit, "Morning loop");
        let event = uploads_done(&mut app, 1).pop().unwrap();
        assert!(matches!(event, AppEvent::UploadFailed { .. }), "{event:?}");
        drop(app);
        fake.go_offline(false);
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        app.set_upload_platforms(vec![fake.clone()]);
        app.resume_uploads();
        let event = uploads_done(&mut app, 1).pop().unwrap();

        assert!(
            matches!(event, AppEvent::UploadFinished { .. }),
            "{event:?}"
        );
        assert_eq!(fake.received()[0].name, "Morning loop");
        app.resume_uploads();
        assert!(
            app.uploading(&fit).is_empty(),
            "gone up: nothing waits any more"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_waiting_upload_is_dropped_once_the_rider_turns_automatic_uploads_off() {
        // R336.
        let (mut app, fake, dir) = app("turned-off");
        let rider = app.profile().id.clone();
        connect(&mut app, "good");
        let fit = ride(&app, None);
        fake.go_offline(true);
        app.keep_ride(&fit, "Morning loop");
        uploads_done(&mut app, 1);
        fake.go_offline(false);

        app.set_auto_upload(&rider, "fake", false).unwrap();
        app.resume_uploads();

        assert_eq!(app.uploading(&fit), [] as [&str; 0]);
        assert_eq!(upload_queue::load(&app.data_dir, &rider), []);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn waiting_uploads_survive_an_accounts_file_that_cannot_be_read_for_now() {
        // R336.
        let (mut app, fake, dir) = app("unreadable-accounts");
        let rider = app.profile().id.clone();
        connect(&mut app, "good");
        let fit = ride(&app, None);
        fake.go_offline(true);
        app.keep_ride(&fit, "Morning loop");
        uploads_done(&mut app, 1);
        let file = profiles::rides_dir(&app.data_dir, &rider).with_file_name("accounts.toml");
        let good = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, "[half written").unwrap();

        app.resume_uploads();

        assert_eq!(upload_queue::load(&app.data_dir, &rider).len(), 1);
        std::fs::write(&file, good).unwrap();
        fake.go_offline(false);
        app.resume_uploads();
        let event = uploads_done(&mut app, 1).pop().unwrap();
        assert!(
            matches!(event, AppEvent::UploadFinished { .. }),
            "{event:?}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_sign_in_turned_down_asks_to_reconnect_and_the_ride_goes_up_once_it_is() {
        // R336.
        let (mut app, fake, dir) = app("reconnect");
        let rider = app.profile().id.clone();
        connect(&mut app, "good");
        let mut stored = accounts::load(&app.data_dir, &rider).unwrap();
        stored.get_mut("fake").unwrap().credentials =
            Credentials::from([("key".to_owned(), "revoked".to_owned())]);
        accounts::save(&app.data_dir, &rider, &stored).unwrap();
        let fit = ride(&app, None);

        app.keep_ride(&fit, "Morning loop");
        uploads_done(&mut app, 1);

        assert!(app.accounts(&rider)[0].needs_reconnect);
        app.resume_uploads();
        assert!(
            app.uploading(&fit).is_empty(),
            "it waits for the rider to connect again"
        );
        connect(&mut app, "good");
        let event = uploads_done(&mut app, 1).pop().unwrap();
        assert!(
            matches!(event, AppEvent::UploadFinished { .. }),
            "{event:?}"
        );
        assert!(!app.accounts(&rider)[0].needs_reconnect);
        assert_eq!(fake.received().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_ride_goes_to_a_platform_once_even_when_kept_while_uploading() {
        let (mut app, fake, dir) = app("once");
        let rider = app.profile().id.clone();
        connect(&mut app, "good");
        app.set_auto_upload(&rider, "fake", true).unwrap();
        let fit = ride(&app, None);

        app.upload_ride(&fit, "fake", "Ride").unwrap();
        let while_uploading = app.uploading(&fit);
        let kept_while_uploading = app.keep_ride(&fit, "Ride");
        app.upload_ride(&fit, "fake", "Ride").unwrap();
        uploads_done(&mut app, 1);
        let kept_after = app.keep_ride(&fit, "Ride");

        assert_eq!(while_uploading, ["fake"]);
        assert!(kept_while_uploading.is_empty() && kept_after.is_empty());
        assert_eq!(app.uploading(&fit), [""; 0]);
        assert_eq!(fake.received().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn uploads_take_turns_so_a_renewed_token_is_never_stale() {
        let (mut app, fake, dir) = app("turns");
        connect(&mut app, "good");
        let first = ride_at(&app, "orqwa-20261012-071500", None);
        let second = ride_at(&app, "orqwa-20261012-181500", None);

        app.upload_ride(&first, "fake", "First").unwrap();
        app.upload_ride(&second, "fake", "Second").unwrap();
        let events = uploads_done(&mut app, 2);

        assert!(
            events
                .iter()
                .all(|e| matches!(e, AppEvent::UploadFinished { .. })),
            "{events:?}"
        );
        assert_eq!(fake.received().len(), 2);
        let stored = accounts::load(&app.data_dir, &app.profile().id).unwrap();
        assert_eq!(stored["fake"].credentials["token"], "renewed 2");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn automatic_uploads_need_an_account_and_survive_connecting_again() {
        let (mut app, _, dir) = app("auto-setting");
        let rider = app.profile().id.clone();

        assert!(matches!(
            app.set_auto_upload(&rider, "fake", true),
            Err(AppError::NotConnected("Fake"))
        ));
        connect(&mut app, "good");
        app.set_auto_upload(&rider, "fake", true).unwrap();
        connect(&mut app, "good");

        assert!(app.accounts(&rider)[0].auto_upload);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn platforms_that_log_in_open_the_riders_browser_first() {
        let (mut app, _, dir) = app("login");

        start_connecting(&mut app, "fake", "login");
        let events = run_until(&mut app, |e| matches!(e, AppEvent::AccountConnected { .. }));

        let opened = events
            .iter()
            .position(|e| *e == AppEvent::OpenUrl("https://fake.example/login".to_owned()));
        assert!(
            opened.is_some_and(|i| i < events.len() - 1),
            "the login opens before the account is connected: {events:?}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_cancelled_login_connects_nothing_and_a_new_one_can_start() {
        let (mut app, _, dir) = app("cancel");
        let rider = app.profile().id.clone();

        start_connecting(&mut app, "fake", "never");
        app.cancel_connect();
        let deadline = std::time::Instant::now() + Duration::from_millis(200);
        let mut events = Vec::new();
        while std::time::Instant::now() < deadline {
            events.extend(app.update(Duration::from_millis(16)));
            std::thread::sleep(Duration::from_millis(16));
        }
        let connected_after = connect(&mut app, "good");

        assert!(
            !events.iter().any(|e| matches!(
                e,
                AppEvent::AccountConnected { .. } | AppEvent::AccountFailed { .. }
            )),
            "{events:?}"
        );
        assert!(matches!(connected_after, AppEvent::AccountConnected { .. }));
        assert_eq!(label(&app, &rider).as_deref(), Some("Ann on Fake"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn disconnecting_withdraws_orqwas_access() {
        let (mut app, fake, dir) = app("revoke");
        let rider = app.profile().id.clone();
        connect(&mut app, "good");

        app.disconnect_account(&rider, "fake").unwrap();

        let revoked = fake.revoked(1);
        assert_eq!(revoked.len(), 1);
        assert_eq!(revoked[0]["key"], "good");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn deleting_a_rider_withdraws_orqwas_access_to_their_accounts() {
        let (mut app, fake, dir) = app("delete-rider");
        let leaving = app.profile().id.clone();
        connect(&mut app, "good");
        let staying = orqwa_domain::profile::Profile {
            name: "Bob".to_owned(),
            ..orqwa_domain::profile::Profile::default()
        };
        app.save_profile(None, staying).unwrap();

        app.delete_profile(&leaving).unwrap();

        assert_eq!(fake.revoked(1).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod failure_tests {
    use super::*;

    #[test]
    fn offline_rejected_and_expired_accounts_have_distinct_messages() {
        let reason = |error: &UploadError| error.to_string();
        let offline = UploadError::Unreachable("DNS failed".to_owned());
        let expired = UploadError::Unauthorized("401 response".to_owned());
        let refused = UploadError::Rejected("try again later.".to_owned());
        for (error, kind, args) in [
            (&offline, Kind::Unreachable, vec!["Strava".to_owned()]),
            (&expired, Kind::Unauthorized, vec!["Strava".to_owned()]),
            (
                &refused,
                Kind::Upload,
                vec!["Strava".to_owned(), reason(&refused)],
            ),
        ] {
            let failure = upload_failure(error, "Strava", true);
            assert_eq!(failure.kind, kind);
            assert_eq!(failure.args, args);
            assert_eq!(failure.details, reason(error));
        }
    }

    #[test]
    fn a_refused_login_says_why_instead_of_asking_to_connect_again() {
        let key = UploadError::Unauthorized("copy the API key again.".to_owned());
        let failure = upload_failure(&key, "intervals.icu", false);
        assert_eq!(failure.kind, Kind::ConnectAccount);
        assert_eq!(failure.args, ["intervals.icu", "copy the API key again."]);
        let cancelled = UploadError::Rejected("You did not let velo^orbit in.".to_owned());
        assert_eq!(
            upload_failure(&cancelled, "Strava", false).kind,
            Kind::ConnectAccount
        );
    }
}
