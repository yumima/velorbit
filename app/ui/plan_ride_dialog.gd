class_name PlanRideDialog
extends ConfirmationDialog
# gdlint: disable=max-line-length
## Scheduling a group ride, or changing one (R425): the day and time in this computer's time
## zone, where everyone rides, and the course, workout or both with their previews.

## The core took the choice, or not: `{id, error}`, and whether a ride was `changed`.
signal planned(result: Dictionary, changed: bool)

const MINUTE_STEP: int = 5

var _orqwa: OrqwaApp
## The ride being changed, by its id; empty for a new one.
var _id: String = ""
var _day: OptionButton = OptionButton.new()
var _month: OptionButton = OptionButton.new()
var _year: OptionButton = OptionButton.new()
var _hour: OptionButton = OptionButton.new()
var _minute: OptionButton = OptionButton.new()
var _when: Label = Label.new()
var _where: OptionButton = OptionButton.new()
var _lookup: CheckBox = CheckBox.new()
var _picker: GroupActivityPicker = GroupActivityPicker.new()
var _error: Label = Label.new()


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_picker.bind(orqwa)


func _ready() -> void:
	theme = UiTheme.build()
	dialog_hide_on_ok = false
	UiTheme.main_action(get_ok_button())
	var rows: VBoxContainer = VBoxContainer.new()
	rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rows.add_theme_constant_override("separation", 12)
	var scroll: ScrollContainer = UiTheme.scrolling(rows)
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_child(scroll)
	rows.add_child(_heading(tr("When?")))
	var choices: HFlowContainer = HFlowContainer.new()
	choices.add_theme_constant_override("h_separation", 8)
	choices.add_theme_constant_override("v_separation", 8)
	for day: int in range(1, 32):
		_day.add_item(str(day), day)
	# i18n-begin
	var months: Array[String] = [
		"Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
	]
	# i18n-end
	for month: int in range(1, 13):
		_month.add_item(tr(months[month - 1]), month)
	for hour: int in range(24):
		_hour.add_item("%02d" % hour, hour)
	_named(choices, _day, tr("Day"))
	_named(choices, _month, tr("Month"))
	_named(choices, _year, tr("Year"))
	var gap: Control = Control.new()
	gap.custom_minimum_size.x = 12
	choices.add_child(gap)
	_named(choices, _hour, tr("Hour"))
	_named(choices, _minute, tr("Minute"))
	rows.add_child(choices)
	_when.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_when.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	rows.add_child(_when)
	rows.add_child(_heading(tr("Where will everyone ride?")))
	# The same choices as for a ride created now (R197).
	_where.add_item(tr("Separate homes"))
	_where.set_item_metadata(0, "internet")
	_where.add_item(tr("Same home Wi-Fi"))
	_where.set_item_metadata(1, "home")
	_where.add_item(tr("Some together, some elsewhere"))
	_where.set_item_metadata(2, "mixed")
	_where.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_where.item_selected.connect(func(_index: int) -> void: _update())
	rows.add_child(_where)
	_lookup.text = tr("Find my internet address automatically")
	_lookup.tooltip_text = tr(
		"Helps friends in other homes reach you. Contacts public address lookup services; your ride data and voice are not sent to them. Turn this off only if you know you can connect without it."
	)
	rows.add_child(_lookup)
	_picker.shares = false
	_picker.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_picker.browsed.connect(func(_course: String, _workout: String) -> void: _update())
	rows.add_child(_picker)
	var note: Label = Label.new()
	note.text = tr(
		"Keep velo^orbit open on this computer from 15 minutes before the start: it opens the lobby there by itself."
	)
	note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	note.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(note)
	_error.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_error.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_error.add_theme_color_override("font_color", UiTheme.DANGER_TEXT)
	rows.add_child(_error)
	confirmed.connect(_confirm)
	canceled.connect(hide)


func _heading(text: String) -> Label:
	var label: Label = Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", 18)
	return label


func _named(parent: Node, option: OptionButton, caption: String) -> void:
	option.tooltip_text = caption
	option.custom_minimum_size = Vector2(84, 40)
	option.item_selected.connect(func(_index: int) -> void: _update())
	parent.add_child(option)


