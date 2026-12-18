//! Putting Velorbit into the rider's desktop and taking it out again (R343, ADR 0023).
//!
//! On Linux Velorbit ships as one AppImage. Started from wherever it was downloaded, it offers
//! to install itself: it copies itself to `~/Applications`, adds an entry with its icon to the
//! applications menu, puts a shortcut on the desktop, pins itself to the dock on GNOME and adds a
//! `velorbit` command. Nothing
//! needs root. Uninstalling removes exactly those. Windows (the MSI) and macOS (the app dragged
//! to Applications) install the system's own way; uninstalling from Velorbit hands over to the
//! system there too.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The application's identifier: the name of its menu entry and its icon.
pub const APP_ID: &str = "io.github.yumima.velorbit";

/// Marks a menu entry as Velorbit's own, so uninstalling never removes one the rider wrote.
const MARKER: &str = "X-Velorbit-Installed=true";

/// How the running Velorbit sits in the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Installed: started from its menu entry's AppImage, or installed by the system's own
    /// installer (Windows, macOS).
    Installed,
    /// An AppImage started from where it was downloaded: it can install itself.
    Installable,
    /// Started some other way (a build from source, the editor): nothing to install.
    Unmanaged,
}

/// Why installing or uninstalling failed.
#[derive(Debug, thiserror::Error)]
pub enum DesktopError {
    /// A file could not be written, copied or removed.
    #[error("{what}: {source}")]
    Io {
        /// What was being done, for the rider.
        what: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// Nothing to install or uninstall from here.
    #[error("{0}")]
    Unsupported(String),
}

fn io(what: impl Into<String>) -> impl FnOnce(std::io::Error) -> DesktopError {
    let what = what.into();
    move |source| DesktopError::Io { what, source }
}

/// The places a Linux install writes to, from the rider's home, `XDG_DATA_HOME` and the
/// desktop folder.
#[derive(Debug, Clone)]
pub struct Places {
    home: PathBuf,
    data_home: PathBuf,
    /// The desktop folder, where the shortcut goes; none when the rider has none.
    desktop: Option<PathBuf>,
}

impl Places {
    /// The places for the rider running Velorbit; none without a home folder.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"));
        let config_home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        let user_dirs = std::fs::read_to_string(config_home.join("user-dirs.dirs")).ok();
        let desktop = std::env::var_os("XDG_DESKTOP_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| desktop_in(user_dirs.as_deref().unwrap_or(""), &home))
            .unwrap_or_else(|| home.join("Desktop"));
        // A folder the rider never had is not made for one shortcut.
        let desktop = desktop.is_dir().then_some(desktop);
        Some(Self {
            home,
            data_home,
            desktop,
        })
    }

    /// Places under an explicit home and desktop folder, for tests.
    #[must_use]
    pub fn new(home: PathBuf, data_home: PathBuf, desktop: Option<PathBuf>) -> Self {
        Self {
            home,
            data_home,
            desktop,
        }
    }

    /// Where the installed AppImage lives.
    #[must_use]
    pub fn app_image(&self) -> PathBuf {
        self.home.join("Applications/Velorbit.AppImage")
    }

    fn entry(&self) -> PathBuf {
        self.data_home
            .join("applications")
            .join(format!("{APP_ID}.desktop"))
    }

    fn shortcut(&self) -> Option<PathBuf> {
        self.desktop.as_ref().map(|d| d.join("Velorbit.desktop"))
    }

    fn icon(&self) -> PathBuf {
        self.data_home
            .join("icons/hicolor/256x256/apps")
            .join(format!("{APP_ID}.png"))
    }

    fn command(&self) -> PathBuf {
        self.home.join(".local/bin/velorbit")
    }

    /// Whether `app_image` is the installed AppImage and its menu entry is Velorbit's.
    #[must_use]
    pub fn installed_from(&self, app_image: &Path) -> bool {
        same_file(app_image, &self.app_image())
            && std::fs::read_to_string(self.entry()).is_ok_and(|text| text.contains(MARKER))
    }

