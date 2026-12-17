class_name CadenceChart
extends Control
## How long the rider pedalled at each cadence and power (R418): a cell per step of both, the
## stronger its colour the longer, with the FTP dashed across. Pointing at a cell reads it.

const FONT_SIZE: int = ChartKit.FONT_SIZE
const LEFT: float = 40.0
const RIGHT: float = 10.0
const TOP: float = 22.0
const BOTTOM: float = 20.0
## The faintest cell: there, but barely.
const FAINTEST: float = 0.12
## Rows and columns drawn at least, so few cells do not grow into blocks.
const FEWEST: int = 12

## As `OrqwaApp.cadence_use()` gives them.
var _cadence: PackedInt64Array = PackedInt64Array()
var _power: PackedInt64Array = PackedInt64Array()
var _seconds: PackedFloat64Array = PackedFloat64Array()
var _cadence_step: int = 5
var _power_step: int = 20
var _ftp: float = 0.0
var _longest: float = 0.0
## The first column's cadence, and how many columns and rows there are.
var _first: int = 0
var _columns: int = FEWEST
var _rows: int = FEWEST
## The cell pointed at; none if negative.
var _hover: Vector2i = Vector2i(-1, -1)
var _touched: bool = false


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_PASS


func set_use(use: Dictionary) -> void:
	_cadence = use["cadence"]
	_power = use["power"]
	_seconds = use["seconds"]
	_cadence_step = use["cadence_step"]
	_power_step = use["power_step"]
	_ftp = use["ftp"]
	_hover = Vector2i(-1, -1)
	_longest = 0.0
	var last: int = 0
	var highest: int = 0
	_first = 0 if _cadence.is_empty() else _cadence[0]
	for i: int in range(_cadence.size()):
		_first = mini(_first, _cadence[i])
		last = maxi(last, _cadence[i])
		highest = maxi(highest, _power[i])
		_longest = maxf(_longest, _seconds[i])
	_columns = (last - _first) / _cadence_step + 1
	if _columns < FEWEST:
		# A rider of one cadence stays in the middle.
		_first = maxi(_first - (FEWEST - _columns) / 2 * _cadence_step, 0)
		_columns = FEWEST
	_rows = maxi(highest / _power_step + 1, FEWEST)
	queue_redraw()


func _gui_input(event: InputEvent) -> void:
	var at: Vector2 = ChartKit.pointed(event)
	if not at.is_finite():
		return
	_touched = ChartKit.is_touch(event)
	var plot: Rect2 = _plot()
	var share: Vector2 = (at - plot.position) / plot.size.max(Vector2.ONE)
	_hover = Vector2i(-1, -1)
	if Rect2(0.0, 0.0, 1.0, 1.0).has_point(share):
		_hover = Vector2i(int(share.x * _columns), int((1.0 - share.y) * _rows))
	queue_redraw()


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT and not _touched:
		_hover = Vector2i(-1, -1)
		queue_redraw()


func _draw() -> void:
	if _cadence.is_empty():
		return
	var font: Font = get_theme_default_font()
	var plot: Rect2 = _plot()
	var cell: Vector2 = plot.size / Vector2(_columns, _rows)
	_draw_axes(font, plot, cell)
	for i: int in range(_cadence.size()):
		var column: int = (_cadence[i] - _first) / _cadence_step
		var row: int = _power[i] / _power_step
		# By the root of the time, or an hour at one cadence would leave all else blank.
		var strength: float = lerpf(FAINTEST, 1.0, sqrt(_seconds[i] / _longest))
		var corner: Vector2 = Vector2(
			plot.position.x + column * cell.x, plot.end.y - (row + 1) * cell.y
		)
		var box: Rect2 = Rect2(corner, cell).grow(-0.5)
		draw_rect(box, Color(ChartKit.blue(), strength))
		if _hover == Vector2i(column, row):
			draw_rect(box, UiTheme.TEXT, false, 2.0)
			_draw_readout(i)
	var height: float = _rows * _power_step
	if _ftp > 0.0 and _ftp < height:
		var y: float = roundf(plot.end.y - _ftp / height * plot.size.y)
		draw_dashed_line(
			Vector2(plot.position.x, y), Vector2(plot.end.x, y), UiTheme.TEXT, 2.0, 6.0
		)


func _draw_axes(font: Font, plot: Rect2, cell: Vector2) -> void:
	var height: float = _rows * _power_step
	var step: float = ChartKit.value_step(height)
	var value: float = 0.0
	while value <= height:
		var y: float = plot.end.y - value / height * plot.size.y
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), ChartKit.grid())
		draw_string(
			font,
			Vector2(0.0, y + FONT_SIZE * 0.35),
			"%d" % roundi(value),
			HORIZONTAL_ALIGNMENT_RIGHT,
			LEFT - 6.0,
			FONT_SIZE,
			UiTheme.MUTED
		)
		value += step
	for column: int in range(_columns + 1):
		var cadence: int = _first + column * _cadence_step
		if cadence % 20 != 0:
			continue
		var text: String = "%d" % cadence
		var width: float = font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		var x: float = plot.position.x + column * cell.x
		draw_string(
			font,
			Vector2(clampf(x - width / 2.0, 0.0, size.x - width), size.y - 4.0),
			text,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			UiTheme.MUTED
		)


func _draw_readout(index: int) -> void:
	var cadence: int = _cadence[index]
	var power: int = _power[index]
	var parts: Array[Array] = [
		["%d–%d rpm" % [cadence, cadence + _cadence_step - 1], Color.TRANSPARENT],
		["%d–%d W" % [power, power + _power_step - 1], Color.TRANSPARENT],
		[UiTheme.duration(_seconds[index]), ChartKit.blue()],
	]
	ChartKit.draw_readout(self, LEFT, parts)


func _plot() -> Rect2:
	return Rect2(LEFT, TOP, size.x - LEFT - RIGHT, size.y - TOP - BOTTOM)
