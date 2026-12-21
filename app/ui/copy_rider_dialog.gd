class_name CopyRiderDialog
extends ConfirmationDialog
## Copies a rider's setup between their devices (R423). With this page open on both, each lists
## the other; the rider compares six digits, and then takes the other device's setup here or has
## this one's offered there. What differs is listed to choose from before anything changes, and
## what was taken can be put back until the page is closed.

## A rider here changed: their figures, bikes, language or HUD.
signal riders_changed

# i18n-begin
## What each part of a setup is called.
const PARTS: Dictionary[String, String] = {
	"rider": "Rider details",
	"preferences": "Preferences",
	"bike": "Bike: %s",
	"hud": "HUD layouts",
	"buttons": "Shifter buttons",
}
## The core's fields, named as in the rider's and the bike's forms.
const FIELDS: Dictionary[String, String] = {
	"name": "Name",
	"weight": "Weight",
	"ftp": "FTP",
	"max_heart_rate": "Max heart rate",
	"power_zones": "Power zones",
	"heart_rate_zones": "Heart-rate zones",
	"calories": "Calories",
	"rides_per_week": "Rides planned per week",
	"avatar": "Rider on the bike",
	"units": "Units",
	"language": "Language",
	"map_style": "Ride map",
	"voice": "Voice",
	"elevation_colours": "Elevation colors",
	"auto_pause": "Pause",
	"brand": "Brand",
	"kind": "Type",
	"colour": "Color",
	"position": "Riding position",
	"gears": "Gears",
	"wheel": "Wheel",
	"crank_length": "Crank length",
}
const ENDINGS: Dictionary[String, String] = {
	"there": "The other device closed the connection.",
	"unreachable": "Could not connect. Check that this page is still open there, and any firewall.",
	"lost": "The connection ended. Connect again to continue.",
}
const PROBLEMS: Dictionary[String, String] = {
	"newer": "The other device has a newer velo^orbit. Update this one first.",
	"damaged": "The other device's setup could not be read.",
}
# i18n-end
const UNITS: Dictionary[String, String] = {"ftp": " W", "max_heart_rate": " bpm"}
const KG_TO_LB: float = 2.20462

var _orqwa: OrqwaApp
var _notice: Label = _text(UiTheme.WARNING_TEXT)
var _search: VBoxContainer = _rows()
var _devices: VBoxContainer = _rows()
var _nobody: Label = _text(UiTheme.MUTED)
var _compare: VBoxContainer = _rows()
var _compare_with: Label = _text()
var _code: Label = Label.new()
var _same: Button = Button.new()
var _waiting: Label = _text(UiTheme.MUTED)
var _review: VBoxContainer = _rows()
var _connected: Label = _text(UiTheme.SUCCESS_TEXT)
var _into: OptionButton = OptionButton.new()
var _changes: VBoxContainer = _rows()
var _nothing: Label = _text(UiTheme.MUTED)
var _take: Button = Button.new()
var _offer: Button = Button.new()
var _undo: Button = Button.new()
var _done: Label = _text(UiTheme.SUCCESS_TEXT)
## The page as last shown, so it is built again only when it changes.
var _shown: Dictionary = {}
## The checked parts, by the core's name.
var _boxes: Dictionary[String, CheckBox] = {}
## What was last done here, until something else happens.
var _outcome: String = ""
## Whether the rider chose whom to copy to, rather than the likeliest one being shown.
var _picked: bool = false


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa


## Opens the page: this device looks for others and can be found while it is open.
func open() -> void:
	if _orqwa == null or not _orqwa.start_copying(device_name()):
		return
	_shown = {}
	_outcome = ""
	set_process(true)
	_refresh()
	popup_centered_clamped(Vector2i(640, 620), 0.9)


## What the other device calls this one, after the rider's name.
static func device_name() -> String:
	var system: String = OS.get_name()
	if system == "Android":
		return OS.get_model_name()
	var computer: String = OS.get_environment("COMPUTERNAME")
	return system if computer.is_empty() else computer


