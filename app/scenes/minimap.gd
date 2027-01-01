class_name Minimap
extends Control
## The map around the rider, or of the whole route, which is north up. Around the rider it turns
## with the direction of travel, or keeps north up if they choose, and zooms (R430). Buttons in
## its corner do all of it; the wheel zooms, and a click switches between the two views.
##
## The map itself (land, rivers, roads and the route) is drawn once at the view's scale and then
## only moved and turned as the rider goes: drawing a city's thousands of lines anew every frame
## held whole courses to ten frames a second. The rider, ghost and north mark are drawn over it
## every frame.

## A simulated ride's rider should jump to `position_m` (metres east/north of the start, #53).
signal jump_requested(position_m: Vector2)
## The rider chose whether north stays up (R430).
signal north_up_changed(on: bool)

const PADDING: float = 24.0
## Half the width of the view around the rider, from the nearest zoom to the furthest (R430).
const RADII_M: Array[float] = [150.0, 250.0, 450.0, 800.0, 1500.0, 3000.0, 6000.0, 12000.0]
const USUAL_ZOOM: int = 2
const TRACK_COLOR: Color = Color(1.0, 0.56, 0.2)
const START_COLOR: Color = Color(0.3, 0.8, 0.45)
const FINISH_COLOR: Color = Color(0.92, 0.3, 0.3)

## What stays of the land, and of its roads and rivers, when seen through.
const LAND_LEFT: float = 0.2
const LINES_LEFT: float = 0.6
## The height the buttons take at the bottom: the whole route is shown above them.
const BUTTONS_HEIGHT: float = 36.0

## Clicks jump the rider there (simulated rides).
var jumpable: bool = false:
	set(value):
		jumpable = value
		tooltip_text = tr("Click: jump there") if value else tr("Click: whole route, or around you")

## Shows what lies behind the window through the land (R428); the route and riders stay as solid.
var see_through: bool = false:
	set(value):
		see_through = value
		clip_contents = value
		queue_redraw()
		_redraw_map()

## Around the rider, north stays up rather than the direction of travel (R430).
var north_up: bool = false:
	set(value):
		north_up = value
		_buttons.show_state(north_up, not _follow)
		_redraw_map()

## The index into [constant RADII_M].
var _zoom: int = USUAL_ZOOM
## The part of a step the wheel has turned since the last.
var _wheel: float = 0.0
var _buttons: MapButtons = MapButtons.new()
## Metres east/north of the route start.
var _ghost: Vector2 = Vector2.ZERO
var _ghost_shown: bool = false
var _peers: Array[Dictionary] = []
var _track: PackedVector2Array = PackedVector2Array()
## The rider's segments' stretches of the track (R304), on its grid.
var _segments: Array[PackedVector2Array] = []
## The track's extent, for the whole-route view.
var _bounds: Rect2 = Rect2()
var _rider: Vector2 = Vector2.ZERO
## Direction of travel, radians clockwise from north.
var _heading: float = 0.0
## The land around the whole route, its rivers and roads over it, then the corridor in detail.
var _land: ArrayMesh
var _lines: Array[Dictionary] = []
var _corridor: ArrayMesh
var _background: Color = Color(0.15, 0.17, 0.16)
var _follow: bool = true:
	set(value):
		_follow = value
		_buttons.show_state(north_up, not value)
## The map, drawn in metres scaled by `_map_scale`: scaled when drawn rather than by the layer,
## so lines keep their widths in pixels. Each frame only moves and turns the layer.
var _map: Node2D = Node2D.new()
var _map_scale: Transform2D = Transform2D(Vector2.ZERO, Vector2.ZERO, Vector2.ZERO)
## The rider, ghost, north mark and caption over the map.
var _marks: Node2D = Node2D.new()


func set_track(track: PackedVector2Array) -> void:
	_track = track
	_zoom = USUAL_ZOOM
	_bounds = Rect2(_track[0], Vector2.ZERO) if not _track.is_empty() else Rect2()
	for point: Vector2 in _track:
		_bounds = _bounds.expand(point)
	_redraw_map()


## Marks the rider's segments (`OrqwaApp.segments()`, R304) in their colour over the route.
func set_segments(segments: Array) -> void:
	_segments.clear()
	for segment: Dictionary in segments:
		var stretch: PackedVector2Array = segment.get("track", PackedVector2Array())
		if stretch.size() >= 2:
			_segments.append(stretch)
	_redraw_map()


## Takes the maps from `OrqwaApp.minimap_mesh()`.
func set_map(map: Dictionary) -> void:
	_land = null
	_lines.clear()
	_corridor = null
	if not map.is_empty():
		_background = map["background"]
		var land: Dictionary = map["land"]
		_land = _mesh(land)
		var lines: Array = map["lines"]
		_lines.assign(lines)
		var corridor: Dictionary = map["corridor"]
		_corridor = _mesh(corridor)
	queue_redraw()
	_redraw_map()


