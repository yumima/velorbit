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
        vec![
            crate::paths::data_dir(),
            crate::paths::cache_dir(),
            crate::paths::computer_dir(),
        ]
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
    /// The installer the rider chose to download, with "Update now".
    downloaded: Option<PathBuf>,
    /// When Velorbit last looked by itself; it looks again every [`CHECK_EVERY`] (R345). Only
    /// a look nobody asked for sets it, and release builds alone make those.
    last_check: Option<Instant>,
    /// An update installed without asking that waits to be used (R345).
    ready: Option<Ready>,
}

/// An update installed without asking (R345).
#[derive(Debug, Clone)]
pub(crate) struct Ready {
    /// Its release.
    release: Release,
    /// On Windows, the installer to run as Velorbit quits; on Linux it is in place already.
    on_quit: Option<PathBuf>,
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
            ready: None,
        }
    }
}

/// What a background update job found.
pub(crate) enum Done {
    /// The latest release, looked for at start-up or because the rider `asked`.
    Checked {
        asked: bool,
        result: Result<Release, UpdateError>,
    },
    /// The installer the rider asked for, downloaded.
    Downloaded(Result<PathBuf, UpdateError>),
    /// `release` installed without asking (R345): on Linux put in place, on Windows the
    /// installer to run on quit.
    Prepared {
        release: Release,
        result: Result<PathBuf, UpdateError>,
    },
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

    /// Looks again every [`CHECK_EVERY`] once Velorbit looked by itself at start-up: only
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
        if !asked {
            self.updates.last_check = Some(Instant::now());
        }
        if self.updates.busy || self.ride.is_some() || (!asked && !self.checks_for_updates()) {
            return false;
        }
        self.updates.busy = true;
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

    /// Whether `release` may be installed without asking (R345): on Windows and Linux, by a
    /// Velorbit that can install itself, and only a file whose SHA-256 the release lists.
    fn installs_by_itself(&self, release: &Release) -> bool {
        cfg!(any(windows, target_os = "linux"))
            && self.updates_automatically()
            && release
                .installer
                .as_ref()
                .is_some_and(|installer| installer.sha256.is_some())
            && orqwa_update::can_install()
    }

    /// Downloads `release` in the background and, on Linux, puts it in place, all off the
    /// frame, so a ride that starts meanwhile never stalls; whether it started.
    fn prepare_update(&mut self, release: Release) -> bool {
        let Some(installer) = release.installer.clone() else {
            return false;
        };
        if self.updates.busy || self.ride.is_some() {
            return false;
        }
        self.updates.busy = true;
        let dir = self.cache_dir.join("updates");
        let name = orqwa_update::download_name(release.version);
        let tx = self.jobs_tx.clone();
        self.runtime.spawn(async move {
            let mut result = orqwa_update::download(&installer, &dir, &name).await;
            if cfg!(not(windows))
                && let Ok(path) = result
            {
                // Windows' files are in use until Velorbit quits; an AppImage goes in now.
                result = tokio::task::spawn_blocking(move || {
                    let app =
                        std::env::current_exe().map_err(|e| UpdateError::Install(e.to_string()))?;
                    orqwa_update::install(&path, &app, false).map(|()| path)
                })
                .await
                .unwrap_or_else(|e| Err(UpdateError::Install(e.to_string())));
            }
            let _ = tx.send(JobResult::Update(Done::Prepared { release, result }));
        });
        true
    }

    /// Starts using the update: the one the rider downloaded is installed, then Velorbit
    /// starts again; one installed without asking is started (Linux) or installed and
    /// started (Windows). The front end quits at once after this succeeds.
    ///
    /// # Errors
    /// [`AppError::Reported`] without an update, during a ride, or if it cannot be started.
    pub fn install_update(&mut self) -> Result<(), AppError> {
        let failed = |cause: &dyn std::fmt::Display| {
            AppError::Reported(Failure::new(Kind::InstallUpdate, cause))
        };
        if self.ride.is_some() {
            return Err(failed(&"not during a ride"));
        }
        let app = std::env::current_exe().map_err(|e| failed(&e))?;
        if let Some(installer) = self.updates.downloaded.clone() {
            orqwa_update::install(&installer, &app, true).map_err(|e| failed(&e))?;
            // The rider's choice replaces one that waited for quitting.
            self.updates.ready = None;
            info!(installer = %installer.display(), "installing the update");
            return Ok(());
        }
        let ready = self
            .updates
            .ready
            .clone()
            .ok_or_else(|| failed(&"nothing downloaded"))?;
        match &ready.on_quit {
            Some(installer) => {
                orqwa_update::install(installer, &app, true).map_err(|e| failed(&e))?;
                self.updates.ready = None;
            }
            None => orqwa_update::start_again_when_quit().map_err(|e| failed(&e))?,
        }
        info!(version = %ready.release.version, "restarting into the update");
        Ok(())
    }