    /// Installs the AppImage `source` (R343, R353): copies it to `~/Applications` (replacing an
    /// installed one), then adds the menu entry with `icon`, the desktop shortcut, the
    /// `velorbit` command and, on GNOME, the dock favourite. Returns the installed AppImage and what could not be added,
    /// in words for the rider (empty when everything was).
    ///
    /// # Errors
    /// [`DesktopError::Io`] if the AppImage cannot be copied or the menu entry written.
    pub fn install(
        &self,
        source: &Path,
        icon: Option<&Path>,
    ) -> Result<(PathBuf, Vec<String>), DesktopError> {
        let target = self.app_image();
        if !same_file(source, &target) {
            replace_with_copy(source, &target)?;
        }
        let mut missed = Vec::new();
        if let Some(icon) = icon
            && let Err(error) = copy_into(icon, &self.icon())
        {
            missed.push(format!("the icon ({error})"));
        }
        write_file(&self.entry(), &desktop_entry(&target))
            .map_err(io("could not add velo^orbit to the applications menu"))?;
        if let Some(shortcut) = self.shortcut()
            && let Err(error) = add_shortcut(&shortcut, &desktop_entry(&target))
        {
            missed.push(format!("the desktop shortcut ({error})"));
        }
        if let Err(error) = link_command(&target, &self.command()) {
            missed.push(format!("the velorbit command ({error})"));
        }
        refresh_menu(&self.data_home);
        // The dock is a convenience: a desktop without GNOME's has none to pin to.
        let _ = set_favourite(true);
        Ok((target, missed))
    }

    /// Removes what [`Places::install`] added: the dock favourite, the command, the desktop
    /// shortcut, the menu entry, the icon and the AppImage. Leaves the rider's data.
    ///
    /// # Errors
    /// [`DesktopError::Io`] if the AppImage or the menu entry cannot be removed.
    pub fn uninstall(&self) -> Result<(), DesktopError> {
        let _ = set_favourite(false);
        if std::fs::read_link(self.command()).is_ok_and(|to| same_file(&to, &self.app_image())) {
            let _ = std::fs::remove_file(self.command());
        }
        if let Some(shortcut) = self.shortcut()
            && std::fs::read_to_string(&shortcut).is_ok_and(|text| text.contains(MARKER))
        {
            let _ = std::fs::remove_file(shortcut);
        }
        let entry = self.entry();
        if std::fs::read_to_string(&entry).is_ok_and(|text| text.contains(MARKER)) {
            std::fs::remove_file(&entry)
                .map_err(io("could not remove velo^orbit from the applications menu"))?;
        }
        let _ = std::fs::remove_file(self.icon());
        remove_if_present(&self.app_image()).map_err(io("could not remove velo^orbit"))?;
        refresh_menu(&self.data_home);
        Ok(())
    }
}

/// How the running Velorbit sits in the desktop.
#[must_use]
pub fn state() -> State {
    if cfg!(any(windows, target_os = "macos")) {
        return if installed_by_system() {
            State::Installed
        } else {
            State::Unmanaged
        };
    }
    match (running_app_image(), Places::from_env()) {
        (Some(image), Some(places)) if places.installed_from(&image) => State::Installed,
        (Some(_), Some(_)) => State::Installable,
        _ => State::Unmanaged,
    }
}

/// The AppImage the running Velorbit was started from, as its runtime names it.
#[must_use]
pub fn running_app_image() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
}

/// The icon packed in the running AppImage, beside its `AppRun`.
fn packed_icon() -> Option<PathBuf> {
    let dir = std::env::var_os("APPDIR").map(PathBuf::from)?;
    let icon = dir.join("velorbit.png");
    icon.is_file().then_some(icon)
}

/// Installs the running AppImage into the desktop (R343). Returns the installed AppImage and
/// what could not be added.
///
/// # Errors
/// [`DesktopError::Unsupported`] when not running from an AppImage; otherwise as
/// [`Places::install`].
pub fn install() -> Result<(PathBuf, Vec<String>), DesktopError> {
    let (Some(image), Some(places)) = (running_app_image(), Places::from_env()) else {
        return Err(DesktopError::Unsupported(
            "velo^orbit installs itself only from its Linux AppImage".to_owned(),
        ));
    };
    places.install(&image, packed_icon().as_deref())
}

