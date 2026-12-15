class_name DeviceItem
extends Button
## One kind of device in the Devices list (R393): its icon, what it is, the device chosen and
## how it is doing at a glance: a dot in the state's colour and the state in words while it is
## not connected and working. Red is not found or failed, amber connected but not working or
## on its way, green connected and working; a side Zwift locks shows a padlock for the dot
## (R407). Its batteries are under its drawing in the details (R395). Pressed, the list
## shows its details.

const HEIGHT: int = 64
## The room around the entry's content, in interface units.
const PADDING: int = 14
## The most the state in words takes beside the name in a narrow entry, in
## interface units: a longer one, such as a translation's, is cut short (the tooltip has it in
## full), as the entry's content draws past the entry rather than widening it.
const SIDE_WIDTH: float = 140.0
## The room the device's name keeps beside a long state in a wide entry.
const NAME_WIDTH: float = 100.0
## Between the icon, the text, the state and the dot.
const GAP: int = 12

var _icon: TextureRect = TextureRect.new()
var _caption: Label = Label.new()
var _name: Label = Label.new()
var _state: Label = Label.new()
var _dot: Panel = Panel.new()
## The padlock that stands for the dot while the device is locked (R407).
var _lock: TextureRect = TextureRect.new()
var _icon_name: String


## `icon` is a [UiIcons] name; `caption` is translated as it shows.
func _init(icon: String, caption: String) -> void:
	_icon_name = icon
	toggle_mode = true
	custom_minimum_size = Vector2(0, HEIGHT)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_stylebox_override("normal", _box(false))
	add_theme_stylebox_override("hover", _box(false, true))
	add_theme_stylebox_override("pressed", _box(true))
	add_theme_stylebox_override("hover_pressed", _box(true))
	add_theme_stylebox_override("focus", UiTheme.focus_ring())
	var row: HBoxContainer = HBoxContainer.new()
	row.set_anchors_and_offsets_preset(
		Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, PADDING
	)
	row.add_theme_constant_override("separation", GAP)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_icon.texture = UiIcons.texture(icon, 26, UiTheme.MUTED)
	_icon.stretch_mode = TextureRect.STRETCH_KEEP_CENTERED
	_icon.custom_minimum_size = Vector2(28, 0)
	row.add_child(_icon)
	var text: VBoxContainer = VBoxContainer.new()
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	text.alignment = BoxContainer.ALIGNMENT_CENTER
	text.add_theme_constant_override("separation", 0)
	_caption.text = caption
	_caption.add_theme_font_size_override("font_size", 12)
	_caption.add_theme_color_override("font_color", UiTheme.MUTED)
	text.add_child(_caption)
	# Device names are never translated, and long ones are cut rather than widening the list.
	_name.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_name.clip_text = true
	_name.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	text.add_child(_name)
	row.add_child(text)
	_state.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_state.add_theme_font_size_override("font_size", 13)
	_state.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_state.clip_text = true
	_state.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	row.add_child(_state)
	_dot.custom_minimum_size = Vector2(10, 10)
	_dot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_dot)
	_lock.custom_minimum_size = Vector2(14, 14)
	_lock.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_lock.stretch_mode = TextureRect.STRETCH_KEEP_CENTERED
	_lock.visible = false
	row.add_child(_lock)
	for child: Control in row.find_children("*", "Control", true, false):
		child.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(row)
	toggled.connect(func(_on: bool) -> void: _paint_icon())
	show_device("", false, "", "")


## Shows `device_name`, dimmed when it is no `device` (as "None"), in `state` (as the Devices
## tab has it), with the state in full as the tooltip, `tip`.
func show_device(device_name: String, device: bool, state: String, tip: String) -> void:
	_name.text = device_name
	_name.add_theme_color_override("font_color", UiTheme.TEXT if device else UiTheme.MUTED)
	# Connected says itself by the green dot; the other states in words, so they are noticed.
	var word: String = DevicesTab.STATE_LABELS.get(state, "") if state != "connected" else ""
	paint_state(_state, state, tr(word) if not word.is_empty() else "")
	_lock.visible = state == "locked"
	_dot.visible = not _lock.visible
	if _lock.visible:
		_lock.texture = UiIcons.texture("lock", 14, UiTheme.WARNING_TEXT)
	_state.visible = not _state.text.is_empty()
	var dot: StyleBoxFlat = StyleBoxFlat.new()
	dot.set_corner_radius_all(5)
	dot.anti_aliasing = true
	dot.bg_color = (
		_state.get_theme_color("font_color") if not state.is_empty() else Color.TRANSPARENT
	)
	_dot.add_theme_stylebox_override("panel", dot)
	tooltip_text = tip
	_fit_sides()


