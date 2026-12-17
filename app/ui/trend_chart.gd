class_name TrendChart
extends Control
## Values over the weeks or months of a period (R65): lines, such as the best 1, 5 and 20
## minutes and the FTP, and dots, such as FTP tests. Hovering reads a week or month off.

const FONT_SIZE: int = ChartKit.FONT_SIZE
const LEFT: float = 44.0
const RIGHT: float = 10.0
const TOP: float = 22.0
const BOTTOM: float = 20.0

## The values' unit; "W/kg" and "%" show them with one decimal, "W/bpm" with two.
var unit: String = "W"

## Whether values may be negative; there is none where one is NaN, then, and zero is drawn.
var signed_values: bool = false

## The start of each week or month (Unix seconds) and whether they are months.
var _starts: PackedInt64Array = PackedInt64Array()
var _monthly: bool = false
## Per series: `values` (negative where there is none), `color`, `name`, `dashed`, `dots`.
var _series: Array[Dictionary] = []
## The week or month under the pointer; -1 when the pointer is elsewhere.
var _hover: int = -1
var _touched: bool = false


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_PASS


## Clears the chart for the weeks or months starting at `starts`.
func set_periods(starts: PackedInt64Array, monthly: bool) -> void:
	_starts = starts
	_monthly = monthly
	_series.clear()
	_hover = -1
	queue_redraw()


## A series of one value per week or month (none where `_is_missing()`), named `name` in
## the readout: a line, dashed if asked, or with `dots` single marks.
func add_series(
	values: PackedFloat64Array, color: Color, series_name: String, dashed: bool, dots: bool
) -> void:
	_series.append(
		{"values": values, "color": color, "name": series_name, "dashed": dashed, "dots": dots}
	)
	queue_redraw()


func _gui_input(event: InputEvent) -> void:
	var at: Vector2 = ChartKit.pointed(event)
	if not at.is_finite() or _starts.is_empty():
		return
	_touched = ChartKit.is_touch(event)
	var share: float = clampf((at.x - LEFT) / maxf(_plot().size.x, 1.0), 0.0, 0.999)
	_hover = int(share * _starts.size())
	queue_redraw()


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT and not _touched:
		_hover = -1
		queue_redraw()


func _draw() -> void:
	var span: Vector2 = _value_range()
	if _starts.is_empty() or span == Vector2.ZERO:
		return
	var font: Font = get_theme_default_font()
	var plot: Rect2 = _plot()
	for share: float in [0.0, 0.5, 1.0]:
		var value: float = lerpf(span.x, span.y, share)
		var y: float = _y(value, span)
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), ChartKit.grid())
		draw_string(
			font,
			Vector2(0.0, y + FONT_SIZE * 0.35),
			_format(value, false),
			HORIZONTAL_ALIGNMENT_RIGHT,
			LEFT - 6.0,
			FONT_SIZE,
			UiTheme.MUTED
		)
	if signed_values:
		var zero: float = _y(0.0, span)
		draw_line(
			Vector2(plot.position.x, zero), Vector2(plot.end.x, zero), Color(UiTheme.INK, 0.35)
		)
	for series: Dictionary in _series:
		_draw_series(series, span)
	_draw_periods(font)
	if _hover >= 0 and _hover < _starts.size():
		_draw_readout(plot)


func _draw_series(series: Dictionary, span: Vector2) -> void:
	var values: PackedFloat64Array = series["values"]
	var color: Color = series["color"]
	var dashed: bool = series["dashed"]
	var dots: bool = series["dots"]
	var previous: Vector2 = Vector2(-1.0, -1.0)
	for i: int in range(mini(values.size(), _starts.size())):
		if _is_missing(values[i]):
			previous = Vector2(-1.0, -1.0)
			continue
		var point: Vector2 = Vector2(_x(i), _y(values[i], span))
		if dots:
			draw_circle(point, 4.5, color)
			continue
		if previous.x >= 0.0:
			if dashed:
				draw_dashed_line(previous, point, color, 1.5, 6.0)
			else:
				draw_line(previous, point, color, 2.0, true)
		draw_circle(point, 2.5, color)
		previous = point


## Labels under the chart, evenly spread, as many as fit side by side: months by name, weeks by
## their days.
func _draw_periods(font: Font) -> void:
	var count: int = _starts.size()
	var widest: float = 0.0
	for i: int in range(count):
		var text: String = _period_name(i, false)
		widest = maxf(
			widest, font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		)
	for i: int in ChartKit.label_indices(count, _plot().size.x, widest):
		var text: String = _period_name(i, false)
		var width: float = font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		var x: float = clampf(_x(i) - width / 2.0, 0.0, size.x - width)
		draw_string(
			font,
			Vector2(x, size.y - 4.0),
			text,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			UiTheme.MUTED
		)


## A line at the hovered week or month and, above the chart, each series' value there.
func _draw_readout(plot: Rect2) -> void:
	var x: float = _x(_hover)
	draw_line(Vector2(x, plot.position.y), Vector2(x, plot.end.y), Color(UiTheme.INK, 0.35))
	var parts: Array[Array] = [[_period_name(_hover, true), Color.TRANSPARENT]]
	for series: Dictionary in _series:
		var values: PackedFloat64Array = series["values"]
		if _hover < values.size() and not _is_missing(values[_hover]):
			var series_name: String = series["name"]
			parts.append(["%s %s" % [series_name, _format(values[_hover], true)], series["color"]])
	ChartKit.draw_readout(self, plot.position.x, parts)


## A month as "Oct" ("Oct 2026" in full), a week as "19–25 Oct".
func _period_name(index: int, full: bool) -> String:
	if not _monthly:
		return FitnessChart.week_dates(_starts[index])
	var parts: PackedStringArray = UiTheme.date(_starts[index]).get_slice(",", 0).split(" ")
	if parts.size() < 4:
		return ""
	return "%s %s" % [parts[2], parts[3]] if full else parts[2]


func _is_missing(value: float) -> bool:
	return is_nan(value) or (value < 0.0 and not signed_values)


func _format(value: float, with_unit: bool) -> String:
	var number: String = "%d" % roundi(value)
	if unit in ["W/kg", "%"]:
		number = "%.1f" % value
	elif unit == "W/bpm":
		number = "%.2f" % value
	return "%s %s" % [number, unit] if with_unit else number


## The values' range on the chart, with some room around them; zero without values.
func _value_range() -> Vector2:
	var low: float = INF
	var high: float = -INF
	for series: Dictionary in _series:
		var values: PackedFloat64Array = series["values"]
		for value: float in values:
			if not _is_missing(value):
				low = minf(low, value)
				high = maxf(high, value)
	if high < low:
		return Vector2.ZERO
	var margin: float = maxf((high - low) * 0.15, maxf(absf(low), absf(high)) * 0.05)
	if signed_values:
		# Around zero, which the drift is read against.
		return Vector2(minf(low - margin, -1.0), maxf(high + margin, 1.0))
	return Vector2(maxf(low - margin, 0.0), high + margin)


func _plot() -> Rect2:
	return Rect2(LEFT, TOP, size.x - LEFT - RIGHT, size.y - TOP - BOTTOM)


func _x(index: int) -> float:
	var plot: Rect2 = _plot()
	return plot.position.x + (index + 0.5) * plot.size.x / maxf(_starts.size(), 1.0)


func _y(value: float, span: Vector2) -> float:
	var plot: Rect2 = _plot()
	var share: float = (value - span.x) / maxf(span.y - span.x, 1e-6)
	return plot.end.y - clampf(share, 0.0, 1.0) * plot.size.y