func _init() -> void:
	title = tr("Copy between devices")
	get_ok_button().hide()
	cancel_button_text = tr("Done")
	set_process(false)
	visibility_changed.connect(_on_visibility_changed)
	var rows: VBoxContainer = _rows()
	rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rows.add_child(_notice)
	_build_search()
	_build_compare()
	_build_review()
	for page: Control in [_search, _compare, _review]:
		rows.add_child(page)
	var foot: HBoxContainer = HBoxContainer.new()
	foot.add_theme_constant_override("separation", 12)
	_done.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	foot.add_child(_done)
	_undo.text = tr("Undo")
	_undo.tooltip_text = tr("Put back what was here before")
	_undo.pressed.connect(_on_undo_pressed)
	foot.add_child(_undo)
	rows.add_child(foot)
	var scroll: ScrollContainer = UiTheme.scrolling(rows)
	add_child(scroll)


func _build_search() -> void:
	var how: Label = _text()
	how.text = tr(
		"Open this page on your other device too, on the same Wi-Fi. Then choose it here."
	)
	_search.add_child(how)
	_search.add_child(_devices)
	_nobody.text = tr("Looking for devices…")
	_search.add_child(_nobody)


func _build_compare() -> void:
	# The other device's name is never translated.
	_compare_with.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_compare.add_child(_compare_with)
	_code.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_code.add_theme_font_size_override("font_size", 56)
	_code.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_compare.add_child(_code)
	var buttons: HBoxContainer = HBoxContainer.new()
	buttons.alignment = BoxContainer.ALIGNMENT_CENTER
	buttons.add_theme_constant_override("separation", 12)
	_same.text = tr("They are the same")
	UiTheme.main_action(_same)
	_same.pressed.connect(func() -> void: _orqwa.confirm_copy_code())
	buttons.add_child(_same)
	var differ: Button = Button.new()
	differ.text = tr("Cancel")
	differ.pressed.connect(func() -> void: _orqwa.disconnect_copy())
	buttons.add_child(differ)
	_compare.add_child(buttons)
	_waiting.text = tr("Now confirm it on the other device.")
	_waiting.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_compare.add_child(_waiting)


func _build_review() -> void:
	_connected.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_review.add_child(_connected)
	var into: HBoxContainer = HBoxContainer.new()
	into.add_theme_constant_override("separation", 12)
	var into_label: Label = Label.new()
	into_label.text = tr("Copy to rider")
	into.add_child(into_label)
	# Riders' names are never translated; "New rider" is, when it is added.
	_into.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_into.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	UiTheme.narrowable(_into)
	_into.item_selected.connect(_on_target_picked)
	into.add_child(_into)
	_review.add_child(into)
	_review.add_child(_changes)
	_nothing.text = tr("Nothing differs: both devices have the same setup.")
	_review.add_child(_nothing)
	var buttons: HFlowContainer = HFlowContainer.new()
	buttons.add_theme_constant_override("h_separation", 12)
	buttons.add_theme_constant_override("v_separation", 8)
	_take.text = tr("Get from the other device")
	_take.icon = UiIcons.texture("download")
	UiTheme.main_action(_take)
	_take.pressed.connect(_on_take_pressed)
	buttons.add_child(_take)
	_offer.text = tr("Send to the other device")
	_offer.icon = UiIcons.texture("upload")
	_offer.tooltip_text = tr("You choose there what to keep")
	_offer.pressed.connect(_on_offer_pressed)
	buttons.add_child(_offer)
	_review.add_child(buttons)


func _process(_delta: float) -> void:
	_refresh()


func _on_visibility_changed() -> void:
	if not visible and is_processing():
		set_process(false)
		_orqwa.stop_copying()


func _refresh() -> void:
	var view: Dictionary = _orqwa.copying()
	if view != _shown:
		show_view(view)


