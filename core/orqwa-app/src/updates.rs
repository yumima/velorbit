//! Newer versions of ORQWA (R99, ADR 0023): looked for at start-up unless this computer turned
//! that off, or when the rider asks; never during a ride. On Windows, Android and Linux the new
//! installer is downloaded and installed over ORQWA when the rider agrees (on Linux where ORQWA
//! may replace its own AppImage, R268); elsewhere the rider gets its page. Also installing
//! Velorbit into the desktop and uninstalling it (R343).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use orqwa_storage::computer;
use orqwa_update::{Release, UpdateError};
use tracing::{info, warn};

use crate::failure::{Failure, Kind};
use crate::{App, AppError, AppEvent, JobResult};

pub use orqwa_update::desktop::State as DesktopState;

/// How the running Velorbit sits in the desktop (R343).
#[must_use]
pub fn desktop_state() -> DesktopState {
    orqwa_update::desktop::state()
}

/// Installs the running AppImage into the desktop (R343): the installed AppImage, and what
/// could not be added (the icon, the command), in words for the rider.
///
/// # Errors
/// The reason, in words for the rider, when Velorbit could not install itself.
pub fn install_into_desktop() -> Result<(PathBuf, Vec<String>), String> {
    orqwa_update::desktop::install().map_err(|e| e.to_string())
}

/// Uninstalls Velorbit (R343), deleting the rider's rides, courses and settings first when
/// `remove_data`, with `engine_dir` (Godot's own folder for Velorbit's logs). The caller quits
/// at once.
///
/// # Errors
/// The reason, in words for the rider, when Velorbit cannot be uninstalled from here.
pub fn uninstall(remove_data: bool, engine_dir: Option<PathBuf>) -> Result<(), String> {
    let data: Vec<PathBuf> = if remove_data {
        vec![crate::paths::data_dir(), crate::paths::cache_dir()]
    } else {
        Vec::new()
    };
    orqwa_update::desktop::uninstall(&data).map_err(|e| e.to_string())?;
    // Logs and shader caches only, and the open log keeps Windows from deleting all of it.
    if remove_data && let Some(dir) = engine_dir {
        let _ = std::fs::remove_dir_all(dir);
    }
    Ok(())
}

/// What the app knows about updates.
pub(crate) struct UpdateState {
    /// Where the latest release is asked for: GitHub, except in tests.
    pub(crate) source: String,
    /// The newer release found, if any.
    release: Option<Release>,
    /// A check or download is under way.
    busy: bool,
    /// The newer release's installer, downloaded.
    downloaded: Option<PathBuf>,
    /// When Velorbit last looked; it looks again every [`CHECK_EVERY`] once it has (R345).
    last_check: Option<Instant>,
    /// The download under way, or done, is an update installed without asking (R345).
    automatic: bool,
    /// The downloaded installer goes in as Velorbit quits (Windows, R345).
    on_quit: bool,
}

/// How often a running Velorbit looks for a newer release again (R345).
pub(crate) const CHECK_EVERY: Duration = Duration::from_hours(6);

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            source: orqwa_update::LATEST_RELEASE.to_owned(),
            release: None,
            busy: false,
            downloaded: None,
            last_check: None,
            automatic: false,
            on_quit: false,
        }
    }
}

/// Background work on updates, done.
pub(crate) enum Done {
    /// The latest release, looked for at start-up or because the rider `asked`.
    Checked {
        asked: bool,
        result: Result<Release, UpdateError>,
    },
    /// The installer, downloaded.
    Downloaded(Result<PathBuf, UpdateError>),
}

impl App {
    /// Whether this computer looks for a newer ORQWA at start-up (R99); yes unless turned off.
    #[must_use]
    pub fn checks_for_updates(&self) -> bool {
        computer::check_updates(&self.computer)
    }

