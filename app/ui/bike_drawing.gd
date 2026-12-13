class_name BikeDrawing
extends Control
## A bike as a line drawing, side on and facing right (R376): its frame in its colour, its
## wheels to scale, the bar its type has, its chainrings and largest cog to their teeth.
## A sketch of the kind of bike, not of the make: every bike of a type shares its geometry.

## Frame geometry per type, in metres: wheelbase, bottom-bracket drop, seat-tube length and
## angle, head-tube length and angle, fork length. Typical of each type's mid-size frames.
const GEOMETRY: Dictionary[String, Array] = {
	"road": [0.99, 0.072, 0.52, 73.5, 0.15, 73.0, 0.37],
	"aero": [0.99, 0.072, 0.52, 73.5, 0.13, 73.0, 0.37],
	"time_trial": [0.99, 0.072, 0.50, 78.0, 0.10, 73.0, 0.37],
	"gravel": [1.03, 0.075, 0.52, 73.0, 0.15, 71.5, 0.40],
	"cyclocross": [1.01, 0.065, 0.52, 73.0, 0.15, 72.0, 0.39],
	"mountain": [1.17, 0.045, 0.44, 75.5, 0.11, 66.0, 0.52],
	"hybrid": [1.06, 0.065, 0.48, 73.0, 0.16, 71.0, 0.42],
}
## Tyre width drawn per type, in metres; deep rims on aero and time-trial bikes.
const TYRES: Dictionary[String, float] = {
	"road": 0.026,
	"aero": 0.026,
	"time_trial": 0.025,
	"gravel": 0.04,
	"cyclocross": 0.034,
	"mountain": 0.058,
	"hybrid": 0.038,
}
const DEEP_RIMS: Array[String] = ["aero", "time_trial"]
## A chain's pitch over 2π: a ring of n teeth has a pitch radius of n times this, in metres.
const TOOTH_RADIUS: float = 0.0127 / TAU
const PARTS: Color = Color(0.62, 0.65, 0.7)

var bike: Dictionary = {}:
	set(value):
		bike = value
		queue_redraw()

## Metres to pixels for the drawing under way: scale, and where the origin lands.
var _scale: float = 1.0
var _origin: Vector2 = Vector2.ZERO


