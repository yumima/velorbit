extends SceneTree
## Draws every world shader with the Compatibility renderer, which Intel Macs use (R369): each
## compiles there, and leaves Godot its textures of the 16 Apple's OpenGL allows a shader.
## Run with --rendering-method gl_compatibility and a display.

const FOLDER: String = "res://shaders"
## Of the 16: the sky's light, a shadow, the two tables for area lights and one in reserve.
const GODOT_TEXTURES: int = 5
const MOST_TEXTURES: int = 16 - GODOT_TEXTURES

var _failed: bool = false


func _init() -> void:
	_run.call_deferred()


func _run() -> void:
	_check(SurfaceTextures.packed(), "draws with the Compatibility renderer")
	var camera: Camera3D = Camera3D.new()
	root.add_child(camera)
	camera.look_at_from_position(Vector3(0.0, 4.0, 0.01), Vector3.ZERO)
	var sun: DirectionalLight3D = DirectionalLight3D.new()
	sun.rotation_degrees.x = -60.0
	sun.shadow_enabled = true
	root.add_child(sun)
	var ground: MeshInstance3D = MeshInstance3D.new()
	ground.mesh = _square()
	root.add_child(ground)
	var drawn: int = 0
	for file: String in ResourceLoader.list_directory(FOLDER):
		if not file.ends_with(".gdshader"):
			continue
		var shader: Shader = load(FOLDER.path_join(file))
		var textures: int = _textures(shader)
		_check(textures <= MOST_TEXTURES, "%s reads %d textures" % [file, textures])
		if shader.get_mode() != Shader.MODE_SPATIAL:
			continue
		var material: ShaderMaterial = ShaderMaterial.new()
		material.shader = shader
		ground.material_override = material
		await _frames()
		drawn += 1
	_check(drawn > 15, "drew %d shaders" % drawn)
	var terrain: ShaderMaterial = ShaderMaterial.new()
	terrain.shader = preload("res://shaders/terrain.gdshader")
	UrbanSurfaces.configure_terrain(terrain)
	ground.material_override = terrain
	var meadow: Color = await _colour()
	_check(meadow.g > meadow.b + 0.02, "a meadow is green: %s" % meadow)
	_check(_layers_of_a_world_file(), "a world file's layers, whatever their sizes, as one array")
	if not _failed:
		print("COMPATIBILITY RENDER SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## A square of meadow, as the world's ground has it.
func _square() -> ArrayMesh:
	var surface: SurfaceTool = SurfaceTool.new()
	surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	surface.set_color(Color(0.698, 0.757, 0.471, 0.0))
	surface.set_normal(Vector3.UP)
	for corner: Vector2 in [
		Vector2(0, 0), Vector2(1, 0), Vector2(1, 1), Vector2(0, 0), Vector2(1, 1), Vector2(0, 1)
	]:
		surface.set_uv(corner)
		surface.add_vertex(Vector3(corner.x - 0.5, 0.0, corner.y - 0.5) * 20.0)
	return surface.commit()


func _textures(shader: Shader) -> int:
	var count: int = 0
	for uniform: Dictionary in shader.get_shader_uniform_list():
		var hint: String = uniform["hint_string"]
		if uniform["type"] == TYPE_OBJECT:
			count += 1
		elif uniform["type"] == TYPE_ARRAY and "Texture" in hint:
			# Godot lists an array of textures without its length: none may be left.
			count += MOST_TEXTURES + 1
	return count


func _colour() -> Color:
	await _frames()
	var image: Image = root.get_texture().get_image()
	return image.get_pixelv(image.get_size() / 2)


func _frames() -> void:
	for _i: int in range(2):
		await process_frame
	await RenderingServer.frame_post_draw


func _layers_of_a_world_file() -> bool:
	var small: Image = Image.create_empty(16, 16, false, Image.FORMAT_RGB8)
	var wide: Image = Image.create_empty(64, 32, true, Image.FORMAT_RGBA8)
	var layers: Texture2DArray = SurfaceTextures.array(
		[ImageTexture.create_from_image(small), null, ImageTexture.create_from_image(wide)]
	)
	return layers != null and layers.get_layers() == 3 and layers.get_width() == 64


func _check(ok: bool, message: String) -> void:
	if not ok:
		_failed = true
		push_error(message)
