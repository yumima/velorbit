class_name ElevationProfile
extends Control
## The route's elevation profile as a clean area chart with a crisp outline and the rider's
## position: the ridden part in the accent colour and the rest light, or coloured by gradient
## (R241, R349), blending as the road steepens and eases (R434): a clear line over a tint of it,
## the ridden part fainter (R431).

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
## The colour at each gradient in percent (R241, R349), blended between: the app's own green on the
## flat and all the way down, so that colour means climbing alone, then yellow, orange and red to
## magenta for walls, as soft as the green. Bright enough to glow on dark screens, where yellowish
## greens turn olive and deeper tones to mud (R434). The route line on cards uses the same scale
## (R347).
const STOPS_ON_DARK: Array[Array] = [
	[0.0, UiTheme.SUCCESS],
	[3.0, Color("#f2d65c")],
	[6.0, Color("#f5a756")],
	[9.0, Color("#f06469")],
	[13.0, Color("#dc66ae")],
]
## On light screens the softer, deeper tones of R431, to crimson for walls.
const STOPS_ON_LIGHT: Array[Array] = [
	[-8.0, Color("#3f9f95")],
	[-3.0, Color("#4fae78")],
	[0.0, Color("#8fbb5c")],
	[3.0, Color("#e3bd45")],
	[6.0, Color("#de8a45")],
	[9.0, Color("#cb4b4f")],
	[13.0, Color("#98305a")],
]
## The line's colour in the area below it, at the line (x) and at the bottom (y), the rest the
## page's: a dark page swallows more of it than a light one.
const TINT_ON_DARK: Vector2 = Vector2(0.95, 0.68)
const TINT_ON_LIGHT: Vector2 = Vector2(0.6, 0.34)
## How much of the line and the area the ridden part keeps: what is still to come stands out.
const RIDDEN_STRENGTH: float = 0.45
const LINE_WIDTH: float = 2.0
const GRADE_LINE_WIDTH: float = 3.0
## How much darker the line is on light screens, where yellow would be lost, and how much lighter
## on dark ones, as a bright edge over its area.
const LINE_DARKER: float = 0.14
const LINE_LIGHTER: float = 0.15
## The dark strip below the area that holds the climbs' marks.
const CLIMB_STRIP: float = 6.0
## Segment shading over the profile: saved segments light enough to keep the gradient colours
## readable through them, the stretch being marked stronger so it stands out among them.
const SEGMENT_FILL_ALPHA: float = 0.35
const DRAFT_FILL_ALPHA: float = 0.5
const STRETCH_FILL_FADE: float = 0.6
## How strongly the other segments show while one is highlighted.
const DIMMED: float = 0.4
## Gradients are averaged over this much road around each point, and over an 80th of a long
## course, twice, so that the colours blend from one to the next rather than flicker on noise.
const SMOOTHING_M: float = 2.0 * PathCard.GRADE_REACH_M
const SMOOTHING_SHARE: float = 1.0 / 80.0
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
## The colour of the gradient at each profile point; line and area blend between them.
var _colors: PackedColorArray = PackedColorArray()


func set_profile(profile: PackedVector2Array) -> void:
	_profile = profile
	# Before a ride nobody is on it.
	_rider_distance = 0.0 if shows_progress else -1.0
	_colors.clear()
	if _profile.size() >= 2:
		var length: float = _profile[_profile.size() - 1].x - _profile[0].x
		_colors = colors_of(_profile, maxf(SMOOTHING_M, length * SMOOTHING_SHARE))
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
		var middle: Color = _colors[i].lerp(_colors[i + 1], t)
		_tint(outline[i], at, floor_y, _colors[i], middle, RIDDEN_STRENGTH)
		_tint(at, outline[i + 1], floor_y, middle, _colors[i + 1], 1.0)
	if gradient_colours:
		_draw_grade_line(outline)
	else:
		draw_polyline(outline, _outline, LINE_WIDTH, true)
	if _strip() > 0.0:
		# Apart from the area above it, whose colours the climbs' share.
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


## The area below the line from `a` to `b`, a tint blending from colour `left` to `right` that
## fades towards the bottom.
func _tint(
	a: Vector2, b: Vector2, bottom: float, left: Color, right: Color, strength: float
) -> void:
	if b.x - a.x < 0.01:
		return
	var tint: Vector2 = (TINT_ON_LIGHT if UiTheme.LIGHT else TINT_ON_DARK) * strength
	draw_primitive(
		PackedVector2Array([a, b, Vector2(b.x, bottom), Vector2(a.x, bottom)]),
		PackedColorArray(
			[
				UiTheme.PAGE.lerp(left, tint.x),
				UiTheme.PAGE.lerp(right, tint.x),
				UiTheme.PAGE.lerp(right, tint.y),
				UiTheme.PAGE.lerp(left, tint.y)
			]
		),
		PackedVector2Array()
	)


