// Colours in linear light, whichever renderer draws (R369). The standard renderers hand a shader
// its `source_color` uniforms and textures in linear light and take linear light back. The
// Compatibility renderer hands them over in sRGB, as stored, and takes sRGB back. So shaders read
// each such colour through `linear` and give the light they worked out through `drawn`.
#ifndef COLOUR_INCLUDED
#define COLOUR_INCLUDED

// A colour stored in sRGB, such as the world's vertex colours, in linear light.
vec3 to_linear(vec3 srgb) {
	return mix(srgb / 12.92, pow((srgb + 0.055) / 1.055, vec3(2.4)), step(0.04045, srgb));
}

// A `source_color` as the renderer hands it over, in linear light.
vec3 linear(vec3 colour) {
#if CURRENT_RENDERER == RENDERER_COMPATIBILITY
	// The renderer's own approximation: cheap enough for every texture read.
	return colour * (colour * (colour * 0.305306011 + 0.682171111) + 0.012522878);
#else
	return colour;
#endif
}

// Linear light as the renderer takes it, for ALBEDO, EMISSION and a sky's COLOR.
vec3 drawn(vec3 light) {
#if CURRENT_RENDERER == RENDERER_COMPATIBILITY
	return max(1.055 * pow(max(light, vec3(0.0)), vec3(0.416666667)) - 0.055, vec3(0.0));
#else
	return light;
#endif
}
#endif