    /// Turns looking for a newer ORQWA at start-up on or off for this computer.
    ///
    /// # Errors
    /// [`AppError::Reported`] if it cannot be saved.
    pub fn set_checks_for_updates(&mut self, on: bool) -> Result<(), AppError> {
        computer::set_check_updates(&self.computer, on)
            .map_err(|e| AppError::Reported(Failure::new(Kind::SaveSetting, e)))
    }

    /// Whether this computer installs a newer release without asking (R345); yes unless
    /// turned off.
    #[must_use]
    pub fn updates_automatically(&self) -> bool {
        computer::auto_update(&self.computer)
    }

    /// Turns installing updates without asking on or off for this computer.
    ///
    /// # Errors
    /// [`AppError::Reported`] if it cannot be saved.
    pub fn set_updates_automatically(&mut self, on: bool) -> Result<(), AppError> {
        computer::set_auto_update(&self.computer, on)
            .map_err(|e| AppError::Reported(Failure::new(Kind::SaveSetting, e)))
    }

    /// Looks again every [`CHECK_EVERY`] while Velorbit runs, once it looked at start-up: only
    /// release builds do, so development builds and the checks never contact GitHub (R345).
    pub(crate) fn poll_updates(&mut self) {
        if self
            .updates
            .last_check
            .is_some_and(|last| last.elapsed() >= CHECK_EVERY)
        {
            // Turned off, or riding: the next try is a period later, not every frame.
            self.updates.last_check = Some(Instant::now());
            self.check_for_updates(false);
        }
    }

    /// Looks for a newer release in the background; whether it does. At start-up (`asked`
    /// false) only if this computer looks for updates, and then only a newer version is told:
    /// a failure goes to the log, as the rider asked for nothing. When the rider `asked`, being
    /// up to date and failures are told too. Never during a ride or while already looking.
    pub fn check_for_updates(&mut self, asked: bool) -> bool {
        if self.updates.busy || self.ride.is_some() || (!asked && !self.checks_for_updates()) {
            return false;
        }
        self.updates.busy = true;
        self.updates.last_check = Some(Instant::now());
        let source = self.updates.source.clone();
        let tx = self.jobs_tx.clone();
        self.runtime.spawn(async move {
            let result = orqwa_update::latest_release(&source).await;
            let _ = tx.send(JobResult::Update(Done::Checked { asked, result }));
        });
        true
    }

    /// Downloads the newer release's installer in the background; whether it does. Only with
    /// one found that this system installs itself, and never during a ride.
    pub fn download_update(&mut self) -> bool {
        let Some(installer) = self
            .updates
            .release
            .as_ref()
            .and_then(|r| r.installer.clone())
        else {
            return false;
        };
        if self.updates.busy || self.ride.is_some() || !orqwa_update::can_install() {
            return false;
        }
        let name = self
            .updates
            .release
            .as_ref()
            .map(|release| orqwa_update::download_name(release.version))
            .unwrap_or_default();
        self.updates.busy = true;
        let dir = self.cache_dir.join("updates");
        let tx = self.jobs_tx.clone();
        self.runtime.spawn(async move {
            let result = orqwa_update::download(&installer, &dir, &name).await;
            let _ = tx.send(JobResult::Update(Done::Downloaded(result)));
        });
        true
    }

    /// Starts installing the downloaded update over ORQWA, which then starts again; the front
    /// end quits at once after this succeeds, so the installer can replace ORQWA's files.
    ///
    /// # Errors
    /// [`AppError::Reported`] without a downloaded update, during a ride, or if the installer
    /// cannot be started.
    pub fn install_update(&mut self) -> Result<(), AppError> {
        let failed = |cause: &dyn std::fmt::Display| {
            AppError::Reported(Failure::new(Kind::InstallUpdate, cause))
        };
        if self.ride.is_some() {
            return Err(failed(&"not during a ride"));
        }
        let installer = self
            .updates
            .downloaded
            .clone()
            .ok_or_else(|| failed(&"nothing downloaded"))?;
        let app = std::env::current_exe().map_err(|e| failed(&e))?;
        if self.updates.automatic && !self.updates.on_quit {
            // Already in place (Linux): only the new one is to start.
            orqwa_update::start_again_when_quit().map_err(|e| failed(&e))?;
            return Ok(());
        }
        orqwa_update::install(&installer, &app, true).map_err(|e| failed(&e))?;
        self.updates.on_quit = false;
        info!(installer = %installer.display(), "installing the update");
        Ok(())
    }

