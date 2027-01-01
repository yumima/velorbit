class_name PlannedRidesCard
extends PanelContainer
# gdlint: disable=max-line-length
## Group rides planned ahead (R425), below creating and joining: the rider's own and their
## friends', by date, with who is joining. Plans and answers go outside velo^orbit as codes,
## pasted into the one field here.

## How long Copy says Copied.
const COPIED_S: float = 2.0

var _orqwa: OrqwaApp
var _rides: Array = []
var _list: VBoxContainer = VBoxContainer.new()
var _empty: Label = Label.new()
var _field: LineEdit = LineEdit.new()
var _add: Button = Button.new()
var _result: Label = Label.new()
var _dialog: PlanRideDialog = PlanRideDialog.new()
var _confirm: ConfirmationDialog = ConfirmationDialog.new()
var _confirmed: Callable = Callable()
## The line with the time left of each ride, by its id.
var _left: Dictionary[String, Label] = {}
var _key: String = ""
var _elapsed: float = 1.0


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_dialog.bind(orqwa)


func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 14)
	add_child(rows)
	var header: HBoxContainer = HBoxContainer.new()
	var title: Label = Label.new()
	title.text = tr("Planned rides")
	title.add_theme_font_size_override("font_size", 22)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(title)
	var schedule: Button = Button.new()
	schedule.text = tr("Schedule a ride")
	schedule.custom_minimum_size.y = 42
	UiTheme.main_action(schedule)
	schedule.pressed.connect(func() -> void: _dialog.ask({}))
	header.add_child(schedule)
	rows.add_child(header)
	_empty.text = tr(
		"Pick a day and a time, and send friends the plan. velo^orbit opens the lobby 15 minutes before and starts the ride."
	)
	_empty.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_empty.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(_empty)
	_list.add_theme_constant_override("separation", 14)
	rows.add_child(_list)
	rows.add_child(HSeparator.new())
	var paste: HBoxContainer = HBoxContainer.new()
	paste.add_theme_constant_override("separation", 8)
	_field.placeholder_text = tr("Paste a plan, or a friend's answer to yours")
	_field.max_length = 4096
	_field.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_field.custom_minimum_size.y = 42
	_field.text_changed.connect(
		func(text: String) -> void:
			_add.disabled = text.strip_edges().is_empty()
			_result.hide()
	)
	_field.text_submitted.connect(func(_text: String) -> void: _take())
	paste.add_child(_field)
	_add.text = tr("Add")
	_add.custom_minimum_size = Vector2(96, 42)
	_add.disabled = true
	_add.pressed.connect(_take)
	paste.add_child(_add)
	rows.add_child(paste)
	_result.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_result.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_result.hide()
	rows.add_child(_result)
	_dialog.planned.connect(_planned)
	add_child(_dialog)
	_confirm.theme = UiTheme.build()
	_confirm.dialog_autowrap = true
	_confirm.confirmed.connect(func() -> void: _confirmed.call())
	add_child(_confirm)


func _process(delta: float) -> void:
	_elapsed += delta
	if _elapsed < 0.5 or _orqwa == null or not (get_parent() as Control).is_visible_in_tree():
		return
	_elapsed = 0.0
	# In a group, its lobby has the page to itself.
	visible = _orqwa.group_status().get("phase", "idle") == "idle"
	if visible:
		refresh()
	else:
		# The lobby may have opened behind them, where the ride is changed from now on.
		_dialog.hide()
		_confirm.hide()


func refresh() -> void:
	var listed: Dictionary = _orqwa.planned_rides()
	_rides = listed.get("rides", [])
	var error: String = listed.get("error", "")
	_empty.visible = _rides.is_empty()
	if not error.is_empty():
		_say(_problem("storage"), true)
	var steady: Array = []
	for ride: Dictionary in _rides:
		var kept: Dictionary = ride.duplicate()
		kept.erase("left_s")
		steady.append(kept)
	var key: String = str(steady) + TranslationServer.get_locale()
	if key != _key:
		_key = key
		_build()
	for ride: Dictionary in _rides:
		var id: String = ride["id"]
		_left[id].text = _when(ride)


## Opens the ride with `id` to change it, e.g. once its start has passed.
func change(id: String) -> void:
	refresh()
	for ride: Dictionary in _rides:
		if ride["id"] == id:
			_dialog.ask(ride)


func _build() -> void:
	_left.clear()
	for child: Node in _list.get_children():
		_list.remove_child(child)
		child.queue_free()
	for ride: Dictionary in _rides:
		_list.add_child(HSeparator.new())
		_list.add_child(_row(ride))


