// p is in screen space, y down, everywhere (baked textures too)
uniform sampler2D noise; // r: soft fbm, g: fine fbm, b: brush strokes, a: brush dabs
#define TAU 6.2831853
vec4 N(vec2 p) { return texture(noise, p); }
float hash(float x) { return fract(sin(x * 127.1) * 43758.5453); }
