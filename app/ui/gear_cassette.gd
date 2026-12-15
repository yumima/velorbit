class_name GearCassette
extends VBoxContainer
## The virtual gear at a glance (R363, R378), at the foot of the HUD's panel: the bike's
## chainrings and its cassette seen from the side, each ring and cog to its teeth, the ones
## ridden lit; beside them the chainring and cog ridden, the gear's number and how many are
## left harder and easier. The left shifter moves along the chainrings, the right along the
## cassette (R377). A shift swells the figures; a press past the hardest or easiest gear
## flashes the end it headed for. A gear the trainer cannot brake as the road would is marked.
## A dot under the chainrings and one under the cassette tell whether the shifter's left and
## right buttons work, green or red (R399). Hidden without virtual gears.

## The trainer started falling short of the gear: it cannot brake it as the road asks (R404).
signal fell_short

# i18n-begin
## What the rider is told as the trainer starts falling short.
const SHORT: String = "Trainer can't brake this gear fully — shift down or calibrate it"
# i18n-end

## How long a shift's pulse and a limit's flash last.
const PULSE_SECONDS: float = 0.35
const FLASH_SECONDS: float = 0.7
## The drawing's size: the chainrings on the left, the cassette on the right.
const CASSETTE_SIZE: Vector2 = Vector2(132.0, 56.0)
## The row under the drivetrain the shifter's dots sit in, and their radius.
const DOT_ROW: float = 10.0
const DOT_RADIUS: float = 3.0
## The core's codes for how a shifter's side is doing (R407).
const SIDE_OFF: int = 0
const SIDE_WORKING: int = 1
const SIDE_CHECKING: int = 2
const SIDE_LOCKED: int = 3
const CHAINRING_WIDTH: float = 6.0
const COG_WIDTH: float = 5.0
const COG_GAP: float = 2.0
## Between the chainrings and the cassette.
const DRIVETRAIN_GAP: float = 12.0
## The smallest drawn as a share of the largest, where the teeth are unknown.
const SMALLEST_COG: float = 0.3

var _number: Label = UiTheme.value(28)
var _of: Label = Label.new()
var _harder: Label = Label.new()
var _easier: Label = Label.new()
var _erg: Label = UiTheme.caption("ERG")
var _limited: Label = UiTheme.caption("LIMIT")
var _chainrings: PackedInt32Array = []
var _cogs: PackedInt32Array = []
var _chainring_index: int = -1
var _cog_index: int = -1
## How the shifter's left and right buttons are doing, as the core's codes (R399, R407): 0 not
## connected, 1 working, 2 connected and not yet known to work, 3 locked by Zwift; empty without
## a shifter.
var _sides: PackedByteArray = []
var _cassette: Control = Control.new()
var _content: Array[Control] = []
var _gear: int = 0
## Whether the trainer fell short of the gear as last shown: told once as it starts.
var _short: bool = false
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
	_limited.tooltip_text = tr(
		"The trainer can't brake this gear as hard as the road would: it feels lighter"
	)
	_limited.add_theme_color_override("font_color", UiTheme.WARNING_TEXT)
	_limited.mouse_filter = Control.MOUSE_FILTER_PASS
	_limited.hide()
	caption.add_child(_limited)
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
	text.add_child(figures)
	# Under the chainring and cog, so the panel keeps its width.
	_of.add_theme_font_size_override("font_size", 13)
	_of.add_theme_color_override("font_color", UiTheme.MUTED)
	text.add_child(_of)
	for label: Label in [_harder, _easier]:
		label.add_theme_font_size_override("font_size", 13)
		text.add_child(label)
	row.add_child(text)
	_content = [caption, row]
	_paint_counts()