func _row(ride: Dictionary) -> VBoxContainer:
	var id: String = ride["id"]
	var start: int = ride["start_unix"]
	var cancelled: bool = ride["cancelled"]
	var row: VBoxContainer = VBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	var heading: HFlowContainer = HFlowContainer.new()
	heading.add_theme_constant_override("h_separation", 12)
	var date: Label = _text(PlannedTime.date(start), 18)
	date.autowrap_mode = TextServer.AUTOWRAP_OFF
	heading.add_child(date)
	var left: Label = _text("", 15, UiTheme.MUTED if cancelled else UiTheme.ACCENT_TEXT)
	left.autowrap_mode = TextServer.AUTOWRAP_OFF
	left.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	heading.add_child(left)
	_left[id] = left
	row.add_child(heading)
	var activity: String = ride["activity"]
	row.add_child(_text(activity, 16))
	var people: String = _people(ride)
	row.add_child(_text(people, 14, UiTheme.MUTED))
	var hint: String = _hint(ride)
	if not hint.is_empty():
		row.add_child(_text(hint, 14, UiTheme.WARNING_TEXT))
	var buttons: HFlowContainer = HFlowContainer.new()
	buttons.add_theme_constant_override("h_separation", 8)
	buttons.add_theme_constant_override("v_separation", 8)
	if ride["organizing"]:
		_own_buttons(buttons, ride)
	else:
		_friend_buttons(buttons, ride)
	var remove: Button = _button(buttons, "", _ask_remove.bind(ride))
	remove.icon = UiIcons.texture("bin")
	remove.tooltip_text = tr("Remove from your list")
	UiTheme.danger_button(remove)
	row.add_child(buttons)
	return row


func _own_buttons(buttons: HFlowContainer, ride: Dictionary) -> void:
	var id: String = ride["id"]
	var stage: String = ride["stage"]
	var cancelled: bool = ride["cancelled"]
	if not cancelled and stage != "planned":
		UiTheme.main_action(
			_button(
				buttons, tr("Open the lobby now"), func() -> void: _orqwa.open_planned_lobby(id)
			)
		)
	# A passed start can only be changed: nobody is sent a plan for it.
	if stage != "past":
		_copy_button(buttons, tr("Copy plan"), _plan_message(ride))
	if not cancelled:
		_button(
			buttons,
			tr("Choose another time") if stage == "past" else tr("Change"),
			func() -> void: _dialog.ask(ride)
		)
		_button(buttons, tr("Cancel ride"), _ask_cancel.bind(ride))


func _friend_buttons(buttons: HFlowContainer, ride: Dictionary) -> void:
	var id: String = ride["id"]
	var going: String = ride["going"]
	if ride["cancelled"] or ride["stage"] == "past":
		return
	var answers: ButtonGroup = ButtonGroup.new()
	for answer: Array in [["yes", tr("I'm in")], ["no", tr("Can't make it")]]:
		var yes: bool = answer[0] == "yes"
		var text: String = answer[1]
		var button: Button = UiTheme.toggle_chip(text)
		button.button_group = answers
		button.custom_minimum_size.y = 36
		button.add_theme_font_size_override("font_size", 16)
		button.button_pressed = going == answer[0]
		button.pressed.connect(
			func() -> void:
				_tell(_orqwa.answer_planned_ride(id, yes), "")
				refresh()
		)
		buttons.add_child(button)
	if not going.is_empty():
		var code: String = ride["code"]
		UiTheme.main_action(_copy_button(buttons, tr("Copy answer"), code))


## Who organizes and who joins, as far as this rider knows.
func _people(ride: Dictionary) -> String:
	var lines: PackedStringArray = []
	lines.append(
		tr("You organize") if ride["organizing"] else tr("%s organizes") % ride["organizer"]
	)
	var named: Dictionary[String, PackedStringArray] = {"yes": [], "no": [], "": []}
	for rider: Dictionary in ride["riders"]:
		var going: String = rider["going"]
		var rider_name: String = rider["name"]
		named[going].append(rider_name)
	if named["yes"].is_empty():
		lines.append(tr("Nobody has joined yet"))
	else:
		lines.append(tr("Joining: %s") % ", ".join(named["yes"]))
	if not named["no"].is_empty():
		lines.append(tr("Can't make it: %s") % ", ".join(named["no"]))
	if not named[""].is_empty():
		lines.append(tr("To ask again: %s") % ", ".join(named[""]))
	return " · ".join(lines)


## What the rider should do next about the ride, if anything.
func _hint(ride: Dictionary) -> String:
	var organizer: String = ride["organizer"]
	var stage: String = ride["stage"]
	if ride["organizing"]:
		if ride["cancelled"]:
			return "" if stage == "past" else tr("Send friends the plan so that they know.")
		return tr("The start has passed.") if stage == "past" else ""
	if ride["cancelled"] or stage == "past" or ride["going"] == "no":
		return ""
	if stage != "planned":
		return tr("Ask %s for the invitation and paste it under Join friends.") % organizer
	return tr("Will you join?") if ride["going"] == "" else ""


func _when(ride: Dictionary) -> String:
	if ride["cancelled"]:
		return tr("Cancelled")
	if ride["stage"] == "past":
		return ""
	var start: int = ride["start_unix"]
	var left: float = ride["left_s"]
	return PlannedTime.until(start, left)


