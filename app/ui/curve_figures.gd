class_name CurveFigures
extends Control
## The power at the durations riders compare, each figure centred under its mark on the time
## axis of the power curve above (R411). Both are as wide as the column they share. The text is
## drawn rather than laid out in labels: its size depends on the width, and labels resized while
## they are laid out ask to be laid out again.

const SIZES: Array[int] = [14, 13]
## The least room between two figures.
const GAP: float = 10.0
const LINE: float = 1.4

var _chart: PowerCurveChart
## `[seconds, value, compared value]` each, shortest first; the compared one empty if the same.
var _figures: Array[Array] = []
## Whether any figure has a compared value, which takes a second line.
var _compares: bool = false


func _init(chart: PowerCurveChart) -> void:
	_chart = chart
	mouse_filter = Control.MOUSE_FILTER_IGNORE


## Shows `figures`, `[seconds, value, compared value]` each, shortest first. A compared value is
## only shown where it differs. Durations beyond the chart's axis have no mark to stand under and
## are left out.
func set_figures(figures: Array[Array]) -> void:
	_figures = []
	_compares = false
	for figure: Array in figures:
		var seconds: float = figure[0]
		if seconds > _chart.longest():
			continue
		var value: String = figure[1]
		var compared: String = figure[2]
		if compared == value:
			compared = ""
		_compares = _compares or not compared.is_empty()
		_figures.append([seconds, value, compared])
	update_minimum_size()
	queue_redraw()


## Where each figure stands at the present width: `x` its left edge and `y` its width.
func spans() -> PackedVector2Array:
	return _spans(_text_size())


func _get_minimum_size() -> Vector2:
	# Never narrower than the smallest text needs to stand clear.
	var widths: PackedFloat64Array = PackedFloat64Array()
	for figure: Array in _figures:
		widths.append(_width(figure, SIZES[-1]))
	var least: float = 0.0
	for i: int in range(_figures.size() - 1):
		var from: float = _figures[i][0]
		var to: float = _figures[i + 1][0]
		# A pixel more, as layouts round.
		var room: float = (widths[i] + widths[i + 1]) / 2.0 + GAP + 1.0
		least = maxf(least, _chart.width_for(from, to, room))
	return Vector2(ceilf(least), SIZES[0] * LINE * (2.0 if _compares else 1.0))


func _draw() -> void:
	var text_size: int = _text_size()
	var placed: PackedVector2Array = _spans(text_size)
	for i: int in range(_figures.size()):
		var value: String = _figures[i][1]
		var compared: String = _figures[i][2]
		var baseline: float = SIZES[0] * 1.1
		_draw_centred(value, placed[i], baseline, text_size, UiTheme.TEXT)
		baseline += SIZES[0] * LINE
		_draw_centred(compared, placed[i], baseline, text_size, UiTheme.MUTED)


func _draw_centred(
	text: String, span: Vector2, baseline: float, text_size: int, color: Color
) -> void:
	var font: Font = get_theme_default_font()
	var width: float = font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, text_size).x
	var left: float = span.x + (span.y - width) / 2.0
	draw_string(
		font, Vector2(left, baseline), text, HORIZONTAL_ALIGNMENT_LEFT, -1, text_size, color
	)


## The largest text at which no figure runs into the next.
func _text_size() -> int:
	for text_size: int in SIZES:
		var end: float = -INF
		var clear: bool = true
		for span: Vector2 in _spans(text_size):
			clear = clear and span.x >= end + GAP
			end = span.x + span.y
		if clear:
			return text_size
	return SIZES[-1]


func _spans(text_size: int) -> PackedVector2Array:
	var placed: PackedVector2Array = PackedVector2Array()
	for figure: Array in _figures:
		var seconds: float = figure[0]
		var width: float = _width(figure, text_size)
		placed.append(Vector2(_chart.axis_x(seconds, size.x) - width / 2.0, width))
	return placed


## The width of the wider of a figure's two lines.
func _width(figure: Array, text_size: int) -> float:
	var font: Font = get_theme_default_font()
	var value: String = figure[1]
	var compared: String = figure[2]
	return maxf(
		font.get_string_size(value, HORIZONTAL_ALIGNMENT_LEFT, -1, text_size).x,
		font.get_string_size(compared, HORIZONTAL_ALIGNMENT_LEFT, -1, text_size).x
	)
