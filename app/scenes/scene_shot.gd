class_name SceneShot
extends RefCounted
## The ride's shot of the world (R366): the rider's view drawn once more, through a copy of the
## camera into a picture of its own, so it shows no panels and the screen does not flicker.

## The picture's size: wide, as the screen is, and large enough for a post.
const SIZE: Vector2i = Vector2i(1600, 900)
const JPEG_QUALITY: float = 0.9

var _orqwa: OrqwaApp
var _world: Node3D
## A shot is being drawn.
var _busy: bool = false
## The last shot drawn, for a ride saved meanwhile.
var _last: PackedByteArray


func _init(orqwa: OrqwaApp, world: Node3D) -> void:
	_orqwa = orqwa
	_world = world


## Takes the ride's shot for ORQWA to save with it: none while the world is hidden, as on a
## video course, nor while one is being drawn.
func keep() -> void:
	if _busy or not _world.is_visible_in_tree():
		return
	_busy = true
	var jpg: PackedByteArray = await take(_world.get_viewport())
	_busy = false
	_last = jpg
	if not jpg.is_empty():
		_orqwa.keep_ride_picture(jpg)


## As the ride ends: waits for a shot being drawn, and takes one if the ride never reached its
## spot (a workout, a short ride, one joined past it).
func finish() -> void:
	while _busy:
		await _world.get_tree().process_frame
	if not _orqwa.ride_has_picture():
		await keep()


## Once the ride at `path` is saved: takes the shot it ended without, as the organizer ending a
## group's activity saves everyone's ride at once (R427).
func finish_saved(path: String) -> void:
	if _orqwa.ride_has_scene(path):
		return
	var jpg: PackedByteArray
	if _busy:
		# Begun during the ride, which ended before it was drawn.
		while _busy:
			await _world.get_tree().process_frame
		jpg = _last
	elif _world.is_visible_in_tree():
		_busy = true
		jpg = await take(_world.get_viewport())
		_busy = false
	if not jpg.is_empty():
		_orqwa.save_ride_scene(path, jpg)


## Whether a shot is being drawn: the world must stay in sight.
func drawing() -> bool:
	return _busy


## Draws the world `on` shows through its camera at [constant SIZE] and returns it as JPEG;
## empty without a camera or with no renderer to draw with (headless).
static func take(on: Viewport) -> PackedByteArray:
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
	camera.cull_mask = source.cull_mask
	camera.environment = source.environment
	camera.attributes = source.attributes
	view.add_child(camera)
	on.add_child(view)
	camera.global_transform = source.global_transform
	camera.current = true
	await RenderingServer.frame_post_draw
	await RenderingServer.frame_post_draw
	var image: Image = view.get_texture().get_image()
	view.queue_free()
	if image == null or image.is_empty():
		return PackedByteArray()
	return image.save_jpg_to_buffer(JPEG_QUALITY)
