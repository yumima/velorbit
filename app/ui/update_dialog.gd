# gdlint: disable=max-line-length
class_name UpdateDialog
extends ConfirmationDialog
## Offers a newer ORQWA (R99): on Windows it downloads the installer, closes ORQWA and installs
## it, ORQWA starting again when done; on Linux the new release takes ORQWA's folder and starts
## (R268); on Android ORQWA's Android plugin installs the APK and Android closes ORQWA
## (ADR 0024); elsewhere it opens the release page. Shown only outside rides; the rider's rides
## and settings are kept. An update installed without asking (R345) is told here too, with the
## choice to restart into it now.

signal quit_requested

## ORQWA's Android plugin, there only on Android.
const ANDROID: StringName = &"OrqwaAndroid"

var _orqwa: OrqwaApp
var _version: String = ""
var _page: String = ""
var _installable: bool = false
## Android forbids every app to install apps here (Advanced Protection or the device's admin).
var _forbidden: bool = false
## The installer is being downloaded.
var _downloading: bool = false
## An update installed without asking waits to be used: the button restarts into it.
var _ready_to_use: bool = false


func _init() -> void:
	# Not exclusive: the settings may be open when the rider asked for the check there.
	exclusive = false
	dialog_hide_on_ok = false
	dialog_autowrap = true
	min_size = Vector2i(520, 0)
	confirmed.connect(_on_confirmed)
	custom_action.connect(_on_custom_action)
	add_button(tr("What's new"), false, "notes")


func _ready() -> void:
	theme = UiTheme.build()
	if not _ready_to_use:
		title = tr("Update available")


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_orqwa.update_downloaded.connect(_on_downloaded)
	_orqwa.update_failed.connect(_on_failed)
	if Engine.has_singleton(ANDROID):
		Engine.get_singleton(ANDROID).connect(&"update_failed", _on_android_failed)


## Shows the newer `version`, its release `page`, and whether ORQWA can install it itself.
func offer(version: String, page: String, installable: bool) -> void:
	_version = version
	_page = page
	_forbidden = (
		installable
		and Engine.has_singleton(ANDROID)
		and not Engine.get_singleton(ANDROID).call(&"canInstallUpdates")
	)
	_installable = installable and not _forbidden
	_downloading = false
	_ready_to_use = false
	_show_offer()
	UiScale.popup(self, Vector2i(560, 220))


func _show_offer() -> void:
	var text: String = (
		tr("Version %s is available (you have %s).") % [_version, OrqwaCore.version()]
	)
	if _installable:
		ok_button_text = tr("Update now")
		# Names the button as translated, so the text always matches it.
		var how: String = tr("“%s” downloads and installs the new version, then restarts the app.")
		if Engine.has_singleton(ANDROID):
			how = tr(
				"“%s” downloads and installs the new version. Open the app again when it's done."
			)
		text += " " + how % ok_button_text
		text += " " + tr("Your rides and settings are kept.")
	else:
		if _forbidden:
			# Advanced Protection allows no exception for one app: only turning it off helps.
			text += (
				" "
				+ tr("This device lets no app install apps, so velo^orbit cannot update itself.")
			)
			text += " " + tr("If Advanced Protection is on, turn it off in Android's settings.")
			text += " " + tr("It is under Security & privacy; then check for updates again.")
		else:
			text += " " + tr("You can download the new version from the release page.")
		ok_button_text = tr("Open the release page")
	title = tr("Update available")
	dialog_text = text
	cancel_button_text = tr("Later")
	get_ok_button().disabled = false


## Tells that newer `version` was installed without asking (R345): it opens next time, or, with
## `on_quit` (Windows), is installed as Velorbit quits; "Restart now" uses it at once.
func ready_to_use(version: String, on_quit: bool, page: String) -> void:
	_version = version
	_page = page
	_downloading = false
	_ready_to_use = true
	title = tr("Update ready")
	ok_button_text = tr("Restart now")
	cancel_button_text = tr("Later")
	var text: String = tr("velo^orbit %s is ready.") % version
	if on_quit:
		var later: String = tr(
			"It is installed when you quit velo^orbit (Windows asks for your permission) and opens next time."
		)
		text += " " + later
	else:
		text += " " + tr("It opens the next time you start velo^orbit.")
	dialog_text = text + " " + tr("Your rides and settings are kept.")
	get_ok_button().disabled = false
	UiScale.popup(self, Vector2i(560, 200))


func _on_confirmed() -> void:
	if _ready_to_use:
		if _orqwa != null and _orqwa.install_update():
			quit_requested.emit()
			return
		# The update is still in place for the next start: only restarting failed.
		get_ok_button().disabled = true
		dialog_text = tr(
			"velo^orbit could not restart. The new version opens the next time you start it."
		)
		return
	if not _installable:
		OS.shell_open(_page)
		hide()
		return
	if _orqwa == null or not _orqwa.download_update():
		return
	_downloading = true
	get_ok_button().disabled = true
	dialog_text = tr("Downloading velo^orbit %s…") % _version


func _on_custom_action(action: StringName) -> void:
	if action == &"notes":
		OS.shell_open(_page)


func _on_downloaded() -> void:
	if not _downloading:
		return
	dialog_text = tr("Installing velo^orbit %s…") % _version
	if Engine.has_singleton(ANDROID):
		# Android's installer closes ORQWA itself once the update is in place.
		Engine.get_singleton(ANDROID).call(&"installUpdate", _orqwa.downloaded_update())
		return
	# The installer replaces ORQWA's files only once it has closed.
	if _orqwa.install_update():
		quit_requested.emit()
		return
	_downloading = false
	_show_offer()


func _on_failed(message: String) -> void:
	if not _downloading:
		return
	_downloading = false
	_show_offer()
	dialog_text = message + "\n\n" + dialog_text


func _on_android_failed(details: String) -> void:
	_orqwa.android_update_failed(details)
