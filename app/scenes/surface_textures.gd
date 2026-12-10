class_name SurfaceTextures
extends RefCounted
## The ground's and roads' textures as two texture arrays, for the Compatibility renderer: Apple's
## OpenGL allows a shader too few textures for one a map (R369, surface_maps.gdshaderinc).

## The surfaces, in the order of the layers surface_maps.gdshaderinc names.
const LAYERS: Array[String] = [
	"grass", "dirt", "gravel", "rock", "canopy", "asphalt", "paving", "concrete"
]
## The most pixels a side of a layer brought to the others' size and format, which leaves it
## uncompressed.
const CONVERTED_SIZE: int = 1024

static var _arrays: Dictionary[String, Texture2DArray] = {}


## Whether this renderer's shaders read arrays.
static func packed() -> bool:
	return RenderingServer.get_current_rendering_method() == "gl_compatibility"


## Gives `material` the arrays, if its shader reads them.
static func configure(material: ShaderMaterial) -> void:
	if not packed():
		return
	for channel: String in ["albedo", "normal"]:
		if not _arrays.has(channel):
			var maps: Array[Texture2D] = []
			for surface: String in LAYERS:
				maps.append(load("res://assets/textures/%s_%s.webp" % [surface, channel]))
			_arrays[channel] = array(maps)
		material.set_shader_parameter("surface_%ss" % channel, _arrays[channel])


## `textures` as the layers of one array: as they are if they are alike, else brought to one size
## and format. White stands in for one that is missing. Null without any.
static func array(textures: Array[Texture2D]) -> Texture2DArray:
	var images: Array[Image] = []
	for texture: Texture2D in textures:
		var image: Image = texture.get_image() if texture != null else null
		if image == null or image.is_empty():
			image = Image.create_empty(4, 4, false, Image.FORMAT_RGBA8)
			image.fill(Color.WHITE)
		images.append(image)
	if images.is_empty():
		return null
	if not _alike(images):
		_convert(images)
	var layers: Texture2DArray = Texture2DArray.new()
	return layers if layers.create_from_images(images) == OK else null


static func _alike(images: Array[Image]) -> bool:
	var first: Image = images[0]
	return images.all(
		func(image: Image) -> bool:
			return (
				image.get_size() == first.get_size()
				and image.get_format() == first.get_format()
				and image.has_mipmaps() == first.has_mipmaps()
			)
	)


static func _convert(images: Array[Image]) -> void:
	var size: Vector2i = Vector2i.ONE
	for image: Image in images:
		size = size.max(image.get_size())
	size = size.min(Vector2i.ONE * CONVERTED_SIZE)
	for index: int in images.size():
		var image: Image = images[index].duplicate() as Image
		if image.is_compressed() and image.decompress() != OK:
			image = Image.create_empty(size.x, size.y, false, Image.FORMAT_RGBA8)
			image.fill(Color.WHITE)
		image.clear_mipmaps()
		image.convert(Image.FORMAT_RGBA8)
		if image.get_size() != size:
			image.resize(size.x, size.y, Image.INTERPOLATE_BILINEAR)
		image.generate_mipmaps()
		images[index] = image
