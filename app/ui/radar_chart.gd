class_name RadarChart
extends Control
## The power profile (R414): one spoke per duration, how strong the rider is over it against a
## typical keen rider. The dashed shape is that rider, the filled one the period's best and the
## thin one the rider's best of all rides. Its shape shows strengths and weaknesses: round is
## even, a corner further out is a strength.

const FONT_SIZE: int = 13
## Room around the rim for the labels.
const MARGIN: float = 62.0
## Rings are this far apart, as shares of the typical rider.
const RING: float = 0.25

## Per spoke: `label`, `share` and `best_share` of the typical rider (1 is as strong, negative
## without a ride) and `value` (text under the share).
var _spokes: Array[Dictionary] = []


## Shows `spokes`, clockwise from the top.
func set_spokes(spokes: Array[Dictionary]) -> void:
	_spokes = spokes
	queue_redraw()


## The share at the rim: the typical rider's, or further out for a rider beyond that.
func rim() -> float:
	var furthest: float = 1.0
	for spoke: Dictionary in _spokes:
		var share: float = spoke["share"]
		var best: float = spoke["best_share"]
		furthest = maxf(furthest, maxf(share, best))
	return ceilf(furthest / RING - 0.001) * RING


func _draw() -> void:
	var count: int = _spokes.size()
	if count < 3:
		return
	var center: Vector2 = size / 2.0
	var radius: float = maxf(minf(size.x, size.y) / 2.0 - MARGIN, 10.0)
	var rim_share: float = rim()
	for ring: int in range(1, roundi(rim_share / RING) + 1):
		draw_polyline(_even(center, radius * ring * RING / rim_share), ChartKit.grid(), 1.0, true)
	for i: int in range(count):
		draw_line(center, center + _direction(i, count) * radius, ChartKit.grid())
	var period: PackedVector2Array = _shape("share", center, radius / rim_share)
	var fill: Color = Color(ChartKit.blue(), 0.22)
	# A fan of triangles from the centre: a share of zero would break a triangulated polygon.
	for i: int in range(count):
		draw_primitive(
			PackedVector2Array([center, period[i], period[i + 1]]),
			PackedColorArray([fill, fill, fill]),
			PackedVector2Array()
		)
	var typical: PackedVector2Array = _even(center, radius / rim_share)
	for i: int in range(count):
		draw_dashed_line(typical[i], typical[i + 1], UiTheme.TEXT, 1.5, 5.0, true, true)
	var best: PackedVector2Array = _shape("best_share", center, radius / rim_share)
	if best != period:
		draw_polyline(best, UiTheme.MUTED, 1.5, true)
	draw_polyline(period, ChartKit.blue(), 2.5, true)
	for i: int in range(count):
		var share: float = _spokes[i]["share"]
		if share >= 0.0:
			draw_circle(period[i], 4.0, ChartKit.blue())
	for i: int in range(count):
		_draw_label(center + _direction(i, count) * (radius + 12.0), i, count)


## The closed shape `distance` from the centre on every spoke.
func _even(center: Vector2, distance: float) -> PackedVector2Array:
	var corners: PackedVector2Array = PackedVector2Array()
	for i: int in range(_spokes.size() + 1):
		corners.append(center + _direction(i % _spokes.size(), _spokes.size()) * distance)
	return corners


## The closed shape of the spokes' `key`, `scale_px` from the centre for a share of 1.
func _shape(key: String, center: Vector2, scale_px: float) -> PackedVector2Array:
	var corners: PackedVector2Array = PackedVector2Array()
	for i: int in range(_spokes.size() + 1):
		var spoke: int = i % _spokes.size()
		var share: float = _spokes[spoke][key]
		corners.append(center + _direction(spoke, _spokes.size()) * scale_px * maxf(share, 0.0))
	return corners


## The spoke's duration, share and value beside its end, pushed outward from the centre.
func _draw_label(at: Vector2, index: int, count: int) -> void:
	var font: Font = get_theme_default_font()
	var spoke: Dictionary = _spokes[index]
	var share: float = spoke["share"]
	var label: String = spoke["label"]
	var value: String = spoke["value"]
	var lines: Array[Array] = [
		[label, UiTheme.MUTED],
		["--" if share < 0.0 else "%d %%" % roundi(share * 100.0), UiTheme.TEXT],
		[value, UiTheme.MUTED],
	]
	var direction: Vector2 = _direction(index, count)
	var height: float = FONT_SIZE * 1.3 * lines.size()
	var top: float = at.y - height / 2.0 + direction.y * height / 2.0
	for row: int in range(lines.size()):
		var text: String = lines[row][0]
		var color: Color = lines[row][1]
		var width: float = font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		# Left of the spoke on the left side, right of it on the right, centred at the top.
		var left: float = at.x - width / 2.0 + direction.x * width / 2.0
		var baseline: float = top + FONT_SIZE * 1.3 * (row + 1) - 3.0
		draw_string(
			font, Vector2(left, baseline), text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, color
		)


## The direction of spoke `index` of `count`, clockwise from the top.
static func _direction(index: int, count: int) -> Vector2:
	var angle: float = -PI / 2.0 + TAU * index / count
	return Vector2(cos(angle), sin(angle))