## Shows the core's `view` of the page.
func show_view(view: Dictionary) -> void:
	var before: Dictionary = _shown
	_shown = view
	var stage: String = view.get("stage", "searching")
	_search.visible = stage == "searching" or stage == "connecting"
	_compare.visible = stage == "comparing"
	# What was sent stays to choose from when the other device's page is closed.
	var paired: bool = stage == "paired"
	var rider: String = view.get("rider", "")
	_review.visible = paired or (stage == "searching" and not rider.is_empty())
	_connected.visible = paired
	_offer.disabled = not paired
	if stage == "comparing":
		_picked = false
	_show_notice(view)
	_show_devices(view, stage == "connecting")
	_show_code(view)
	var other: String = view.get("other", "")
	_connected.text = tr("Connected to %s") % other
	var received: int = view.get("received", 0)
	if received != before.get("received", 0):
		_show_riders()
	_show_changes()
	var can_undo: bool = view.get("can_undo", false)
	_undo.visible = can_undo
	_show_outcome()


func _show_notice(view: Dictionary) -> void:
	var ending: String = view.get("ending", "")
	var problem: String = view.get("problem", "")
	var offered: bool = view.get("offered", false)
	var text: String = ""
	if not problem.is_empty():
		text = tr(PROBLEMS[problem])
	elif offered:
		text = tr("The other device sent its setup. Choose what to keep.")
	elif not ending.is_empty():
		text = tr(ENDINGS[ending])
	_notice.text = text
	_notice.visible = not text.is_empty()


func _show_devices(view: Dictionary, connecting: bool) -> void:
	for child: Node in _devices.get_children():
		_devices.remove_child(child)
		child.queue_free()
	var names: PackedStringArray = view.get("devices", PackedStringArray())
	var ids: PackedStringArray = view.get("ids", PackedStringArray())
	for i: int in range(names.size()):
		var button: Button = Button.new()
		button.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		button.text = names[i]
		button.disabled = connecting
		button.pressed.connect(_connect_to.bind(ids[i]))
		_devices.add_child(button)
	_nobody.text = tr("Connecting…") if connecting else tr("Looking for devices…")
	_nobody.visible = connecting or names.is_empty()


func _show_code(view: Dictionary) -> void:
	var code: int = view.get("code", 0)
	var confirmed: bool = view.get("confirmed", false)
	var other: String = view.get("other", "")
	_compare_with.text = tr("Does %s show the same digits?") % other
	@warning_ignore("integer_division")
	_code.text = "%03d %03d" % [code / 1000, code % 1000]
	_same.disabled = confirmed
	_waiting.visible = confirmed


## The riders here to copy to and a new one: the one the rider picked, else the likeliest.
func _show_riders() -> void:
	if _orqwa == null:
		return
	var target: String = _target() if _picked else _orqwa.copy_target()
	if not target.is_empty() and not _has_rider(target):
		_picked = false
		target = _orqwa.copy_target()
	_into.clear()
	for rider: Dictionary in _orqwa.profiles():
		var id: String = rider.get("id", "")
		var rider_name: String = rider.get("name", "")
		_add_target(rider_name, id, id == target)
	_add_target(tr("New rider"), "", target.is_empty())


func _has_rider(id: String) -> bool:
	return _orqwa.profiles().any(func(rider: Dictionary) -> bool: return rider.get("id") == id)


func _on_target_picked(_index: int) -> void:
	_picked = true
	_show_changes()


func _add_target(text: String, id: String, chosen: bool) -> void:
	_into.add_item(text)
	_into.set_item_metadata(_into.item_count - 1, id)
	if chosen:
		_into.select(_into.item_count - 1)


func _target() -> String:
	return "" if _into.selected < 0 else _into.get_selected_metadata()


func _show_changes() -> void:
	var rider: String = _shown.get("rider", "")
	if _orqwa == null or rider.is_empty():
		list_changes([], false)
		_nothing.hide()
		_take.disabled = true
		return
	var imperial: bool = _orqwa.profile().get("units", "metric") == "imperial"
	list_changes(_orqwa.copy_changes(_target()), imperial)


