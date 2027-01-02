class_name ElevationProfile
extends Control
## The route's elevation profile as a clean area chart with a crisp outline and the rider's
## position: the ridden part in the accent colour and the rest light, or coloured by gradient
## (R241, R349) in bands, one colour per steepness: a clear line over a calm tint of it, the
## ridden part fainter (R429, R431).

## A simulated ride's rider should jump to `distance_m` along the route (#53).
signal jump_requested(distance_m: float)
## A drag across the profile marks the stretch from `start_m` to `end_m` (R304), or moves an
## end or the whole of the one marked; sent as the drag goes, so whatever shows its ends follows
## the pointer.
signal stretch_picked(start_m: float, end_m: float)
## With [member hover_segments], the pointer moved onto segment `id`, or off them (`""`).
signal segment_hovered(id: String)

## What a press on a stretchable profile takes hold of: a new stretch, an end of the one
## marked, or all of it.
enum Grab { NEW, START, END, WHOLE }

## How far the pointer moves before a press counts as a drag rather than a click.
const DRAG_PX: float = 6.0
## How near an end of the marked stretch a press takes that end.
const HANDLE_PX: float = 8.0

const PADDING: float = 2.0
## The smallest elevation range drawn, so flat routes do not look mountainous.
const MIN_RANGE_M: float = 40.0
## The colour at each gradient in percent (R241, R349), blended between: greens down and
## on the flat, yellow, orange and red up, to magenta for walls. Bright enough to glow on dark
## screens, where deeper tones turn to mud (R434), and spread so ordinary climbs already show
## orange and red. The route line on cards uses the same scale (R347).
const GRADE_STOPS: Array[Array] = [
	[-8.0, Color("#35c9bd")],
	[-3.0, Color("#4fd18b")],
	[0.0, Color("#b3de6b")],
	[3.0, Color("#ffd84d")],
	[6.0, Color("#ffa04a")],
	[9.0, Color("#fb6568")],
	[13.0, Color("#dd5aa6")],
]
## The line's colour in the area below it, at the line (x) and at the bottom (y), the rest the
## page's: a dark page swallows more of it than a light one.
const TINT_ON_DARK: Vector2 = Vector2(0.8, 0.56)
const TINT_ON_LIGHT: Vector2 = Vector2(0.64, 0.38)
## How much of the line and the area the ridden part keeps: what is still to come stands out.
const RIDDEN_STRENGTH: float = 0.5
const LINE_WIDTH: float = 2.0
const GRADE_LINE_WIDTH: float = 3.0
## How much darker the line is on light screens, where yellow would be lost, and how much lighter
## on dark ones, as a bright edge over its area.
const LINE_DARKER: float = 0.28
const LINE_LIGHTER: float = 0.3
## A band shorter than this share of the course joins its neighbour: slivers a few pixels
## wide read as noise.
const MIN_BAND_SHARE: float = 1.0 / 100.0
## The dark strip below the bands that holds the climbs' marks.
const CLIMB_STRIP: float = 6.0
## Segment shading over the profile: saved segments light enough to keep the gradient colours
## readable through them, the stretch being marked stronger so it stands out among them.
const SEGMENT_FILL_ALPHA: float = 0.35
const DRAFT_FILL_ALPHA: float = 0.5
const STRETCH_FILL_FADE: float = 0.6
## How strongly the other segments show while one is highlighted.
const DIMMED: float = 0.4
## Gradients are averaged over this much road around each point, and over a 300th of a long
## course, so neighbouring points do not flicker between colours on a few metres of noise: the
## route line's reach either side (R347), so the profile and the line agree.
const SMOOTHING_M: float = 2.0 * PathCard.GRADE_REACH_M
const SMOOTHING_SHARE: float = 1.0 / 300.0
static var _ahead: Color = Color(UiTheme.INK, 0.13 if UiTheme.LIGHT else 0.24)
static var _outline: Color = Color(UiTheme.INK, 0.75 if UiTheme.LIGHT else 0.95)

