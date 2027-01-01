extends SceneTree
## Records the gear cassette (R363) on a real ride for the release notes: the bundled sample
## course with the fake trainer, shifting up to the hardest gear, pressing past it, and back
## down; once in the ride screen and once in the overlay. Every frame of each part is saved as
## a lossy WebP, cropped to the HUD, for scripts/animate_webp.py to join into one animation.
## Run with a fixed frame rate, so the animation keeps time however slowly frames render:
## xvfb-run godot --path app --rendering-driver vulkan --fixed-fps 8
##     -s res://tests/gear_demo.gd

## Frames between two shifts, and how long the start and the end are held.
const STEP_FRAMES: int = 5
const HOLD_FRAMES: int = 10
## Room around the HUD column in the ride screen's crop, showing the world behind it, and
## around the overlay's window, showing the app it floats over.
const MARGIN: int = 20
## What the overlay's see-through window is laid over: a plain stand-in for another app.
## WebP quality: text stays crisp, the world behind the panels costs little.
const QUALITY: float = 0.85
const DESK: Color = Color(0.42, 0.47, 0.53)
const TIMEOUT_S: float = 300.0

var _main: Control
var _orqwa: OrqwaApp
var _started: bool = false


func _initialize() -> void:
	_main = (load("res://scenes/main.tscn") as PackedScene).instantiate()
	root.add_child(_main)
	_run.call_deferred()


func _run() -> void:
	var out: String = OS.get_environment("DEMO_DIR")
	if out.is_empty():
		_fail("set DEMO_DIR")
		return
	_orqwa = _main.get_node("Orqwa")
	var start: StartPage = _main.get_node("StartPage")
	var world: RideWorld = _main.get_node("World")
	var screen: RideScreen = _main.get_node("RideScreen")
	start.ride_started.connect(func(_options: Dictionary) -> void: _started = true)
	_orqwa.set_graphics_quality("low")
	# Drawn by the processor here, 3D would first be advised against (R426).
	_orqwa.set_draw_3d(true)
	if not _orqwa.connect_fake_trainer(230.0, 88.0):
		_fail("fake trainer")
		return
	# A new data folder starts with the sample course (R95) and a rider on a single cog (R98).
	var course: Dictionary = _orqwa.courses()[0]
	start.call("_open_course", course)
	var detail: CourseDetail = start.get("_detail")
	if not await _until(func() -> bool: return not detail._loading_route, "course opened"):
		return
	detail.call("_ride", false)
	if not await _until(func() -> bool: return _started, "ride started"):
		return
	if not await _until(world.chunks_uploaded, "surroundings built"):
		return
	# Up to speed before recording.
	for _i: int in range(36):
		await process_frame

	var column: Control = screen.get_node("HudColumn")
	var crop: Rect2i = Rect2i(column.get_global_rect().grow(MARGIN))
	await _record(out.path_join("ride"), 1, func() -> Image: return _cropped(crop))

	# Near the easiest gear, so the overlay's part is as short as the ride screen's.
	while _gear() > 4:
		_orqwa.shift(-1)
		await process_frame
	screen.overlay_requested.emit(true)
	for _i: int in range(12):
		await process_frame
	await _record(out.path_join("overlay"), -1, _on_desk)
	screen.overlay_requested.emit(false)
	_orqwa.abort_ride()
	print("DEMO RECORDED")
	quit(0)


## Shifts towards one end (`toward` 1 the hardest, -1 the easiest), presses twice past it,
## and comes back three gears, saving every frame `capture` gives into `dir`.
func _record(dir: String, toward: int, capture: Callable) -> void:
	DirAccess.make_dir_recursive_absolute(dir)
	var gear: Dictionary = _orqwa.ride_state()["gear"]
	var number: int = gear["number"]
	var of: int = gear["of"]
	print("recording from gear %d of %d" % [number, of])
	var to_end: int = of - number if toward > 0 else number - 1
	var plan: Array[int] = []
	plan.append_array(_repeat(0, HOLD_FRAMES))
	for _i: int in range(to_end + 2):
		plan.append(toward)
		plan.append_array(_repeat(0, STEP_FRAMES))
	plan.append_array(_repeat(0, HOLD_FRAMES - STEP_FRAMES))
	for _i: int in range(3):
		plan.append(-toward)
		plan.append_array(_repeat(0, STEP_FRAMES))
	plan.append_array(_repeat(0, HOLD_FRAMES))
	var frame: int = 0
	for shift: int in plan:
		if shift != 0:
			_orqwa.shift(shift)
		await process_frame
		var image: Image = capture.call()
		image.save_webp(dir.path_join("frame-%04d.webp" % frame), true, QUALITY)
		frame += 1
	print("recorded %d frames into %s" % [frame, dir])


func _gear() -> int:
	var gear: Dictionary = _orqwa.ride_state()["gear"]
	return gear["number"]


func _cropped(rect: Rect2i) -> Image:
	var image: Image = root.get_texture().get_image()
	var inside: Rect2i = rect.intersection(Rect2i(Vector2i.ZERO, image.get_size()))
	var region: Image = image.get_region(inside)
	region.convert(Image.FORMAT_RGB8)
	return region


## The overlay window as it looks over another app: its see-through parts show the desk.
func _on_desk() -> Image:
	var window: Image = root.get_texture().get_image()
	window.convert(Image.FORMAT_RGBA8)
	var size: Vector2i = window.get_size()
	var around: Vector2i = Vector2i(MARGIN, MARGIN)
	var desk: Image = Image.create(
		size.x + 2 * MARGIN, size.y + 2 * MARGIN, false, Image.FORMAT_RGBA8
	)
	desk.fill(DESK)
	desk.blend_rect(window, Rect2i(Vector2i.ZERO, size), around)
	desk.convert(Image.FORMAT_RGB8)
	return desk


func _repeat(value: int, count: int) -> Array[int]:
	var values: Array[int] = []
	values.resize(count)
	values.fill(value)
	return values


func _until(done: Callable, what: String) -> bool:
	var until: int = Time.get_ticks_msec() + int(TIMEOUT_S * 1000.0)
	while not done.call():
		if Time.get_ticks_msec() > until:
			_fail("timed out waiting for: " + what)
			return false
		await process_frame
	return true


func _fail(message: String) -> void:
	push_error("GEAR DEMO FAILED: " + message)
	quit(1)
