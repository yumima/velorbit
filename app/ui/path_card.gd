class_name PathCard
extends Control
## A course's route image (R37): the track on the course's map where it has one (#192), else on
## a dark card, start and finish marked. With the route's elevation profile the track is drawn in
## the colours of its gradient, as the profile is; without, in the logo blue.

## The pointer moved onto segment `id` on the map, or off them (`""`).
signal segment_hovered(id: String)

const BLUE: Color = Color("#2EB0FF")
const BACKGROUND: Color = Color(0.08, 0.1, 0.13)
## How far either side of a point its gradient is taken for the line's colour: about a city
## block, so a climb reads as one colour and a single noisy sample does not.
const GRADE_REACH_M: float = 150.0
const START: Color = Color(0.3, 0.85, 0.45)
const FINISH: Color = Color.WHITE
## Laid over the route where the course has segments, so they stand out in their own colour as
## the brightest lines on the card while the route stays readable.
const ROUTE_VEIL: Color = Color(0.06, 0.07, 0.08, 0.6)
## How near a segment's line the pointer names it.
const HOVER_PX: float = 10.0
## How strongly the other segments show while one is highlighted.
const DIMMED: float = 0.4
## The dark edge of a line in its gradient's colours over a map.
const CASING: Color = Color(0.04, 0.05, 0.06)
const PADDING: float = 14.0
## The fewest screen pixels between two points of a drawn line: closer ones add nothing a card
## can show, only joins that turn sharply enough to spike out of the line.
const LINE_STEP_PX: float = 2.0
## Under a route without its map: a grid of round distances, about this far apart on screen.
const GRID_PX: float = 44.0
## The grid's steps, in kilometres or miles.
const GRID_STEPS: Array[float] = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0]
const RADIUS: int = 10

## Whether the grid is measured in miles.
var imperial: bool = false:
	set(value):
		imperial = value
		_lines.queue_redraw()

## Metres east/north of the start.
var _track: PackedVector2Array = PackedVector2Array()
## The route's elevation profile (distance, elevation), for the track's colours; empty for blue.
var _profile: PackedVector2Array = PackedVector2Array()
## Each track point's colour from [member _profile], worked out when either changes.
var _colors: PackedColorArray = PackedColorArray()
## The course's map with the track on it, drawn when the course was prepared (#192).
var _map: TextureRect = TextureRect.new()
## Draws the track over the map; clipped to the rounded card with it.
var _lines: Control = Control.new()
## A saved course position in route coordinates and its prepared map frame, if any.
var _marker: Dictionary = {}
## The rider's segments' stretches (R304) in route coordinates, and the map picture's frame.
var _segments: Array[PackedVector2Array] = []
## Each segment's `[id, name]`, beside [member _segments].
var _segment_names: Array[Array] = []
var _frame: Rect2 = Rect2()
## Places the track's ends over those the map picture was drawn with, empty to keep the
## picture's: see [method mark_ends].
var _ends_frame: Rect2 = Rect2()
## Whether the track's ends are marked as the course's start and finish; not where the track is
## only part of it.
var _show_ends: bool = true
## The segment shown above the others, `""` for none.
var _highlight: String = ""
var _hovered: String = ""


func _init() -> void:
	clip_children = CanvasItem.CLIP_CHILDREN_ONLY
	_map.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_map.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_map.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_map.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_map.hide()
	add_child(_map)
	_lines.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_lines.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_lines.draw.connect(_draw_lines)
	_lines.resized.connect(_lines.queue_redraw)
	add_child(_lines)
	resized.connect(queue_redraw)


## Shows the course's map under the track, `png` as the app drew it (with the track on it);
## empty for the plain black card.
func set_map(png: PackedByteArray) -> void:
	set_map_texture(map_texture(png))


## Shows a map picture [method map_texture] made, so a page that switches between pictures
## decodes each once; null for the plain black card.
func set_map_texture(texture: Texture2D) -> void:
	_map.texture = texture
	_map.visible = texture != null
	_lines.queue_redraw()
	queue_redraw()


## The map picture `png` as a texture; null when it is empty or not a PNG.
static func map_texture(png: PackedByteArray) -> Texture2D:
	var image: Image = Image.new()
	# Only a PNG is tried: anything else would have Godot report an error for a bad picture.
	var signature: PackedByteArray = PackedByteArray([137, 80, 78, 71, 13, 10, 26, 10])
	if png.slice(0, 8) != signature or image.load_png_from_buffer(png) != OK:
		return null
	return ImageTexture.create_from_image(image)