## With gradient colours, during a ride the part already ridden is darker; a course view shows
## all of it alike. The ride screen's scene turns it on.
@export var shows_progress: bool = false:
	set(value):
		shows_progress = value
		queue_redraw()

## The rider's choice to colour the area by gradient (R242, the profile's `gradient_colours`).
var gradient_colours: bool = false:
	set(value):
		gradient_colours = value
		queue_redraw()

## Clicks jump the rider there (simulated rides).
var jumpable: bool = false:
	set(value):
		jumpable = value
		_press_x = -1.0
		_dragging = false
		_update_mouse_filter()
		tooltip_text = tr("Click: jump there") if value else ""
		mouse_default_cursor_shape = CURSOR_POINTING_HAND if value else CURSOR_ARROW

## Hovering a segment names it and sends [signal segment_hovered], so the page can show the
## same segment elsewhere.
var hover_segments: bool = false:
	set(value):
		hover_segments = value
		_update_mouse_filter()

## With [member jumpable], a drag marks a stretch ([signal stretch_picked]) and a click goes
## out on release, as only then is it known not to be a drag. The stretch stays on the profile
## until this ends, its ends and its middle to be dragged on.
var stretchable: bool = false:
	set(value):
		stretchable = value
		_press_x = -1.0
		_dragging = false
		if not value:
			_draft.clear()
		queue_redraw()

## `(distance m, elevation m)` points.
var _profile: PackedVector2Array = PackedVector2Array()
## Where the left button went down while stretchable, negative when it is up.
var _press_x: float = -1.0
## The press has moved far enough to be a drag.
var _dragging: bool = false
var _grab: Grab = Grab.NEW
## The marked stretch as it was when the button went down.
var _grabbed: Array[float] = []
## The stretch being marked, `[start m, end m]`, empty when none.
var _draft: Array[float] = []
var _rider_distance: float = 0.0
var _ghost_distance: float = -1.0
var _peers: Array[Dictionary] = []
## `[start m, end m, colour]` per climb.
var _climbs: Array[Array] = []
## `[start m, end m, id, name]` per segment of the rider's (R304).
var _segments: Array[Array] = []
## The segment shown above the others, `""` for none.
var _highlight: String = ""
var _hovered: String = ""
var _min_elevation: float = 0.0
var _max_elevation: float = 0.0
## The colour of the gradient's band from each profile point to the next.
var _colors: PackedColorArray = PackedColorArray()


func set_profile(profile: PackedVector2Array) -> void:
	_profile = profile
	# Before a ride nobody is on it.
	_rider_distance = 0.0 if shows_progress else -1.0
	_colors.clear()
	if _profile.size() >= 2:
		var length: float = _profile[_profile.size() - 1].x - _profile[0].x
		var window: float = maxf(SMOOTHING_M, length * SMOOTHING_SHARE)
		_colors = _bands(point_grades(_profile, window), length * MIN_BAND_SHARE)
	if not _profile.is_empty():
		_min_elevation = _profile[0].y
		_max_elevation = _profile[0].y
		for point: Vector2 in _profile:
			_min_elevation = minf(_min_elevation, point.y)
			_max_elevation = maxf(_max_elevation, point.y)
		var missing: float = MIN_RANGE_M - (_max_elevation - _min_elevation)
		if missing > 0.0:
			_min_elevation -= missing / 2.0
			_max_elevation += missing / 2.0
	queue_redraw()


## Marks the route's climbs (`OrqwaApp.climbs()["climbs"]`) with a band in their category colour.
func set_climbs(climbs: Array) -> void:
	_climbs.clear()
	for climb: Dictionary in climbs:
		var category: String = climb["category"]
		_climbs.append(
			[climb["start_m"], climb["end_m"], UiTheme.CLIMB_COLORS.get(category, Color.GRAY)]
		)
	queue_redraw()