## Shows `gear` from `OrqwaApp.ride_state()`: hidden when it is null (a cassette, where the
## bike shifts and ORQWA cannot know the gear). `trainer_short` (the ride state's) marks the gear
## as the trainer's limit does: it cannot brake it as the road asks.
func show_gear(gear: Variant, trainer_short: bool = false) -> void:
	# Told on a cassette too, where the trainer's speed sets the speed (R404).
	if trainer_short and not _short:
		fell_short.emit()
	_short = trainer_short
	if gear == null:
		hide()
		_gear = 0
		_limit_presses = -1
		return
	var info: Dictionary = gear
	var number: int = info["number"]
	var of: int = info["of"]
	var presses: int = info.get("limit_presses", 0)
	var chainrings: PackedInt32Array = info.get("chainrings", PackedInt32Array())
	var cogs: PackedInt32Array = info.get("cassette", PackedInt32Array())
	var chainring_index: int = info.get("chainring_index", -1)
	var cog_index: int = info.get("cog_index", -1)
	var holds_power: bool = info.get("holds_power", false)
	# Nil without a shifter.
	var told: Variant = info.get("shifter")
	var sides: PackedByteArray = told if told is PackedByteArray else PackedByteArray()
	if sides != _sides:
		_sides = sides
		_cassette.queue_redraw()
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
	if (
		number != _gear
		or of != _gears
		or chainrings != _chainrings
		or cogs != _cogs
		or chainring_index != _chainring_index
		or cog_index != _cog_index
	):
		_gear = number
		_gears = of
		_chainrings = chainrings
		_cogs = cogs
		_chainring_index = chainring_index
		_cog_index = cog_index
		var has_teeth: bool = (
			chainring_index >= 0
			and chainring_index < chainrings.size()
			and cog_index >= 0
			and cog_index < cogs.size()
		)
		# The chainring and cog ridden, as riders name a gear; the number without the teeth.
		_number.text = (
			"%d × %d" % [chainrings[chainring_index], cogs[cog_index]] if has_teeth else str(number)
		)
		_of.text = tr("gear %d / %d") % [number, of] if has_teeth else "/ %d" % of
		var harder: int = of - number
		_harder.text = tr("▲ hardest gear") if harder == 0 else tr("▲ %d harder") % harder
		_easier.text = tr("▼ easiest gear") if number == 1 else tr("▼ %d easier") % (number - 1)
		_cassette.queue_redraw()
	_erg.visible = holds_power
	var limited: bool = info.get("trainer_limited", false) or trainer_short
	_limited.visible = limited and not holds_power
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


## The bike's drivetrain from the side: its chainrings, smallest first, then its cassette,
## largest (easiest) first, each to its teeth, the ones ridden lit. Without the teeth, one cog
## a gear as before.
func _draw_cassette() -> void:
	if _gears <= 0:
		return
	var area: Vector2 = _cassette.size - Vector2(0.0, DOT_ROW)
	var axle: float = area.y / 2.0
	var idle: Color = Color(UiTheme.MUTED, 0.4)
	var flashing: bool = _flash_lit()
	if _chainrings.is_empty() or _cogs.is_empty():
		_draw_gears(area, axle, idle, flashing)
		_draw_sides(area, 0.0)
		return
	var x: float = 0.0
	var largest_ring: int = _chainrings[_chainrings.size() - 1]
	for i: int in range(_chainrings.size()):
		var height: float = area.y * float(_chainrings[i]) / float(largest_ring)
		var color: Color = UiTheme.ACCENT if i == _chainring_index else idle
		# The hard end is the outer ring with the smallest cog, the easy end the inner ring
		# with the largest.
		var ring_end: bool = (
			(_flash_end == 1 and i == _chainrings.size() - 1) or (_flash_end == -1 and i == 0)
		)
		if flashing and ring_end:
			color = UiTheme.WARNING
		_draw_tooth(Rect2(x, axle - height / 2.0, CHAINRING_WIDTH, height), color)
		x += CHAINRING_WIDTH + COG_GAP
	_draw_sides(area, x - COG_GAP)
	x += DRIVETRAIN_GAP - COG_GAP
	var largest_cog: int = _cogs[_cogs.size() - 1]
	var cassette_height: float = area.y * 0.8
	var width: float = maxf(
		minf(COG_WIDTH, (area.x - x - COG_GAP * (_cogs.size() - 1)) / _cogs.size()), 1.5
	)
	_cassette.draw_line(
		Vector2(x, axle), Vector2(area.x, axle), Color(UiTheme.MUTED, 0.35), 1.0, true
	)
	# Largest first, as the cassette sits behind the chainrings: easier to the left.
	for i: int in range(_cogs.size() - 1, -1, -1):
		var height: float = cassette_height * float(_cogs[i]) / float(largest_cog)
		var color: Color = UiTheme.ACCENT if i == _cog_index else idle
		var at_end: bool = (
			(_flash_end == 1 and i == 0) or (_flash_end == -1 and i == _cogs.size() - 1)
		)
		if flashing and at_end:
			color = UiTheme.WARNING
		_draw_tooth(Rect2(x, axle - height / 2.0, width, height), color)
		x += width + COG_GAP


