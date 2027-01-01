class_name PlannedRideNotices
extends Node
# gdlint: disable=max-line-length
## Tells the rider that a planned group ride is due (R425): the organizer is taken to the lobby
## that opened, or asked what to do once the start has passed; a friend is told to ask for the
## invitation. During a ride a line says so and nothing is interrupted.

var _orqwa: OrqwaApp
var _start: StartPage
var _ride: RideScreen
var _dialog: ConfirmationDialog = ConfirmationDialog.new()
var _later: Button
## The passed ride the dialog asks about, by its id.
var _id: String = ""
## Rides that came due during a ride, asked about once it ends.
var _waiting: Dictionary[String, String] = {}


func bind(orqwa: OrqwaApp, start: StartPage, ride: RideScreen) -> void:
	_orqwa = orqwa
	_start = start
	_ride = ride
	_orqwa.planned_ride_due.connect(_due)
	_start.visibility_changed.connect(_back)


func _ready() -> void:
	_dialog.theme = UiTheme.build()
	_dialog.dialog_autowrap = true
	_dialog.confirmed.connect(_open)
	_later = _dialog.add_button("", true, "later")
	_dialog.custom_action.connect(
		func(_action: StringName) -> void:
			_dialog.hide()
			_start.change_planned_ride(_id)
	)
	add_child(_dialog)


func _process(_delta: float) -> void:
	# A solo ride the rider has just started is not taken away while its world is made.
	_orqwa.hold_planned_rides(_start.preparing_ride())


func _back() -> void:
	if not _start.is_visible_in_tree():
		return
	var waiting: Dictionary[String, String] = _waiting.duplicate()
	_waiting.clear()
	for id: String in waiting:
		_due(id, waiting[id])


func _due(id: String, stage: String) -> void:
	var ride: Dictionary = _listed(id)
	if ride.is_empty() or ride.get("cancelled", false):
		return
	var organizing: bool = ride["organizing"]
	# A friend who cannot make it is left alone, and after the start there is nothing to ask.
	if not organizing and (ride["going"] == "no" or stage == "past"):
		return
	if not _start.is_visible_in_tree():
		_tell_riding(ride)
		_waiting[id] = stage
		return
	if not organizing:
		_tell_friend(ride)
	elif stage == "past":
		_ask(ride)
	elif _in_another_group(id):
		_tell_in_group(ride)
	else:
		_start.show_group_lobby()


func _in_another_group(id: String) -> bool:
	var status: Dictionary = _orqwa.group_status()
	var planned: Dictionary = status.get("planned", {})
	return status.get("phase", "idle") != "idle" and planned.get("id", "") != id


func _tell_riding(ride: Dictionary) -> void:
	# Once: the countdown and the start follow the lobby during the same ride.
	var id: String = ride["id"]
	if _waiting.has(id):
		return
	_ride._show_toast(
		(
			(
				tr("%s is due. Its lobby opens once you finish this ride.")
				if ride["organizing"]
				else tr("%s starts soon. Ask for the invitation once you finish this ride.")
			)
			% ride["activity"]
		)
	)


func _tell_friend(ride: Dictionary) -> void:
	var start: int = ride["start_unix"]
	_id = ""
	_later.hide()
	_dialog.get_cancel_button().hide()
	_dialog.title = tr("Your group ride is about to start")
	_dialog.ok_button_text = tr("Go to Group Rides")
	_dialog.dialog_text = (
		tr("%s starts at %s. Ask %s for the invitation and paste it under Join friends.")
		% [ride["activity"], PlannedTime.clock(start), ride["organizer"]]
	)
	UiScale.popup(_dialog, Vector2i(480, 180))


func _tell_in_group(ride: Dictionary) -> void:
	_id = ""
	_later.hide()
	_dialog.get_cancel_button().hide()
	_dialog.title = tr("Your group ride is about to start")
	_dialog.ok_button_text = tr("Go to Group Rides")
	_dialog.dialog_text = (
		tr("%s is due, but you are in another group. Its lobby opens once you leave that group.")
		% ride["activity"]
	)
	UiScale.popup(_dialog, Vector2i(480, 180))


func _ask(ride: Dictionary) -> void:
	var start: int = ride["start_unix"]
	_id = ride["id"]
	_later.text = tr("Choose another time")
	_later.show()
	_dialog.get_cancel_button().show()
	_dialog.title = tr("Your group ride has not started")
	_dialog.ok_button_text = tr("Open the lobby now")
	_dialog.cancel_button_text = tr("Not now")
	_dialog.dialog_text = (
		tr("%s was planned for %s. It stays under Planned rides until you remove it.")
		% [ride["activity"], PlannedTime.date(start)]
	)
	UiScale.popup(_dialog, Vector2i(560, 190))


func _open() -> void:
	if not _id.is_empty():
		_orqwa.open_planned_lobby(_id)
	_start.show_group_lobby()


func _listed(id: String) -> Dictionary:
	for ride: Dictionary in _orqwa.planned_rides().get("rides", []):
		if ride["id"] == id:
			return ride
	return {}
