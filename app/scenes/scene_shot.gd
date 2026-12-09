class_name SceneShot
## The ride's shot of the world (R366): the rider's view drawn once more, through a copy of the
## camera into a picture of its own, so it shows no panels and the screen does not flicker.

## The picture's size: wide, as the screen is, and large enough for a post.
const SIZE: Vector2i = Vector2i(1600, 900)
const JPEG_QUALITY: float = 0.9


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