## A line to check per change (as `OrqwaApp.copy_changes()` lists them), weights in pounds if
## `imperial`. What the rider unchecked stays so while the list is shown again.
func list_changes(changes: Array, imperial: bool) -> void:
	var unchecked: Array[String] = []
	for part: String in _boxes:
		if not _boxes[part].button_pressed:
			unchecked.append(part)
	_boxes = {}
	for child: Node in _changes.get_children():
		_changes.remove_child(child)
		child.queue_free()
	for change: Dictionary in changes:
		var part: String = change.get("part", "")
		var kind: String = change.get("kind", "")
		var bike: String = change.get("name", "")
		var box: CheckBox = CheckBox.new()
		box.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		box.text = tr(PARTS[kind]) % bike if kind == "bike" else tr(PARTS[kind])
		# A new rider has a name and figures in any case.
		var needed: bool = kind == "rider" and _target().is_empty() and _into.item_count > 0
		box.disabled = needed
		box.button_pressed = needed or not unchecked.has(part)
		box.toggled.connect(func(_on: bool) -> void: _allow_take())
		_boxes[part] = box
		_changes.add_child(box)
		var details: Label = _text(UiTheme.MUTED)
		details.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		details.text = _details(change, imperial)
		details.visible = not details.text.is_empty()
		var inset: MarginContainer = MarginContainer.new()
		inset.add_theme_constant_override("margin_left", 32)
		inset.add_child(details)
		_changes.add_child(inset)
	_nothing.visible = changes.is_empty()
	_allow_take()


## Nothing to take while nothing is checked.
func _allow_take() -> void:
	_take.disabled = _checked().is_empty()


func _checked() -> PackedStringArray:
	var parts: PackedStringArray = []
	for part: String in _boxes:
		if _boxes[part].button_pressed:
			parts.append(part)
	return parts


## What differs, here → there where that is short, the other fields by name.
func _details(change: Dictionary, imperial: bool) -> String:
	if change.get("new", false):
		return tr("Not on this device yet")
	var shown: PackedStringArray = []
	var differences: Array = change.get("differences", [])
	for difference: Dictionary in differences:
		var field: String = difference.get("field", "")
		var text: String = tr(FIELDS[field])
		if difference.get("here") != null:
			text += (
				": %s → %s"
				% [
					_value(difference, "here", field, imperial),
					_value(difference, "there", field, imperial),
				]
			)
		shown.append(text)
	return "  ·  ".join(shown)


static func _value(difference: Dictionary, side: String, field: String, imperial: bool) -> String:
	var value: Variant = difference.get(side)
	if value is String:
		var text: String = value
		return "–" if text.is_empty() else text
	var number: float = value
	if difference.get("mass", false):
		return "%.1f lb" % (number * KG_TO_LB) if imperial else "%.1f kg" % number
	return "%d%s" % [roundi(number), UNITS.get(field, "")]


func _show_outcome() -> void:
	var there: bool = _shown.get("taken_there", false)
	_done.text = tr("Copied to the other device.") if there else _outcome


func _connect_to(id: String) -> void:
	_outcome = ""
	_orqwa.copy_with(id)


func _on_take_pressed() -> void:
	if _orqwa.take_copy(_target(), _checked()):
		_outcome = tr("Copied to this device.")
		# A new rider is made once: from now on they are the one of that name.
		_picked = _picked and not _target().is_empty()
		_changed_here()


func _on_offer_pressed() -> void:
	_orqwa.offer_copy()
	_outcome = tr("Sent. Choose on the other device what to keep.")
	_show_outcome()


func _on_undo_pressed() -> void:
	if _orqwa.undo_copy():
		_outcome = tr("Undone.")
		_changed_here()


func _changed_here() -> void:
	riders_changed.emit()
	_show_riders()
	show_view(_orqwa.copying())


static func _rows() -> VBoxContainer:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 10)
	return rows


static func _text(color: Color = UiTheme.TEXT) -> Label:
	var label: Label = Label.new()
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.add_theme_color_override("font_color", color)
	return label
