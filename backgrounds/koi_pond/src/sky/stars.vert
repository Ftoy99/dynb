// one point per star, sorted by angle around the pole; no buffer, all from the number
uniform sampler2D map;
uniform vec2 size, pole;
uniform float turn, night;
uniform int first, all;
flat out vec4 f; // colour, radius in pixels
flat out float box;
uint mixed(uint v) {
    v = v * 747796405u + 2891336453u;
    v = ((v >> ((v >> 28u) + 4u)) ^ v) * 277803737u;
    return (v >> 22u) ^ v;
}
void main() {
    int id = (gl_VertexID + first) % all;
    uint s = mixed(uint(id));
    float h[6];
    for (int i = 0; i < 6; i++) { s = mixed(s + 7u); h[i] = float(s >> 8u) / 16777216.0; }
    float th = (float(id) + h[0]) / float(all) * TAU, r = sqrt(mix(NEAR * NEAR, FAR * FAR, h[1]));
    vec2 p = pole + r * vec2(cos(th + turn), sin(th + turn));
    float crowd = textureLod(map, vec2(th / TAU, (r - NEAR) / (FAR - NEAR)), 0.0).a;
    // many faint, few bright: share that exists, radius, light
    vec3 k = h[2] < 0.811 ? vec3(0.28 + crowd * 1.6, 0.45, 0.38) : h[2] < 0.988 ? vec3(0.34 + crowd * 0.9, 0.58, 0.90)
           : h[2] < 0.998 ? vec3(1.0, 0.82, 1.6) : vec3(1.0, 1.20, 2.4);
    float m = 0.25 + 0.75 * h[4] * h[4], rad = k.y * (0.75 + 0.5 * m) / 576.0 * size.y;
    // never thinner than a pixel, or it would flicker on its way
    float wide = max(rad, 1.05);
    vec3 tint = h[5] < 0.5 ? mix(vec3(0.62, 0.76, 1.0), vec3(1.0), h[5] * 2.0) : mix(vec3(1.0), vec3(1.0, 0.72, 0.46), pow(h[5] * 2.0 - 1.0, 2.0));
    f = vec4(k.z * m * tint * rad * rad / (wide * wide) * (1.0 - 0.85 * cover(p)) * night * night, wide);
    box = ceil(wide * 6.0);
    gl_PointSize = box;
    gl_Position = vec4(h[3] < k.x ? p * vec2(size.y / size.x, 1.0) * 2.0 - 1.0 : vec2(9.0), 0.0, 1.0);
}
