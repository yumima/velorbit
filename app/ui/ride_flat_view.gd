class_name RideFlatView
extends PanelContainer
## Riding without the 3D world (R426): the switch at the ride's lower right, "3D ON | OFF", and
## what shows with it off. The map and the elevation profile move from the side to the middle of
## the screen, over the chart of power and heart rate, and nothing 3D is drawn. With 3D off in
## the settings the switch is dimmed: the rider turned it off for this computer.

## The 3D world should be drawn, or not.
signal drawn_changed(on: bool)

## From the window's bottom to the middle's: room for the ride bar and this switch.
const BOTTOM: float = 92.0

## Riding without the 3D world now.
var flat: bool = false
var _allowed: bool = true
## The middle of the screen, between the metrics and the right column.
var _middle: VBoxContainer = VBoxContainer.new()
var _backdrop: ColorRect = ColorRect.new()
var _column: VBoxContainer
var _map: Control
var _profile: Control
var _charts: RideChartPanel
var _attribution: Label
var _on: Button = _side("ON")
var _off: Button = _side("OFF")


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_STOP
	add_theme_stylebox_override("panel", UiTheme.bar())
	var row: HBoxContainer = HBoxContainer.new()
	row.add_theme_constant_override("separation", 4)
	add_child(row)
	var caption: Label = Label.new()
	caption.text = "3D"
	caption.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	caption.add_theme_font_size_override("font_size", 13)
	row.add_child(caption)
	var group: ButtonGroup = ButtonGroup.new()
	for side: Button in [_on, _off]:
		side.button_group = group
		row.add_child(side)
	_on.pressed.connect(func() -> void: _switch(false))
	_off.pressed.connect(func() -> void: _switch(true))


## Puts the switch and the middle on `screen`. `map` and `profile` are the panels in `column`
## that move to the middle.
func attach(
	screen: Control,
	column: VBoxContainer,
	map: Control,
	profile: Control,
	charts: RideChartPanel,
	attribution: Label
) -> void:
	_column = column
	_map = map
	_profile = profile
	_charts = charts
	_attribution = attribution
	_backdrop.color = UiTheme.PAGE
	_backdrop.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_backdrop.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_backdrop.hide()
	screen.add_child(_backdrop)
	screen.move_child(_backdrop, 0)
	_middle.set_anchors_preset(Control.PRESET_FULL_RECT)
	_middle.offset_top = 24.0
	_middle.offset_bottom = -BOTTOM
	_middle.add_theme_constant_override("separation", 8)
	_middle.mouse_filter = Control.MOUSE_FILTER_IGNORE
	charts.size_flags_vertical = Control.SIZE_EXPAND_FILL
	charts.hide()
	_middle.add_child(charts)
	screen.add_child(_middle)
	screen.move_child(_middle, 1)
	place(308.0, 398.0)
	screen.add_child(self)
	# Above the credits, which end at the same edge.
	set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT, Control.PRESET_MODE_MINSIZE, 24)
	grow_horizontal = Control.GROW_DIRECTION_BEGIN
	grow_vertical = Control.GROW_DIRECTION_BEGIN
	offset_bottom = -32.0


## A new ride: `has_world` unless it plays a video or is a workout on its own, which shows only
## the chart (`charts_only`). `allowed` is the computer's setting.
func begin(has_world: bool, charts_only: bool, allowed: bool) -> void:
	visible = has_world
	_allowed = not allowed
	allow(allowed)
	flat = has_world and not allowed
	_show()
	_backdrop.visible = flat or charts_only
	_charts.visible = flat or charts_only
	if has_world:
		drawn_changed.emit(not flat)


## Whether the rider may switch: dimmed with 3D off in the settings, or its world failed.
func allow(allowed: bool) -> void:
	if allowed == _allowed:
		return
	_allowed = allowed
	for side: Button in [_on, _off]:
		side.disabled = not allowed and (side == _on or flat)
	modulate.a = 1.0 if allowed else 0.5
	var why: String = "" if allowed else tr("3D is off in Settings → Graphics, or not available")
	tooltip_text = why
	_on.tooltip_text = tr("Draw the 3D world") if allowed else why
	_off.tooltip_text = tr("Ride with the map and elevation: easier on the graphics")


## Keeps the middle between `left` and `right`, from the window's edges.
func place(left: float, right: float) -> void:
	_middle.offset_left = left
	_middle.offset_right = -right


func _switch(to_flat: bool) -> void:
	if to_flat == flat:
		return
	flat = to_flat
	_show()
	_backdrop.visible = flat
	_charts.visible = flat
	drawn_changed.emit(not flat)


func _show() -> void:
	(_off if flat else _on).set_pressed_no_signal(true)
	(_on if flat else _off).set_pressed_no_signal(false)
	var target: VBoxContainer = _middle if flat else _column
	if _map.get_parent() != target:
		_map.reparent(target, false)
		_profile.reparent(target, false)
	target.move_child(_map, 0)
	target.move_child(_profile, 1)
	# The map takes twice the chart's share of what the profile leaves.
	_map.size_flags_vertical = Control.SIZE_EXPAND_FILL if flat else Control.SIZE_FILL
	_map.size_flags_stretch_ratio = 2.0
	# White over the 3D world; over the page it would vanish on light screens.
	_attribution.add_theme_color_override(
		"font_color", UiTheme.MUTED if flat else Color(1, 1, 1, 0.55)
	)
	_attribution.add_theme_constant_override("outline_size", 0 if flat else 3)


static func _side(text: String) -> Button:
	var side: Button = UiTheme.toggle_chip(text)
	side.custom_minimum_size = Vector2(44, 32)
	return side
