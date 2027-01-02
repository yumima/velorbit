extends SceneTree
## Riding without the 3D world (R426): the switch at the lower right, the map, elevation and
## curves in its place, the computer's setting, and the suggestion on weak graphics.
## Run: godot --headless --path app -s res://tests/ride_flat_smoke.gd
## With a display and SCREENSHOT_DIR it also saves pictures of both views, on the route file in
## SCREENSHOT_ROUTE with its map downloaded if set.

const MAIN: String = "res://scenes/main.tscn"
const TIMEOUT_S: float = 60.0
## With a real route, whose map and terrain are downloaded first.
const ROUTE_TIMEOUT_S: float = 300.0
const COURSE_OPTIONS: Dictionary = {
	"time": "Midday", "weather": "Clear", "camera": 0, "flat_descents": false
}

var _failed: bool = false
var _main: Control
var _orqwa: OrqwaApp
var _world: RideWorld
var _ride: RideScreen
var _flat: RideFlatView


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	TranslationServer.set_locale("en")
	# This computer's settings from nothing: the suggestion comes only until it is answered.
	var cache: String = OS.get_user_data_dir().path_join("flat-cache")
	DirAccess.remove_absolute(cache.path_join("velorbit/computer.toml"))
	OS.set_environment("XDG_CACHE_HOME", cache)
	root.gui_embed_subwindows = true
	root.size = Vector2i(1280, 800)
	_main = (load(MAIN) as PackedScene).instantiate() as Control
	root.add_child(_main)
	await process_frame
	_orqwa = _main.get_node("Orqwa")
	_world = _main.get_node("World")
	_ride = _main.get_node("RideScreen")
	_flat = _ride.get("_flat")
	_orqwa.set_graphics_quality("low")
	_slow_start_is_left_out()
	_skips_unasked()
	await _advice()
	_orqwa.set_draw_3d(true)
	await _load_course()
	_begin()
	await _switching()
	await _saves_without_3d()
	await _setting_off()
	await _no_world_built()
	await _skips_on_tablets()
	_orqwa.set_draw_3d(true)
	_main.free()
	if not _failed:
		print("RIDE FLAT SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## A slow start alone says nothing about the graphics; frames that stay slow do.
func _slow_start_is_left_out() -> void:
	var watch: FrameWatch = FrameWatch.new()
	var told: float = 0.0
	for _frame: int in range(140):
		told = maxf(told, watch.frame(0.1))
	for _frame: int in range(1800):
		told = maxf(told, watch.frame(1.0 / 60.0))
	_check(told == 0.0, "a slow start is not held against the graphics")
	for _frame: int in range(160):
		told = maxf(told, watch.frame(0.1))
	_check(absf(told - 0.1) < 0.02, "lasting 10 fps is measured: %f" % told)


## Where nobody is asked, weak graphics turn 3D off by themselves, until measured faster (R433).
func _skips_unasked() -> void:
	var advice: GraphicsAdvice = _main.get_node("StartPage").get("_advice")
	GraphicsAdvice.skips = true
	_orqwa.note_graphics_speed(GraphicsAdvice.adapter(), 0.1)
	_check(not advice.ask(), "a tablet is not asked")
	(_main.get_node("StartPage") as StartPage).refresh()
	_check(not _orqwa.draw_3d(), "its 3D is off")
	_orqwa.note_graphics_speed(GraphicsAdvice.adapter(), 0.02)
	GraphicsAdvice.settle(_orqwa)
	if not GraphicsAdvice.software():
		_check(_orqwa.draw_3d(), "and on again once the graphics manage")
	GraphicsAdvice.skips = false
	_orqwa.note_graphics_speed(GraphicsAdvice.adapter(), 0.1)


## Measured too slow, riding without 3D is suggested once; the answer is the setting.
func _advice() -> void:
	var advice: GraphicsAdvice = _main.get_node("StartPage").get("_advice")
	var adapter: String = GraphicsAdvice.adapter()
	_check(not _orqwa.note_graphics_speed(adapter, 0.02), "50 fps is enough")
	if not GraphicsAdvice.software():
		_check(not advice.ask(), "nothing to suggest on graphics that manage")
	_check(_orqwa.note_graphics_speed(adapter, 0.1), "10 fps is too slow")
	_check(advice.ask() and advice.visible, "weak graphics: riding without 3D is suggested")
	advice.get_ok_button().pressed.emit()
	await process_frame
	_check(not _orqwa.draw_3d(), "accepted, 3D is off")
	_check(not advice.ask(), "and it is not asked again")
	var settings: GraphicsSettings = GraphicsSettings.new()
	root.add_child(settings)
	settings.bind(_orqwa)
	var box: CheckBox = settings.get("_draw_3d")
	_check(not box.button_pressed, "the settings show it")
	box.button_pressed = true
	_check(_orqwa.draw_3d(), "and turn it on again")
	var note: Label = settings.get("_power_note")
	_check(note.visible and note.text.contains("too weak"), "with a warning: %s" % note.text)
	settings.free()


func _load_course() -> void:
	var xml: String = "<gpx><trk><name>Flat view</name><trkseg>"
	for i: int in range(200):
		var lat: float = 46.0 + i * 10.0 / 111195.0
		var lon: float = 7.0 + sin(i * 0.05) * 0.002
		var ele: float = 500.0 + 30.0 * sin(i * 0.04)
		xml += '<trkpt lat="%f" lon="%f"><ele>%f</ele></trkpt>' % [lat, lon, ele]
	var path: String = OS.get_user_data_dir().path_join("flat.gpx")
	var file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	file.store_string(xml + "</trkseg></trk></gpx>")
	file.close()
	var ready: Array[bool] = [false]
	_orqwa.world_ready.connect(func(_info: Dictionary) -> void: ready[0] = true)
	var pictured: String = OS.get_environment("SCREENSHOT_ROUTE")
	_orqwa.load_route(path if pictured.is_empty() else pictured, pictured.is_empty())
	await _wait_until(func() -> bool: return ready[0], "the course's world is built")
	_check(_orqwa.connect_fake_trainer(250.0, 85.0), "fake trainer connected")


func _begin() -> void:
	_check(_orqwa.start_ride(false, {"kind": "none"}), "ride started")
	(_main.get_node("StartPage") as StartPage).ride_started.emit(COURSE_OPTIONS.duplicate())


func _switching() -> void:
	await _settle()
	_check(_world.visible and not root.disable_3d, "a ride starts in 3D")
	_check(_flat.is_visible_in_tree(), "with the switch in sight")
	var bounds: Rect2 = _flat.get_global_rect()
	_check(
		bounds.end.x > _ride.size.x * 0.9 and bounds.position.y > _ride.size.y * 0.85,
		"at the lower right: %s" % bounds
	)
	var side: Rect2 = (_ride.get_node("RightColumnScroll") as Control).get_global_rect()
	_check(not side.intersects(bounds), "clear of the map's column: %s, %s" % [side, bounds])
	await _picture("3d")
	while not _world.is_free_camera():
		_world.cycle_camera()
	await _press_3d()
	_check(not _world.is_free_camera(), "the free camera gives the gear keys back")
	await create_timer(2.5).timeout
	await _click_at_the_edge()
	_check(not _world.visible and root.disable_3d, "off draws nothing 3D")
	var map: Control = _ride.get("_minimap")
	var profile: Control = _ride.get("_profile")
	var charts: RideChartPanel = _ride.get("_charts")
	for size: Vector2i in [Vector2i(1024, 640), Vector2i(1600, 900), Vector2i(1280, 800)]:
		root.size = size
		await _settle()
		_layout(map, profile, charts, size)
	# A small group, posed along the road from the rider's own state.
	var here: float = _orqwa.ride_state()["position_m"]
	var names: PackedStringArray = ["Ada", "Ben", "Cleo"]
	var peers: Array = []
	for i: int in range(names.size()):
		_orqwa.jump_to_distance(here + 120.0 * (i + 1))
		var peer: Dictionary = _orqwa.ride_state().duplicate(true)
		var own: Dictionary = {
			"id": i + 1,
			"generation": "1",
			"name": names[i],
			"gap_m": 120.0 * (i + 1),
			"speed_kmh": 24.0,
			"power_w": 210.0,
			"watts_per_kg": 3.0,
			"cadence": 85.0,
			"effort": 4.0,
		}
		peer.merge(own, true)
		peers.append(peer)
	_orqwa.jump_to_distance(here)
	# The ride's own update would take these made-up riders away again.
	_ride.set_process(false)
	var riders: GroupRidersPanel = _ride.get("_group_riders")
	riders.show_riders(peers, false)
	map.call("set_group_riders", peers)
	profile.call("set_group_riders", peers)
	await _settle()
	for size: Vector2i in [Vector2i(1024, 640), Vector2i(1280, 800)]:
		root.size = size
		await _settle()
		_layout(map, profile, charts, size)
		if size.x == 1024:
			await _picture("narrow")
	var clear: Button = _flat.get("_clear")
	# As on a desktop that shows windows see-through, which the test's does not.
	clear.show()
	await _picture("off")
	(map as Minimap).north_up = true
	(map as Minimap).zoom(1)
	await _picture("north-up")
	(map as Minimap).show_whole_route(true)
	await _picture("whole-route")
	(map as Minimap).show_whole_route(false)
	(map as Minimap).zoom(-1)
	(map as Minimap).north_up = false
	await _see_through(map)
	_ride.set_process(true)
	var power: PackedVector2Array = charts.chart.get("_power")
	_check(power.size() >= 2, "the power curve follows the ride")
	var before: float = _orqwa.ride_state()["position_m"]
	await create_timer(1.0).timeout
	var after: float = _orqwa.ride_state()["position_m"]
	_check(after > before and not _orqwa.is_paused(), "the ride goes on: %s, %s" % [before, after])
	# The overlay takes the whole screen and gives it back as it was.
	_ride.set_overlay(true)
	_check(not _flat.visible, "the overlay hides the switch")
	_ride.set_overlay(false)
	await _settle()
	_check(_flat.visible and charts.is_visible_in_tree(), "and brings the map view back")
	await _press_3d()
	await _settle()
	_check(_world.visible and not root.disable_3d, "on draws the world again")
	_check(not charts.visible, "the curves are for the map view")
	_check(side.encloses(map.get_global_rect()), "the map is back at the side")


## Alone, the map reaches under the empty right column, and still takes the clicks there.
func _click_at_the_edge() -> void:
	var map: Control = _ride.get("_minimap")
	map.set("jumpable", false)
	var followed: bool = map.get("_follow")
	var at: Vector2 = map.get_global_rect().end - Vector2(40.0, map.size.y * 0.5)
	for pressed: bool in [true, false]:
		var click: InputEventMouseButton = InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.pressed = pressed
		click.position = at
		click.global_position = at
		root.push_input(click, true)
	await _settle()
	var now: bool = map.get("_follow")
	_check(now != followed, "a click at the map's right edge reaches it")
	map.set("_follow", followed)
	map.set("jumpable", true)


## What lies behind the window shows through the map, the figures stay readable, and the window
## is as it was afterwards (R428).
func _see_through(map: Control) -> void:
	_check(Engine.max_fps == 30, "half the frames do without 3D")
	var opaque: ColorRect = _main.get("_opaque")
	var clear: Button = _flat.get("_clear")
	clear.show()
	_flat.set_see_through(true)
	await _settle()
	_check(root.transparent_bg and not opaque.visible, "the window lets through what is behind")
	var bounds: Rect2 = _flat.get_global_rect()
	_check(_ride.get_global_rect().encloses(bounds), "the switches fit: %s" % bounds)
	if DisplayServer.get_name() != "headless":
		_check(root.always_on_top, "and stays in front")
		await RenderingServer.frame_post_draw
		var image: Image = root.get_texture().get_image()
		var land: Vector2 = map.get_global_rect().position + Vector2(40, 40)
		var on_map: float = image.get_pixelv(Vector2i(land)).a
		_check(on_map < 0.6, "the land is see-through: alpha %f" % on_map)
		var figures: Control = _ride.get_node("HudColumn/MetricsPanel")
		var at: Vector2i = Vector2i(figures.get_global_rect().get_center())
		_check(image.get_pixelv(at).a > 0.6, "the figures are not")
		await _picture("see-through")
	# Full screen hides what is behind, so it ends the see-through map.
	var filled: bool = _orqwa.fullscreen()
	_main.call("_toggle_fullscreen")
	await _settle()
	_check(not _flat.sees_through(), "full screen draws the map solid again")
	FullScreen.set_on(root, _orqwa, filled)
	_flat.set_see_through(true)
	_main.call("_set_overlay", true)
	await _settle()
	var overlay: bool = root.borderless or DisplayServer.get_name() == "headless"
	_check(not _flat.sees_through() and overlay, "the overlay takes over from it")
	_main.call("_set_overlay", false)
	await _settle()
	_check(opaque.visible and not root.always_on_top, "and leaves a plain window")
	_flat.set_see_through(true)
	await _settle()
	_flat.set_see_through(false)
	await _settle()
	_check(opaque.visible and not root.transparent_bg, "off, nothing shows through")
	_check(not root.always_on_top, "and the window is one like others")


## The map is the main thing, over the elevation and the curves, none over another panel.
func _layout(map: Control, profile: Control, charts: Control, size: Vector2i) -> void:
	var rects: Array[Rect2] = [
		(_ride.get_node("HudColumn/MetricsPanel") as Control).get_global_rect(),
		(map.get_parent() as Control).get_global_rect(),
		(profile.get_parent().get_parent() as Control).get_global_rect(),
		charts.get_global_rect(),
		_flat.get_global_rect(),
	]
	var screen: Rect2 = _ride.get_global_rect()
	for i: int in range(rects.size()):
		_check(screen.encloses(rects[i]), "%s: panel %d on screen: %s" % [size, i, rects[i]])
		for j: int in range(i):
			_check(not rects[i].intersects(rects[j]), "%s: panels %d, %d apart" % [size, j, i])
	var beside: ScrollContainer = _ride.get_node("RightColumnScroll")
	var shown: Array[Node] = _ride.get_node("RightColumnScroll/RightColumn").get_children().filter(
		func(panel: Control) -> bool: return panel.visible
	)
	if not shown.is_empty():
		for i: int in range(1, 4):
			_check(not beside.get_global_rect().intersects(rects[i]), "%s: beside %d" % [size, i])
	if size.x >= 1200:
		_check(rects[1].get_area() > rects[2].get_area(), "%s: the map is larger" % size)
	_check(rects[1].size.y > rects[3].size.y, "%s: and taller than the curves" % size)


## A ride finished without 3D is saved as any other, and the next page gets its 3D back.
func _saves_without_3d() -> void:
	await _press_3d()
	await _settle()
	var saved: Array[bool] = [false]
	_orqwa.ride_saved.connect(func(_path: String) -> void: saved[0] = true)
	_ride.call("_finish_ride")
	await _wait_until(func() -> bool: return saved[0], "the ride is saved")
	await _settle()
	_main.call("_back_home")
	_check(not root.disable_3d, "3D is given back after the ride")
	_check(Engine.max_fps == 60, "and the frame limit")


## Off in the settings: rides start on the map, and the switch is dimmed.
func _setting_off() -> void:
	_orqwa.set_draw_3d(false)
	_begin()
	await _settle()
	_check(not _world.visible and _ride.is_flat(), "a ride starts without 3D")
	var toggle: Button = _flat.get("_toggle")
	_check(toggle.disabled and toggle.text == "3D OFF", "and the switch is off and dimmed")
	TranslationServer.set_locale("de")
	await _settle()
	var clear: Button = _flat.get("_clear")
	_check(clear.text == "DURCHSICHTIGE KARTE", "in the language set later: %s" % clear.text)
	TranslationServer.set_locale("en")
	await _settle()
	_check(not clear.disabled, "the map's own switch is not dimmed")
	_check(toggle.tooltip_text.contains("Settings"), "saying where 3D was turned off")
	await _picture("muted")
	_orqwa.abort_ride()
	_main.call("_back_home")
	# A workout on its own has neither switch nor camera.
	var workout: Dictionary = {"kind": "power", "watts": 150.0}
	_ride.begin({"workout": workout, "on_course": false})
	var cameras: RideCameraControls = _ride.get("_cameras")
	var bar: CameraBar = cameras.get("_buttons")
	_check(not bar.visible and not _flat.visible, "no camera buttons or switch in a workout")


## With 3D off, Ride starts a course at once, with no world built for it.
func _no_world_built() -> void:
	var saved: Array[String] = [""]
	_orqwa.course_added.connect(func(path: String) -> void: saved[0] = path)
	_orqwa.save_course()
	await _wait_until(func() -> bool: return not saved[0].is_empty(), "the course is kept")
	var loaded: Array[bool] = [false]
	_orqwa.route_loaded.connect(func(_info: Dictionary) -> void: loaded[0] = true)
	_orqwa.open_course(saved[0])
	await _wait_until(func() -> bool: return loaded[0], "the course opens")
	var start: StartPage = _main.get_node("StartPage")
	start.set("_pending_ride", [COURSE_OPTIONS.duplicate(), {"kind": "none"}])
	var detail: CourseDetail = start.get("_detail")
	detail.build()
	await _wait_until(func() -> bool: return _ride.visible, "the ride starts")
	await _settle()
	_check(_orqwa.world_chunk_count() == 0, "without a world")
	_check(_ride.is_flat() and not _orqwa.is_paused(), "on the map, and going")
	_orqwa.set_draw_3d(true)
	await _settle()
	var toggle: Button = _flat.get("_toggle")
	_check(toggle.disabled, "3D cannot come on in a ride without a world")
	_orqwa.abort_ride()
	_main.call("_back_home")


## A tablet found too slow during a ride goes on with the map; the button brings 3D back, and
## from then on it stays (R433).
func _skips_on_tablets() -> void:
	_main.free()
	DirAccess.remove_absolute(
		OS.get_environment("XDG_CACHE_HOME").path_join("velorbit/computer.toml")
	)
	_main = (load(MAIN) as PackedScene).instantiate() as Control
	root.add_child(_main)
	await process_frame
	_orqwa = _main.get_node("Orqwa")
	_world = _main.get_node("World")
	_ride = _main.get_node("RideScreen")
	_flat = _ride.get("_flat")
	_orqwa.set_graphics_quality("low")
	GraphicsAdvice.skips = true
	await _load_course()
	_begin()
	await _settle()
	if GraphicsAdvice.software():
		print("Skipped: found slow during a ride, as the processor draws here")
	else:
		_check(not _ride.is_flat(), "not measured yet, a ride starts in 3D")
		var told: String = GraphicsAdvice.measured(_orqwa, 0.1, _flat)
		_check(told.contains("so it is off"), "the rider is told: %s" % told)
		_check(_ride.is_flat() and not _orqwa.is_paused(), "and rides on with the map")
		await _wait_until(func() -> bool: return not _world.visible, "the world goes")
		await _press_3d()
		GraphicsAdvice.settle(_orqwa)
		_check(_orqwa.draw_3d(), "brought back, 3D stays on")
		told = GraphicsAdvice.measured(_orqwa, 0.1, _flat)
		_check(not _ride.is_flat() and not told.is_empty(), "from then on it is only told")
	_orqwa.abort_ride()
	_main.call("_back_home")
	await _told_why()
	GraphicsAdvice.skips = false


## The first ride left without 3D says so, even if other messages come first, and only once.
func _told_why() -> void:
	DirAccess.remove_absolute(
		OS.get_environment("XDG_CACHE_HOME").path_join("velorbit/computer.toml")
	)
	_orqwa.note_graphics_speed(GraphicsAdvice.adapter(), 0.1)
	GraphicsAdvice.settle(_orqwa)
	var toast: Label = _ride.get_node("%ToastLabel")
	_begin()
	_ride.call("_show_toast", "Another message")
	await _settle()
	_check(_ride.is_flat() and toast.text == "Another message", "other messages come first")
	await _wait_until(
		func() -> bool: return toast.text.begins_with("3D is off"), "then why 3D is off"
	)
	_check(GraphicsAdvice.at_start(_orqwa).is_empty(), "told once")
	_orqwa.abort_ride()
	_main.call("_back_home")


## A click on the one button, which turns 3D the other way.
func _press_3d() -> void:
	var button: Button = _flat.get("_toggle")
	var was: bool = _ride.is_flat()
	_check(button.text == ("3D OFF" if was else "3D ON"), "it reads how 3D is: " + button.text)
	button.button_pressed = not button.button_pressed
	_check(_ride.is_flat() != was, "a click turns 3D the other way")
	# It goes once the ride's pictures of it are taken (R432).
	await _wait_until(func() -> bool: return _world.visible == was, "the world follows the button")


func _picture(name: String) -> void:
	var out: String = OS.get_environment("SCREENSHOT_DIR")
	if out.is_empty() or DisplayServer.get_name() == "headless":
		return
	await create_timer(1.0).timeout
	await RenderingServer.frame_post_draw
	root.get_texture().get_image().save_png(out.path_join("ride-3d-%s.png" % name))


func _settle() -> void:
	for i: int in range(5):
		await process_frame


func _wait_until(done: Callable, what: String) -> void:
	var real: bool = not OS.get_environment("SCREENSHOT_ROUTE").is_empty()
	var limit: float = ROUTE_TIMEOUT_S if real else TIMEOUT_S
	var deadline: int = Time.get_ticks_msec() + roundi(limit * 1000.0)
	while not done.call():
		if Time.get_ticks_msec() > deadline:
			_check(false, "timed out: " + what)
			return
		await process_frame


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("RIDE FLAT SMOKE TEST FAILED: " + what)
		_failed = true