## Whether a map shows under the track.
func has_map() -> bool:
	return _map.visible


## Shows a course's track (`OrqwaApp.courses()` `track`).
func set_track(track: PackedVector2Array) -> void:
	_track = track
	_marker = {}
	_ends_frame = Rect2()
	_colors = grade_colors(_track, _profile)
	_lines.queue_redraw()


## Colours the track by the gradient of `profile` (distance, elevation), the same route's, set
## with or after [method set_track]; empty draws it in blue.
func set_profile(profile: PackedVector2Array) -> void:
	_profile = profile
	_colors = grade_colors(_track, _profile)
	_lines.queue_redraw()


## A colour for each point of `track`, from the gradient of `profile` where the point lies along
## the route: the track and the profile are thinned apart, so each track point is placed by its
## share of the track's length. Empty when either is too short to tell.
static func grade_colors(
	track: PackedVector2Array, profile: PackedVector2Array
) -> PackedColorArray:
	var colors: PackedColorArray = PackedColorArray()
	if track.size() < 2 or profile.size() < 2:
		return colors
	var along: PackedFloat32Array = PackedFloat32Array([0.0])
	for i: int in range(1, track.size()):
		along.append(along[i - 1] + track[i].distance_to(track[i - 1]))
	var length: float = along[along.size() - 1]
	var distance: float = profile[profile.size() - 1].x - profile[0].x
	if length <= 0.0 or distance <= 0.0:
		return colors
	var reach: float = minf(GRADE_REACH_M, distance / 4.0)
	for i: int in range(track.size()):
		var at: float = profile[0].x + along[i] / length * distance
		var from: float = maxf(at - reach, profile[0].x)
		var to: float = minf(at + reach, profile[profile.size() - 1].x)
		var grade: float = 0.0
		if to > from:
			grade = (
				(_elevation_at(profile, to) - _elevation_at(profile, from)) / (to - from) * 100.0
			)
		colors.append(ElevationProfile.grade_color(grade))
	return colors


## The elevation of `profile` at `distance`, between its points.
static func _elevation_at(profile: PackedVector2Array, distance: float) -> float:
	var low: int = 0
	var high: int = profile.size() - 1
	while high - low > 1:
		var middle: int = (low + high) / 2
		if profile[middle].x <= distance:
			low = middle
		else:
			high = middle
	var span: float = profile[high].x - profile[low].x
	if span <= 0.0:
		return profile[low].y
	return lerpf(profile[low].y, profile[high].y, (distance - profile[low].x) / span)


## Marks the track's start and finish over the map picture's, placed by `frame`
## (`OrqwaApp.course_position()`'s): for a course ridden the other way (R316), whose picture
## shows it the way it was made. Set after [method set_track]; an empty frame keeps the
## picture's own.
func mark_ends(frame: Rect2) -> void:
	_ends_frame = frame
	_lines.queue_redraw()


## Leaves the track's ends unmarked, for a track that is only part of its course. A map picture
## is to be drawn without them too ([method MapPreview.capture]).
func hide_ends() -> void:
	_show_ends = false
	_lines.queue_redraw()


## Marks a saved position (`OrqwaApp.course_position()`); empty clears it.
func set_marker(marker: Dictionary) -> void:
	_marker = marker
	_lines.queue_redraw()


## Marks the rider's segments (`OrqwaApp.segments()`, R304) in their colour; `frame` places
## them on the map picture (`OrqwaApp.course_position()`'s), empty where there is none.
func set_segments(segments: Array, frame: Rect2) -> void:
	_segments.clear()
	_segment_names.clear()
	for segment: Dictionary in segments:
		var stretch: PackedVector2Array = segment.get("track", PackedVector2Array())
		if stretch.size() >= 2:
			_segments.append(stretch)
			_segment_names.append([segment.get("id", ""), segment.get("name", "")])
	_frame = frame
	_lines.queue_redraw()


## Shows segment `id` above the others, which dim; `""` shows them all alike.
func set_highlight(id: String) -> void:
	_highlight = id
	_lines.queue_redraw()


