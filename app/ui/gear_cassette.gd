class_name GearCassette
extends VBoxContainer
## The virtual gear at a glance (R363), at the foot of the HUD's panel: a cassette seen from
## the side, every virtual gear a cog from the largest (easiest) to the smallest (hardest) with
## the gear ridden lit, and beside it the gear's number and how many are left harder and
## easier. A shift swells the number; a press past the hardest or easiest gear flashes that
## end, where it would otherwise do nothing visible. Hidden without virtual gears.

## How long a shift's pulse and a limit's flash last.
const PULSE_SECONDS: float = 0.35
const FLASH_SECONDS: float = 0.7
## The cassette's size, and its smallest cog as a share of the largest.
const CASSETTE_SIZE: Vector2 = Vector2(118.0, 46.0)
const SMALLEST_COG: float = 0.3
const COG_GAP: float = 1.5

var _number: Label = UiTheme.value(28)
var _of: Label = Label.new()
var _harder: Label = Label.new()
var _easier: Label = Label.new()
var _erg: Label = UiTheme.caption("ERG")
var _cassette: Control = Control.new()
var _content: Array[Control] = []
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
	add_theme_constant_override("separation", 8)
	# The same line as between the HUD's large figure and the rest.
	var divider: ColorRect = ColorRect.new()
	divider.color = Color(UiTheme.INK, 0.08)
	divider.custom_minimum_size = Vector2(0, 1)
	add_child(divider)

	var caption: HBoxContainer = HBoxContainer.new()
	caption.add_child(UiTheme.caption("Gear"))
	var spacer: Control = Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	caption.add_child(spacer)
	_erg.tooltip_text = tr("ERG: the trainer holds the power; gears change only your cadence")
	_erg.mouse_filter = Control.MOUSE_FILTER_PASS
	_erg.hide()
	caption.add_child(_erg)
	add_child(caption)

	var row: HBoxContainer = HBoxContainer.new()
	row.add_theme_constant_override("separation", 14)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(row)
	_cassette.custom_minimum_size = CASSETTE_SIZE
	_cassette.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_cassette.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_cassette.draw.connect(_draw_cassette)
	row.add_child(_cassette)

	var text: VBoxContainer = VBoxContainer.new()
	text.add_theme_constant_override("separation", 0)
	text.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var figures: HBoxContainer = HBoxContainer.new()
	figures.add_theme_constant_override("separation", 4)
	_number.pivot_offset = Vector2(0.0, 18.0)
	figures.add_child(_number)
	_of.add_theme_font_size_override("font_size", 15)
	_of.add_theme_color_override("font_color", UiTheme.MUTED)
	_of.size_flags_vertical = Control.SIZE_SHRINK_END
	figures.add_child(_of)
	text.add_child(figures)
	for label: Label in [_harder, _easier]:
		label.add_theme_font_size_override("font_size", 13)
		text.add_child(label)
	row.add_child(text)
	_content = [caption, row]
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
		# The end the rider was heading for: a chainring or cog shift can find none short of
		# the last gear (R377).
		var harder: bool = info.get("limit_harder", number == of)
		_flash_end = 1 if harder else -1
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
		_cassette.queue_redraw()
	_erg.visible = holds_power
	# Shifting still works in ERG, but only changes the cadence: shown, but quieter.
	for part: Control in _content:
		part.modulate.a = 0.5 if holds_power else 1.0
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
		_cassette.queue_redraw()
		_paint_counts()


func _flash_lit() -> bool:
	return _flash > 0.0 and fmod(_flash, 0.2) > 0.1


func _paint_counts() -> void:
	for pair: Array in [[_harder, 1], [_easier, -1]]:
		var label: Label = pair[0]
		var end: int = pair[1]
		var lit: bool = _flash_lit() and end == _flash_end
		label.add_theme_color_override("font_color", UiTheme.WARNING_TEXT if lit else UiTheme.MUTED)


## The cassette from the side: one cog a gear, round the axle, the easiest gear's the largest.
func _draw_cassette() -> void:
	if _gears <= 0:
		return
	var area: Vector2 = _cassette.size
	var width: float = maxf((area.x - COG_GAP * (_gears - 1)) / _gears, 1.0)
	var axle: float = area.y / 2.0
	_cassette.draw_line(
		Vector2(0.0, axle), Vector2(area.x, axle), Color(UiTheme.MUTED, 0.35), 1.0, true
	)
	for i: int in range(_gears):
		var share: float = float(i) / float(maxi(_gears - 1, 1))
		var height: float = area.y * lerpf(1.0, SMALLEST_COG, share)
		var cog: Rect2 = Rect2(i * (width + COG_GAP), axle - height / 2.0, width, height)
		var number: int = i + 1
		var color: Color = Color(UiTheme.MUTED, 0.4)
		if number == _gear:
			color = UiTheme.ACCENT
		var at_end: bool = (
			(_flash_end == 1 and number == _gears) or (_flash_end == -1 and number == 1)
		)
		if _flash_lit() and at_end:
			color = UiTheme.WARNING
		_cassette.draw_rect(cog, color)