    /// Installs an update downloaded without asking as Velorbit quits, the new version opening
    /// next time (R345); nothing when none waits. The front end calls it as it quits.
    pub fn install_update_on_quit(&mut self) {
        if !self.updates.on_quit {
            return;
        }
        self.updates.on_quit = false;
        let Some(installer) = self.updates.downloaded.clone() else {
            return;
        };
        let started = std::env::current_exe()
            .map_err(|e| orqwa_update::UpdateError::Install(e.to_string()))
            .and_then(|app| orqwa_update::install(&installer, &app, false));
        match started {
            Ok(()) => info!(installer = %installer.display(), "installing the update on quit"),
            Err(error) => warn!(%error, "cannot install the update on quit"),
        }
    }

    /// Whether a newer version waits to be used (R345): in place for the next start, or to be
    /// installed as Velorbit quits.
    #[must_use]
    pub fn update_ready(&self) -> bool {
        self.updates.automatic && self.updates.downloaded.is_some()
    }

    /// Removes what an update left beside the running ORQWA once it started again: on Linux
    /// the replaced release's folder (R268).
    pub fn clean_up_update() {
        orqwa_update::clean_up();
    }

    /// The downloaded update, for the front end that installs it itself: on Android, ORQWA's
    /// Android plugin hands the APK to Android's installer (ADR 0024).
    #[must_use]
    pub fn downloaded_update(&self) -> Option<&std::path::Path> {
        self.updates.downloaded.as_deref()
    }