/// Uninstalls Velorbit the system's way (R343), after deleting `data` (the rider's folders)
/// when given. On Linux everything is removed at once; on Windows the MSI's uninstall starts
/// once Velorbit has quit, and on macOS the app goes to the Trash. The caller quits at once.
///
/// # Errors
/// [`DesktopError::Unsupported`] where Velorbit was not installed (a build from source);
/// [`DesktopError::Io`] if a step fails.
pub fn uninstall(data: &[PathBuf]) -> Result<(), DesktopError> {
    if state() != State::Installed && running_app_image().is_none() {
        return Err(DesktopError::Unsupported(
            "This velo^orbit was not installed, so there is nothing to uninstall".to_owned(),
        ));
    }
    // A relative path would be read from wherever Velorbit was started.
    if let Some(dir) = data.iter().find(|dir| !dir.is_absolute()) {
        return Err(DesktopError::Unsupported(format!(
            "{} is not a full path, so it was not deleted",
            dir.display()
        )));
    }
    for dir in data {
        remove_if_present(dir).map_err(io(format!("could not delete {}", dir.display())))?;
    }
    uninstall_app()
}

#[cfg(target_os = "linux")]
fn uninstall_app() -> Result<(), DesktopError> {
    let places = Places::from_env()
        .ok_or_else(|| DesktopError::Unsupported("No home folder to uninstall from".to_owned()))?;
    places.uninstall()?;
    // Started from a downloaded AppImage that was never installed: that file goes too.
    if let Some(image) = running_app_image() {
        let _ = std::fs::remove_file(image);
    }
    Ok(())
}

/// Starts a console program without a console window flashing up.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
fn uninstall_app() -> Result<(), DesktopError> {
    use std::os::windows::process::CommandExt;
    let code = windows_product_code().ok_or_else(|| {
        DesktopError::Unsupported("Windows does not list velo^orbit as installed".to_owned())
    })?;
    // As for updates: `ping` waits until Velorbit has quit, so its files can go.
    let script = format!("/S /C \"ping -n 4 127.0.0.1 >nul & msiexec /x {code} /passive\"");
    Command::new("cmd")
        .raw_arg(script)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(io("could not start Windows' uninstaller"))
}

#[cfg(target_os = "macos")]
fn uninstall_app() -> Result<(), DesktopError> {
    let bundle = mac_bundle().ok_or_else(|| {
        DesktopError::Unsupported("velo^orbit is not an installed app here".to_owned())
    })?;
    // The Finder moves it to the Trash, where the rider can still take it back.
    let path = bundle
        .display()
        .to_string()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let script = format!("tell application \"Finder\" to delete (POSIX file \"{path}\")");
    let status = Command::new("osascript")
        .args(["-e", &script])
        .status()
        .map_err(io(
            "could not ask the Finder to move velo^orbit to the Trash",
        ))?;
    if status.success() {
        Ok(())
    } else {
        Err(DesktopError::Unsupported(
            "The Finder did not move velo^orbit to the Trash: drag it there from Applications"
                .to_owned(),
        ))
    }
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn uninstall_app() -> Result<(), DesktopError> {
    Err(DesktopError::Unsupported(
        "Uninstall velo^orbit as this system's other apps".to_owned(),
    ))
}

/// Whether the system's installer put the running Velorbit in place: the MSI's product code
/// on Windows, an app bundle in an Applications folder on macOS.
fn installed_by_system() -> bool {
    #[cfg(windows)]
    {
        windows_product_code().is_some()
    }
    #[cfg(target_os = "macos")]
    {
        mac_bundle().is_some_and(|b| b.parent().is_some_and(|p| p.ends_with("Applications")))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        false
    }
}

/// The installed MSI's product code, which the installer records in Velorbit's registry key.
#[cfg(windows)]
fn windows_product_code() -> Option<String> {
    use std::os::windows::process::CommandExt;
    // Asked at every start (Settings → About): no console window may flash up for it.
    let out = Command::new("reg")
        .args(["query", r"HKLM\Software\Velorbit", "/v", "ProductCode"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    product_code_in(&text)
}

/// The `{…}` product code in `reg query`'s answer.
#[cfg_attr(not(windows), allow(dead_code))]
fn product_code_in(text: &str) -> Option<String> {
    let start = text.find('{')?;
    let end = start + text[start..].find('}')?;
    let code = &text[start..=end];
    (code.len() == 38
        && code[1..37]
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '-'))
    .then(|| code.to_owned())
}

/// The running app's bundle, `…/Velorbit.app`.
#[cfg(target_os = "macos")]
fn mac_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe.parent()?.parent()?.parent()?;
    (bundle.extension()? == "app").then(|| bundle.to_owned())
}

/// The menu entry for the AppImage at `target`.
fn desktop_entry(target: &Path) -> String {
    let path = target.to_string_lossy();
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=velo^orbit\n\
         GenericName=Indoor cycling\n\
         Comment=Ride real routes on your smart trainer\n\
         Exec={exec}\n\
         TryExec={try_exec}\n\
         Icon={APP_ID}\n\
         Terminal=false\n\
         Categories=Game;SportsGame;\n\
         Keywords=cycling;trainer;bike;\n\
         StartupWMClass=Velorbit\n\
         {MARKER}\n",
        exec = exec_value(&path),
        try_exec = escape_string(&path),
    )
}