func _draw() -> void:
	var background: StyleBoxFlat = StyleBoxFlat.new()
	background.bg_color = BACKGROUND
	background.set_corner_radius_all(RADIUS)
	background.anti_aliasing = true
	var area: Rect2 = Rect2(Vector2.ZERO, size)
	if has_map():
		# A cover can be square or portrait. Clip its actual bounds, including when it
		# leaves room at the sides, so its corners round just like a full-width map's.
		var picture: Vector2 = _map.texture.get_size()
		var fitted: Vector2 = picture * minf(size.x / picture.x, size.y / picture.y)
		area = Rect2((size - fitted) / 2.0, fitted)
	draw_style_box(background, area)


func _draw_lines() -> void:
	# The map picture carries the track already, placed to its own fit.
	if _track.size() >= 2 and not _map.visible:
		# The grid's lines cross at the course's start.
		if _show_ends:
			_draw_grid(
				Rect2(Vector2(PADDING, PADDING), size - Vector2(PADDING * 2.0, PADDING * 2.0))
			)
		_draw_track(Rect2(Vector2(PADDING, PADDING), size - Vector2(PADDING * 2.0, PADDING * 2.0)))
	elif _segments.is_empty() and _track.size() >= 2 and not _colors.is_empty():
		_color_map_track()
	elif not _segments.is_empty() and _track.size() >= 2:
		_veil_map_track()
	elif _ends_frame.has_area() and _track.size() >= 2:
		_mark_map_ends()
	# The highlighted segment last, so it lies over any it crosses.
	var order: Array[int] = []
	for i: int in range(_segments.size()):
		if _segment_names[i][0] == _highlight:
			order.append(i)
		else:
			order.push_front(i)
	for i: int in order:
		var points: PackedVector2Array = _segment_points(i)
		if points.size() >= 2 and points[0].is_finite():
			var dimmed: bool = _highlight != "" and _segment_names[i][0] != _highlight
			_draw_segment(points, DIMMED if dimmed else 1.0)
	var marker: Vector2 = _marker_screen_position()
	if marker.is_finite():
		_lines.draw_circle(marker, 8.0, Color(BLUE, 0.3))
		_lines.draw_circle(marker, 5.0, Color.WHITE)
		_lines.draw_circle(marker, 3.0, BLUE)


## A segment on its dark casing, a dot where it starts and a ring where it ends, so its
## direction reads too.
func _draw_segment(points: PackedVector2Array, strength: float) -> void:
	var start: Vector2 = points[0]
	var end: Vector2 = points[points.size() - 1]
	var casing: Color = Color(0, 0, 0, 0.6 * strength)
	var color: Color = Color(UiTheme.SEGMENT_COLOR, strength)
	_lines.draw_polyline(points, casing, 9.0, true)
	_lines.draw_polyline(points, color, 4.5, true)
	_lines.draw_circle(start, 6.5, casing)
	_lines.draw_circle(start, 4.5, color)
	_lines.draw_circle(end, 6.5, casing)
	_lines.draw_circle(end, 4.5, color, false, 2.0, true)


## Segment `i`'s line on the card.
func _segment_points(i: int) -> PackedVector2Array:
	var points: PackedVector2Array = PackedVector2Array()
	for point: Vector2 in _segments[i]:
		points.append(_card_position(point, _frame))
	return points


## The index of the segment whose line passes within [constant HOVER_PX] of `at`, the nearest;
## -1 for none.
func _segment_at(at: Vector2) -> int:
	var found: int = -1
	var nearest: float = HOVER_PX
	for i: int in range(_segments.size()):
		var points: PackedVector2Array = _segment_points(i)
		if points.size() < 2 or not points[0].is_finite():
			continue
		for j: int in range(points.size() - 1):
			var closest: Vector2 = Geometry2D.get_closest_point_to_segment(
				at, points[j], points[j + 1]
			)
			if at.distance_to(closest) <= nearest:
				nearest = at.distance_to(closest)
				found = i
	return found


func _gui_input(event: InputEvent) -> void:
	var motion: InputEventMouseMotion = event as InputEventMouseMotion
	if motion != null:
		var i: int = _segment_at(motion.position)
		var id: String = ""
		if i >= 0:
			id = _segment_names[i][0]
		_hover(id)


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT:
		_hover("")