## Marks the rider's segments (`OrqwaApp.segments()`, R304) with a line along the profile and
## their ends with faint lines down from it, so they read apart from the climbs at the bottom.
func set_segments(segments: Array) -> void:
	_segments.clear()
	for segment: Dictionary in segments:
		_segments.append(
			[segment["start_m"], segment["end_m"], segment.get("id", ""), segment.get("name", "")]
		)
	queue_redraw()


## Shows segment `id` above the others, which dim; `""` shows them all alike.
func set_highlight(id: String) -> void:
	_highlight = id
	queue_redraw()


## The ghost's distance along the route, or a negative value to hide it.
func set_ghost_distance(distance_m: float) -> void:
	_ghost_distance = distance_m
	queue_redraw()


## The rider's distance along the route, or a negative value to hide them.
func set_rider_distance(distance_m: float) -> void:
	_rider_distance = distance_m
	queue_redraw()


## The current group riders, in the same identity colours as the road and map.
func set_group_riders(peers: Array) -> void:
	_peers.assign(peers)
	queue_redraw()


func _draw() -> void:
	if _profile.size() < 2:
		return
	var floor_y: float = size.y - _strip()
	var bottom: float = size.y
	var outline: PackedVector2Array = PackedVector2Array()
	for i: int in range(_profile.size()):
		outline.append(_to_screen(_profile[i]))
	var ridden_color: Color = Color(UiTheme.ACCENT, 0.55)
	for i: int in range(_profile.size() - 1):
		var from: Vector2 = _profile[i]
		var to: Vector2 = _profile[i + 1]
		if not gradient_colours:
			var plain: Color = ridden_color if from.x < _rider_distance else _ahead
			_fill(outline[i], outline[i + 1], floor_y, plain)
			continue
		# A segment the rider is on splits there, so the ridden part ends exactly at the rider.
		var ridden: float = _rider_distance if shows_progress else from.x
		var t: float = (clampf(ridden, from.x, to.x) - from.x) / maxf(to.x - from.x, 0.001)
		var at: Vector2 = _to_screen(from.lerp(to, t))
		_tint(outline[i], at, floor_y, _colors[i], RIDDEN_STRENGTH)
		_tint(at, outline[i + 1], floor_y, _colors[i], 1.0)
	if gradient_colours:
		_draw_grade_line(outline)
	else:
		draw_polyline(outline, _outline, LINE_WIDTH, true)
	if _strip() > 0.0:
		# Apart from the bands above it, whose colours the climbs' share.
		draw_rect(Rect2(0.0, floor_y, size.x, _strip()), UiTheme.PAGE)
	for climb: Array in _climbs:
		var start_m: float = climb[0]
		var end_m: float = climb[1]
		var color: Color = climb[2]
		var from: float = _to_screen(Vector2(start_m, 0.0)).x
		var to: float = _to_screen(Vector2(end_m, 0.0)).x
		draw_rect(Rect2(from, bottom - 4.0, to - from, 4.0), color)
	var ends: Color = Color(UiTheme.SEGMENT_COLOR, 0.35)
	for segment: Array in _segments:
		var start_m: float = segment[0]
		var end_m: float = segment[1]
		var id: String = segment[2]
		var fill: float = SEGMENT_FILL_ALPHA
		var strength: float = 1.0
		if id == _highlight and id != "":
			fill = DRAFT_FILL_ALPHA
		elif _highlight != "":
			strength = DIMMED
		var top: PackedVector2Array = _draw_stretch(
			start_m, end_m, bottom, fill * strength, strength
		)
		for end: Vector2 in [top[0], top[top.size() - 1]]:
			draw_line(end, Vector2(end.x, bottom), Color(ends, ends.a * strength), 1.0)
	if not _draft.is_empty():
		_draw_draft(bottom)

	for peer: Dictionary in _peers:
		var id: int = peer["id"]
		var distance: float = peer["distance_m"]
		var position: Vector2 = _to_screen(Vector2(distance, _elevation_at(distance)))
		_draw_mark(position, UiTheme.group_color(id))
	if _ghost_distance >= 0.0:
		var ghost: Vector2 = _to_screen(Vector2(_ghost_distance, _elevation_at(_ghost_distance)))
		_draw_mark(ghost, UiTheme.GHOST_COLOR)
	if _rider_distance < 0.0:
		return
	var rider: Vector2 = _to_screen(Vector2(_rider_distance, _elevation_at(_rider_distance)))
	# The text's color on the page's: the accent was lost on the blue of a descent.
	draw_line(Vector2(rider.x, 0), Vector2(rider.x, bottom), Color(UiTheme.PAGE, 0.8), 4.0)
	draw_line(Vector2(rider.x, 0), Vector2(rider.x, bottom), UiTheme.TEXT, 2.0)
	draw_circle(rider, 7.0, Color(0, 0, 0, 0.7))
	draw_circle(rider, 6.0, Color.WHITE)
	draw_circle(rider, 4.0, UiTheme.ACCENT)


