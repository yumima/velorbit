extends SceneTree
## Group rides planned ahead (R425): scheduling, listing, answering, changing and cancelling
## them, and the lobby's own line, through the real core.
const MAIN_SCENE: PackedScene = preload("res://scenes/main.tscn")

var _failed: bool = false
var _main: Control
var _app: OrqwaApp
var _start: StartPage
var _card: PlannedRidesCard


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_main = MAIN_SCENE.instantiate()
	root.add_child(_main)
	_app = _main.get_node("Orqwa")
	_start = _main.get_node("StartPage")
	_card = _start._planned
	await process_frame
	for ride: Dictionary in _listed():
		var left_over: String = ride["id"]
		_app.remove_planned_ride(left_over)
	_start.show_group_lobby()
	_times()
	_schedule()
	_pastes()
	_answers()
	_friend_rides()
	_lobby_line()
	_cancels()
	await _opens_by_itself()
	_main.free()
	if not _failed:
		print("PLANNED RIDES SMOKE TEST PASSED")
	quit(1 if _failed else 0)


func _listed() -> Array:
	var rides: Array = _app.planned_rides()["rides"]
	return rides


func _first() -> Dictionary:
	var ride: Dictionary = _listed()[0]
	return ride


func _in_days(days: int) -> int:
	return roundi(Time.get_unix_time_from_system()) + days * 86400


func _times() -> void:
	var at: int = OrqwaApp.unix_time(2027, 7, 15, 19, 5)
	_check(PlannedTime.date(at) == "Thu 15 Jul 2027, 19:05", "a summer date shows as chosen")
	_check(PlannedTime.clock(at) == "19:05", "and its time of day")
	_check(OrqwaApp.unix_time(2027, 2, 30, 19, 0) == -1, "30 February does not exist")
	_check(PlannedTime.until(at, 2700.0) == "in 45 min", "minutes within the hour")
	_check(PlannedTime.until(at, 5400.0) == "in 1 h 30 min", "hours on the day")
	_check(PlannedTime.until(at, 86400.0) == "tomorrow", "then the calendar's days")
	_check(PlannedTime.until(at, 3 * 86400.0) == "in 3 days", "however many")


func _schedule() -> void:
	var dialog: PlanRideDialog = _card._dialog
	_check(_card._empty.visible, "without rides the page says what planning does")
	dialog.ask({})
	var ok: Button = dialog.get_ok_button()
	_check(ok.disabled, "a ride needs a course or a workout")
	_check(_shown_hour(dialog) == 19, "a new ride is offered for an evening")
	dialog._picker._workout.select(1)
	dialog._picker._browse()
	_check(not ok.disabled, "a workout is enough")
	_check(not dialog._picker._apply.visible, "nothing is shared with a group yet")
	dialog._where.select(1)
	dialog._update()
	_check(not dialog._lookup.visible, "one home network looks nothing up")
	dialog._where.select(0)
	dialog._day.select(29)
	dialog._month.select(1)
	dialog._update()
	_check(ok.disabled, "a day that does not exist cannot be chosen")
	dialog._show_time(_in_days(3), _in_days(0))
	dialog._update()
	dialog.confirmed.emit()
	_check(not dialog.visible and _listed().size() == 1, "the ride is planned")
	_check(_card._list.get_child_count() == 2, "and listed below a line")
	var text: String = _card._plan_message(_first())
	_check(OrqwaApp.group_code_kind(text) == "plan", "the message to friends holds the plan")
	dialog.ask(_first())
	_check(dialog._picker._workout.selected == 1, "changing starts from what was planned")
	dialog.confirmed.emit()
	_check(_listed().size() == 1, "and changes that ride")
	# Another at the same time would need a second lobby.
	dialog.ask({})
	dialog._picker._workout.select(1)
	dialog._show_time(_in_days(3), _in_days(0))
	dialog._update()
	dialog.confirmed.emit()
	_check(dialog.visible and dialog._error.visible, "overlapping rides are refused with a reason")
	dialog.hide()


func _shown_hour(dialog: PlanRideDialog) -> int:
	return dialog._hour.get_selected_id()


func _paste(text: String) -> String:
	_card._field.text = text
	_card._take()
	return _card._result.text


func _pastes() -> void:
	var code: String = _first()["code"]
	_check(_paste(code).begins_with("That's your own plan"), "one's own plan is recognised")
	var line: String = _card._plan_message(_first()).strip_escapes()
	_check(_paste(line).begins_with("That's your own plan"), "the message too, as a field takes it")
	_check(_paste("see you").begins_with("That's neither"), "anything else is refused")
	_start._group._join._field.text = code
	_start._group._join._submit()
	_check(
		_start._group._join._error.text.contains("Planned rides"),
		"a plan pasted as an invitation is pointed to its place"
	)
	_start._group._join.clear()


## A friend's answer, as their own app would make it, cannot be made here: what the page says
## about answers is checked on listed rides.
func _answers() -> void:
	var ride: Dictionary = _first().duplicate()
	ride["riders"] = [
		{"name": "Anna", "going": "yes"},
		{"name": "Ben", "going": "no"},
		{"name": "Cleo", "going": ""},
	]
	_check(
		(
			_card._people(ride)
			== "You organize · Joining: Anna · Can't make it: Ben · To ask again: Cleo"
		),
		"the organizer sees who joins, who cannot and who must be asked again"
	)


