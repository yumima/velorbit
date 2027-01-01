extends SceneTree
## Headless checks of uploading rides to training platforms (R29, R60): the platforms on the
## rider's card, the dialog that connects an account, uploading automatically, and a ride's
## upload menu. Needs no network.
## Run: godot --headless --path app -s res://tests/upload_smoke.gd

const MAIN_SCENE: String = "res://scenes/main.tscn"

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	await _uploads()
	await _pictures_on_strava()
	if not _failed:
		print("UPLOAD SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## Once an uploaded ride is on Strava, its page opens for the pictures (R432): only for a ride
## that has some, and not over a ride under way.
func _pictures_on_strava() -> void:
	var orqwa: OrqwaApp = OrqwaApp.new()
	root.add_child(orqwa)
	var busy: Array[bool] = [true]
	var pictures: StravaPictures = StravaPictures.new()
	root.add_child(pictures)
	pictures.bind(orqwa, func() -> bool: return busy[0])
	var folder: String = OS.get_user_data_dir().path_join("strava-pictures")
	DirAccess.make_dir_recursive_absolute(folder)
	var ride: String = folder.path_join("velorbit-20270101-120000.fit")
	StravaPictures.expect(orqwa, ride, "Test ride")
	_check(StravaPictures._expected.is_empty(), "a ride without pictures expects none")
	_check(orqwa.save_ride_scene(ride, "drone", "jpg".to_utf8_buffer()), "a picture is kept")
	var url: String = "https://www.strava.com/activities/1"
	StravaPictures.expect(orqwa, ride, "Test ride")
	pictures._on_upload_finished(ride, "intervals", url)
	_check(not StravaPictures._expected.is_empty(), "another platform is not Strava")
	pictures._on_upload_finished(ride, "strava", url)
	_check(not pictures.visible, "nothing opens over a ride")
	busy[0] = false
	pictures._on_upload_finished(ride, "strava", url)
	_check(not pictures.visible, "nor later for that ride")
	StravaPictures.expect(orqwa, ride, "Test ride")
	pictures._on_upload_finished(ride, "strava", url)
	await process_frame
	_check(pictures.visible and pictures._page == url + "/edit", "the ride's page opens")
	_check(pictures._picture.ends_with("Test ride - drone.jpg"), "with its pictures saved")
	DirAccess.remove_absolute(pictures._picture)
	orqwa.set_after_ride(true, false)
	pictures.hide()
	StravaPictures.expect(orqwa, ride, "Test ride")
	pictures._on_upload_finished(ride, "strava", url)
	_check(not pictures.visible, "unticked, it does not")
	orqwa.set_after_ride(true, true)
	DirAccess.remove_absolute(folder.path_join("velorbit-20270101-120000.drone.jpg"))
	pictures.free()
	orqwa.free()


## Rides go up to the rider's training platforms (R29): every platform is listed on the
## rider's card with the way to connect it, connecting asks for what the platform needs, and
## a ride's upload menu connects first, uploads, or leads to the ride's page.
func _uploads() -> void:
	var main: Control = (load(MAIN_SCENE) as PackedScene).instantiate()
	root.add_child(main)
	await process_frame
	var orqwa: OrqwaApp = main.get_node("Orqwa")
	var tab: ProfileTab = ProfileTab.new()
	root.add_child(tab)
	tab.bind(orqwa)
	var unfolded: Dictionary = tab.get("_unfolded")
	unfolded["nobody-yet"] = true
	tab.call("_show_riders", [{"id": "nobody-yet", "name": "Nobody"}], "nobody-yet")
	var cards: VBoxContainer = tab.get("_cards")
	var texts: Array[String] = []
	for label: Node in cards.find_children("*", "Label", true, false):
		texts.append((label as Label).text)
	_check(
		(
			"Connected apps" in texts
			and "intervals.icu" in texts
			and "Strava" in texts
			and "Ride with GPS" in texts
			and texts.count("Not connected") == 3
		),
		"the rider's card lists the platforms: %s" % [texts]
	)
	var connects: Array[Button] = _buttons_with_text(cards, "Connect…")
	_check(connects.size() == 3, "a platform not connected can be connected")
	if connects.is_empty():
		return
	connects[0].pressed.emit()
	var dialog: AccountDialog = tab.get("_account_dialog")
	var edits: Array[Node] = dialog.find_children("*", "LineEdit", true, false)
	var link: LinkButton = dialog.get("_link")
	_check(
		(
			dialog.visible
			and dialog.title == "Connect intervals.icu"
			and edits.size() == 1
			and (edits[0] as LineEdit).secret
			and link.uri == "https://intervals.icu/settings"
		),
		"connecting intervals.icu asks for the API key, hidden, and where to find it"
	)
	dialog.get_ok_button().pressed.emit()
	var status: Label = dialog.get("_status")
	_check(
		dialog.visible and status.visible and not status.text.is_empty(),
		"an empty key is not sent, and the dialog says so"
	)
	dialog.hide()
	if connects.size() > 1:
		connects[1].pressed.emit()
	edits = dialog.find_children("*", "LineEdit", true, false)
	# The fields of intervals.icu are freed at the end of the frame.
	edits = edits.filter(func(edit: Node) -> bool: return not edit.is_queued_for_deletion())
	_check(
		(
			dialog.visible
			and dialog.title == "Connect Strava"
			and edits.size() == 2
			and not (edits[0] as LineEdit).secret
			and (edits[1] as LineEdit).secret
			and link.uri == "https://www.strava.com/settings/api"
		),
		"connecting Strava asks for the application's id and its secret, hidden, and where to make one"
	)
	dialog.hide()
	# A connected account (R60): kept rides can go up by themselves.
	var connected: Dictionary = {
		"platform": "intervals",
		"name": "intervals.icu",
		"label": "Ann Rider",
		"auto_upload": true,
	}
	var section: Control = tab.call("_account_section", "nobody-yet", [connected])
	tab.add_child(section)
	var automatic: CheckBox = null
	for box: Node in section.find_children("*", "CheckBox", true, false):
		automatic = box
	_check(
		(
			_label_with_text(section, "Connected as Ann Rider")
			and _button_with_text(section, "Disconnect") != null
			and automatic != null
			and automatic.text == "Upload automatically"
			and automatic.button_pressed
		),
		"a connected account can be disconnected and set to upload automatically"
	)
	tab.free()

	var history: HistoryScreen = main.get_node("HistoryScreen")
	var ride: Dictionary = {
		"path": "/nowhere/orqwa-20261012-071500.fit",
		"name": "Morning loop",
		"route": "Gurten",
		"start_unix_s": 0,
		"uploads": {},
	}
	history.set("_rides", [ride])
	history.set("_selected", 0)
	var upload: UploadMenu = history.get("_upload_button")
	upload.call("_fill")
	var menu: PopupMenu = upload.get_popup()
	_check(
		(
			menu.item_count == 4
			and menu.get_item_text(0) == "Connect intervals.icu and upload…"
			and menu.get_item_text(1) == "Upload to Strava…"
			and menu.get_item_text(2) == "Connect Strava for automatic uploads…"
			and menu.get_item_text(3) == "Connect Ride with GPS and upload…"
		),
		"a platform not connected is connected first: %s" % menu.get_item_text(0)
	)
	# Strava without a key: its own upload page, free for every rider (R354).
	_check(
		menu.get_item_id(1) == UploadMenu.GUIDED_STRAVA,
		"Strava can be uploaded to without connecting it"
	)
	ride["uploads"] = {"intervals": "https://intervals.icu/activities/i1"}
	upload.call("_fill")
	_check(
		(
			menu.get_item_text(0) == "View on intervals.icu"
			and menu.get_item_text(1) == "Upload to Strava…"
		),
		"an uploaded ride leads to its page, per platform: %s" % menu.get_item_text(0)
	)
	# A refused upload says why, in red, and does not ask to connect again when that would
	# not help (Strava without a subscription).
	var refused: String = "Strava has switched off your API application."
	upload.call("_on_upload_failed", ride["path"], "strava", refused, false)
	var history_status: Label = history.get("_export_status")
	var reconnecting: AccountDialog = upload.account_dialog
	_check(
		(
			history_status.visible
			and history_status.text == refused
			and history_status.get_theme_color("font_color") == UiTheme.DANGER_TEXT
			and not reconnecting.visible
		),
		"a refused upload says why: %s" % history_status.text
	)
	# Connecting again says why it is needed.
	var strava: Dictionary = orqwa.accounts("nobody-yet")[1]
	reconnecting.open("nobody-yet", strava, "Strava no longer lets velo^orbit in.")
	var why: Label = reconnecting.get("_status")
	_check(
		reconnecting.visible and why.visible and why.text == "Strava no longer lets velo^orbit in.",
		"connecting again says why: %s" % why.text
	)
	reconnecting.hide()
	# The paste steps fit the system the rider is on.
	var steps: String = StravaUploadDialog._paste_text()
	_check(
		steps.begins_with("1. Click Choose files.") and ("Ctrl+V" in steps or "Cmd+V" in steps),
		"the guided upload says how to paste the file's path: %s" % steps
	)
	main.free()


func _label_with_text(node: Node, text: String) -> bool:
	for label: Node in node.find_children("*", "Label", true, false):
		if (label as Label).text == text:
			return true
	return false


func _button_with_text(node: Node, text: String) -> Button:
	var found: Array[Button] = _buttons_with_text(node, text)
	return found[0] if not found.is_empty() else null


func _buttons_with_text(node: Node, text: String) -> Array[Button]:
	var found: Array[Button] = []
	for button: Node in node.find_children("*", "Button", true, false):
		if (button as Button).text == text:
			found.append(button)
	return found


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("UPLOAD SMOKE TEST FAILED: " + what)
		_failed = true
