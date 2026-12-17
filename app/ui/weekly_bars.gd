class_name WeeklyBars
extends Control
## The weeks of a period as bars (R64): one value a week, or several stacked in their colours,
## such as the time in each zone. Hovering reads a week off.

const FONT_SIZE: int = ChartKit.FONT_SIZE
const LEFT: float = 52.0
const RIGHT: float = 10.0
const TOP: float = 22.0
const BOTTOM: float = 20.0
## The widest a bar gets, however few weeks there are.
const BAR: float = 40.0

## Per week: the start of its Monday (Unix seconds) and its stacked values.
var _starts: PackedInt64Array = PackedInt64Array()
var _stacks: Array[PackedFloat64Array] = []
var _colors: Array[Color] = []
## Names of the stacked parts for the readout, e.g. "Z2"; empty for one value a week.
var _names: PackedStringArray = PackedStringArray()
## Turns a value into text for the axis and the readout.
var _format: Callable = func(value: float) -> String: return "%d" % roundi(value)
## The week under the pointer; -1 when the pointer is elsewhere.
var _hover: int = -1
var _touched: bool = false


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_PASS


## Bars for the weeks starting at `starts`, each the `stacks` of that week drawn bottom up in
## `colors`, the parts named `names` in the readout; `format` writes a value.
func set_weeks(
	starts: PackedInt64Array,
	stacks: Array[PackedFloat64Array],
	colors: Array[Color],
	names: PackedStringArray,
	format: Callable
) -> void:
	_starts = starts
	_stacks = stacks
	_colors = colors
	_names = names
	_format = format
	_hover = -1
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
	if _starts.is_empty():
		return
	var font: Font = get_theme_default_font()
	var plot: Rect2 = _plot()
	var top: float = 0.0
	for stack: PackedFloat64Array in _stacks:
		top = maxf(top, _total(stack))
	if top <= 0.0:
		top = 1.0
	for share: float in [0.0, 0.5, 1.0]:
		var y: float = plot.end.y - share * plot.size.y
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), ChartKit.grid())
		var text: String = _format.call(top * share)
		draw_string(
			font,
			Vector2(0.0, y + FONT_SIZE * 0.35),
			text,
			HORIZONTAL_ALIGNMENT_RIGHT,
			LEFT - 6.0,
			FONT_SIZE,
			UiTheme.MUTED
		)
	var step: float = plot.size.x / _starts.size()
	var width: float = minf(step - clampf(step * 0.25, 1.0, 10.0), BAR)
	for i: int in range(_starts.size()):
		var bottom: float = plot.end.y
		var stack: PackedFloat64Array = _stacks[i]
		for part: int in range(stack.size()):
			var height: float = stack[part] / top * plot.size.y
			if height <= 0.0:
				continue
			var color: Color = _colors[part % _colors.size()]
			if _hover >= 0 and i != _hover:
				color.a *= 0.55
			# A thin gap sets stacked parts apart where the part is tall enough to show one.
			var drawn: float = height - 1.5 if height > 4.0 and part > 0 else height
			var left: float = plot.position.x + (i + 0.5) * step - width / 2.0
			draw_rect(Rect2(left, bottom - height, width, drawn), color)
			bottom -= height
	_draw_dates(font, plot, step)
	if _hover >= 0 and _hover < _starts.size():
		_draw_readout(plot)


## The weeks' dates under the chart, evenly spread, as many as fit side by side.
func _draw_dates(font: Font, plot: Rect2, step: float) -> void:
	var count: int = _starts.size()
	var widest: float = 0.0
	for i: int in range(count):
		var text: String = FitnessChart.week_dates(_starts[i])
		widest = maxf(
			widest, font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		)
	for i: int in ChartKit.label_indices(count, plot.size.x, widest):
		var text: String = FitnessChart.week_dates(_starts[i])
		var width: float = font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		var x: float = clampf(plot.position.x + (i + 0.5) * step - width / 2.0, 0.0, size.x - width)
		draw_string(
			font,
			Vector2(x, size.y - 4.0),
			text,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			UiTheme.MUTED
		)


## Above the chart: the week, its total and, for stacked parts, each part.
func _draw_readout(plot: Rect2) -> void:
	var stack: PackedFloat64Array = _stacks[_hover]
	var total: String = _format.call(_total(stack))
	var parts: Array[Array] = [
		[FitnessChart.week_dates(_starts[_hover]), Color.TRANSPARENT],
		[total, Color.TRANSPARENT],
	]
	if not _names.is_empty():
		for part: int in range(mini(stack.size(), _names.size())):
			if stack[part] > 0.0:
				var value: String = _format.call(stack[part])
				parts.append(["%s %s" % [_names[part], value], _colors[part % _colors.size()]])
	ChartKit.draw_readout(self, plot.position.x, parts)


func _plot() -> Rect2:
	return Rect2(LEFT, TOP, size.x - LEFT - RIGHT, size.y - TOP - BOTTOM)


static func _total(stack: PackedFloat64Array) -> float:
	var total: float = 0.0
	for value: float in stack:
		total += value
	return total