    /// Tells what a background update job found.
    pub(crate) fn update_done(&mut self, done: Done) -> Option<AppEvent> {
        self.updates.busy = false;
        match done {
            Done::Checked {
                asked,
                result: Ok(release),
            } => {
                if !release.is_newer_than(orqwa_domain::version()) {
                    return asked.then_some(AppEvent::UpToDate);
                }
                // Already downloaded and waiting: only the rider who asks hears of it again.
                if self.update_ready()
                    && self
                        .updates
                        .release
                        .as_ref()
                        .is_some_and(|known| known.version == release.version)
                {
                    return asked.then(|| AppEvent::UpdateReady {
                        version: release.version.to_string(),
                        on_quit: self.updates.on_quit,
                    });
                }
                let automatic = !asked
                    && self.updates_automatically()
                    && cfg!(any(windows, target_os = "linux"))
                    && release.installer.is_some()
                    && orqwa_update::can_install();
                if automatic {
                    self.updates.release = Some(release.clone());
                    self.updates.automatic = true;
                    self.updates.downloaded = None;
                    if self.download_update() {
                        return None;
                    }
                    // During a ride: offered afterwards, as without automatic updates.
                    self.updates.automatic = false;
                }
                let event = AppEvent::UpdateAvailable {
                    version: release.version.to_string(),
                    page: release.page.clone(),
                    installable: orqwa_update::can_install() && release.installer.is_some(),
                };
                self.updates.release = Some(release);
                Some(event)
            }
            Done::Checked {
                asked,
                result: Err(error),
            } => {
                warn!(%error, "cannot look for updates");
                asked.then(|| AppEvent::UpdateFailed(Failure::new(Kind::CheckUpdate, error)))
            }
            Done::Downloaded(Ok(path)) if self.updates.automatic => {
                self.updates.downloaded = Some(path.clone());
                let version = self
                    .updates
                    .release
                    .as_ref()
                    .map(|release| release.version.to_string())
                    .unwrap_or_default();
                if cfg!(windows) {
                    // Velorbit's own files are in use until it quits.
                    self.updates.on_quit = true;
                } else if let Err(error) = std::env::current_exe()
                    .map_err(|e| orqwa_update::UpdateError::Install(e.to_string()))
                    .and_then(|app| orqwa_update::install(&path, &app, false))
                {
                    warn!(%error, "cannot put the update in place");
                    self.updates.automatic = false;
                    self.updates.downloaded = None;
                    return None;
                }
                info!(%version, "update ready");
                Some(AppEvent::UpdateReady {
                    version,
                    on_quit: self.updates.on_quit,
                })
            }
            Done::Downloaded(Ok(path)) => {
                self.updates.downloaded = Some(path);
                Some(AppEvent::UpdateDownloaded)
            }
            Done::Downloaded(Err(error)) if self.updates.automatic => {
                // Nobody asked: tried again at the next look.
                warn!(%error, "cannot download the update");
                self.updates.automatic = false;
                None
            }
            Done::Downloaded(Err(error)) => {
                warn!(%error, "cannot download the update");
                Some(AppEvent::UpdateFailed(Failure::new(
                    Kind::DownloadUpdate,
                    error,
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};

    use super::*;
    use crate::tests::temp_dir;

    /// A stand-in for GitHub answering each request with the next of `answers`.
    fn github(answers: Vec<(&'static str, String)>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (status, body) in answers {
                let (mut socket, _) = listener.accept().unwrap();
                let _ = socket.read(&mut [0; 4096]).unwrap();
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });
        site
    }

    fn release(tag: &str) -> (&'static str, String) {
        let json = format!(
            r#"{{"tag_name":"{tag}","html_url":"https://example.org/{tag}","assets":[{{"name":"{}","size":4,"browser_download_url":"https://example.org/msi"}}]}}"#,
            orqwa_update::installer_name(orqwa_update::Version::parse(tag).unwrap())
        );
        ("200 OK", json)
    }

    /// The events until the check or download is over.
    fn settle(app: &mut App) -> Vec<AppEvent> {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut events = Vec::new();
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            events.extend(app.update(Duration::from_millis(10)));
            if !app.updates.busy {
                return events;
            }
        }
        panic!("the update job never finished");
    }

    fn app(name: &str, answers: Vec<(&'static str, String)>) -> App {
        let dir = temp_dir(name);
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        app.updates.source = github(answers);
        app
    }

    #[test]
    fn a_newer_release_is_offered_at_start_up() {
        let mut app = app("update-newer", vec![release("v99.0.0")]);

        assert!(app.check_for_updates(false));
        let events = settle(&mut app);

        assert!(
            events.iter().any(|e| matches!(
                e,
                AppEvent::UpdateAvailable { version, page, installable }
                    if version == "99.0.0"
                        && page.ends_with("v99.0.0")
                        && *installable == orqwa_update::can_install()
            )),
            "{events:?}"
        );
        app.shutdown();
    }

    #[test]
    fn at_start_up_only_a_newer_version_is_told() {
        let mut app = app(
            "update-quiet",
            vec![
                release(&format!("v{}", orqwa_domain::version())),
                ("500 Oops", String::new()),
            ],
        );

        assert!(app.check_for_updates(false));
        let same = settle(&mut app);
        assert!(app.check_for_updates(false));
        let failed = settle(&mut app);

        assert!(same.is_empty(), "the running version: {same:?}");
        assert!(
            failed.is_empty(),
            "a failure the rider did not ask about: {failed:?}"
        );
        app.shutdown();
    }

    #[test]
    fn asked_the_rider_hears_of_being_up_to_date_and_of_failures() {
        let mut app = app(
            "update-asked",
            vec![
                release(&format!("v{}", orqwa_domain::version())),
                ("500 Oops", String::new()),
            ],
        );

        assert!(app.check_for_updates(true));
        let same = settle(&mut app);
        assert!(app.check_for_updates(true));
        let failed = settle(&mut app);

        assert!(matches!(same.as_slice(), [AppEvent::UpToDate]), "{same:?}");
        assert!(
            matches!(failed.as_slice(), [AppEvent::UpdateFailed(f)] if f.kind == Kind::CheckUpdate),
            "{failed:?}"
        );
        app.shutdown();
    }

    #[test]
    fn turned_off_only_asking_looks() {
        let mut app = app("update-off", vec![release("v99.0.0")]);

        app.set_checks_for_updates(false).unwrap();

        assert!(!app.checks_for_updates());
        assert!(!app.check_for_updates(false), "not at start-up");
        assert!(app.check_for_updates(true), "the rider's button still does");
        settle(&mut app);
        app.shutdown();
    }

    #[test]
    fn nothing_is_installed_without_a_download() {
        let mut app = app("update-install", vec![release("v99.0.0")]);

        assert!(app.install_update().is_err(), "nothing downloaded");
        assert!(app.downloaded_update().is_none());
        assert!(!app.download_update(), "no newer release known yet");
        app.check_for_updates(true);
        settle(&mut app);

        assert_eq!(
            app.download_update(),
            orqwa_update::can_install(),
            "elsewhere the rider gets the release page"
        );
        app.shutdown();
    }

    #[test]
    fn turned_off_a_newer_release_is_only_offered() {
        let mut app = app("update-manual", vec![release("v99.0.0")]);
        app.set_updates_automatically(false).unwrap();

        assert!(!app.updates_automatically());
        assert!(app.check_for_updates(false));
        let events = settle(&mut app);

        assert!(
            matches!(events.as_slice(), [AppEvent::UpdateAvailable { .. }]),
            "offered, not downloaded (R345): {events:?}"
        );
        assert!(!app.update_ready());
        app.shutdown();
    }

    #[test]
    fn asking_offers_the_update_even_when_it_installs_itself() {
        let mut app = app("update-asked-auto", vec![release("v99.0.0")]);
        assert!(app.updates_automatically(), "on unless turned off (R345)");

        assert!(app.check_for_updates(true));
        let events = settle(&mut app);

        assert!(
            matches!(events.as_slice(), [AppEvent::UpdateAvailable { .. }]),
            "the rider who asks chooses: {events:?}"
        );
        app.shutdown();
    }

    #[test]
    fn where_velorbit_cannot_install_itself_the_update_is_offered() {
        if orqwa_update::can_install() {
            return;
        }
        let mut app = app("update-not-here", vec![release("v99.0.0")]);

        assert!(app.check_for_updates(false));
        let events = settle(&mut app);

        assert!(
            matches!(
                events.as_slice(),
                [AppEvent::UpdateAvailable {
                    installable: false,
                    ..
                }]
            ),
            "{events:?}"
        );
        assert!(!app.update_ready());
        app.shutdown();
    }

    #[test]
    fn velorbit_looks_again_while_it_runs() {
        let mut app = app(
            "update-again",
            vec![
                release(&format!("v{}", orqwa_domain::version())),
                release("v99.0.0"),
            ],
        );
        app.set_updates_automatically(false).unwrap();
        assert!(app.check_for_updates(false));
        let same = settle(&mut app);
        assert!(same.is_empty(), "the running version: {same:?}");

        app.poll_updates();
        assert!(!app.updates.busy, "not before the period is over");
        app.updates.last_check = Instant::now().checked_sub(CHECK_EVERY);
        app.poll_updates();
        let events = settle(&mut app);

        assert!(
            matches!(events.as_slice(), [AppEvent::UpdateAvailable { version, .. }] if version == "99.0.0"),
            "{events:?}"
        );
        app.shutdown();
    }

    #[test]
    fn turned_off_velorbit_does_not_look_again_each_frame() {
        let mut app = app("update-again-off", vec![]);
        app.set_checks_for_updates(false).unwrap();
        app.updates.last_check = Instant::now().checked_sub(CHECK_EVERY);

        app.poll_updates();

        assert!(!app.updates.busy);
        assert!(
            app.updates
                .last_check
                .is_some_and(|last| last.elapsed() < CHECK_EVERY),
            "the next try waits a period"
        );
        app.shutdown();
    }
}