func _init() -> void:
	custom_minimum_size = Vector2(240, 150)
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func _draw() -> void:
	var kind: String = bike.get("kind", "road")
	var shape: Array = GEOMETRY.get(kind, GEOMETRY["road"])
	var wheelbase: float = shape[0]
	var drop: float = shape[1]
	var seat_tube: float = shape[2]
	var seat_degrees: float = shape[3]
	var head_tube: float = shape[4]
	var head_degrees: float = shape[5]
	var fork: float = shape[6]
	var circumference: float = bike.get("wheel_circumference_m", 2.105)
	var radius: float = circumference / TAU
	var tyre: float = TYRES.get(kind, 0.026)
	var colour: Color = bike.get("colour", UiTheme.ACCENT)
	var chainrings: PackedInt32Array = bike.get("chainrings", PackedInt32Array([34, 50]))
	var cassette: PackedInt32Array = bike.get("cassette", PackedInt32Array([11, 34]))

	# Metres, y up, the rear axle at x 0 and the ground at y 0.
	var rear: Vector2 = Vector2(0.0, radius)
	var front: Vector2 = Vector2(wheelbase, radius)
	var bottom_bracket: Vector2 = Vector2(0.41 if kind != "mountain" else 0.44, radius - drop)
	var seat_angle: float = deg_to_rad(seat_degrees)
	var seat_cluster: Vector2 = (
		bottom_bracket + Vector2(-cos(seat_angle), sin(seat_angle)) * seat_tube
	)
	var head_angle: float = deg_to_rad(head_degrees)
	var steering: Vector2 = Vector2(-cos(head_angle), sin(head_angle))
	var crown: Vector2 = front + steering * fork
	var head_top: Vector2 = crown + steering * head_tube
	var saddle: Vector2 = seat_cluster + Vector2(-cos(seat_angle), sin(seat_angle)) * 0.17
	var stem: Vector2 = head_top + steering * 0.03 + Vector2(0.1, 0.0)
	var top: float = maxf(saddle.y, stem.y) + 0.06

	# Fit the drawing, wheels and saddle included, into the control.
	var left: float = -radius - tyre
	var right: float = wheelbase + radius + tyre + 0.04
	var margin: float = 8.0
	_scale = minf((size.x - 2.0 * margin) / (right - left), (size.y - 2.0 * margin) / top)
	_origin = Vector2(
		(size.x - (right - left) * _scale) / 2.0 - left * _scale, (size.y + top * _scale) / 2.0
	)
	var line: float = clampf(_scale * 0.022, 2.0, 7.0)
	var thin: float = maxf(line * 0.45, 1.2)

	# Wheels: tyre, rim and hub.
	for axle: Vector2 in [rear, front]:
		var centre: Vector2 = _at(axle)
		draw_arc(centre, (radius - tyre / 2.0) * _scale, 0.0, TAU, 64, PARTS, tyre * _scale, true)
		var rim: float = 0.05 if kind in DEEP_RIMS else 0.02
		draw_arc(centre, (radius - tyre - rim) * _scale, 0.0, TAU, 64, PARTS, thin, true)
		draw_circle(centre, thin * 1.6, PARTS)

	# Drivetrain: the chainrings, the largest cog, the chain over the largest of each.
	var bb: Vector2 = _at(bottom_bracket)
	var largest_ring: float = 0.0
	for teeth: int in chainrings:
		var ring: float = teeth * TOOTH_RADIUS
		largest_ring = maxf(largest_ring, ring)
		draw_arc(bb, ring * _scale, 0.0, TAU, 48, PARTS, thin, true)
	var largest_cog: float = 0.0
	for teeth: int in cassette:
		largest_cog = maxf(largest_cog, teeth * TOOTH_RADIUS)
	draw_arc(_at(rear), largest_cog * _scale, 0.0, TAU, 40, PARTS, thin, true)
	draw_line(
		_at(bottom_bracket + Vector2(0.0, largest_ring)),
		_at(rear + Vector2(0.0, largest_cog)),
		PARTS,
		thin,
		true
	)
	draw_line(
		_at(bottom_bracket - Vector2(0.0, largest_ring)),
		_at(rear - Vector2(0.0, largest_cog)),
		PARTS,
		thin,
		true
	)
	var crank_length: float = bike.get("crank_length_m", 0.1725)
	var crank: Vector2 = Vector2(cos(deg_to_rad(-60.0)), sin(deg_to_rad(-60.0))) * crank_length
	draw_line(bb, _at(bottom_bracket + crank), PARTS, line * 0.8, true)

	# Seat post and saddle, bar and stem.
	draw_line(_at(seat_cluster), _at(saddle), PARTS, line * 0.8, true)
	draw_line(
		_at(saddle + Vector2(-0.12, 0.0)), _at(saddle + Vector2(0.13, 0.0)), PARTS, line, true
	)
	draw_line(_at(head_top), _at(stem), PARTS, line * 0.8, true)
	_draw_bar(kind, stem, line * 0.8)

	# The frame, in its colour: main triangle, stays, fork.
	for tube: PackedVector2Array in [
		PackedVector2Array([bottom_bracket, seat_cluster]),
		PackedVector2Array([seat_cluster, head_top + steering * -0.02]),
		PackedVector2Array([bottom_bracket, crown]),
		PackedVector2Array([crown, head_top]),
		PackedVector2Array([bottom_bracket, rear]),
		PackedVector2Array(
			[seat_cluster + Vector2(cos(seat_angle), -sin(seat_angle)) * 0.03, rear]
		),
	]:
		draw_line(_at(tube[0]), _at(tube[1]), colour, line, true)
	var fork_width: float = line * (1.5 if kind == "mountain" else 1.0)
	draw_line(_at(crown), _at(front), colour, fork_width, true)
	draw_circle(bb, line * 1.1, colour)


## The bar of a bike `kind`, from the stem's end at `stem`: drops curling down and back on
## drop-bar bikes, a base bar with aero extensions on a time-trial bike, a flat bar otherwise.
func _draw_bar(kind: String, stem: Vector2, width: float) -> void:
	match kind:
		"time_trial":
			draw_line(_at(stem), _at(stem + Vector2(0.06, -0.02)), PARTS, width, true)
			var pad: Vector2 = stem + Vector2(-0.02, 0.05)
			draw_line(_at(stem), _at(pad), PARTS, width, true)
			draw_line(_at(pad), _at(pad + Vector2(0.2, 0.015)), PARTS, width, true)
		"mountain", "hybrid":
			var bar: Vector2 = stem + Vector2(-0.03, 0.05)
			draw_line(_at(stem), _at(bar), PARTS, width, true)
			draw_circle(_at(bar), width * 1.4, PARTS)
		_:
			# Reach forward, then the drop curling down and back under it.
			var points: PackedVector2Array = PackedVector2Array()
			for step: int in range(13):
				var angle: float = PI / 2.0 - PI * step / 12.0
				var point: Vector2 = (
					stem + Vector2(0.04 + cos(angle) * 0.065, -0.065 + sin(angle) * 0.065)
				)
				points.append(_at(point))
			points.append(_at(stem + Vector2(-0.02, -0.13)))
			draw_line(_at(stem), points[0], PARTS, width, true)
			draw_polyline(points, PARTS, width, true)


## A point in metres, y up, as a pixel of the control.
func _at(point: Vector2) -> Vector2:
	return Vector2(point.x * _scale + _origin.x, _origin.y - point.y * _scale)