## The ghost's position in metres east/north of the start, or hides it with `visible` false.
func set_ghost(position_m: Vector2, visible_on_map: bool) -> void:
	_ghost = position_m
	_ghost_shown = visible_on_map
	_marks.queue_redraw()


func set_rider(position_m: Vector2, heading: float) -> void:
	_rider = position_m
	_heading = heading
	_place_map()


## Marks the current authenticated group riders without rebuilding the background map.
func set_group_riders(peers: Array) -> void:
	_peers.assign(peers)
	_marks.queue_redraw()


func _ready() -> void:
	mouse_filter = MOUSE_FILTER_STOP
	jumpable = jumpable
	add_child(_map)
	add_child(_marks)
	_map.draw.connect(_draw_map)
	_marks.draw.connect(_draw_marks)
	add_child(_buttons)
	_buttons.place()
	_buttons.zoomed.connect(zoom)
	_buttons.whole_route_chosen.connect(show_whole_route)
	_buttons.north_up_chosen.connect(
		func(on: bool) -> void:
			north_up = on
			north_up_changed.emit(on)
	)
	resized.connect(_redraw_map)


func _gui_input(event: InputEvent) -> void:
	var click: InputEventMouseButton = event as InputEventMouseButton
	if click == null or not click.pressed:
		return
	if click.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
		# A touchpad sends a swipe as many parts of a step.
		var part: float = click.factor if click.factor > 0.0 else 1.0
		_wheel += -part if click.button_index == MOUSE_BUTTON_WHEEL_UP else part
		if absf(_wheel) >= 1.0:
			zoom(int(signf(_wheel)))
			_wheel = 0.0
		accept_event()
		return
	if click.button_index != MOUSE_BUTTON_LEFT:
		return
	# In a simulated ride a click jumps there; the buttons still switch the view.
	if jumpable:
		jump_requested.emit(_view().affine_inverse() * click.position)
	else:
		show_whole_route(_follow)
	accept_event()


## The whole route, or the stretch around the rider.
func show_whole_route(whole: bool) -> void:
	_follow = not whole
	_redraw_map()


## Zooms `steps` out, or in if negative. Out past the whole route shows that; in from it shows
## the rider's surroundings again, at the furthest zoom that is nearer than it.
func zoom(steps: int) -> void:
	var furthest: int = _furthest_zoom()
	if steps < 0:
		_zoom = maxi(mini(_zoom, furthest) + steps, 0) if _follow else furthest
		show_whole_route(false)
	elif _follow and _zoom + steps > furthest:
		show_whole_route(true)
	elif _follow:
		_zoom += steps
		_redraw_map()


## The furthest zoom that still draws the road larger than the whole route's view does.
func _furthest_zoom() -> int:
	var whole: float = _whole_scale()
	var furthest: int = 0
	for i: int in range(RADII_M.size()):
		if minf(size.x, size.y) / 2.0 / RADII_M[i] > whole:
			furthest = i
	return furthest


## The pixels per metre at which the whole route fits above the buttons.
func _whole_scale() -> float:
	var extent: Vector2 = _bounds.size.max(Vector2(1, 1))
	var shown: Vector2 = size - Vector2(0, _below())
	# A short map, beside many panels, keeps most of its height for the route.
	var padding: Vector2 = (shown * 0.15).min(Vector2(PADDING, PADDING))
	var available: Vector2 = (shown - padding * 2.0).max(Vector2(1, 1))
	return minf(available.x / extent.x, available.y / extent.y)


## The height left free for the buttons below the whole route: none on a short map.
func _below() -> float:
	return BUTTONS_HEIGHT if size.y >= 4.0 * BUTTONS_HEIGHT else 0.0


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color(_background, LAND_LEFT if see_through else 1.0))


## Draws the map again at the view's current scale, after the map, the track, the view or the
## size changed.
func _redraw_map() -> void:
	_map_scale = Transform2D().scaled(_view().get_scale())
	_map.queue_redraw()
	_place_map()


## Moves and turns the map drawn at `_map_scale` to where the view has it now: the view is that
## scale followed by a turn and a shift, which leave the lines as they were drawn.
func _place_map() -> void:
	_marks.queue_redraw()
	if is_zero_approx(_map_scale.x.x):
		return
	_map.transform = _view() * _map_scale.affine_inverse()


