extends SceneTree
## Records a saved course being ridden with friends for the website's and the README's video
## (scripts/render-ride-video.sh), at 30 frames a second, into $OUT_DIR/<name>/<frame>.jpg.
## $ROUTE is the course file and $CLIP name:distance:seconds with the key=value fields time=,
## season= and rider= of render_views.gd. Run with --fixed-fps 30: the animation then steps a
## thirtieth of a second each frame, and so does the ride, however slowly frames are drawn.

const FPS: int = 30
const SIZE: Vector2i = Vector2i(1600, 900)
const POWER_W: float = 210.0
const CADENCE: float = 88.0
## How far apart the friends' places along the road are looked up.
const STEP_M: float = 0.5
## Ridden before the recording starts, so that speed, figures and world have settled.
const LEAD_S: float = 5.0
## Metres a turn of the cranks covers in a 1:1 gear.
const WHEEL_M: float = 2.1
const SHIFT_FRAMES: int = 45
const FRIENDS: Array[Dictionary] = [
	{"name": "Alex", "gap": 4.0, "avatar": "male", "watts": 265.0, "kg": 74.0},
	{"name": "Mia", "gap": 9.0, "avatar": "female", "watts": 205.0, "kg": 58.0},
	{"name": "Noah", "gap": 14.0, "avatar": "male", "watts": 290.0, "kg": 82.0},
]


## Runs after the app's own nodes each frame, so the friends are drawn where the rider is now.
class Late:
	extends Node
	var step: Callable

	func _process(delta: float) -> void:
		step.call(delta)


var _main: Control
var _orqwa: OrqwaApp
var _ride: RideScreen
var _panel: GroupRidersPanel
var _riders: GroupRidersWorld
var _road: Array[Dictionary] = []
var _road_start: float = 0.0
var _frame: int = 0


func _initialize() -> void:
	_main = (load("res://scenes/main.tscn") as PackedScene).instantiate()
	root.add_child(_main)
	_run.call_deferred()


func _run() -> void:
	var parts: PackedStringArray = OS.get_environment("CLIP").split(":")
	var distance: float = parts[1].to_float()
	var seconds: float = parts[2].to_float()
	var options: Dictionary[String, String] = {}
	for field: String in parts.slice(3):
		options[field.get_slice("=", 0)] = field.get_slice("=", 1)
	var out: String = OS.get_environment("OUT_DIR").path_join(parts[0])
	DirAccess.make_dir_recursive_absolute(out)
	_orqwa = _main.get_node("Orqwa")
	_ride = _main.get_node("RideScreen")
	var world: RideWorld = _main.get_node("World")
	if not await _open(world):
		quit(1)
		return
	root.mode = Window.MODE_WINDOWED
	root.size = SIZE
	_orqwa.connect_fake_trainer(POWER_W, CADENCE)
	_orqwa.start_ride(false, {"kind": "none"})
	var start: StartPage = _main.get_node("StartPage")
	start.ride_started.emit(start.ride_options())
	var toast: Control = _ride.get("_toast")
	toast.modulate = Color.TRANSPARENT
	var moments: MomentCard = _ride.get("_moment_card")
	moments.shown.connect(func(_text: String) -> void: moments.clear())
	var looks: Dictionary = _orqwa.profile().duplicate()
	looks["gradient_colours"] = true
	looks["map_style"] = "dark"
	_ride.call("_on_profile_changed", looks)
	var avatar: RiderAvatar = world.get("_avatar")
	avatar.rider = options.get("rider", "female")
	(
		world
		. apply_options(
			{
				"time": options.get("time", "Midday"),
				"weather": "Clear",
				"camera": 0,
				"season": options.get("season", "Summer"),
			}
		)
	)
	_orqwa.set_paused(true)
	_learn_road(distance - 60.0, distance + seconds * 15.0 + 60.0)
	_orqwa.set_frame_step(0.1)
	await _ride_up_to(distance)
	_orqwa.set_frame_step(1.0 / FPS)
	_take_over_friends(world)
	while not world.chunks_uploaded():
		await process_frame
	await _record(out, seconds)
	print("recorded %d frames into %s" % [_frame, out])
	quit(0)


func _open(world: RideWorld) -> bool:
	_orqwa.set_graphics_quality(OS.get_environment("QUALITY"))
	_orqwa.set_draw_3d(true)
	var built: Array[bool] = [false]
	var failure: Array[String] = [""]
	_orqwa.world_ready.connect(
		func(_info: Variant = null) -> void: built[0] = true, CONNECT_ONE_SHOT
	)
	_orqwa.failed.connect(func(message: String) -> void: failure[0] = message)
	_orqwa.route_loaded.connect(
		func(_info: Variant = null) -> void: _orqwa.call_deferred("build_world", false, INF),
		CONNECT_ONE_SHOT
	)
	_orqwa.open_course(OS.get_environment("ROUTE"))
	while not built[0] and failure[0].is_empty():
		await process_frame
	if not built[0]:
		push_error("Cannot open the course: " + failure[0])
		return false
	while not world.chunks_uploaded():
		await process_frame
	return true


