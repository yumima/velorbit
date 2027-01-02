class_name RideCard
extends Control
## A saved ride's summary card (R366): a picture to post with it, as platforms take no
## pictures with an uploaded activity. The course on its map, the ride's name, date and key
## figures, the elevation profile, and Velorbit's wordmark. Always dark, so a card looks the same
## whichever appearance the rider chose. The course is shown without its ends, often the rider's
## home (R367, `OrqwaApp.card_course()`), so never on its stored map picture, which has the whole
## route drawn in.

## The card's size: as wide as the ride's shot of the world, so the two sit well together.
const SIZE: Vector2i = Vector2i(1600, 900)
const BACKGROUND: Color = PathCard.BACKGROUND
const TEXT: Color = Color(0.95, 0.96, 0.97)
const MUTED: Color = Color(0.62, 0.67, 0.73)
const MARGIN: float = 56.0
const PROFILE_HEIGHT: float = 150.0
## The map's share of the card's width.
const MAP_WIDTH: float = 880.0
## Over how much road the profile's colour is taken: a climb reads as one colour.
const GRADE_WINDOW_M: float = 600.0
const KM_PER_MILE: float = 1.609344
const METERS_PER_FOOT: float = 0.3048
const WORDMARK: Texture2D = preload("res://assets/brand/velorbit-wordmark-dark.svg")

## The course of the ride whose card was drawn last, by the ride's path: a group may have loaded
## its next course by the time the rider renames the ride (R427).
static var _ridden: Dictionary = {}
## The name on that card.
static var _named: String = ""

var _profile: PackedVector2Array = PackedVector2Array()
var _profile_box: Control = Control.new()


## Draws the card of the ride saved at `path` and saves it beside the ride, with `orqwa`'s
## loaded course: right after the ride, or after the rider renamed it in its summary.
static func keep(orqwa: OrqwaApp, tree: SceneTree, path: String) -> void:
	var ride: Dictionary = {}
	for entry: Dictionary in orqwa.history():
		if entry["path"] == path:
			ride = entry
	if ride.is_empty():
		return
	remember(orqwa, path)
	var course: Dictionary = _ridden[path]
	_named = ride["name"]
	var imperial: bool = orqwa.profile().get("units", "metric") == "imperial"
	var png: PackedByteArray = await render(tree, ride, course, imperial)
	if not png.is_empty():
		orqwa.save_ride_card(path, png)


## Holds on to the loaded course as the one the ride saved at `path` was ridden on.
static func remember(orqwa: OrqwaApp, path: String) -> void:
	if not _ridden.has(path):
		_ridden = {path: orqwa.card_course()}


## Draws the card of the ride saved at `path` again if the rider has renamed the ride since:
## only the ride whose card was drawn last, as no other's course is known.
static func refresh(orqwa: OrqwaApp, tree: SceneTree, path: String) -> void:
	if not _ridden.has(path) or orqwa.ride_pictures(path).is_empty():
		return
	for entry: Dictionary in orqwa.history():
		if entry["path"] == path and entry["name"] != _named:
			await keep(orqwa, tree, path)


## Draws the card of `ride` (an `OrqwaApp.history()` entry) and returns it as PNG, with what
## `course` shows of its course (`OrqwaApp.card_course()`; empty without one, as for a workout
## on its own), in miles and feet when `imperial`. Empty with no renderer to draw with
## (headless).
static func render(
	tree: SceneTree, ride: Dictionary, course: Dictionary, imperial: bool
) -> PackedByteArray:
	if DisplayServer.get_name() == "headless":
		return PackedByteArray()
	var track: PackedVector2Array = course.get("track", PackedVector2Array())
	var map: Dictionary = course.get("map", {})
	var map_png: PackedByteArray = await MapPreview.capture(tree, map, track, false)
	var view: SubViewport = SubViewport.new()
	view.size = SIZE
	view.transparent_bg = false
	view.render_target_update_mode = SubViewport.UPDATE_ONCE
	view.msaa_2d = Viewport.MSAA_4X
	var card: RideCard = RideCard.new()
	card.build(ride, course, map_png, imperial)
	view.add_child(card)
	tree.root.add_child(view)
	await RenderingServer.frame_post_draw
	await RenderingServer.frame_post_draw
	var image: Image = view.get_texture().get_image()
	view.queue_free()
	if image == null or image.is_empty():
		return PackedByteArray()
	return image.save_png_to_buffer()


