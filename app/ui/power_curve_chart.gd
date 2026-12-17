class_name PowerCurveChart
extends Control
## Best power, or highest heart rate (R418), over the duration of an effort (R62): curves on a
## logarithmic time axis from a second to the longest effort, the first added on top. Pointing at
## it reads every curve off there.

## Durations marked on the time axis, in seconds.
const TICKS: Array[int] = [1, 5, 15, 60, 300, 1200, 3600, 10800]
const FONT_SIZE: int = ChartKit.FONT_SIZE
## Room for the value labels on the left, the duration labels below and the readout above; on the
## right for half a figure under the last duration (`CurveFigures`).
const LEFT: float = 40.0
const RIGHT: float = 36.0
const TOP: float = 22.0
const BOTTOM: float = 20.0

## The values' unit; "W/kg" shows them with one decimal.
var unit: String = "W":
	set(value):
		unit = value
		queue_redraw()

## The value at the foot of the chart.
var base: float = 0.0:
	set(value):
		base = value
		queue_redraw()

## Durations marked with a dot on the first curve, in seconds.
var marked: Array[int] = []

## Per curve: `points` `(duration s, value)`, `color`, `notes` per point for the readout and
## whether it is `dashed`.
var _curves: Array[Dictionary] = []
var _longest: float = 60.0
var _highest: float = 1.0
## The duration under the pointer, in seconds; negative when the pointer is elsewhere.
var _hover_s: float = -1.0
var _touched: bool = false


## "5 s", "20 min", "1 h", or m:ss and h:mm:ss between whole minutes and hours.
static func duration_label(seconds: float) -> String:
	var whole: int = roundi(seconds)
	if whole < 60:
		return TranslationServer.translate("%d s") % whole
	if whole % 3600 == 0:
		return TranslationServer.translate("%d h") % (whole / 3600)
	if whole < 3600 and whole % 60 == 0:
		return TranslationServer.translate("%d min") % (whole / 60)
	return UiTheme.duration(whole)


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_PASS


## Removes all curves.
func clear() -> void:
	_curves.clear()
	_longest = 60.0
	_highest = 1.0
	queue_redraw()


## Adds a curve of `(duration s, value)` points in `color`, beneath those added before; `notes`
## per point follow its value in the readout, e.g. the date of the ride. A `dashed` one is a
## model rather than rides.
func add_curve(
	points: PackedVector2Array,
	color: Color,
	notes: PackedStringArray = PackedStringArray(),
	dashed: bool = false
) -> void:
	if points.is_empty():
		return
	_curves.append({"points": points, "color": color, "notes": notes, "dashed": dashed})
	for point: Vector2 in points:
		_longest = maxf(_longest, point.x)
		_highest = maxf(_highest, point.y)
	queue_redraw()


## Adds the best efforts of `OrqwaApp.power_curves()` as a curve, in W/kg with `per_kg`, each
## noted with the date of its ride.
func add_efforts(efforts: Array, color: Color, per_kg: bool = false) -> void:
	var points: PackedVector2Array = PackedVector2Array()
	var notes: PackedStringArray = PackedStringArray()
	for effort: Dictionary in efforts:
		var duration_s: float = effort["duration_s"]
		var value: float = effort["watts_per_kg"] if per_kg else effort["power"]
		var start: int = effort["start_unix_s"]
		points.append(Vector2(duration_s, value))
		notes.append(UiTheme.date(start).get_slice(",", 0))
	add_curve(points, color, notes)


## The longest duration on the time axis, in seconds.
func longest() -> float:
	return _longest


## Where `seconds` is on the time axis of a chart `width` wide.
func axis_x(seconds: float, width: float) -> float:
	return LEFT + log(maxf(seconds, 1.0)) / log(_longest) * (width - LEFT - RIGHT)


## How wide a chart must be for the marks at `from` and `to` seconds to be `room` apart.
func width_for(from: float, to: float, room: float) -> float:
	return LEFT + RIGHT + room * log(_longest) / log(to / from)


func _gui_input(event: InputEvent) -> void:
	var at: Vector2 = ChartKit.pointed(event)
	if not at.is_finite():
		return
	_touched = ChartKit.is_touch(event)
	var width: float = _plot().size.x
	var share: float = clampf((at.x - LEFT) / maxf(width, 1.0), 0.0, 1.0)
	_hover_s = exp(share * log(_longest))
	queue_redraw()


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT and not _touched:
		_hover_s = -1.0
		queue_redraw()