/// `path` as an Exec value (Desktop Entry spec): quoted, with `"`, `` ` ``, `$` and `\`
/// escaped inside the quotes, `%` doubled, then escaped as any string value.
fn exec_value(path: &str) -> String {
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(c);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    escape_string(&quoted)
}

/// A string value of a desktop entry: backslashes doubled, line breaks and tabs escaped.
fn escape_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
}

/// Copies `source` over `target` without a moment where `target` is half written: into a file
/// beside it first, made executable, then renamed into place. A running AppImage can be
/// replaced so.
fn replace_with_copy(source: &Path, target: &Path) -> Result<(), DesktopError> {
    let parent = target.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(io(format!("could not create {}", parent.display())))?;
    let fresh = target.with_extension("AppImage.new");
    let copied = std::fs::copy(source, &fresh)
        .map_err(io(format!(
            "could not copy velo^orbit to {}",
            parent.display()
        )))
        .and_then(|_| make_executable(&fresh))
        .and_then(|()| {
            std::fs::rename(&fresh, target).map_err(io(format!(
                "could not put velo^orbit in {}",
                parent.display()
            )))
        });
    if copied.is_err() {
        let _ = std::fs::remove_file(&fresh);
    }
    copied
}

fn make_executable(path: &Path) -> Result<(), DesktopError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .map_err(io("could not make velo^orbit executable"))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

fn copy_into(source: &Path, target: &Path) -> std::io::Result<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(source, target).map(drop)
}

fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let fresh = path.with_extension("desktop.new");
    std::fs::write(&fresh, text)?;
    std::fs::rename(fresh, path)
}

/// `XDG_DESKTOP_DIR` in `user-dirs.dirs`, where `$HOME` stands for `home`: the desktop folder
/// in the rider's language (`~/Schreibtisch`, `~/Bureau`).
fn desktop_in(user_dirs: &str, home: &Path) -> Option<PathBuf> {
    let line = user_dirs
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("XDG_DESKTOP_DIR="))?;
    let value = line["XDG_DESKTOP_DIR=".len()..].trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    (path.is_absolute() && path != home).then_some(path)
}

/// The desktop shortcut: the menu entry's text, executable and, on GNOME, marked as trusted, so
/// that a double click starts Velorbit instead of asking whether to allow it. A shortcut the
/// rider made is left alone.
fn add_shortcut(path: &Path, entry: &str) -> std::io::Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|text| !text.contains(MARKER)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("{} is someone else's", path.display()),
        ));
    }
    write_file(path, entry)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    // Only GNOME's desktop reads it; elsewhere `gio` is missing or the mark means nothing.
    let _ = Command::new("gio")
        .args(["set", "-t", "string"])
        .arg(path)
        .args(["metadata::trusted", "true"])
        .output();
    Ok(())
}

/// `~/.local/bin/velorbit`, a link to the AppImage; an existing file that is not such a link
/// is left alone.
fn link_command(target: &Path, command: &Path) -> std::io::Result<()> {
    if let Some(parent) = command.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::symlink_metadata(command) {
        Ok(meta) if meta.file_type().is_symlink() => std::fs::remove_file(command)?,
        Ok(_) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("{} is another program", command.display()),
            ));
        }
        Err(_) => {}
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, command)
    }
    #[cfg(not(unix))]
    {
        let _ = target;
        Ok(())
    }
}