## The road itself in the full colours, fainter up to the rider.
func _draw_grade_line(outline: PackedVector2Array) -> void:
	var rider: float = _rider_distance if shows_progress else -INF
	var ridden: PackedVector2Array = PackedVector2Array()
	var ridden_colors: PackedColorArray = PackedColorArray()
	var ahead: PackedVector2Array = PackedVector2Array()
	var ahead_colors: PackedColorArray = PackedColorArray()
	for i: int in range(outline.size()):
		var color: Color = _line_color(_colors[i])
		if _profile[i].x > rider:
			if ahead.is_empty() and i > 0 and rider > -INF:
				# Both parts meet exactly at the rider.
				var from: Vector2 = _profile[i - 1]
				var t: float = clampf((rider - from.x) / (_profile[i].x - from.x), 0.0, 1.0)
				var middle: Color = _line_color(_colors[i - 1]).lerp(color, t)
				var at: Vector2 = outline[i - 1].lerp(outline[i], t)
				if t > 0.0:
					ridden.append(at)
					ridden_colors.append(UiTheme.PAGE.lerp(middle, RIDDEN_STRENGTH))
				ahead.append(at)
				ahead_colors.append(middle)
			ahead.append(outline[i])
			ahead_colors.append(color)
		else:
			ridden.append(outline[i])
			ridden_colors.append(UiTheme.PAGE.lerp(color, RIDDEN_STRENGTH))
	if ridden.size() >= 2:
		draw_polyline_colors(ridden, ridden_colors, GRADE_LINE_WIDTH, true)
	if ahead.size() >= 2:
		draw_polyline_colors(ahead, ahead_colors, GRADE_LINE_WIDTH, true)


static func _line_color(color: Color) -> Color:
	return color.darkened(LINE_DARKER) if UiTheme.LIGHT else color.lightened(LINE_LIGHTER)


## Another rider's dot, ringed so it stands out from an area of its own colour.
func _draw_mark(at: Vector2, color: Color) -> void:
	draw_circle(at, 6.5, Color(0, 0, 0, 0.8))
	draw_circle(at, 5.5, Color.WHITE)
	draw_circle(at, 4.0, color)


## The scale for the rider's screens.
static func stops() -> Array[Array]:
	return STOPS_ON_LIGHT if UiTheme.LIGHT else STOPS_ON_DARK


## The colour at each of `profile`'s points, for gradients over `window_m`.
static func colors_of(profile: PackedVector2Array, window_m: float) -> PackedColorArray:
	var colors: PackedColorArray = PackedColorArray()
	for grade: float in _averaged(profile, point_grades(profile, window_m), window_m):
		colors.append(grade_color(grade))
	return colors


## Each of `grades` averaged with those within `window_m` centred on its point: averaged once,
## the gradient still jumps where a bump enters or leaves the stretch, which shows as stripes.
static func _averaged(
	profile: PackedVector2Array, grades: PackedFloat32Array, window_m: float
) -> PackedFloat32Array:
	var averaged: PackedFloat32Array = PackedFloat32Array()
	var from: int = 0
	var to: int = 0
	var sum: float = 0.0
	for point: Vector2 in profile:
		while to < grades.size() and profile[to].x <= point.x + window_m / 2.0:
			sum += grades[to]
			to += 1
		while profile[from].x < point.x - window_m / 2.0:
			sum -= grades[from]
			from += 1
		averaged.append(sum / (to - from))
	return averaged


## The colour for `grade_percent`, from [method stops].
static func grade_color(grade_percent: float) -> Color:
	var scale_stops: Array[Array] = stops()
	var first: Array = scale_stops[0]
	var first_grade: float = first[0]
	var first_color: Color = first[1]
	if grade_percent <= first_grade:
		return first_color
	for i: int in range(1, scale_stops.size()):
		var low: Array = scale_stops[i - 1]
		var high: Array = scale_stops[i]
		if grade_percent <= high[0]:
			var low_grade: float = low[0]
			var high_grade: float = high[0]
			var low_color: Color = low[1]
			var high_color: Color = high[1]
			return low_color.lerp(
				high_color, (grade_percent - low_grade) / (high_grade - low_grade)
			)
	var last: Color = scale_stops[scale_stops.size() - 1][1]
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


## The height the climbs' marks take below the area.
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