## The area below the line from `a` to `b`, a tint of `color` that fades towards the bottom.
func _tint(a: Vector2, b: Vector2, bottom: float, color: Color, strength: float) -> void:
	if b.x - a.x < 0.01:
		return
	var tint: Vector2 = (TINT_ON_LIGHT if UiTheme.LIGHT else TINT_ON_DARK) * strength
	var high: Color = UiTheme.PAGE.lerp(color, tint.x)
	var low: Color = UiTheme.PAGE.lerp(color, tint.y)
	draw_primitive(
		PackedVector2Array([a, b, Vector2(b.x, bottom), Vector2(a.x, bottom)]),
		PackedColorArray([high, high, low, low]),
		PackedVector2Array()
	)


## The road itself, each band in its full colour.
func _draw_grade_line(outline: PackedVector2Array) -> void:
	var rider: float = _rider_distance if shows_progress else -INF
	var from: int = 0
	for i: int in range(1, outline.size()):
		var last: bool = i == outline.size() - 1
		var ridden: bool = _profile[i].x <= rider
		if (
			not last
			and _colors[i] == _colors[from]
			and ridden == (_profile[mini(i + 1, outline.size() - 1)].x <= rider)
		):
			continue
		var color: Color = _colors[from]
		color = color.darkened(LINE_DARKER) if UiTheme.LIGHT else color.lightened(LINE_LIGHTER)
		if ridden:
			color = UiTheme.PAGE.lerp(color, RIDDEN_STRENGTH)
		draw_polyline(outline.slice(from, i + 1), color, GRADE_LINE_WIDTH, true)
		from = i


## Another rider's dot, ringed so it stands out from a band of its own colour.
func _draw_mark(at: Vector2, color: Color) -> void:
	draw_circle(at, 6.5, Color(0, 0, 0, 0.8))
	draw_circle(at, 5.5, Color.WHITE)
	draw_circle(at, 4.0, color)


## The one colour of `grade_percent`'s band: that of the nearest of [constant GRADE_STOPS].
static func band_color(grade_percent: float) -> Color:
	var nearest: Array = GRADE_STOPS[0]
	for stop: Array in GRADE_STOPS:
		var grade: float = stop[0]
		var best: float = nearest[0]
		if absf(grade_percent - grade) < absf(grade_percent - best):
			nearest = stop
	return nearest[1]


## The colours of `profile`'s bands, as [method _bands] gives them, for gradients over `window_m`.
static func bands_of(profile: PackedVector2Array, window_m: float) -> PackedColorArray:
	var drawn: ElevationProfile = ElevationProfile.new()
	drawn._profile = profile
	var length: float = profile[profile.size() - 1].x - profile[0].x
	var colors: PackedColorArray = drawn._bands(
		point_grades(profile, window_m), length * MIN_BAND_SHARE
	)
	drawn.free()
	return colors