## The shifter's dots: the left buttons' under the chainrings, which end at `rings_end` (0
## where the drivetrain is drawn as one cassette, its easy end then the left's), the right's
## under the cassette. Red is not connected, green connected and working, amber connected but
## not working: a padlock where Zwift locks that side, a dot while it is not yet known to work
## (R407).
func _draw_sides(area: Vector2, rings_end: float) -> void:
	if _sides.size() != 2:
		return
	var y: float = area.y + DOT_ROW / 2.0
	var left_x: float = rings_end / 2.0 if rings_end > 0.0 else area.x * 0.25
	var right_x: float = (
		(rings_end + DRIVETRAIN_GAP + area.x) / 2.0 if rings_end > 0.0 else area.x * 0.75
	)
	for pair: Array in [[left_x, _sides[0]], [right_x, _sides[1]]]:
		var x: float = pair[0]
		var code: int = pair[1]
		if code == SIDE_LOCKED:
			_draw_padlock(Vector2(x, y))
		else:
			_cassette.draw_circle(Vector2(x, y), DOT_RADIUS, side_color(code), true, -1.0, true)


## A padlock in the amber of a side connected but not working, as tall as the dots' row.
func _draw_padlock(at: Vector2) -> void:
	var body: Rect2 = Rect2(at.x - 3.5, at.y - 0.5, 7.0, 5.0)
	_cassette.draw_rect(body, UiTheme.WARNING)
	_cassette.draw_arc(Vector2(at.x, at.y - 0.5), 2.2, PI, TAU, 10, UiTheme.WARNING, 1.4, true)


## The colour of a shifter's side by the core's code: red not connected, green working, amber
## connected but not working.
static func side_color(code: int) -> Color:
	if code == SIDE_WORKING:
		return UiTheme.SUCCESS
	if code == SIDE_OFF:
		return UiTheme.DANGER
	return UiTheme.WARNING


## Whether the shifter's left and right buttons work, as drawn: empty without a shifter.
func shifter_sides() -> PackedByteArray:
	return _sides


func _draw_tooth(rect: Rect2, color: Color) -> void:
	_cassette.draw_rect(rect, color)


## One cog a gear, from the largest (easiest) to the smallest (hardest), the gear ridden lit.
func _draw_gears(area: Vector2, axle: float, idle: Color, flashing: bool) -> void:
	var width: float = maxf((area.x - COG_GAP * (_gears - 1)) / _gears, 1.0)
	_cassette.draw_line(
		Vector2(0.0, axle), Vector2(area.x, axle), Color(UiTheme.MUTED, 0.35), 1.0, true
	)
	for i: int in range(_gears):
		var share: float = float(i) / float(maxi(_gears - 1, 1))
		var height: float = area.y * lerpf(1.0, SMALLEST_COG, share)
		var cog: Rect2 = Rect2(i * (width + COG_GAP), axle - height / 2.0, width, height)
		var number: int = i + 1
		var color: Color = idle
		if number == _gear:
			color = UiTheme.ACCENT
		var at_end: bool = (
			(_flash_end == 1 and number == _gears) or (_flash_end == -1 and number == 1)
		)
		if flashing and at_end:
			color = UiTheme.WARNING
		_cassette.draw_rect(cog, color)