func _draw_map() -> void:
	if is_zero_approx(_map_scale.x.x):
		return
	# Over the background, which shows through too.
	var land: Color = Color(1, 1, 1, LAND_LEFT if see_through else 1.0)
	if _land != null:
		_map.draw_mesh(_land, null, _map_scale, land)
	for line: Dictionary in _lines:
		var points: PackedVector2Array = line["points"]
		var width: float = line["width"]
		var color: Color = line["color"]
		color.a *= LINES_LEFT if see_through else 1.0
		_map.draw_polyline(_map_scale * points, color, width, true)
	if _corridor != null:
		_map.draw_mesh(_corridor, null, _map_scale, land)
	if _track.size() >= 2:
		var track: PackedVector2Array = _map_scale * _track
		_map.draw_polyline(track, Color(0, 0, 0, 0.35), 6.0, true)
		_map.draw_polyline(track, TRACK_COLOR, 3.5, true)
		for stretch: PackedVector2Array in _segments:
			_map.draw_polyline(_map_scale * stretch, Color(0, 0, 0, 0.5), 8.0, true)
			_map.draw_polyline(_map_scale * stretch, UiTheme.SEGMENT_COLOR, 4.5, true)
		_map.draw_circle(track[0], 5.0, START_COLOR)
		_map.draw_circle(track[track.size() - 1], 5.0, FINISH_COLOR)


func _draw_marks() -> void:
	var view: Transform2D = _view()
	for peer: Dictionary in _peers:
		if not peer.has("x"):
			continue
		var id: int = peer["id"]
		var east: float = peer["x"]
		var north: float = peer["y"]
		var position: Vector2 = view * Vector2(east, north)
		_draw_mark(position, UiTheme.group_color(id))
	if _ghost_shown:
		_draw_mark(view * _ghost, UiTheme.GHOST_COLOR)
	var turning: bool = _follow and not north_up
	_draw_rider(view * _rider, 0.0 if turning else _heading)
	if turning:
		_draw_north(view)


## Another rider's dot, ringed as on the profile: an orange one was lost on the route.
func _draw_mark(at: Vector2, color: Color) -> void:
	_marks.draw_circle(at, 7.5, Color(0, 0, 0, 0.8))
	_marks.draw_circle(at, 6.5, Color.WHITE)
	_marks.draw_circle(at, 4.5, color)


## Coloured triangles `{vertices, colors}` as a mesh; null without any.
static func _mesh(triangles: Dictionary) -> ArrayMesh:
	var vertices: PackedVector2Array = triangles["vertices"]
	if vertices.is_empty():
		return null
	var arrays: Array = []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_COLOR] = triangles["colors"]
	var mesh: ArrayMesh = ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## An arrow pointing in the direction of travel (`angle` clockwise from screen up).
func _draw_rider(center: Vector2, angle: float) -> void:
	var tip: Vector2 = Vector2(0, -11).rotated(angle)
	var left: Vector2 = Vector2(-7, 8).rotated(angle)
	var right: Vector2 = Vector2(7, 8).rotated(angle)
	var notch: Vector2 = Vector2(0, 4).rotated(angle)
	var arrow: PackedVector2Array = PackedVector2Array(
		[center + tip, center + right, center + notch, center + left]
	)
	_marks.draw_circle(center, 14.0, Color(0, 0, 0, 0.25))
	_marks.draw_colored_polygon(arrow, Color.WHITE)
	_marks.draw_polyline(arrow + PackedVector2Array([center + tip]), UiTheme.ACCENT, 1.5, true)


## A small "N" at the edge showing where north is in the rotated close view.
func _draw_north(view: Transform2D) -> void:
	var north: Vector2 = (view.basis_xform(Vector2(0, 1))).normalized()
	var center: Vector2 = size / 2.0
	var position: Vector2 = center + north * (minf(size.x, size.y) / 2.0 - 18.0)
	_marks.draw_circle(position, 10.0, Color(0, 0, 0, 0.45))
	var font: Font = get_theme_default_font()
	_marks.draw_string(
		font, position + Vector2(-4.5, 4.5), "N", HORIZONTAL_ALIGNMENT_LEFT, -1, 12, Color.WHITE
	)


## Map metres to control pixels: around the rider, heading or north up, or the whole route.
func _view() -> Transform2D:
	if not _follow and _track.size() >= 2:
		var fit: float = _whole_scale()
		return (
			Transform2D()
			. translated(-_bounds.get_center())
			. scaled(Vector2(fit, -fit))
			. translated((size - Vector2(0, _below())) / 2.0)
		)
	var scale_px: float = (minf(size.x, size.y) / 2.0) / RADII_M[_zoom]
	if north_up:
		return Transform2D().translated(-_rider).scaled(Vector2(scale_px, -scale_px)).translated(
			size / 2.0
		)
	# Turning the map by the heading (counter-clockwise in map space) puts travel at the top.
	return (
		Transform2D()
		. translated(-_rider)
		. rotated(_heading)
		. scaled(Vector2(scale_px, -scale_px))
		. translated(size / 2.0 + Vector2(0, size.y * 0.15))
	)