## Opens for `ride` as `OrqwaApp.planned_rides()` lists it, or for a new one with `{}`: then
## tomorrow evening, which most rides are changed from least.
func ask(ride: Dictionary) -> void:
	_id = ride.get("id", "")
	title = tr("Schedule a ride") if _id.is_empty() else tr("Change the ride")
	ok_button_text = tr("Schedule") if _id.is_empty() else tr("Save changes")
	cancel_button_text = tr("Cancel")
	_error.hide()
	var now: int = roundi(Time.get_unix_time_from_system())
	var start: int = ride.get("start_unix", 0)
	if start <= now:
		var evening: Dictionary = OrqwaApp.local_time(now + 24 * PlannedTime.HOUR)
		evening["hour"] = 19
		evening["minute"] = 0
		start = _unix(evening)
	_show_time(start, now)
	var mode: String = ride.get("mode", "internet")
	for index: int in range(_where.item_count):
		if _where.get_item_metadata(index) == mode:
			_where.select(index)
	# At one home nothing is looked up, which says nothing about riding at separate ones.
	var lookup: bool = ride.get("lookup", true)
	_lookup.set_pressed_no_signal(mode == "home" or lookup)
	var course: String = ride.get("course", "")
	var workout: String = ride.get("workout", "")
	_picker.choose(course, workout)
	_update()
	UiScale.popup(self, Vector2i(820, 760))


func _show_time(start: int, now: int) -> void:
	var local: Dictionary = OrqwaApp.local_time(start)
	var this_year: int = OrqwaApp.local_time(now).get("year", 2027)
	_year.clear()
	for year: int in [this_year, this_year + 1]:
		_year.add_item(str(year), year)
	_minute.clear()
	var minute: int = local["minute"]
	for step: int in range(0, 60):
		if step % MINUTE_STEP == 0 or step == minute:
			_minute.add_item("%02d" % step, step)
	for field: Array in [
		[_day, "day"], [_month, "month"], [_year, "year"], [_hour, "hour"], [_minute, "minute"]
	]:
		var option: OptionButton = field[0]
		var value: int = local[field[1]]
		option.select(option.get_item_index(value))


func _unix(local: Dictionary) -> int:
	var year: int = local["year"]
	var month: int = local["month"]
	var day: int = local["day"]
	var hour: int = local["hour"]
	var minute: int = local["minute"]
	return OrqwaApp.unix_time(year, month, day, hour, minute)


func _start() -> int:
	return OrqwaApp.unix_time(
		_year.get_selected_id(),
		_month.get_selected_id(),
		_day.get_selected_id(),
		_hour.get_selected_id(),
		_minute.get_selected_id()
	)


func _update() -> void:
	var start: int = _start()
	var left: float = start - Time.get_unix_time_from_system()
	var fits: bool = start >= 0 and left > 0.0
	if start < 0:
		_when.text = tr("That day or time does not exist.")
	elif left <= 0.0:
		_when.text = tr("That time has passed.")
	else:
		_when.text = PlannedTime.date(start) + " · " + PlannedTime.until(start, left)
	_when.add_theme_color_override("font_color", UiTheme.MUTED if fits else UiTheme.DANGER_TEXT)
	_lookup.visible = _where.get_selected_metadata() != "home"
	get_ok_button().disabled = not fits or _picker.chosen_name().is_empty()


func _confirm() -> void:
	if get_ok_button().disabled:
		return
	var result: Dictionary = (
		_orqwa
		. plan_group_ride(
			_id,
			{
				"start_unix": _start(),
				"activity": _picker.chosen_name(),
				"course": _picker.course(),
				"workout": _picker.workout(),
				"mode": _where.get_selected_metadata(),
				"lookup": _lookup.button_pressed,
			}
		)
	)
	var error: String = result.get("error", "")
	if not error.is_empty():
		_error.text = PlannedRidesCard._problem(error)
		_error.show()
		return
	hide()
	planned.emit(result, not _id.is_empty())