func _get_tooltip(at_position: Vector2) -> String:
	var i: int = _segment_at(at_position)
	if i < 0:
		return tooltip_text
	var segment_name: String = _segment_names[i][1]
	return segment_name


func _hover(id: String) -> void:
	if id == _hovered:
		return
	_hovered = id
	segment_hovered.emit(id)


## Dims the route the map picture carries, along its own line at the width it was drawn with
## (`MapPreview`).
func _veil_map_track() -> void:
	var points: PackedVector2Array = PackedVector2Array()
	for point: Vector2 in _track:
		points.append(_card_position(point, _frame))
	if not points[0].is_finite():
		return
	var unit: float = _map_unit()
	_lines.draw_polyline(points, ROUTE_VEIL, 7.0 * unit, true)
	# Start and finish keep their full colour over the veil.
	var radius: float = MapPreview.MARKER_RADIUS * unit
	MapPreview.draw_end(_lines, points[points.size() - 1], radius, FINISH)
	MapPreview.draw_end(_lines, points[0], radius, START)


## The route in its gradient's colours over the map picture's blue line, at its width, with
## the start and finish (a turned course's where it starts now) over the picture's.
func _color_map_track() -> void:
	var frame: Rect2 = _ends_frame if _ends_frame.has_area() else _frame
	var points: PackedVector2Array = PackedVector2Array()
	for point: Vector2 in _track:
		points.append(_card_position(point, frame))
	if not points[0].is_finite():
		return
	var unit: float = _map_unit()
	stroke(_lines, points, _colors, 4.5 * unit, CASING, 7.0 * unit)
	var radius: float = MapPreview.MARKER_RADIUS * unit
	MapPreview.draw_end(_lines, points[points.size() - 1], radius, FINISH)
	MapPreview.draw_end(_lines, points[0], radius, START)


## The ends of a turned course over the picture's: each covers the other's mark, a little larger
## so none of the picture's shows round it.
func _mark_map_ends() -> void:
	var start: Vector2 = _card_position(_track[0], _ends_frame)
	var finish: Vector2 = _card_position(_track[_track.size() - 1], _ends_frame)
	if not (start.is_finite() and finish.is_finite()):
		return
	var radius: float = MapPreview.MARKER_RADIUS * _map_unit() + 1.0
	MapPreview.draw_end(_lines, finish, radius, FINISH)
	MapPreview.draw_end(_lines, start, radius, START)


## The map picture's drawing unit as shown on the card: lines and marks scale with it.
func _map_unit() -> float:
	var picture: Vector2 = _map.texture.get_size()
	var fitted: float = picture.x * minf(size.x / picture.x, size.y / picture.y)
	return fitted / MapPreview.BASE_WIDTH


func _draw_track(area: Rect2) -> void:
	var points: PackedVector2Array = _track_view(area) * _track
	var colors: PackedColorArray = _colors
	if not _segments.is_empty() or colors.is_empty():
		var line: Color = BLUE
		if not _segments.is_empty():
			line = BLUE.lerp(Color(ROUTE_VEIL, 1.0), ROUTE_VEIL.a)
		colors = PackedColorArray()
		colors.resize(points.size())
		colors.fill(line)
	# An opaque line with nothing round it: a light outline on the dark card reads as a blur.
	# The outline is the card's own dark, only keeping crossing stretches apart.
	stroke(_lines, points, colors, 2.0, BACKGROUND.darkened(0.4), 3.5)
	if not _show_ends:
		return
	if UiTheme.LIGHT:
		_lines.draw_circle(points[points.size() - 1], 6.5, UiTheme.TEXT)
	_lines.draw_circle(points[points.size() - 1], 5.0, FINISH)
	_lines.draw_circle(points[0], 5.0, START)


## Draws on `canvas` the line through `points` in each point's colour, crisp at any turn:
## straight pieces with round joins, not a polyline, whose joins spike out where the route turns
## sharply.
## Points closer than [constant LINE_STEP_PX] are dropped first; the ends always stay.
static func stroke(
	canvas: CanvasItem,
	points: PackedVector2Array,
	colors: PackedColorArray,
	width: float,
	casing: Color,
	casing_width: float
) -> void:
	var kept: PackedVector2Array = PackedVector2Array([points[0]])
	var kept_colors: PackedColorArray = PackedColorArray([colors[0]])
	var last: int = points.size() - 1
	for i: int in range(1, last + 1):
		if i == last or points[i].distance_to(kept[kept.size() - 1]) >= LINE_STEP_PX:
			kept.append(points[i])
			kept_colors.append(colors[i])
	for pass_width: float in [casing_width, width]:
		var cased: bool = pass_width == casing_width
		for i: int in range(kept.size()):
			var color: Color = casing if cased else kept_colors[i]
			canvas.draw_circle(kept[i], pass_width / 2.0, color, true, -1.0, true)
			if i + 1 < kept.size():
				canvas.draw_line(kept[i], kept[i + 1], color, pass_width, true)