## Marks the entry as the one whose details show, as pressing it does, without telling.
func mark(on: bool) -> void:
	set_pressed_no_signal(on)
	_paint_icon()


func _notification(what: int) -> void:
	if what == NOTIFICATION_THEME_CHANGED or what == NOTIFICATION_RESIZED:
		_fit_sides()


## Gives the state its text's width, up to [constant SIDE_WIDTH] and the room the caption
## leaves, or more where the entry is wide enough to leave the name [constant NAME_WIDTH] too.
func _fit_sides() -> void:
	var room: float = (
		size.x
		- 2.0 * PADDING
		- _icon.custom_minimum_size.x
		- (_lock.custom_minimum_size.x if _lock.visible else _dot.custom_minimum_size.x)
		- 3.0 * GAP
		- _caption.get_combined_minimum_size().x
	)
	var most: float = maxf(minf(SIDE_WIDTH, room), room - NAME_WIDTH)
	var font: Font = _state.get_theme_font("font")
	var font_size: int = _state.get_theme_font_size("font_size")
	var width: float = font.get_string_size(_state.text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x
	_state.custom_minimum_size.x = minf(ceilf(width) + 1.0, most)


## A device's batteries from its `reading` (R97): `battery` for its own, or a pair's
## `battery_left` and `battery_right` as far as told, each in percent; empty while it told none.
static func battery_levels(reading: Dictionary) -> Dictionary:
	var levels: Dictionary = {}
	for key: String in ["battery", "battery_left", "battery_right"]:
		if reading.get(key) != null:
			var level: int = reading[key]
			levels[key] = level
	return levels


## What a device in `role` (the Devices tab's name for it) measures or tells of itself, from
## its `reading`, in the units of its kind (R80): a trainer's and a power meter's power and
## cadence, a strap's heart rate, a shifter's firmware version (R407).
static func reading_text(role: String, reading: Dictionary) -> String:
	var parts: PackedStringArray = PackedStringArray()
	if role in [DevicesTab.TRAINER, DevicesTab.POWER_METER] and reading.get("power") != null:
		var power: float = reading["power"]
		parts.append(TranslationServer.translate("%d W") % roundi(power))
	var turns: bool = role in [DevicesTab.TRAINER, DevicesTab.POWER_METER, DevicesTab.CADENCE]
	if turns and reading.get("cadence") != null:
		var cadence: float = reading["cadence"]
		parts.append(TranslationServer.translate("%d rpm") % roundi(cadence))
	if role == DevicesTab.HEART_RATE and reading.get("heart_rate") != null:
		var heart_rate: float = reading["heart_rate"]
		parts.append(TranslationServer.translate("%d bpm") % roundi(heart_rate))
	if role == DevicesTab.CONTROLLER and reading.get("firmware") != null:
		var firmware: String = reading["firmware"]
		parts.append(TranslationServer.translate(ShifterStatus.FIRMWARE) % firmware)
	return " · ".join(parts)


## The first scanned device in a choice (the nearest: the scan lists them by signal), or −1.
static func first_scanned(option: OptionButton) -> int:
	for i: int in range(option.item_count):
		var index: int = option.get_item_metadata(i)
		if index >= 0:
			return i
	return -1


## Writes `text` into `label` in the colour of `state`.
static func paint_state(label: Label, state: String, text: String) -> void:
	label.text = text
	var color: Color = UiTheme.MUTED
	if state == "connected":
		color = UiTheme.SUCCESS_TEXT
	elif state in ["searching", "connecting", "reconnecting", "waiting", "locked", "limited"]:
		color = UiTheme.WARNING_TEXT
	elif state in ["missing", "failed"]:
		color = UiTheme.DANGER_TEXT
	label.add_theme_color_override("font_color", color)


func _paint_icon() -> void:
	_icon.texture = UiIcons.texture(
		_icon_name, 26, UiTheme.ACCENT_TEXT if button_pressed else UiTheme.MUTED
	)


static func _box(selected: bool, hover: bool = false) -> StyleBoxFlat:
	var box: StyleBoxFlat = StyleBoxFlat.new()
	box.set_corner_radius_all(12)
	box.anti_aliasing = true
	box.bg_color = Color(UiTheme.ACCENT, 0.14) if selected else UiTheme.SURFACE
	if hover and not selected:
		box.bg_color = Color(UiTheme.INK, 0.1)
	box.border_color = Color(UiTheme.ACCENT, 0.55) if selected else Color(UiTheme.INK, 0.05)
	box.set_border_width_all(1)
	return box