## The band's colour from each point to the next. While a band is shorter than `shortest_m`, it
## joins the neighbour nearer in gradient, and both take the colour of their average: a climb in
## short steps becomes one band of its own rather than part of the flat before it.
func _bands(grades: PackedFloat32Array, shortest_m: float) -> PackedColorArray:
	# `(length m, gradient %)` of each band, and the points it spans.
	var bands: Array[Vector2] = []
	var counts: Array[int] = []
	for i: int in range(grades.size() - 1):
		var step: Vector2 = Vector2(
			_profile[i + 1].x - _profile[i].x, (grades[i] + grades[i + 1]) / 2.0
		)
		var last: int = bands.size() - 1
		if last >= 0 and band_color(step.y) == band_color(bands[last].y):
			bands[last] = _joined(bands[last], step)
			counts[last] += 1
		else:
			bands.append(step)
			counts.append(1)
	while bands.size() > 1:
		var at: int = 0
		for i: int in range(bands.size()):
			if bands[i].x < bands[at].x:
				at = i
		if bands[at].x >= shortest_m:
			break
		var before: float = absf(bands[at].y - bands[at - 1].y) if at > 0 else INF
		var after: float = INF
		if at < bands.size() - 1:
			after = absf(bands[at].y - bands[at + 1].y)
		var left: int = at - 1 if before <= after else at
		bands[left] = _joined(bands[left], bands[left + 1])
		counts[left] += counts[left + 1]
		bands.remove_at(left + 1)
		counts.remove_at(left + 1)
	var colors: PackedColorArray = PackedColorArray()
	for i: int in range(bands.size()):
		var color: Color = band_color(bands[i].y)
		for _point: int in range(counts[i]):
			colors.append(color)
	return colors


static func _joined(a: Vector2, b: Vector2) -> Vector2:
	var length: float = a.x + b.x
	return Vector2(length, (a.x * a.y + b.x * b.y) / maxf(length, 0.001))


## The colour for `grade_percent`, from [constant GRADE_STOPS].
static func grade_color(grade_percent: float) -> Color:
	var first: Array = GRADE_STOPS[0]
	var first_grade: float = first[0]
	var first_color: Color = first[1]
	if grade_percent <= first_grade:
		return first_color
	for i: int in range(1, GRADE_STOPS.size()):
		var low: Array = GRADE_STOPS[i - 1]
		var high: Array = GRADE_STOPS[i]
		if grade_percent <= high[0]:
			var low_grade: float = low[0]
			var high_grade: float = high[0]
			var low_color: Color = low[1]
			var high_color: Color = high[1]
			return low_color.lerp(
				high_color, (grade_percent - low_grade) / (high_grade - low_grade)
			)
	var last: Color = GRADE_STOPS[GRADE_STOPS.size() - 1][1]
	return last


## The gradient in percent at each of `profile`'s `(distance m, elevation m)` points, over
## `window_m` of road centred on it (shortened at the ends).
static func point_grades(profile: PackedVector2Array, window_m: float) -> PackedFloat32Array:
	var grades: PackedFloat32Array = PackedFloat32Array()
	var last: int = profile.size() - 1
	var behind: int = 0
	var ahead: int = 0
	for point: Vector2 in profile:
		var from: float = maxf(point.x - window_m / 2.0, profile[0].x)
		var to: float = minf(point.x + window_m / 2.0, profile[last].x)
		while behind < last - 1 and profile[behind + 1].x < from:
			behind += 1
		while ahead < last - 1 and profile[ahead + 1].x < to:
			ahead += 1
		var rise: float = _height(profile, ahead, to) - _height(profile, behind, from)
		grades.append(rise / maxf(to - from, 0.001) * 100.0)
	return grades


## The elevation at `distance_m` on the segment from point `index` to the next.
static func _height(profile: PackedVector2Array, index: int, distance_m: float) -> float:
	var a: Vector2 = profile[index]
	var b: Vector2 = profile[index + 1]
	return lerpf(a.y, b.y, clampf((distance_m - a.x) / maxf(b.x - a.x, 0.001), 0.0, 1.0))


