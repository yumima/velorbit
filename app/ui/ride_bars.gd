class_name RideBars
extends Control
## What each ride took (R415): its average power as a bar and its normalized power as a dot over
## it, with the FTP of the time dashed across. A dot close to its bar is a steady ride, one near
## the FTP a hard one.

## The ride pointed at or tapped. It stays chosen, so its figures can be read in peace.
signal pointed(index: int)

const FONT_SIZE: int = ChartKit.FONT_SIZE
const LEFT: float = 40.0
const RIGHT: float = 10.0
const TOP: float = 10.0
const BOTTOM: float = 20.0
## The widest a bar gets, however few rides there are.
const BAR: float = 40.0

## "W" or "W/kg", which is written with a decimal.
var unit: String = "W"

## The rides as `OrqwaApp.ride_powers()` gives them, oldest first.
var _rides: Array[Dictionary] = []
var _hover: int = -1


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_PASS


func set_rides(rides: Array[Dictionary]) -> void:
	_rides = rides
	_hover = -1
	queue_redraw()


func _gui_input(event: InputEvent) -> void:
	var mouse: InputEventMouse = event as InputEventMouse
	if mouse == null or _rides.is_empty():
		return
	# A tap on a touch screen is a press without any motion before it.
	var button: InputEventMouseButton = event as InputEventMouseButton
	if button != null and not (button.pressed and button.button_index == MOUSE_BUTTON_LEFT):
		return
	var share: float = clampf((mouse.position.x - LEFT) / maxf(_plot().size.x, 1.0), 0.0, 0.999)
	_point(int(share * _rides.size()))


func _point(index: int) -> void:
	if index == _hover:
		return
	_hover = index
	pointed.emit(index)
	queue_redraw()


func _draw() -> void:
	if _rides.is_empty():
		return
	var font: Font = get_theme_default_font()
	var plot: Rect2 = _plot()
	var highest: float = 0.0
	for ride: Dictionary in _rides:
		for key: String in ["average", "normalized", "ftp"]:
			if ride[key] != null:
				var value: float = ride[key]
				highest = maxf(highest, value)
	var value_step: float = ChartKit.value_step(highest)
	var top: float = ceilf(highest * 1.05 / value_step) * value_step
	for line: int in range(roundi(top / value_step) + 1):
		var value: float = line * value_step
		var y: float = plot.end.y - value / top * plot.size.y
		draw_line(Vector2(plot.position.x, y), Vector2(plot.end.x, y), ChartKit.grid())
		draw_string(
			font,
			Vector2(0.0, y + FONT_SIZE * 0.35),
			"%.1f" % value if unit == "W/kg" else "%d" % roundi(value),
			HORIZONTAL_ALIGNMENT_RIGHT,
			LEFT - 6.0,
			FONT_SIZE,
			UiTheme.MUTED
		)
	var step: float = plot.size.x / _rides.size()
	var width: float = minf(step * 0.7, BAR)
	for i: int in range(_rides.size()):
		var average: float = _rides[i]["average"]
		var height: float = average / top * plot.size.y
		var color: Color = ChartKit.blue()
		if _hover >= 0 and i != _hover:
			color.a = 0.45
		draw_rect(Rect2(_x(i) - width / 2.0, plot.end.y - height, width, height), color)
	_draw_ftp(plot, step, top)
	var dot: float = clampf(step * 0.3, 1.5, 5.0)
	var ring: float = clampf(step * 0.1, 0.5, 2.0)
	var dots: PackedVector2Array = PackedVector2Array()
	for i: int in range(_rides.size()):
		var normalized: float = _rides[i]["normalized"]
		dots.append(Vector2(_x(i), plot.end.y - normalized / top * plot.size.y))
	# All rings first: with many rides, one would cover the dot beside it.
	for at: Vector2 in dots:
		draw_circle(at, dot + ring, UiTheme.RAISED)
	for at: Vector2 in dots:
		draw_circle(at, dot, ChartKit.crimson())
	_draw_dates(font, plot)


## The FTP each ride was saved with, a step where it changed. Rides of the same FTP share one line,
## which keeps its dashes even.
func _draw_ftp(plot: Rect2, step: float, top: float) -> void:
	var first: int = 0
	var previous: float = -1.0
	for i: int in range(1, _rides.size() + 1):
		if i < _rides.size() and _rides[i]["ftp"] == _rides[first]["ftp"]:
			continue
		var y: float = -1.0
		if _rides[first]["ftp"] != null:
			var ftp: float = _rides[first]["ftp"]
			# On a whole pixel, or some lines look thinner than others.
			y = roundf(plot.end.y - ftp / top * plot.size.y)
			var left: float = plot.position.x + first * step
			var right: float = plot.position.x + i * step
			if previous >= 0.0:
				draw_line(Vector2(left, previous), Vector2(left, y), UiTheme.MUTED, 2.0)
			draw_dashed_line(Vector2(left, y), Vector2(right, y), UiTheme.MUTED, 2.0, 6.0)
		previous = y
		first = i


func _draw_dates(font: Font, plot: Rect2) -> void:
	var texts: PackedStringArray = PackedStringArray()
	var widest: float = 0.0
	for ride: Dictionary in _rides:
		var start: int = ride["start_unix_s"]
		var text: String = FitnessChart.short_date(start)
		texts.append(text)
		widest = maxf(
			widest, font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		)
	for i: int in ChartKit.label_indices(_rides.size(), plot.size.x, widest):
		var wide: float = font.get_string_size(texts[i], HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		draw_string(
			font,
			Vector2(clampf(_x(i) - wide / 2.0, 0.0, size.x - wide), size.y - 4.0),
			texts[i],
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			UiTheme.MUTED
		)


## The middle of ride `index`.
func _x(index: int) -> float:
	var plot: Rect2 = _plot()
	return plot.position.x + (index + 0.5) * plot.size.x / _rides.size()


func _plot() -> Rect2:
	return Rect2(LEFT, TOP, size.x - LEFT - RIGHT, size.y - TOP - BOTTOM)