## Lines every round distance (kilometres, or miles for an imperial rider) under the route, the
## distance named in a corner: the card shows how far the route goes where it has no map.
func _draw_grid(area: Rect2) -> void:
	var view: Transform2D = _track_view(area)
	var metre_px: float = view.x.length()
	if metre_px <= 0.0:
		return
	var unit_m: float = HudPanel.KM_PER_MILE * 1000.0 if imperial else 1000.0
	var step: float = GRID_STEPS[GRID_STEPS.size() - 1]
	for candidate: float in GRID_STEPS:
		if candidate * unit_m * metre_px >= GRID_PX:
			step = candidate
			break
	var step_px: float = step * unit_m * metre_px
	var line: Color = Color(UiTheme.INK, 0.07)
	# Lines through the start (0, 0), one step apart, across the whole card.
	var origin: Vector2 = view * Vector2.ZERO
	var x: float = fposmod(origin.x, step_px)
	while x < size.x:
		_lines.draw_line(Vector2(x, 0.0), Vector2(x, size.y), line, 1.0)
		x += step_px
	var y: float = fposmod(origin.y, step_px)
	while y < size.y:
		_lines.draw_line(Vector2(0.0, y), Vector2(size.x, y), line, 1.0)
		y += step_px
	var label: String
	if imperial:
		label = ("%.1f mi" if step < 1.0 else "%d mi") % (step if step < 1.0 else int(step))
	else:
		label = "%d m" % int(step * 1000.0) if step < 1.0 else "%d km" % int(step)
	var font: Font = get_theme_default_font()
	var font_size: int = 11
	_lines.draw_string(
		font,
		Vector2(8.0, size.y - 8.0),
		label,
		HORIZONTAL_ALIGNMENT_LEFT,
		-1,
		font_size,
		Color(UiTheme.MUTED, 0.8)
	)


func _track_view(area: Rect2) -> Transform2D:
	var low: Vector2 = _track[0]
	var high: Vector2 = _track[0]
	for point: Vector2 in _track:
		low = low.min(point)
		high = high.max(point)
	var extent: Vector2 = (high - low).max(Vector2(1.0, 1.0))
	# One scale for both axes, so the route keeps its shape; centred in the area.
	var scale_factor: float = minf(area.size.x / extent.x, area.size.y / extent.y)
	var offset: Vector2 = area.position + (area.size - extent * scale_factor) / 2.0
	return Transform2D().translated(-low).scaled(Vector2(scale_factor, -scale_factor)).translated(
		offset + Vector2(0.0, extent.y * scale_factor)
	)


func _marker_screen_position() -> Vector2:
	if _marker.is_empty():
		return Vector2.INF
	var position: Vector2 = _marker["position"]
	var marker_frame: Rect2 = _marker.get("frame", Rect2())
	return _card_position(position, marker_frame)


## Where `position` (metres east/north of the start) lies on the card: on the map picture,
## placed by its `frame`, or on the plain track; infinite where it cannot be placed.
func _card_position(position: Vector2, frame: Rect2) -> Vector2:
	if _map.visible:
		if not frame.has_area():
			return Vector2.INF
		var picture: Vector2 = _map.texture.get_size()
		var fitted: Vector2 = picture * minf(size.x / picture.x, size.y / picture.y)
		var offset: Vector2 = (size - fitted) / 2.0
		var relative: Vector2 = (position - frame.position) / frame.size
		return offset + Vector2(relative.x, 1.0 - relative.y) * fitted
	if _track.size() < 2:
		return Vector2.INF
	var area: Rect2 = Rect2(Vector2(PADDING, PADDING), size - Vector2(PADDING * 2.0, PADDING * 2.0))
	return _track_view(area) * position