## The places along the road, looked up before the ride so that it is not disturbed by them.
func _learn_road(from: float, to: float) -> void:
	_road_start = from
	for index: int in range(int((to - from) / STEP_M)):
		_orqwa.jump_to_distance(from + index * STEP_M)
		_road.append(_orqwa.ride_state().duplicate())


func _ride_up_to(distance: float) -> void:
	_orqwa.jump_to_distance(distance - 1500.0)
	_orqwa.set_paused(false)
	_orqwa.set_time_scale(20.0)
	while _position() < distance - 60.0:
		_change_gear()
		await process_frame
	_orqwa.set_time_scale(1.0)
	_orqwa.jump_to_distance(distance - LEAD_S * _speed_kmh() / 3.6)


func _take_over_friends(world: RideWorld) -> void:
	# The screen shows the group's own riders each frame, none here: it gets a list of its own.
	_panel = _ride._group_riders
	_ride._group_riders = GroupRidersPanel.new()
	for child: Node in world.get_children():
		if child is GroupRidersWorld:
			_riders = child
	_riders.set_process(false)
	var late: Late = Late.new()
	late.process_priority = 1000
	late.step = _show_friends
	root.add_child(late)


func _show_friends(delta: float) -> void:
	var at: float = _position()
	var peers: Array[Dictionary] = []
	for index: int in range(FRIENDS.size()):
		var friend: Dictionary = FRIENDS[index]
		var phase: float = _frame / float(FPS) * 0.5 + index * 2.0
		var gap: float = friend["gap"] + sin(phase) * 0.7
		var watts: float = friend["watts"] + roundf(sin(phase * 1.7)) * 4.0
		var kg: float = friend["kg"]
		var peer: Dictionary = _place(at + gap)
		peer["id"] = index + 1
		peer["generation"] = "1"
		peer["name"] = friend["name"]
		peer["gap_m"] = gap
		peer["speed_kmh"] = _speed_kmh()
		peer["power_w"] = watts
		peer["watts_per_kg"] = watts / kg
		peer["avatar"] = friend["avatar"]
		peer["cadence"] = CADENCE - 3.0 + index * 2.0
		peer["effort"] = 4.0
		peers.append(peer)
	_riders.show_riders(peers, delta)
	_panel.show_riders(peers, false)
	_ride._bar.show_group(true)
	_ride._minimap.set_group_riders(peers)
	_ride._profile.set_group_riders(peers)


func _place(distance: float) -> Dictionary:
	var at: float = clampf((distance - _road_start) / STEP_M, 0.0, _road.size() - 2.0)
	var from: Dictionary = _road[int(at)]
	var to: Dictionary = _road[int(at) + 1]
	var t: float = at - floorf(at)
	var place: Dictionary = from.duplicate()
	for key: String in ["rider_x", "rider_y", "elevation_m", "grade", "curvature"]:
		var a: float = from[key]
		var b: float = to[key]
		place[key] = lerpf(a, b, t)
	var heading: float = from["heading"]
	var next_heading: float = to["heading"]
	place["heading"] = lerp_angle(heading, next_heading, t)
	place["distance_m"] = distance
	place["position_m"] = distance
	return place


func _record(out: String, seconds: float) -> void:
	for tick: int in range(int(LEAD_S * FPS)):
		await process_frame
		if tick % SHIFT_FRAMES == 0:
			_change_gear()
	var saving: Array[int] = []
	for index: int in range(int(seconds * FPS)):
		await process_frame
		_frame = index + 1
		if index % SHIFT_FRAMES == 0:
			_change_gear()
		var image: Image = root.get_texture().get_image()
		var path: String = out.path_join("%04d.jpg" % index)
		saving.append(WorkerThreadPool.add_task(func() -> void: image.save_jpg(path, 0.97)))
	for task: int in saving:
		WorkerThreadPool.wait_for_task_completion(task)


## One gear towards the one that carries this speed at the cadence, as a rider would shift.
func _change_gear() -> void:
	var gear: Dictionary = _orqwa.ride_state().get("gear", {})
	if gear.is_empty():
		return
	var ratio: float = gear["ratio"]
	var wanted: float = _speed_kmh() / 3.6 * 60.0 / CADENCE / WHEEL_M
	var off: float = wanted / ratio
	if off > 1.08:
		_orqwa.shift(1)
	elif off < 0.93:
		_orqwa.shift(-1)


func _position() -> float:
	return _orqwa.ride_state().get("position_m", 0.0)


func _speed_kmh() -> float:
	return _orqwa.ride_state().get("speed_kmh", 0.0)
