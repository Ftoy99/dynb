// pads, their floor shadows, flowers: one quad per thing, riding on the waves
uniform vec2 view;
uniform sampler2D waves;
uniform float pixel;
uniform vec3 shade; // offset, and how much it moves with the water
layout(location = 0) in vec4 a; // x, y, radius, rotation
layout(location = 1) in vec4 b;
out vec2 q; // radii from the middle, not rotated
flat out vec4 f;
flat out vec2 h; // rotation, pixel size
void main() {
    vec2 c = a.xy / view;
    vec2 tilt = textureLod(waves, vec2(c.x, 1.0 - c.y), 0.0).xy * shade.z;
    q = (vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0) * 1.4;
    f = b;
    h = vec2(a.w, pixel / a.z);
    vec2 p = (a.xy + shade.xy + tilt * 16.0 + q * a.z) / view;
    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
