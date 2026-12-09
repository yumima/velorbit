class_name UploadMenu
extends MenuButton
## A ride's Upload menu (R29), on its details and on the summary right after it (R358): per
## platform, the ride's page where it went, uploading where the rider has an account and
## connecting first where not; Strava without an account of the rider's own through Strava's
## own upload page (R354). Says how it goes with `status`.

## Something to tell the rider about the upload, in the rider's language.
signal status(text: String, color: Color)
## The rider chose an entry: the host saves the name typed so far before the ride is used.
signal using_ride
## An upload of the ride started: it is on its way to a platform.
signal upload_started(platform: String)

const STRAVA: String = "strava"
## The menu's id for Strava's own upload page (R354), past any account's index.
const GUIDED_STRAVA: int = 1000

var account_dialog: AccountDialog = AccountDialog.new()
## Starting an upload or saving a file: the core's failures meanwhile are this menu's.
var busy: bool = false
var _orqwa: OrqwaApp
## Gives the ride to upload as `{path, name, title, uploads}`: its file, the rider's own name
## for it (empty if none), the title it is shown under, and `{platform: url}` where it went.
## Without side effects: it is asked whenever an upload ends.
var _ride: Callable
## The platforms with the active rider's accounts, as `OrqwaApp.accounts()` gives them.
var _accounts: Array = []
## Uploads started here and not finished yet, by path and platform: only these ask to connect
## again when the platform refuses the account.
var _started: Dictionary[String, bool] = {}
## The platform to upload to once its account is connected.
var _upload_after_connect: String = ""
var _strava_upload: StravaUploadDialog = StravaUploadDialog.new()


func _init() -> void:
	icon = UiIcons.texture("upload")
	tooltip_text = tr("Upload")
	focus_mode = Control.FOCUS_NONE
	# Drawn like the buttons beside it, not as a flat menu title.
	flat = false
	about_to_popup.connect(_fill)
	# Entries name the platform; they are translated as they are made.
	get_popup().auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	get_popup().id_pressed.connect(_on_chosen)
	account_dialog.account_connected.connect(_on_account_connected)
	add_child(_strava_upload)
	add_child(account_dialog)


## Works through `orqwa` on the ride `ride` gives (see `_ride`).
func bind(orqwa: OrqwaApp, ride: Callable) -> void:
	_orqwa = orqwa
	_ride = ride
	account_dialog.bind(orqwa)
	_orqwa.upload_finished.connect(_on_upload_finished)
	_orqwa.upload_failed.connect(_on_upload_failed)
	_orqwa.failed.connect(_on_failed)


## The platform's name, e.g. "Strava".
func platform_name(platform: String) -> String:
	for account: Dictionary in _accounts:
		if account["platform"] == platform:
			var named: String = account["name"]
			return named
	return platform


func _fill() -> void:
	var menu: PopupMenu = get_popup()
	menu.clear()
	var ride: Dictionary = _ride.call()
	if ride.is_empty():
		return
	var path: String = ride["path"]
	var uploads: Dictionary = ride.get("uploads", {})
	_accounts = _orqwa.accounts(_rider())
	for i: int in range(_accounts.size()):
		var account: Dictionary = _accounts[i]
		var platform: String = account["platform"]
		var named: String = account["name"]
		var label: String = account["label"]
		if uploads.has(platform):
			menu.add_item(tr("View on %s") % named, i)
		elif _orqwa.uploading(path).has(platform):
			menu.add_item(tr("Uploading to %s…") % named, i)
			menu.set_item_disabled(menu.get_item_index(i), true)
		elif label.is_empty() and platform == STRAVA:
			# Free for every rider; the automatic way needs a Strava subscription (R354).
			menu.add_item(tr("Upload to Strava…"), GUIDED_STRAVA)
			menu.add_item(tr("Connect Strava for automatic uploads…"), i)
		elif label.is_empty():
			menu.add_item(tr("Connect %s and upload…") % named, i)
		else:
			menu.add_item(tr("Upload to %s") % named, i)


func _on_chosen(index: int) -> void:
	using_ride.emit()
	var ride: Dictionary = _ride.call()
	if ride.is_empty():
		return
	if index == GUIDED_STRAVA:
		busy = true
		var title: String = ride["title"]
		var path: String = ride["path"]
		_strava_upload.start(_orqwa, path, title)
		busy = false
		return
	if index >= _accounts.size():
		return
	var account: Dictionary = _accounts[index]
	var platform: String = account["platform"]
	var uploads: Dictionary = ride.get("uploads", {})
	var label: String = account["label"]
	if uploads.has(platform):
		var url: String = uploads[platform]
		OS.shell_open(url)
	elif label.is_empty():
		_upload_after_connect = platform
		account_dialog.open(_rider(), account)
	else:
		_upload(platform)


## Sends the ride to `platform` under the rider's own name, or none: the core then names it
## after its route (R356).
func _upload(platform: String) -> void:
	var ride: Dictionary = _ride.call()
	if ride.is_empty():
		return
	var path: String = ride["path"]
	var own_name: String = ride["name"]
	busy = true
	var started: bool = _orqwa.upload_ride(path, platform, own_name)
	busy = false
	if started:
		_started[_key(path, platform)] = true
		upload_started.emit(platform)
		status.emit(tr("Uploading to %s…") % platform_name(platform), UiTheme.MUTED)


func _on_account_connected(platform: String) -> void:
	if platform == _upload_after_connect:
		_upload_after_connect = ""
		using_ride.emit()
		_upload(platform)


## What the core could not do while this menu started an upload or saved the file.
func _on_failed(message: String) -> void:
	if busy:
		status.emit(message, UiTheme.DANGER_TEXT)


func _on_upload_finished(path: String, platform: String, _url: String) -> void:
	_started.erase(_key(path, platform))
	if _shown(path):
		status.emit(tr("Uploaded to %s.") % platform_name(platform), UiTheme.MUTED)


func _on_upload_failed(path: String, platform: String, message: String, reconnect: bool) -> void:
	var key: String = _key(path, platform)
	var started_here: bool = _started.has(key)
	_started.erase(key)
	if not _shown(path):
		return
	if not reconnect:
		status.emit(message, UiTheme.DANGER_TEXT)
		return
	status.emit(
		tr("%s no longer accepts the account: connect it again.") % platform_name(platform),
		UiTheme.DANGER_TEXT
	)
	# The platform no longer lets Velorbit in: connect again, then upload. Not for automatic
	# uploads, which may end while the rider is elsewhere.
	if not started_here or not is_visible_in_tree():
		return
	for account: Dictionary in _accounts:
		if account["platform"] == platform:
			_upload_after_connect = platform
			account_dialog.open(_rider(), account, message)


func _shown(path: String) -> bool:
	var ride: Dictionary = _ride.call()
	return not ride.is_empty() and ride["path"] == path


func _rider() -> String:
	var id: String = _orqwa.profile().get("id", "")
	return id


static func _key(path: String, platform: String) -> String:
	return path + "\n" + platform