    /// Installs an update downloaded without asking as Velorbit quits, the new version opening
    /// next time (Windows, R345); nothing when none waits. The front end calls it as it quits.
    pub fn install_update_on_quit(&mut self) {
        let Some(installer) = self
            .updates
            .ready
            .as_mut()
            .and_then(|ready| ready.on_quit.take())
        else {
            return;
        };
        let started = std::env::current_exe()
            .map_err(|e| UpdateError::Install(e.to_string()))
            .and_then(|app| orqwa_update::install(&installer, &app, false));
        match started {
            Ok(()) => info!(installer = %installer.display(), "installing the update on quit"),
            Err(error) => warn!(%error, "cannot install the update on quit"),
        }
    }

    /// Whether an update installed without asking waits to be used (R345): in place for the
    /// next start, or to be installed as Velorbit quits.
    #[must_use]
    pub fn update_ready(&self) -> bool {
        self.updates.ready.is_some()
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

    fn ready_event(ready: &Ready) -> AppEvent {
        AppEvent::UpdateReady {
            version: ready.release.version.to_string(),
            page: ready.release.page.clone(),
            on_quit: ready.on_quit.is_some(),
        }
    }

    /// Tells what a background update job found.
    pub(crate) fn update_done(&mut self, done: Done) -> Option<AppEvent> {
        self.updates.busy = false;
        match done {
            Done::Checked {
                asked,
                result: Ok(release),
            } => {
                if !release.is_newer_than(orqwa_domain::version())
                    || !offered(&release, cfg!(target_os = "android"))
                {
                    return asked.then_some(AppEvent::UpToDate);
                }
                // Already waiting to be used: only the rider who asks hears of it again.
                if let Some(ready) = &self.updates.ready
                    && ready.release.version == release.version
                {
                    return asked.then(|| Self::ready_event(ready));
                }
                self.updates.release = Some(release.clone());
                // The rider who asks chooses; a release that may not install itself, or one
                // found during a ride, is offered as without automatic updates.
                if !asked && self.installs_by_itself(&release) && self.prepare_update(release) {
                    return None;
                }
                let release = self.updates.release.as_ref()?;
                Some(AppEvent::UpdateAvailable {
                    version: release.version.to_string(),
                    page: release.page.clone(),
                    installable: orqwa_update::can_install() && release.installer.is_some(),
                })
            }
            Done::Checked {
                asked,
                result: Err(error),
            } => {
                warn!(%error, "cannot look for updates");
                asked.then(|| AppEvent::UpdateFailed(Failure::new(Kind::CheckUpdate, error)))
            }
            Done::Prepared {
                release,
                result: Ok(path),
            } => {
                let on_quit = cfg!(windows).then_some(path);
                // An earlier one waiting for quitting gives way only now the newer is sure.
                if let Some(earlier) = self.updates.ready.take().and_then(|r| r.on_quit)
                    && Some(&earlier) != on_quit.as_ref()
                {
                    let _ = std::fs::remove_file(earlier);
                }
                info!(version = %release.version, "update ready");
                let ready = Ready { release, on_quit };
                let event = Self::ready_event(&ready);
                self.updates.ready = Some(ready);
                Some(event)
            }
            Done::Prepared {
                release,
                result: Err(error),
            } => {
                // Nobody asked: tried again at the next look, an earlier one still waiting.
                warn!(%error, version = %release.version, "cannot prepare the update");
                None
            }
            Done::Downloaded(Ok(path)) => {
                self.updates.downloaded = Some(path);
                Some(AppEvent::UpdateDownloaded)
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

/// Whether a newer release is told of at all. Android takes updates as an APK only, and until
/// Velorbit's releases carry one (R360) a release without it has nothing for a tablet.
fn offered(release: &Release, android: bool) -> bool {
    !android || release.installer.is_some()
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

    fn found(tag: &str, sha256: Option<[u8; 32]>) -> Release {
        Release {
            version: orqwa_update::Version::parse(tag).unwrap(),
            page: format!("https://example.org/{tag}"),
            installer: Some(orqwa_update::Installer {
                url: "https://example.org/installer".to_owned(),
                size: 4,
                sha256,
            }),
        }
    }

    /// R360: a release without an APK is never offered on Android; elsewhere the release page
    /// is offered even without an installer.
    #[test]
    fn android_is_offered_only_a_release_with_its_apk() {
        let with_apk = found("v99.0.0", None);
        let without = Release {
            installer: None,
            ..found("v99.0.0", None)
        };

        assert!(offered(&with_apk, true));
        assert!(!offered(&without, true));
        assert!(offered(&without, false));
    }

    #[test]
    fn a_ready_update_never_swallows_what_the_rider_asked_for() {
        let mut app = app("update-ready-then-asked", vec![]);
        let ready = app.update_done(Done::Prepared {
            release: found("v98.0.0", Some([0; 32])),
            result: Ok(PathBuf::from("/nowhere/Velorbit-98.0.0.msi")),
        });
        assert!(
            matches!(&ready, Some(AppEvent::UpdateReady { version, page, .. })
                if version == "98.0.0" && page.ends_with("v98.0.0")),
            "{ready:?}"
        );
        assert!(app.update_ready());

        // "Update now" on a newer one the rider was offered: its failure is told.
        let failed = app.update_done(Done::Downloaded(Err(UpdateError::Download("cut".into()))));

        assert!(
            matches!(failed, Some(AppEvent::UpdateFailed(ref f)) if f.kind == Kind::DownloadUpdate),
            "{failed:?}"
        );
        app.shutdown();
    }

    #[test]
    fn a_waiting_update_stays_until_a_newer_one_is_sure() {
        let mut app = app("update-ready-kept", vec![]);
        app.updates.ready = Some(Ready {
            release: found("v98.0.0", Some([0; 32])),
            on_quit: Some(PathBuf::from("/nowhere/Velorbit-98.0.0.msi")),
        });

        let quiet = app.update_done(Done::Prepared {
            release: found("v99.0.0", Some([0; 32])),
            result: Err(UpdateError::Download("SHA-256 differs".into())),
        });

        assert!(quiet.is_none(), "nobody asked: {quiet:?}");
        let ready = app.updates.ready.as_ref().expect("still waiting");
        assert_eq!(ready.release.version.to_string(), "98.0.0");
        assert!(
            ready.on_quit.is_some(),
            "still installed as velo^orbit quits"
        );
        app.shutdown();
    }

    #[test]
    fn a_waiting_update_is_told_again_only_when_asked() {
        let mut app = app("update-ready-again", vec![]);
        app.updates.ready = Some(Ready {
            release: found("v99.0.0", Some([0; 32])),
            on_quit: None,
        });

        let quiet = app.update_done(Done::Checked {
            asked: false,
            result: Ok(found("v99.0.0", Some([0; 32]))),
        });
        let asked = app.update_done(Done::Checked {
            asked: true,
            result: Ok(found("v99.0.0", Some([0; 32]))),
        });

        assert!(quiet.is_none(), "{quiet:?}");
        assert!(
            matches!(asked, Some(AppEvent::UpdateReady { on_quit: false, .. })),
            "{asked:?}"
        );
        app.shutdown();
    }

    #[test]
    fn only_a_release_naming_its_sha256_installs_itself() {
        let mut app = app("update-needs-sha", vec![]);

        assert!(
            !app.installs_by_itself(&found("v99.0.0", None)),
            "checked by size alone, it is offered instead (R345)"
        );
        assert_eq!(
            app.installs_by_itself(&found("v99.0.0", Some([0; 32]))),
            cfg!(any(windows, target_os = "linux")) && orqwa_update::can_install()
        );
        app.shutdown();
    }

    #[test]
    fn asking_alone_never_starts_looking_by_itself() {
        let mut app = app("update-asked-only", vec![release("v99.0.0")]);

        assert!(app.check_for_updates(true));
        settle(&mut app);

        assert!(
            app.updates.last_check.is_none(),
            "a development build where the rider pressed the button stays quiet"
        );
        app.shutdown();
    }
}
