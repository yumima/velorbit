class_name MapButtons
extends PanelContainer
## The buttons in the corner of the ride's map (R430): nearer, further, the whole route or the
## rider's surroundings, and north up.

## The map should zoom `steps` out, or in if negative.
signal zoomed(steps: int)
signal whole_route_chosen(whole: bool)
signal north_up_chosen(on: bool)

const ICON: int = 16
const MARGIN: int = 8

var _whole: Button = _button("route", true)
var _north: Button = _button("north", true)
var _nearer: Button = _button("plus", false)
var _further: Button = _button("minus", false)


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_STOP
	# The land below is dark on light screens too, so the buttons have a panel of their own.
	add_theme_stylebox_override("panel", UiTheme.bar())
	var row: HBoxContainer = HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)
	add_child(row)
	for button: Button in [_nearer, _further, _whole, _north]:
		row.add_child(button)
	_nearer.pressed.connect(zoomed.emit.bind(-1))
	_further.pressed.connect(zoomed.emit.bind(1))
	_whole.toggled.connect(whole_route_chosen.emit)
	_north.toggled.connect(north_up_chosen.emit)
	_name_buttons()


## Puts the buttons in the map's lower right corner, opposite its caption.
func place() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT, Control.PRESET_MODE_MINSIZE, MARGIN)
	grow_horizontal = Control.GROW_DIRECTION_BEGIN
	grow_vertical = Control.GROW_DIRECTION_BEGIN


## Shows what the map does now, however it came to: a click on the map switches views too.
func show_state(north_up: bool, whole_route: bool) -> void:
	_north.set_pressed_no_signal(north_up)
	_whole.set_pressed_no_signal(whole_route)
	# The whole route always has north up.
	_north.disabled = whole_route
	_further.disabled = whole_route


func _notification(what: int) -> void:
	# The rider's language is set after this is made.
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		_name_buttons()


func _name_buttons() -> void:
	_nearer.tooltip_text = tr("Zoom in")
	_further.tooltip_text = tr("Zoom out")
	_whole.tooltip_text = tr("Whole route, or around you")
	_north.tooltip_text = tr("Keep north up, without turning the map")


static func _button(icon: String, toggles: bool) -> Button:
	var button: Button = Button.new()
	RideBar.icon_button(button, icon, "", ICON)
	button.toggle_mode = toggles
	button.focus_mode = Control.FOCUS_NONE
	for state: String in ["normal", "hover", "pressed"]:
		(button.get_theme_stylebox(state) as StyleBoxFlat).set_content_margin_all(5.0)
	var on: StyleBoxFlat = UiTheme.chip(true)
	on.set_content_margin_all(5.0)
	var off: StyleBoxFlat = button.get_theme_stylebox("normal").duplicate()
	button.add_theme_stylebox_override("disabled", off)
	button.add_theme_color_override("icon_disabled_color", Color(1, 1, 1, 0.4))
	if toggles:
		button.add_theme_stylebox_override("pressed", on)
		button.add_theme_stylebox_override("hover_pressed", on)
	return button
