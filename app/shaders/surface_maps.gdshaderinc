// The ground's and roads' surface textures, whichever renderer draws (R369). Apple's OpenGL gives a
// shader 16 textures, Godot's own among them: too few for one map a surface. So the Compatibility
// renderer has them as layers of two arrays (SurfaceTextures), and a surface's name is its layer.
// The others keep one texture a map. Read both with `albedo_at` and `normal_at`.
#if CURRENT_RENDERER == RENDERER_COMPATIBILITY
#define SURFACE_MAP int
#define albedo_at(map, uv) texture(surface_albedos, vec3(uv, float(map)))
#define normal_at(map, uv) texture(surface_normals, vec3(uv, float(map)))
uniform sampler2DArray surface_albedos : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray surface_normals : filter_linear_mipmap_anisotropic, repeat_enable;
// In the order of SurfaceTextures.LAYERS.
const int grass_albedo = 0;
const int grass_normal = 0;
const int dirt_albedo = 1;
const int dirt_normal = 1;
const int gravel_albedo = 2;
const int gravel_normal = 2;
const int rock_albedo = 3;
const int rock_normal = 3;
const int canopy_albedo = 4;
const int canopy_normal = 4;
const int asphalt_albedo = 5;
const int asphalt_normal = 5;
const int paving_albedo = 6;
const int paving_normal = 6;
const int concrete_albedo = 7;
const int concrete_normal = 7;
#else
#define SURFACE_MAP sampler2D
#define albedo_at(map, uv) texture(map, uv)
#define normal_at(map, uv) texture(map, uv)
#endif
