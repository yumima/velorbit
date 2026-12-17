class_name ReserveChart
extends Control
## The anaerobic reserve (W′) a rider had left along a ride (R417), in percent of the full one,
## with the ride's hard efforts shaded behind it. Pointing at it reads a moment off.

const FONT_SIZE: int = ChartKit.FONT_SIZE
const LEFT: float = 44.0
const RIGHT: float = 10.0
const TOP: float = 22.0
const BOTTOM: float = 20.0
## Steps of the time axis, in seconds.
const STEPS: Array[int] = [60, 300, 600, 900, 1800, 3600, 7200, 14400]

## `(elapsed s, kJ)` points, the full reserve and the efforts, as `OrqwaApp.ride_detail()` gives
## them in `effort`.
var _balance: PackedVector2Array = PackedVector2Array()
var _full: float = 1.0
var _intervals: Array[Dictionary] = []
var _duration: float = 1.0
## The point under the pointer; -1 when the pointer is elsewhere.
var _hover: int = -1
var _touched: bool = false


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_PASS


func set_effort(effort: Dictionary) -> void:
	_balance = effort["balance_kj"]
	_full = effort["w_prime_kj"]
	var intervals: Array = effort["intervals"]
	_intervals.assign(intervals)
	_duration = maxf(_balance[_balance.size() - 1].x, 1.0)
	_hover = -1
	queue_redraw()


func _gui_input(event: InputEvent) -> void:
	var at: Vector2 = ChartKit.pointed(event)
	if not at.is_finite() or _balance.is_empty():
		return
	_touched = ChartKit.is_touch(event)
	var share: float = clampf((at.x - LEFT) / maxf(_plot().size.x, 1.0), 0.0, 1.0)
	_hover = 0
	for i: int in range(_balance.size()):
		if absf(_balance[i].x - share * _duration) < absf(_balance[_hover].x - share * _duration):
			_hover = i
	queue_redraw()


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT and not _touched:
		_hover = -1
		queue_redraw()


func _draw() -> void:
	if _balance.size() < 2:
		return
	var font: Font = get_theme_default_font()
	var plot: Rect2 = _plot()
	for interval: Dictionary in _intervals:
		var start: float = interval["start_s"]
		var lasted: float = interval["duration_s"]
		var left: float = _x(start)
		var band: Rect2 = Rect2(
			left, plot.position.y, maxf(_x(start + lasted) - left, 2.0), plot.size.y
		)
		draw_rect(band, Color(ChartKit.amber(), 0.28))
	for share: float in [0.0, 0.5, 1.0]:
		var y: float = plot.end.y - share * plot.size.y
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), ChartKit.grid())
		draw_string(
			font,
			Vector2(0.0, y + FONT_SIZE * 0.35),
			"%d %%" % roundi(share * 100.0),
			HORIZONTAL_ALIGNMENT_RIGHT,
			LEFT - 6.0,
			FONT_SIZE,
			UiTheme.MUTED
		)
	_draw_times(font)
	var line: PackedVector2Array = PackedVector2Array()
	for point: Vector2 in _balance:
		line.append(Vector2(_x(point.x), plot.end.y - _share(point.y) * plot.size.y))
	draw_polyline(line, ChartKit.blue(), 2.0, true)
	if _hover >= 0 and _hover < _balance.size():
		var x: float = line[_hover].x
		draw_line(Vector2(x, plot.position.y), Vector2(x, plot.end.y), Color(UiTheme.INK, 0.35))
		draw_circle(line[_hover], 4.0, ChartKit.blue())
		var left_kj: float = maxf(_balance[_hover].y, 0.0)
		var text: String = (
			"%d %%  ·  %.1f kJ" % [roundi(_share(_balance[_hover].y) * 100.0), left_kj]
		)
		var parts: Array[Array] = [
			[UiTheme.duration(_balance[_hover].x), Color.TRANSPARENT], [text, ChartKit.blue()]
		]
		ChartKit.draw_readout(self, LEFT, parts)


## The time along the ride, at about six round steps.
func _draw_times(font: Font) -> void:
	var step: int = STEPS[STEPS.size() - 1]
	for candidate: int in STEPS:
		if _duration / candidate <= 7.0:
			step = candidate
			break
	var at: int = 0
	while at <= _duration:
		var text: String = UiTheme.duration(at)
		var width: float = font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		draw_string(
			font,
			Vector2(clampf(_x(at) - width / 2.0, 0.0, size.x - width), size.y - 4.0),
			text,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			UiTheme.MUTED
		)
		at += step


## `left_kj` of the full reserve; a rider beyond the model is empty, not below.
func _share(left_kj: float) -> float:
	return clampf(left_kj / maxf(_full, 0.001), 0.0, 1.0)


func _x(seconds: float) -> float:
	return LEFT + minf(seconds / _duration, 1.0) * _plot().size.x


func _plot() -> Rect2:
	return Rect2(LEFT, TOP, size.x - LEFT - RIGHT, size.y - TOP - BOTTOM)