func _friend_rides() -> void:
	var ride: Dictionary = _first().duplicate()
	ride["organizing"] = false
	ride["organizer"] = "Anna"
	ride["riders"] = [{"name": "Ben", "going": "yes"}]
	_check(_card._people(ride) == "Anna organizes · Joining: Ben", "a friend sees who joins")
	_check(_card._hint(ride) == "Will you join?", "and is asked")
	_check(_buttons(ride) == ["I'm in", "Can't make it", ""], "with two answers")
	ride["going"] = "yes"
	_check(_buttons(ride).has("Copy answer"), "an answer can be copied")
	ride["stage"] = "lobby"
	_check(_card._hint(ride).contains("Ask Anna"), "then the invitation is asked for")
	ride["cancelled"] = true
	_check(_buttons(ride) == [""], "a cancelled ride can only be removed")


func _buttons(ride: Dictionary) -> Array[String]:
	var row: VBoxContainer = _card._row(ride)
	var texts: Array[String] = []
	for button: Node in row.get_child(row.get_child_count() - 1).get_children():
		texts.append((button as Button).text)
	row.free()
	_card._key = ""
	_card.refresh()
	return texts


func _lobby_line() -> void:
	var bar: PlannedLobbyBar = _start._group._planned
	bar.show_status({"phase": "waiting", "host": true, "planned": {}}, "Me")
	_check(not bar.visible, "a ride without a plan shows nothing")
	var planned: Dictionary = {
		"id": "a", "activity": "Hills", "left_s": 754.0, "can_delay": true, "overdue": false
	}
	var status: Dictionary = {"phase": "waiting", "host": true, "planned": planned}
	bar.show_status(status, "Me")
	_check(bar.visible and bar._line.text.contains("in 12:34"), "the lobby counts down")
	_check(bar._delay.visible and bar._cancel.visible, "the organizer can delay or cancel")
	planned["overdue"] = true
	bar.show_status(status, "Me")
	_check(bar._line.text.begins_with("Everyone waits for you"), "and reads what is missing")
	status["host"] = false
	planned["left_s"] = -1.0
	bar.show_status(status, "Anna")
	_check(bar._line.text == "Waiting for Anna to start the ride.", "friends wait for them")
	_check(not bar._delay.visible and not bar._cancel.visible, "and decide nothing")
	var late: Dictionary = {"late": true, "countdown_s": 20.0}
	_check(
		PlannedLobbyBar.late_line(late).contains("in 20 seconds"),
		"a friend not ready at the countdown knows that nobody rides yet"
	)
	var step: GroupNextStep = _start._group._next_step
	step.show_status({"phase": "ready", "host": true, "planned": planned}, true, "Me", 0, true)
	_check(step._main.text == "Start now" and step._main.disabled, "Start now needs the organizer")
	planned["can_start"] = true
	step.show_status({"phase": "ready", "host": true, "planned": planned}, true, "Me", 0, true)
	_check(not step._main.disabled, "and nobody else")
	_start._group.refresh()


func _cancels() -> void:
	var id: String = _first()["id"]
	_card._ask_cancel(_first())
	_card._confirm.confirmed.emit()
	_same(_first()["cancelled"], true, "cancelling asks first, then marks the ride")
	_card._confirm.hide()
	_card._ask_remove(_first())
	_check(_listed().is_empty(), "a cancelled ride is removed at once")
	_same(_app.cancel_planned_ride(id)["error"], "unknown", "and is gone")


## Due within the quarter of an hour, the lobby opens without a press and the page follows.
func _opens_by_itself() -> void:
	_start._tabs.current_tab = StartPage.Tab.COURSES
	var workouts: Array = _app.workouts()
	var plan: Dictionary = {
		"start_unix": roundi(Time.get_unix_time_from_system()) + 600,
		"activity": "Evening ride",
		"workout": workouts[0]["id"],
		"mode": "home",
		"lookup": false,
	}
	_same(_app.plan_group_ride("", plan)["error"], "", "a ride ten minutes ahead is planned")
	var until: int = Time.get_ticks_msec() + 15000
	while Time.get_ticks_msec() < until and not _app.group_status().get("prepared", false):
		await process_frame
	_same(_app.group_status()["planned"]["activity"], "Evening ride", "its lobby opened")
	_check(_start._tabs.current_tab == StartPage.Tab.GROUP_RIDES, "and the page shows it")
	_same(_app.group_status()["workout_id"], workouts[0]["id"], "with the planned workout")
	await create_timer(0.8).timeout
	_same(_start._group._picker.workout(), workouts[0]["id"], "which the picker shows")
	_check(not _start._group._next_step._cancel.visible, "one way to cancel, not two")
	_check(not _card.visible, "the list makes room for the lobby")
	_start._group._planned._call_off()
	await create_timer(0.8).timeout
	_same(_app.group_status()["phase"], "idle", "cancelled, it closes")
	_check(_card.visible, "and the list is back")
	_same(_first()["cancelled"], true, "and the plan says so")
	var id: String = _first()["id"]
	_app.remove_planned_ride(id)


func _same(value: Variant, expected: Variant, message: String) -> void:
	var same: bool = value == expected
	_check(same, message + " (%s)" % value)


func _check(condition: bool, message: String) -> void:
	if not condition:
		_failed = true
		printerr("FAILED: ", message)