## Fills the area under `a`–`b` with `color`, fading to `fade` of its opacity at the bottom.
func _fill(a: Vector2, b: Vector2, bottom: float, color: Color, fade: float = 1.0) -> void:
	if b.x - a.x < 0.01:
		return
	var low: Color = Color(color, color.a * fade)
	# Drawn as quads without triangulation, which fails on flat segments at the bottom.
	draw_primitive(
		PackedVector2Array([a, b, Vector2(b.x, bottom), Vector2(a.x, bottom)]),
		PackedColorArray([color, color, low, low]),
		PackedVector2Array()
	)


func _elevation_at(distance_m: float) -> float:
	for i: int in range(_profile.size() - 1):
		var a: Vector2 = _profile[i]
		var b: Vector2 = _profile[i + 1]
		if distance_m <= b.x:
			var t: float = (distance_m - a.x) / maxf(b.x - a.x, 0.001)
			return lerpf(a.y, b.y, clampf(t, 0.0, 1.0))
	return _profile[_profile.size() - 1].y


## Shows the stretch being marked, from `start_m` to `end_m` either way (as typed in, say),
## until [member stretchable] ends.
func set_draft(start_m: float, end_m: float) -> void:
	_draft.assign([minf(start_m, end_m), maxf(start_m, end_m)])
	queue_redraw()


## The marked stretch, shaded under the profile and traced along it, with a grip at each end
## to drag.
func _draw_draft(bottom: float) -> void:
	var top: PackedVector2Array = _draw_stretch(_draft[0], _draft[1], bottom, DRAFT_FILL_ALPHA)
	for end: Vector2 in [top[0], top[top.size() - 1]]:
		draw_line(end, Vector2(end.x, bottom), UiTheme.SEGMENT_COLOR, 2.0)
		var grip: float = (end.y + bottom) / 2.0
		draw_rect(Rect2(end.x - 3.0, grip - 9.0, 6.0, 18.0), UiTheme.SEGMENT_COLOR)


## Shades the profile from `start_m` to `end_m` in the segment colour and traces it on a dark
## casing, which keeps the line apart from any gradient colour below, as on the maps. Returns
## the traced line.
func _draw_stretch(
	start_m: float, end_m: float, bottom: float, alpha: float, strength: float = 1.0
) -> PackedVector2Array:
	var top: PackedVector2Array = _outline_between(start_m, end_m)
	var shade: Color = Color(UiTheme.SEGMENT_COLOR, alpha)
	for i: int in range(top.size() - 1):
		_fill(top[i], top[i + 1], bottom, shade, STRETCH_FILL_FADE)
	draw_polyline(top, Color(0, 0, 0, 0.5 * strength), 6.0, true)
	draw_polyline(top, Color(UiTheme.SEGMENT_COLOR, strength), 3.0, true)
	return top


## The profile on screen from `start_m` to `end_m`, cut at exactly those distances.
func _outline_between(start_m: float, end_m: float) -> PackedVector2Array:
	var outline: PackedVector2Array = PackedVector2Array()
	outline.append(_to_screen(Vector2(start_m, _elevation_at(start_m))))
	for point: Vector2 in _profile:
		if point.x > start_m and point.x < end_m:
			outline.append(_to_screen(point))
	outline.append(_to_screen(Vector2(end_m, _elevation_at(end_m))))
	return outline


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT:
		_hover("")


func _get_tooltip(at_position: Vector2) -> String:
	var segment: Array = _segment_at(at_position.x)
	if segment.is_empty() or stretchable:
		return tooltip_text
	return segment[3]


func _update_mouse_filter() -> void:
	mouse_filter = MOUSE_FILTER_STOP if jumpable else MOUSE_FILTER_IGNORE
	if hover_segments and not jumpable:
		mouse_filter = MOUSE_FILTER_PASS


## The segment under `x`, the shortest where they overlap; empty for none.
func _segment_at(x: float) -> Array:
	if _profile.size() < 2:
		return []
	var at: float = _distance_at(x)
	var found: Array = []
	var shortest: float = INF
	for segment: Array in _segments:
		var start_m: float = segment[0]
		var end_m: float = segment[1]
		if at >= start_m and at <= end_m and end_m - start_m < shortest:
			shortest = end_m - start_m
			found = segment
	return found