fn remove_if_present(path: &Path) -> std::io::Result<()> {
    let result = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(_) => Ok(()),
    };
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Lets the menu see the new or removed entry at once, where the desktop keeps a cache.
fn refresh_menu(data_home: &Path) {
    let _ = Command::new("update-desktop-database")
        .arg(data_home.join("applications"))
        .output();
    let _ = Command::new("gtk-update-icon-cache")
        .args(["-q", "-t"])
        .arg(data_home.join("icons/hicolor"))
        .output();
}

/// Adds Velorbit to GNOME's dock favourites, or takes it out. Does nothing without GNOME.
fn set_favourite(on: bool) -> Option<()> {
    let out = Command::new("gsettings")
        .args(["get", "org.gnome.shell", "favorite-apps"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let current = favourites_in(&String::from_utf8_lossy(&out.stdout));
    let id = format!("{APP_ID}.desktop");
    let changed = with_favourite(&current, &id, on)?;
    let status = Command::new("gsettings")
        .args([
            "set",
            "org.gnome.shell",
            "favorite-apps",
            &gvariant(&changed),
        ])
        .status()
        .ok()?;
    status.success().then_some(())
}

/// The entries of a `gsettings get` string list: `['a.desktop', 'b.desktop']` or `@as []`.
fn favourites_in(text: &str) -> Vec<String> {
    text.split('\'')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// `current` with `id` added at its end or taken out; none when nothing changes.
fn with_favourite(current: &[String], id: &str, on: bool) -> Option<Vec<String>> {
    let has = current.iter().any(|f| f == id);
    if has == on {
        return None;
    }
    let mut list: Vec<String> = current.iter().filter(|f| *f != id).cloned().collect();
    if on {
        list.push(id.to_owned());
    }
    Some(list)
}

fn gvariant(list: &[String]) -> String {
    let items: Vec<String> = list.iter().map(|f| format!("'{f}'")).collect();
    format!("[{}]", items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("velorbit-desktop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    #[cfg(unix)]
    fn an_app_image_installs_into_the_menu_and_uninstalls_without_the_riders_data() {
        let dir = temp("install");
        let home = dir.join("home with 'odd' $chars");
        let desktop = home.join("Desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let places = Places::new(
            home.clone(),
            home.join(".local/share"),
            Some(desktop.clone()),
        );
        let download = dir.join("Velorbit-0.9.0-linux-x86_64.AppImage");
        std::fs::write(&download, b"image").unwrap();
        let icon = dir.join("velorbit.png");
        std::fs::write(&icon, b"png").unwrap();
        let rides = home.join(".local/share/velorbit/rides");
        std::fs::create_dir_all(&rides).unwrap();

        let (installed, missed) = places.install(&download, Some(&icon)).unwrap();

        assert_eq!(installed, home.join("Applications/Velorbit.AppImage"));
        assert!(missed.is_empty(), "{missed:?}");
        assert_eq!(std::fs::read(&installed).unwrap(), b"image");
        assert!(places.installed_from(&installed));
        assert!(
            !places.installed_from(&download),
            "the download is not the installed one"
        );
        let entry = std::fs::read_to_string(places.entry()).unwrap();
        assert!(
            entry.contains("StartupWMClass=Velorbit"),
            "the window groups under its icon"
        );
        assert!(entry.contains(&format!("Icon={APP_ID}")));
        assert!(places.icon().is_file());
        assert_eq!(std::fs::read_link(places.command()).unwrap(), installed);
        let shortcut = desktop.join("Velorbit.desktop");
        assert_eq!(std::fs::read_to_string(&shortcut).unwrap(), entry, "R353");
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&shortcut).unwrap().permissions().mode();
            assert!(
                mode & 0o100 != 0,
                "a desktop launches only an executable shortcut"
            );
        }

        // Installing again, from the installed copy, changes nothing and fails nothing.
        places.install(&installed, Some(&icon)).unwrap();

        places.uninstall().unwrap();
        assert!(!installed.exists() && !places.entry().exists() && !places.icon().exists());
        assert!(!shortcut.exists(), "the shortcut goes with velo^orbit");
        assert!(std::fs::symlink_metadata(places.command()).is_err());
        assert!(rides.is_dir(), "the rider's rides stay");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn uninstalling_leaves_a_menu_entry_and_a_command_that_are_not_velorbits() {
        let dir = temp("foreign");
        let places = Places::new(dir.clone(), dir.join("share"), Some(dir.join("Desktop")));
        write_file(&places.entry(), "[Desktop Entry]\nName=Mine\n").unwrap();
        let shortcut = places.shortcut().unwrap();
        write_file(&shortcut, "[Desktop Entry]\nName=Mine\n").unwrap();
        std::fs::create_dir_all(places.command().parent().unwrap()).unwrap();
        std::fs::write(places.command(), b"#!/bin/sh\n").unwrap();

        places.uninstall().unwrap();

        assert!(places.entry().is_file());
        assert!(places.command().is_file());
        assert!(shortcut.is_file(), "a shortcut the rider made stays");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn without_a_desktop_folder_nothing_is_put_on_the_desktop() {
        let dir = temp("nodesktop");
        let places = Places::new(dir.clone(), dir.join("share"), None);
        let download = dir.join("Velorbit.AppImage.download");
        std::fs::write(&download, b"image").unwrap();
        let (_, missed) = places.install(&download, None).unwrap();
        assert!(missed.is_empty(), "{missed:?}");
        assert!(!dir.join("Desktop").exists());
        places.uninstall().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_desktop_folder_is_the_one_in_the_riders_language() {
        let home = Path::new("/home/r");
        let dirs = "# written by xdg-user-dirs-update\nXDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\n\
                    XDG_DESKTOP_DIR=\"$HOME/Schreibtisch\"\n";
        assert_eq!(desktop_in(dirs, home), Some(home.join("Schreibtisch")));
        assert_eq!(
            desktop_in("XDG_DESKTOP_DIR=\"/data/desk\"", home),
            Some(PathBuf::from("/data/desk"))
        );
        // A desktop turned off points at the home folder itself.
        assert_eq!(desktop_in("XDG_DESKTOP_DIR=\"$HOME/\"", home), None);
        assert_eq!(desktop_in("", home), None);
    }

    #[test]
    fn the_menu_entry_starts_the_app_image_wherever_its_path_points() {
        assert_eq!(
            exec_value("/home/a b/V.AppImage"),
            "\"/home/a b/V.AppImage\""
        );
        // `$` and `"` escaped for the shell-like quoting, `\` then doubled as a string value,
        // `%` doubled as no field code.
        assert_eq!(exec_value("/h/$x\"%"), "\"/h/\\\\$x\\\\\"%%\"");
        assert_eq!(exec_value("/h/back\\slash"), "\"/h/back\\\\\\\\slash\"");
    }

    #[test]
    fn velorbit_joins_and_leaves_the_gnome_dock_once() {
        let current = favourites_in("['org.gnome.Nautilus.desktop', 'firefox.desktop']\n");
        assert_eq!(current, ["org.gnome.Nautilus.desktop", "firefox.desktop"]);
        assert_eq!(favourites_in("@as []"), Vec::<String>::new());
        let id = format!("{APP_ID}.desktop");
        let added = with_favourite(&current, &id, true).unwrap();
        assert_eq!(added.last(), Some(&id));
        assert_eq!(with_favourite(&added, &id, true), None, "never twice");
        assert_eq!(with_favourite(&added, &id, false).unwrap(), current);
        assert_eq!(
            gvariant(&current),
            "['org.gnome.Nautilus.desktop', 'firefox.desktop']"
        );
    }

    #[test]
    fn the_windows_product_code_is_read_from_the_registry_answer() {
        let answer = "\r\nHKEY_LOCAL_MACHINE\\Software\\Velorbit\r\n    ProductCode    REG_SZ    \
                      {4E49C9CF-60F9-40B1-B228-A2F2EFF62E6F}\r\n";
        assert_eq!(
            product_code_in(answer).as_deref(),
            Some("{4E49C9CF-60F9-40B1-B228-A2F2EFF62E6F}")
        );
        assert_eq!(product_code_in("ERROR: not found"), None);
        assert_eq!(product_code_in("{not a code}"), None);
    }
}
