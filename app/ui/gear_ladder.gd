class_name GearLadder
extends PanelContainer
## The virtual gear at a glance (R363): its number, a ladder of every gear with it lit, and how
## many are left harder and easier, so a rider on a single cog sees where a shift will take
## them. A shift pulses the number; a press past the hardest or easiest gear flashes that end,
## where it would otherwise do nothing visible. Hidden without virtual gears.

## How long a shift's pulse and a limit's flash last.
const PULSE_SECONDS: float = 0.35
const FLASH_SECONDS: float = 0.7
## The easiest gear's bar, as a share of the hardest one's height.
const LOWEST_BAR: float = 0.3
const LADDER_HEIGHT: float = 22.0
const BAR_GAP: float = 2.0

var _number: Label = UiTheme.value(30)
var _of: Label = Label.new()
var _harder: Label = Label.new()
var _easier: Label = Label.new()
var _erg: Label = UiTheme.caption("ERG")
var _ladder: Control = Control.new()
var _column: VBoxContainer = VBoxContainer.new()
var _gear: int = 0
var _gears: int = 0
var _limit_presses: int = -1
var _pulse: float = 0.0
## The end that flashes: +1 the hardest gear, -1 the easiest, 0 none.
var _flash_end: int = 0
var _flash: float = 0.0


func _init() -> void:
	hide()
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var column: VBoxContainer = _column
	column.add_theme_constant_override("separation", 4)
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(column)

	var top: HBoxContainer = HBoxContainer.new()
	top.add_theme_constant_override("separation", 6)
	top.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(top)
	var gear: VBoxContainer = VBoxContainer.new()
	gear.add_theme_constant_override("separation", -4)
	gear.add_child(UiTheme.caption("Gear"))
	var figures: HBoxContainer = HBoxContainer.new()
	figures.add_theme_constant_override("separation", 4)
	_number.pivot_offset = Vector2(0.0, 20.0)
	figures.add_child(_number)
	_of.add_theme_font_size_override("font_size", 16)
	_of.add_theme_color_override("font_color", UiTheme.MUTED)
	_of.size_flags_vertical = Control.SIZE_SHRINK_END
	figures.add_child(_of)
	gear.add_child(figures)
	top.add_child(gear)
	var spacer: Control = Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top.add_child(spacer)
	_erg.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_erg.tooltip_text = tr("ERG: the trainer holds the power; gears change only your cadence")
	_erg.mouse_filter = Control.MOUSE_FILTER_PASS
	_erg.hide()
	top.add_child(_erg)
	var left: VBoxContainer = VBoxContainer.new()
	left.add_theme_constant_override("separation", 0)
	left.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	for label: Label in [_harder, _easier]:
		label.add_theme_font_size_override("font_size", 13)
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		left.add_child(label)
	top.add_child(left)

	_ladder.custom_minimum_size = Vector2(0.0, LADDER_HEIGHT)
	_ladder.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_ladder.draw.connect(_draw_ladder)
	column.add_child(_ladder)
	_paint_counts()


## Shows `gear` from `OrqwaApp.ride_state()`: hidden when it is null (a cassette, where the
## bike shifts and ORQWA cannot know the gear).
func show_gear(gear: Variant) -> void:
	if gear == null:
		hide()
		_gear = 0
		_limit_presses = -1
		return
	var info: Dictionary = gear
	var number: int = info["number"]
	var of: int = info["of"]
	var presses: int = info.get("limit_presses", 0)
	var holds_power: bool = info.get("holds_power", false)
	if _gear != 0 and number != _gear:
		_pulse = PULSE_SECONDS
	# The first state after showing only tells where the count stands.
	if _limit_presses >= 0 and presses > _limit_presses:
		_flash_end = 1 if number == of else -1
		_flash = FLASH_SECONDS
	_limit_presses = presses
	if number != _gear or of != _gears:
		_gear = number
		_gears = of
		_number.text = str(number)
		_of.text = "/ %d" % of
		var harder: int = of - number
		_harder.text = tr("▲ hardest gear") if harder == 0 else tr("▲ %d harder") % harder
		_easier.text = tr("▼ easiest gear") if number == 1 else tr("▼ %d easier") % (number - 1)
		_ladder.queue_redraw()
	_erg.visible = holds_power
	# Shifting still works in ERG, but only changes the cadence: shown, but quieter. The panel
	# itself stays as opaque as the HUD's.
	_column.modulate.a = 0.5 if holds_power else 1.0
	show()


## The gear shown, counted from 1; 0 while hidden.
func gear() -> int:
	return _gear


## The end flashing now: 1 the hardest gear, -1 the easiest, 0 none.
func flashing_end() -> int:
	return _flash_end if _flash > 0.0 else 0


func _process(delta: float) -> void:
	if _pulse > 0.0:
		_pulse = maxf(_pulse - delta, 0.0)
		var swell: float = 1.0 + 0.18 * sin(PI * (1.0 - _pulse / PULSE_SECONDS))
		_number.scale = Vector2(swell, swell)
	if _flash > 0.0:
		_flash = maxf(_flash - delta, 0.0)
		_ladder.queue_redraw()
		_paint_counts()


func _paint_counts() -> void:
	var on: bool = _flash > 0.0 and fmod(_flash, 0.2) > 0.1
	for pair: Array in [[_harder, 1], [_easier, -1]]:
		var label: Label = pair[0]
		var end: int = pair[1]
		if on and end == _flash_end:
			label.add_theme_color_override("font_color", UiTheme.WARNING_TEXT)
		else:
			label.add_theme_color_override("font_color", UiTheme.MUTED)


func _draw_ladder() -> void:
	if _gears <= 0:
		return
	var width: float = _ladder.size.x
	var bar: float = maxf((width - BAR_GAP * (_gears - 1)) / _gears, 1.0)
	var lit: bool = _flash > 0.0 and fmod(_flash, 0.2) > 0.1
	for i: int in range(_gears):
		var share: float = float(i) / float(maxi(_gears - 1, 1))
		var height: float = LADDER_HEIGHT * lerpf(LOWEST_BAR, 1.0, share)
		var rect: Rect2 = Rect2(i * (bar + BAR_GAP), LADDER_HEIGHT - height, bar, height)
		var number: int = i + 1
		var color: Color = Color(UiTheme.MUTED, 0.35)
		if number == _gear:
			color = UiTheme.ACCENT
		var at_end: bool = (
			(_flash_end == 1 and number == _gears) or (_flash_end == -1 and number == 1)
		)
		if lit and at_end:
			color = UiTheme.WARNING
		_ladder.draw_rect(rect, color)