func _hover(id: String) -> void:
	if id == _hovered:
		return
	_hovered = id
	segment_hovered.emit(id)


func _gui_input(event: InputEvent) -> void:
	var moved: InputEventMouseMotion = event as InputEventMouseMotion
	if hover_segments and moved != null:
		var under: Array = [] if stretchable else _segment_at(moved.position.x)
		var id: String = ""
		if not under.is_empty():
			id = under[2]
		_hover(id)
	if not jumpable or _profile.size() < 2:
		return
	var motion: InputEventMouseMotion = event as InputEventMouseMotion
	if motion != null:
		if _press_x < 0.0:
			if stretchable:
				mouse_default_cursor_shape = _cursor(_grab_at(motion.position.x))
			return
		if not _dragging and absf(motion.position.x - _press_x) < DRAG_PX:
			return
		_dragging = true
		_drag_to(motion.position.x)
		accept_event()
		return
	var click: InputEventMouseButton = event as InputEventMouseButton
	if click == null or click.button_index != MOUSE_BUTTON_LEFT:
		return
	if not stretchable:
		if click.pressed:
			jump_requested.emit(_distance_at(click.position.x))
			accept_event()
		return
	if click.pressed:
		_press_x = click.position.x
		_dragging = false
		_grab = _grab_at(_press_x)
		_grabbed = _draft.duplicate()
	elif _press_x >= 0.0:
		if _dragging:
			_drag_to(click.position.x)
		else:
			jump_requested.emit(_distance_at(_press_x))
		_press_x = -1.0
		_dragging = false
	accept_event()


## What a press at `x` takes hold of; on a short stretch the nearer end.
func _grab_at(x: float) -> Grab:
	if _draft.is_empty():
		return Grab.NEW
	var from: float = _to_screen(Vector2(_draft[0], 0.0)).x
	var to: float = _to_screen(Vector2(_draft[1], 0.0)).x
	if absf(x - from) <= HANDLE_PX and absf(x - from) <= absf(x - to):
		return Grab.START
	if absf(x - to) <= HANDLE_PX:
		return Grab.END
	if x > from and x < to:
		return Grab.WHOLE
	return Grab.NEW


func _cursor(grab: Grab) -> CursorShape:
	match grab:
		Grab.START, Grab.END:
			return CURSOR_HSIZE
		Grab.WHOLE:
			return CURSOR_MOVE
	return CURSOR_POINTING_HAND


## The drag from where the button went down to `x`: a new stretch either way, an end of the
## marked one moved (past the other, they swap), or all of it moved within the course.
func _drag_to(x: float) -> void:
	var at: float = _distance_at(x)
	var start: float = _distance_at(_press_x)
	var end: float = at
	match _grab:
		Grab.START:
			start = at
			end = _grabbed[1]
		Grab.END:
			start = _grabbed[0]
		Grab.WHOLE:
			var length: float = _profile[_profile.size() - 1].x
			var shift: float = clampf(at - start, -_grabbed[0], length - _grabbed[1])
			start = _grabbed[0] + shift
			end = _grabbed[1] + shift
	set_draft(start, end)
	stretch_picked.emit(_draft[0], _draft[1])


func _distance_at(x: float) -> float:
	return clampf(x / maxf(size.x, 1.0), 0.0, 1.0) * _profile[_profile.size() - 1].x


## The height the climbs' marks take below the bands.
func _strip() -> float:
	return CLIMB_STRIP if gradient_colours and not _climbs.is_empty() else 0.0


func _to_screen(point: Vector2) -> Vector2:
	var length: float = maxf(_profile[_profile.size() - 1].x, 1.0)
	var height: float = size.y - _strip() - PADDING * 2.0
	var x: float = point.x / length * size.x
	var y: float = (
		PADDING + (1.0 - (point.y - _min_elevation) / (_max_elevation - _min_elevation)) * height
	)
	return Vector2(x, y)