func _draw() -> void:
	var plot: Rect2 = _plot()
	var font: Font = get_theme_default_font()
	var step: float = _value_step()
	var value: float = base
	while value <= _top_value():
		var y: float = _y(value)
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), ChartKit.grid())
		var text: String = _format(value, false)
		draw_string(
			font,
			Vector2(0.0, y + FONT_SIZE * 0.35),
			text,
			HORIZONTAL_ALIGNMENT_RIGHT,
			LEFT - 6.0,
			FONT_SIZE,
			UiTheme.MUTED
		)
		value += step
	for tick: int in TICKS:
		if tick > _longest:
			break
		var x: float = _x(tick)
		draw_line(Vector2(x, plot.position.y), Vector2(x, plot.end.y), ChartKit.grid())
		var label: String = duration_label(tick)
		var width: float = font.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		draw_string(
			font,
			Vector2(clampf(x - width / 2.0, 0.0, size.x - width), size.y - 4.0),
			label,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			UiTheme.MUTED
		)
	for i: int in range(_curves.size() - 1, -1, -1):
		var curve: Dictionary = _curves[i]
		var points: PackedVector2Array = curve["points"]
		var line: PackedVector2Array = PackedVector2Array()
		for point: Vector2 in points:
			line.append(Vector2(_x(point.x), _y(point.y)))
		var color: Color = curve["color"]
		if line.size() == 1:
			draw_circle(line[0], 3.0, color)
			continue
		if curve["dashed"]:
			for k: int in range(line.size() - 1):
				draw_dashed_line(line[k], line[k + 1], color, 1.5, 5.0, true, true)
			continue
		if i == 0:
			_draw_wash(line, color)
		draw_polyline(line, color, 2.5 if i == 0 else 1.5, true)
		if i == 0:
			for k: int in range(points.size()):
				if roundi(points[k].x) in marked:
					draw_circle(line[k], 6.0, UiTheme.RAISED)
					draw_circle(line[k], 4.0, color)
	if _hover_s > 0.0 and not _curves.is_empty():
		_draw_readout()


## A light wash of `color` from `line` down to the axis, strip by strip.
func _draw_wash(line: PackedVector2Array, color: Color) -> void:
	var bottom: float = _plot().end.y
	var wash: Color = Color(color, 0.1)
	for k: int in range(line.size() - 1):
		var a: Vector2 = line[k]
		var b: Vector2 = line[k + 1]
		draw_primitive(
			PackedVector2Array([a, b, Vector2(b.x, bottom), Vector2(a.x, bottom)]),
			PackedColorArray([wash, wash, wash, wash]),
			PackedVector2Array()
		)


## A line at the pointer's duration and, above the chart, each curve's value there.
func _draw_readout() -> void:
	var x: float = _x(_hover_s)
	var plot: Rect2 = _plot()
	draw_line(Vector2(x, plot.position.y), Vector2(x, plot.end.y), Color(UiTheme.INK, 0.35))
	var parts: Array[Array] = []
	var shown_s: float = -1.0
	for curve: Dictionary in _curves:
		var points: PackedVector2Array = curve["points"]
		var index: int = _nearest(points, _hover_s)
		if index < 0:
			continue
		var point: Vector2 = points[index]
		if shown_s < 0.0:
			shown_s = point.x
		var notes: PackedStringArray = curve["notes"]
		var text: String = _format(point.y, true)
		if index < notes.size() and not notes[index].is_empty():
			text += "  ·  " + notes[index]
		parts.append([text, curve["color"]])
	if parts.is_empty():
		return
	parts.push_front([duration_label(shown_s), Color.TRANSPARENT])
	ChartKit.draw_readout(self, plot.position.x, parts)


## The point of `points` nearest `seconds` on the logarithmic axis, if it is not far beyond
## either end of the curve; -1 otherwise.
func _nearest(points: PackedVector2Array, seconds: float) -> int:
	var best: int = -1
	var distance: float = INF
	for i: int in range(points.size()):
		var gap: float = absf(log(points[i].x) - log(seconds))
		if gap < distance:
			distance = gap
			best = i
	if best >= 0 and (seconds > points[best].x * 1.5 or seconds < points[best].x / 1.5):
		return -1
	return best


func _format(value: float, with_unit: bool) -> String:
	var number: String = "%.1f" % value if unit == "W/kg" else "%d" % roundi(value)
	return "%s %s" % [number, unit] if with_unit else number


func _plot() -> Rect2:
	return Rect2(LEFT, TOP, size.x - LEFT - RIGHT, size.y - TOP - BOTTOM)


func _x(seconds: float) -> float:
	return axis_x(seconds, size.x)


func _y(value: float) -> float:
	var plot: Rect2 = _plot()
	var share: float = (value - base) / maxf(_top_value() - base, 0.001)
	return plot.end.y - maxf(share, 0.0) * plot.size.y


## The top of the value axis: some room above the highest value, on a grid line.
func _top_value() -> float:
	var step: float = _value_step()
	return base + ceilf((_highest - base) * 1.08 / step) * step


## A round step between grid lines giving about four of them.
func _value_step() -> float:
	return ChartKit.value_step(_highest - base)