## What the organizer sends: readable on its own, with the code friends paste.
func _plan_message(ride: Dictionary) -> String:
	var start: int = ride["start_unix"]
	var text: String = (
		tr("Our group ride is cancelled: %s, %s.")
		if ride["cancelled"]
		else tr("Group ride: %s, %s (my time).")
	)
	return (
		"%s\n%s\n%s"
		% [
			text % [ride["activity"], PlannedTime.date(start)],
			tr("In velo^orbit, paste this under Group Rides → Planned rides:"),
			ride["code"],
		]
	)


func _take() -> void:
	var text: String = _field.text.strip_edges()
	if text.is_empty():
		return
	match OrqwaApp.group_code_kind(text):
		"invitation":
			_say(tr("That's an invitation. Paste it under Join friends."), true)
			return
		"reply":
			_say(tr("That's a reply. Paste it under Your group once your lobby is open."), true)
			return
		"answer":
			_tell(_orqwa.take_planned_code(text), tr("Answer added."))
		_:
			_tell(_orqwa.take_planned_code(text), tr("Plan added. Tell the organizer if you join."))
	refresh()


func _planned(result: Dictionary, changed: bool) -> void:
	_tell(
		result,
		(
			tr("Changed. Send friends the plan again: they are not told by themselves.")
			if changed
			else tr("Scheduled. Copy the plan and send it to your friends.")
		)
	)
	refresh()


## Says what came of `result` (`{id, error}`): `done`, or why not.
func _tell(result: Dictionary, done: String) -> void:
	var error: String = result.get("error", "")
	if error.is_empty():
		_field.clear()
		_add.disabled = true
	_say(done if error.is_empty() else _problem(error), not error.is_empty())


func _say(text: String, wrong: bool) -> void:
	_result.text = text
	_result.visible = not text.is_empty()
	_result.add_theme_color_override(
		"font_color", UiTheme.DANGER_TEXT if wrong else UiTheme.SUCCESS_TEXT
	)


## Why a plan, change or paste was refused, by the core's `error`.
static func _problem(error: String) -> String:
	# i18n-begin
	var problems: Dictionary[String, String] = {
		"start": "Choose a start within the next year.",
		"overlap": "Another ride you organize starts at about that time.",
		"nothing": "Choose a course or a workout.",
		"course": "The course cannot be read. See Technical details for more information.",
		"unknown": "That ride is not in your list.",
		"cancelled": "That ride was cancelled.",
		"open": "The lobby of that ride is open. Change the ride there.",
		"own": "That's your own plan. Send it to your friends.",
		"outdated": "You have a newer version of this plan already.",
		"other_start": "That answer is for an earlier start. Ask your friend again.",
		"full": "The group is full.",
		"newer": "That code is from a newer velo^orbit version. Update velo^orbit to read it.",
		"code": "That's neither a plan nor an answer. Paste the whole message you received.",
		"storage":
		"Your planned rides cannot be read or saved. See Technical details for more information.",
	}
	# i18n-end
	var problem: String = problems.get(error, problems["code"])
	return TranslationServer.translate(problem)


func _ask_cancel(ride: Dictionary) -> void:
	var id: String = ride["id"]
	_confirmed = func() -> void:
		_tell(_orqwa.cancel_planned_ride(id), tr("Cancelled. Send friends the plan again."))
		refresh()
	_confirm.title = tr("Cancel this ride?")
	_confirm.ok_button_text = tr("Cancel ride")
	_confirm.cancel_button_text = tr("Keep ride")
	_confirm.dialog_text = tr("Friends are not told by themselves: send them the plan afterwards.")
	UiScale.popup(_confirm, Vector2i(460, 170))


func _ask_remove(ride: Dictionary) -> void:
	var id: String = ride["id"]
	_confirmed = func() -> void:
		_tell(_orqwa.remove_planned_ride(id), "")
		refresh()
	# Nobody is left waiting for these.
	if ride["cancelled"] or ride["stage"] == "past":
		_confirmed.call()
		return
	_confirm.title = tr("Remove this ride from your list?")
	_confirm.ok_button_text = tr("Remove")
	_confirm.cancel_button_text = tr("Keep ride")
	_confirm.dialog_text = (
		tr("Its lobby will not open, and friends are not told. To tell them, cancel it instead.")
		if ride["organizing"]
		else tr("The organizer is not told.")
	)
	UiScale.popup(_confirm, Vector2i(460, 170))


func _text(text: String, font_size: int, color: Color = UiTheme.TEXT) -> Label:
	var label: Label = Label.new()
	label.text = text
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	return label


func _button(parent: Node, text: String, action: Callable) -> Button:
	var button: Button = Button.new()
	button.text = text
	button.custom_minimum_size.y = 36
	button.pressed.connect(action)
	parent.add_child(button)
	return button


func _copy_button(parent: Node, text: String, copied: String) -> Button:
	var button: Button = _button(parent, text, Callable(self, "_ignore"))
	button.pressed.connect(
		func() -> void:
			DisplayServer.clipboard_set(copied)
			# Copied only when it is there: a refused clipboard must not look like success.
			if DisplayServer.clipboard_get() != copied:
				return
			button.text = tr("Copied")
			await get_tree().create_timer(COPIED_S).timeout
			if is_instance_valid(button):
				button.text = text
	)
	return button


func _ignore() -> void:
	pass
