extends SceneTree
## Checks a ride's pictures (R366) on a real ride, and saves them for review: the bundled
## sample course with the fake trainer, ended early, so its shots are taken where it ends; then
## the card drawn as the ride is saved. All must exist beside the ride's FIT file, at their
## sizes. Needs a renderer:
## xvfb-run godot --path app --rendering-driver vulkan --resolution 1280x720
##     -s res://tests/ride_pictures_smoke.gd
## With REVIEW_DIR set, copies them there.

const TIMEOUT_S: float = 300.0

var _main: Control
var _orqwa: OrqwaApp
var _started: bool = false
var _saved: String = ""
var _failed: bool = false


func _initialize() -> void:
	_main = (load("res://scenes/main.tscn") as PackedScene).instantiate()
	root.add_child(_main)
	_run.call_deferred()


func _run() -> void:
	_orqwa = _main.get_node("Orqwa")
	var start: StartPage = _main.get_node("StartPage")
	var world: RideWorld = _main.get_node("World")
	var screen: RideScreen = _main.get_node("RideScreen")
	start.ride_started.connect(func(_options: Dictionary) -> void: _started = true)
	screen.summary_requested.connect(func(path: String) -> void: _saved = path)
	_orqwa.set_graphics_quality("low")
	# Drawn by the processor here, 3D would first be advised against (R426).
	_orqwa.set_draw_3d(true)
	if not _orqwa.connect_fake_trainer(230.0, 88.0):
		_fail("fake trainer")
		return
	# The sample course every data folder starts with (R95): its spot is 20 km along. Other tests'
	# courses, in the folder they share in CI, are short enough to pass theirs while this one waits.
	var course: Dictionary = {}
	for entry: Dictionary in _orqwa.courses():
		if course.is_empty() or entry["length_m"] > course["length_m"]:
			course = entry
	start.call("_open_course", course)
	var detail: CourseDetail = start.get("_detail")
	if not await _until(func() -> bool: return not detail._loading_route, "course opened"):
		return
	detail.call("_ride", false)
	if not await _until(func() -> bool: return _started, "ride started"):
		return
	if not await _until(world.chunks_uploaded, "surroundings built"):
		return
	for _i: int in range(5):
		await process_frame
	_check(not _orqwa.ride_has_picture("scene"), "no shot before its spot")
	# The ride ends on the map: the world was taken as 3D was turned off (R432).
	var mask: int = world._camera.cull_mask
	screen._flat._switch(true)
	if not await _until(func() -> bool: return not world.visible, "3D turned off"):
		return
	for view: String in SceneShot.VIEWS:
		_check(_orqwa.ride_has_picture(view), "the world is taken from the %s view" % view)
	_check(screen._shots._early, "only until the ride has a better place")
	screen._flat._switch(false)
	await _until(func() -> bool: return world.visible, "3D turned on")
	await create_timer(0.5).timeout
	await screen._shots.finish()
	_check(not screen._shots._early, "where the ride ends, the world is taken again")
	_check(world._camera.cull_mask == mask, "what the rider sees stays as it was")
	screen.call("_finish_ride")
	if not await _until(func() -> bool: return not _saved.is_empty(), "ride saved"):
		return
	var pictures: PackedStringArray = _orqwa.ride_pictures(_saved)
	_check(pictures.size() == 4, "three shots and a card beside the ride: %s" % [pictures])
	var sizes: Array[Vector2i] = [SceneShot.SIZE, SceneShot.SIZE, SceneShot.SIZE, RideCard.SIZE]
	for i: int in range(pictures.size()):
		var image: Image = Image.load_from_file(pictures[i])
		_check(image != null and image.get_size() == sizes[i], "%s at its size" % pictures[i])
	_check_course_hides_its_ends()
	var review: String = OS.get_environment("REVIEW_DIR")
	if not review.is_empty():
		DirAccess.make_dir_recursive_absolute(review)
		for exported: String in _orqwa.export_ride_pictures(_saved, review, "sample"):
			print("saved ", exported)
	if not _failed:
		print("RIDE PICTURES SMOKE TEST PASSED")
		quit(0)


## The card's course keeps clear of the route's start and finish (R367), and its map is framed
## round what it shows.
func _check_course_hides_its_ends() -> void:
	var route: PackedVector2Array = _orqwa.track(2000)
	var course: Dictionary = _orqwa.card_course()
	var shown: PackedVector2Array = course["track"]
	if shown.size() < 2:
		_fail("the sample course shows on its card")
		return
	for i: int in [0, shown.size() - 1]:
		for end: Vector2 in [route[0], route[route.size() - 1]]:
			_check(shown[i].distance_to(end) > 490.0, "the card hides the route's ends")
	var map: Dictionary = course["map"]
	if map.is_empty():
		_fail("the sample course has a map on its card")
		return
	var frame: Rect2 = map["frame"]
	var box: Rect2 = Rect2(shown[0], Vector2.ZERO)
	for point: Vector2 in shown:
		box = box.expand(point)
	_check(
		frame.get_center().distance_to(box.get_center()) < 1.0, "the map is framed round the card's"
	)


func _check(ok: bool, what: String) -> void:
	if not ok:
		_fail(what)


func _until(done: Callable, what: String) -> bool:
	var deadline: float = Time.get_ticks_msec() / 1000.0 + TIMEOUT_S
	while not done.call():
		if Time.get_ticks_msec() / 1000.0 > deadline:
			_fail("timed out: " + what)
			return false
		await process_frame
	return true


func _fail(message: String) -> void:
	_failed = true
	push_error("RIDE PICTURES SMOKE TEST FAILED: " + message)
	quit(1)
