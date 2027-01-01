class_name SceneShot
extends RefCounted
## The ride's shots of the world (R366, R432): from behind the rider or as the rider looks on,
## through the rider's eyes, and from the drone. Each is drawn through a camera of its own into a
## picture, so it shows no panels and the screen does not flicker.

## The pictures' size: wide, as the screen is, and large enough for a post.
const SIZE: Vector2i = Vector2i(1600, 900)
const JPEG_QUALITY: float = 0.9
## The views, as the core names them, and their cameras.
const VIEWS: Dictionary[String, int] = {
	"scene": RideWorld.CameraMode.CHASE,
	"rider": RideWorld.CameraMode.FIRST_PERSON,
	"drone": RideWorld.CameraMode.DRONE,
}
## The rider's body without the bike, which a camera at the rider's eyes leaves out.
const BODY_LAYER: int = 1 << 10
const ALL_LAYERS: int = (1 << 20) - 1

var _orqwa: OrqwaApp
var _world: RideWorld
## Shots are being drawn.
var _busy: bool = false
## The ride's shots were taken as 3D was turned off: a later place is the better one.
var _early: bool = false
## The last shots drawn, by their view, for a ride saved meanwhile.
var _last: Dictionary[String, PackedByteArray] = {}


func _init(orqwa: OrqwaApp, world: RideWorld) -> void:
	_orqwa = orqwa
	_world = world


## What the camera `mode` (`RideWorld.CameraMode`) draws.
static func mask(mode: int) -> int:
	return ALL_LAYERS & ~BODY_LAYER if mode == RideWorld.CameraMode.FIRST_PERSON else ALL_LAYERS


## Takes the ride's shots for ORQWA to save with it: none while the world is hidden, as on a
## video course, nor while some are being drawn.
func keep() -> void:
	_early = false
	await _take_all(
		func(_view: String) -> bool: return true,
		func(view: String, jpg: PackedByteArray) -> void: _orqwa.keep_ride_picture(view, jpg)
	)


## As the ride ends: waits for shots being drawn, and takes those the ride never reached its
## spot for (a workout, a short ride, one joined past it).
func finish() -> void:
	await _drawn()
	await _keep_missing()


## Before 3D is turned off: the rider may end the ride without it, and then there would be no
## world to take. Shots at the ride's spot still replace these. False if the rider has turned 3D
## on again or left the ride meanwhile.
func before_hiding(flat: RideFlatView) -> bool:
	# A ride begun without 3D has shown no world yet.
	if not _world._placed:
		return flat.flat
	await _drawn()
	var early: bool = _early or not _orqwa.ride_has_picture("scene")
	await _keep_missing()
	_early = early
	return flat.flat and not _orqwa.ride_state().is_empty()


func _drawn() -> void:
	while _busy:
		await _world.get_tree().process_frame


func _keep_missing() -> void:
	var again: bool = _early and _world.is_visible_in_tree()
	_early = _early and not again
	await _take_all(
		func(view: String) -> bool: return again or not _orqwa.ride_has_picture(view),
		func(view: String, jpg: PackedByteArray) -> void: _orqwa.keep_ride_picture(view, jpg)
	)


## Once the ride at `path` is saved: takes the shots it ended without, as the organizer ending a
## group's activity saves everyone's ride at once (R427).
func finish_saved(path: String) -> void:
	# Begun during the ride, which ended before they were drawn.
	if _busy:
		await _drawn()
		for view: String in _last:
			if not _orqwa.ride_has_scene(path, view):
				_orqwa.save_ride_scene(path, view, _last[view])
	var again: bool = _early
	_early = false
	await _take_all(
		func(view: String) -> bool: return again or not _orqwa.ride_has_scene(path, view),
		func(view: String, jpg: PackedByteArray) -> void: _orqwa.save_ride_scene(path, view, jpg)
	)


## Whether shots are being drawn: the world must stay in sight.
func drawing() -> bool:
	return _busy


## Takes the shot of each view `wanted` says and hands it to `keep_as`.
func _take_all(wanted: Callable, keep_as: Callable) -> void:
	# A world that failed has nothing left to show.
	if _busy or not _world.is_visible_in_tree() or _orqwa.world_failed():
		return
	_busy = true
	_last.clear()
	for view: String in VIEWS:
		if not wanted.call(view):
			continue
		var mode: int = VIEWS[view]
		var source: Camera3D = _world._camera
		var from: Callable = func() -> Transform3D:
			var camera: RideCamera = RideCamera.new()
			# The drone comes nearer than on a ride, where its picture is the whole screen.
			camera.distance = 0 if mode == RideWorld.CameraMode.DRONE else 1
			return camera.target(mode, _world._rider.global_transform, INF)
		# Wherever the rider has put the camera in use.
		if view == "scene" if _world._free else _world.camera() == mode:
			from = func() -> Transform3D: return source.global_transform
		var jpg: PackedByteArray = await take(_world.get_viewport(), from, mask(mode))
		if not jpg.is_empty():
			_last[view] = jpg
			keep_as.call(view, jpg)
	_busy = false


## Draws the world `on` shows at [constant SIZE], with the layers of `seen`, and returns it as
## JPEG. `from` gives the camera's place, asked for just before drawing, as the rider rides on
## until then. Empty without a camera or with no renderer to draw with (headless).
static func take(on: Viewport, from: Callable, seen: int) -> PackedByteArray:
	var source: Camera3D = on.get_camera_3d()
	if source == null or DisplayServer.get_name() == "headless":
		return PackedByteArray()
	var view: SubViewport = SubViewport.new()
	view.size = SIZE
	view.world_3d = on.find_world_3d()
	view.render_target_update_mode = SubViewport.UPDATE_ONCE
	view.msaa_3d = on.msaa_3d
	view.screen_space_aa = on.screen_space_aa
	view.positional_shadow_atlas_size = on.positional_shadow_atlas_size
	view.mesh_lod_threshold = on.mesh_lod_threshold
	# Temporal antialiasing blends frames: a single one would come out smeared.
	view.use_taa = false
	var camera: Camera3D = Camera3D.new()
	camera.projection = source.projection
	camera.fov = source.fov
	camera.near = source.near
	camera.far = source.far
	camera.keep_aspect = source.keep_aspect
	camera.cull_mask = seen
	camera.environment = source.environment
	camera.attributes = source.attributes
	view.add_child(camera)
	on.add_child(view)
	var place: Callable = func() -> void:
		camera.global_transform = from.call()
		camera.force_update_transform()
	place.call()
	RenderingServer.frame_pre_draw.connect(place)
	camera.current = true
	await RenderingServer.frame_post_draw
	RenderingServer.frame_pre_draw.disconnect(place)
	await RenderingServer.frame_post_draw
	var image: Image = view.get_texture().get_image()
	view.queue_free()
	if image == null or image.is_empty():
		return PackedByteArray()
	return image.save_jpg_to_buffer(JPEG_QUALITY)