## Lays the card out for `ride`, as [method render] describes, on the map picture `map_png`.
func build(ride: Dictionary, course: Dictionary, map_png: PackedByteArray, imperial: bool) -> void:
	theme = UiTheme.build()
	size = Vector2(SIZE)
	var track: PackedVector2Array = course.get("track", PackedVector2Array())
	var profile: PackedVector2Array = course.get("profile", PackedVector2Array())
	_profile = profile
	var background: ColorRect = ColorRect.new()
	background.color = BACKGROUND
	background.size = size
	add_child(background)
	var left: float = 0.0
	if track.size() >= 2:
		var map: PathCard = PathCard.new()
		var texture: Texture2D = PathCard.map_texture(map_png)
		# The map in its own proportions, as tall as fits; a track without one, square.
		var width: float = MAP_WIDTH - MARGIN
		var aspect: float = 1.0 if texture == null else texture.get_size().aspect()
		var height: float = minf(width / aspect, SIZE.y - 2.0 * MARGIN)
		map.size = Vector2(height * aspect, height)
		map.position = Vector2(MARGIN, (SIZE.y - height) / 2.0)
		map.set_map_texture(texture)
		map.set_track(track)
		map.set_profile(profile)
		map.hide_ends()
		add_child(map)
		left = MARGIN + map.size.x
	var column: VBoxContainer = VBoxContainer.new()
	column.position = Vector2(left + MARGIN, MARGIN)
	column.size = Vector2(SIZE.x - left - 2.0 * MARGIN, SIZE.y - 2.0 * MARGIN)
	column.add_theme_constant_override("separation", 14)
	add_child(column)
	var title: String = str(ride.get("name", "")).strip_edges()
	if title.is_empty():
		title = str(ride.get("route", ""))
	var name_label: Label = _label(title, 44, TEXT)
	name_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	name_label.max_lines_visible = 2
	column.add_child(name_label)
	var start: int = ride.get("start_unix_s", 0)
	column.add_child(_label(UiTheme.date(start), 24, MUTED))
	var figures: GridContainer = GridContainer.new()
	figures.columns = 2
	figures.add_theme_constant_override("h_separation", 48)
	figures.add_theme_constant_override("v_separation", 20)
	for figure: Array in _figures(ride, imperial):
		var cell: VBoxContainer = VBoxContainer.new()
		cell.custom_minimum_size = Vector2(240, 0)
		cell.add_theme_constant_override("separation", 0)
		var caption: Label = _label(str(figure[0]).to_upper(), 18, MUTED)
		cell.add_child(caption)
		var text: String = figure[1]
		cell.add_child(_label(text, 48, TEXT))
		figures.add_child(cell)
	var gap: Control = Control.new()
	gap.custom_minimum_size = Vector2(0, 16)
	column.add_child(gap)
	column.add_child(figures)
	var filler: Control = Control.new()
	filler.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(filler)
	if profile.size() >= 2:
		_profile_box.custom_minimum_size = Vector2(0, PROFILE_HEIGHT)
		_profile_box.draw.connect(_draw_profile)
		column.add_child(_profile_box)
	var mark: TextureRect = TextureRect.new()
	mark.texture = WORDMARK
	mark.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	mark.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	mark.custom_minimum_size = Vector2(170, 40)
	mark.size_flags_horizontal = Control.SIZE_SHRINK_END
	column.add_child(mark)


## The figures the card shows, `[caption, text]`, as the ride summary has them.
func _figures(ride: Dictionary, imperial: bool) -> Array[Array]:
	var distance_m: float = ride.get("distance_m", 0.0)
	var distance_km: float = distance_m / 1000.0
	var gain_m: float = ride.get("elevation_gain_m", 0.0)
	var elapsed_s: float = ride.get("elapsed_s", 0.0)
	var figures: Array[Array] = [
		[
			tr("Distance"),
			"%.1f mi" % (distance_km / KM_PER_MILE) if imperial else "%.1f km" % distance_km
		],
		[tr("Time"), UiTheme.duration(elapsed_s)],
		[
			tr("Climbing"),
			"%d ft" % roundi(gain_m / METERS_PER_FOOT) if imperial else "%d m" % roundi(gain_m)
		],
	]
	if ride.get("avg_power") != null:
		var watts: float = ride["avg_power"]
		figures.append([tr("Avg power"), "%d W" % roundi(watts)])
	if ride.get("avg_heart_rate") != null:
		var bpm: float = ride["avg_heart_rate"]
		figures.append([tr("Avg heart rate"), "%d bpm" % roundi(bpm)])
	if ride.get("avg_cadence") != null and figures.size() < 6:
		var rpm: float = ride["avg_cadence"]
		figures.append([tr("Avg cadence"), "%d rpm" % roundi(rpm)])
	return figures


func _label(text: String, font_size: int, color: Color) -> Label:
	var label: Label = Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = text
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	return label


## The course's elevation, filled in the colours of its gradient.
func _draw_profile() -> void:
	var area: Vector2 = _profile_box.size
	var first: Vector2 = _profile[0]
	var last: Vector2 = _profile[_profile.size() - 1]
	var low: float = INF
	var high: float = -INF
	for point: Vector2 in _profile:
		low = minf(low, point.y)
		high = maxf(high, point.y)
	# A flat course still shows a band, not a line on the floor.
	var span: float = maxf(high - low, 50.0)
	var distance: float = maxf(last.x - first.x, 1.0)
	var colors: PackedColorArray = ElevationProfile.colors_of(_profile, GRADE_WINDOW_M)
	var at: Callable = func(point: Vector2) -> Vector2:
		return Vector2(
			(point.x - first.x) / distance * area.x,
			area.y - 8.0 - (point.y - low) / span * (area.y - 16.0)
		)
	for i: int in range(_profile.size() - 1):
		var a: Vector2 = at.call(_profile[i])
		var b: Vector2 = at.call(_profile[i + 1])
		_profile_box.draw_primitive(
			PackedVector2Array([a, b, Vector2(b.x, area.y), Vector2(a.x, area.y)]),
			PackedColorArray([colors[i], colors[i + 1], colors[i + 1], colors[i]]),
			PackedVector2Array()
		)
