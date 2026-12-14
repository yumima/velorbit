class_name DeviceItem
extends Button
## One kind of device in the Devices list (R393): its icon, what it is, the device chosen and
## how it is doing at a glance: a dot in the state's colour, the state in words while it is not
## connected, and its batteries as gauges when the device tells them (R395). Pressed, the list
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
## Between the icon, the text, the batteries, the state and the dot.
const GAP: int = 12

## A pair's sides as their gauges mark them: marks, as the controllers' arrows, not words.
const SIDES: Dictionary[String, String] = {"battery_left": "L", "battery_right": "R"}

var _icon: TextureRect = TextureRect.new()
var _caption: Label = Label.new()
var _name: Label = Label.new()
## A gauge per battery: one, or a pair's left and right.
var _batteries: HBoxContainer = HBoxContainer.new()
var _state: Label = Label.new()
var _dot: Panel = Panel.new()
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
	_batteries.add_theme_constant_override("separation", 8)
	_batteries.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_batteries)
	_state.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_state.add_theme_font_size_override("font_size", 13)
	_state.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_state.clip_text = true
	_state.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	row.add_child(_state)
	_dot.custom_minimum_size = Vector2(10, 10)
	_dot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_dot)
	for child: Control in row.find_children("*", "Control", true, false):
		child.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(row)
	toggled.connect(func(_on: bool) -> void: _paint_icon())
	show_device("", false, "", {}, "")


## Shows `device_name`, dimmed when it is no `device` (as "None"), in `state` (as the Devices
## tab has it), with its `batteries` as [method battery_levels] gives them and the state in
## full as the tooltip, `tip`, the batteries in words under it.
func show_device(
	device_name: String, device: bool, state: String, batteries: Dictionary, tip: String
) -> void:
	_name.text = device_name
	_name.add_theme_color_override("font_color", UiTheme.TEXT if device else UiTheme.MUTED)
	for gauge: Node in _batteries.get_children():
		_batteries.remove_child(gauge)
		gauge.queue_free()
	for key: String in batteries:
		var gauge: BatteryGauge = BatteryGauge.new()
		var level: int = batteries[key]
		var side: String = SIDES.get(key, "")
		gauge.show_level(level, side)
		_batteries.add_child(gauge)
	_batteries.visible = not batteries.is_empty()
	var words: String = battery_text(batteries)
	if not words.is_empty():
		tip = words if tip.is_empty() else tip + "\n" + words
	# Connected says itself by the green dot; the other states in words, so they are noticed.
	var word: String = DevicesTab.STATE_LABELS.get(state, "") if state != "connected" else ""
	DevicesTab.paint_state(_state, state, tr(word) if not word.is_empty() else "")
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


## Gives the state its text's width, up to [constant SIDE_WIDTH] and the room the batteries
## leave, or more where the entry is wide enough to leave the name [constant NAME_WIDTH] too.
func _fit_sides() -> void:
	var room: float = (
		size.x
		- 2.0 * PADDING
		- _icon.custom_minimum_size.x
		- _dot.custom_minimum_size.x
		- 4.0 * GAP
		- _caption.get_combined_minimum_size().x
		- _batteries.get_combined_minimum_size().x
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


## A device's batteries in words, from its `reading` or [method battery_levels]; empty while
## it told none.
func battery_text(reading: Dictionary) -> String:
	if reading.get("battery") != null:
		var level: int = reading["battery"]
		return tr("battery %d %%") % level
	var sides: PackedStringArray = PackedStringArray()
	if reading.get("battery_left") != null:
		var left: int = reading["battery_left"]
		sides.append(tr("left %d %%") % left)
	if reading.get("battery_right") != null:
		var right: int = reading["battery_right"]
		sides.append(tr("right %d %%") % right)
	if sides.is_empty():
		return ""
	return tr("battery %s") % ", ".join(sides)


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
