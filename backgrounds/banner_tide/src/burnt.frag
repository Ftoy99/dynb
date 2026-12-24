// What the fire left on one banner, baked at its size on the screen: rgb = colour of the char,
// a = 0: gone, 0.25: burnt through, rising to 1: sound cloth.
uniform vec2 spot, size; // place in the picture and size of the cloth, px
uniform float phase, design, big;
out vec4 o;
// no mip choice: the dabs of the fire read it at points that jump
vec4 N0(vec2 p) { return textureLod(noise, p, 0.0); }
// how far a point of the cloth is from the fire's edge, in cloth heights; below 0 it is gone
float burn(vec2 u, float wide, float big) {
    vec2 s = vec2(phase * 0.37, phase * 0.61 + design * 0.17);
    float rough = N0(u * vec2(wide, 1.0) * 0.34 + s).g - 0.5;
    // the free end, eaten back unevenly
    float d = (0.955 - 0.60 * max(N0(vec2(u.y * 0.21, s.x)).r - 0.42, 0.0) - u.x) * wide + rough * 0.16;
    // tears from the lower and the upper hem
    float a = 0.56 + 0.24 * hash(phase), b = 0.70 + 0.16 * hash(phase + 3.0);
    d = min(d, abs(u.x + (u.y - 1.0) * 0.20 - a) * wide - 0.050 * (u.y - 0.80) * 5.0 + rough * 0.04 + step(u.y, 0.80));
    d = min(d, abs(u.x - u.y * 0.25 - b) * wide - 0.040 * (0.16 - u.y) * 6.0 + rough * 0.04 + step(0.16, u.y));
    // holes of all shapes, clear of the emblems: one in the cloth, one eating in from the free
    // end; the great banner has a third
    for (float i = 0.0; i < 2.0 + step(design, 0.5) && big > 0.0; i++) {
        float r = hash(phase * 1.7 + i * 5.0), q = hash(phase * 2.9 + i * 3.0);
        vec3 h = i < 0.5 ? vec3(0.17 + 0.12 * r, q < 0.5 ? 0.15 : 0.84, 0.030 + 0.045 * r) : vec3(0.93, 0.25 + 0.5 * r, 0.10 + 0.08 * q);
        if (design < 0.5) h = i == 0.0 ? vec3(0.760, 0.27, 0.070) : i == 1.0 ? vec3(0.95, 0.80, 0.10) : vec3(0.170, 0.80, 0.028);
        vec2 e = (u - h.xy) * vec2(wide, 1.0);
        float turn = r * 6.0 + i;
        e = vec2(e.x * cos(turn) + e.y * sin(turn), (e.y * cos(turn) - e.x * sin(turn)) * (1.35 + 0.8 * q));
        d = min(d, length(e) - h.z + (N0(u * vec2(wide, 1.0) * 0.62 + s.yx + i * 0.3).g - 0.5) * 0.20);
    }
    return d;
}
// colour and cover of one dab of paint at u: dark brown at the fire's edge, umber further in
vec4 dab(vec2 u, vec2 id, float wide, float big) {
    float d = burn(u, wide, big), r = hash(dot(id, vec2(3.1, 7.7)) + phase), q = hash(dot(id, vec2(5.3, 2.9)) + phase);
    if (d < 0.0) return vec4(0);
    if (d < 0.030 + 0.035 * r) return vec4(q > 0.90 ? vec3(0.74, 0.36, 0.17) : mix(vec3(0.19, 0.11, 0.11), vec3(0.27, 0.15, 0.12), q), 1.0);
    if (d < 0.060 + 0.070 * r) return vec4(mix(vec3(0.36, 0.20, 0.14), vec3(0.50, 0.30, 0.19), q), 0.85);
    return vec4(vec3(0.30, 0.19, 0.16), 0.01 + 0.30 * step(1.25, r + u.x * 0.45)); // a sooty touch
}
void main() {
    vec2 uv = (gl_FragCoord.xy - spot - 0.5) / (size - 1.0);
    float wide = size.x / size.y;
    // the fire's marks are laid on in dabs as big as the other brush strokes: the two nearest
    // of a loose field of them, softened where they meet
    vec2 step1 = vec2(0.085, 0.034), g = uv * vec2(wide, 1.0);
    g += (vec2(N(g * 0.9 + phase).g, N(g * 1.1 + phase + 0.5).g) - 0.5) * vec2(0.05, 0.035);
    vec2 at = g / step1, cell = floor(at), id1, id2, m1, m2;
    float l1 = 9.0, l2 = 9.0;
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
        vec2 id = cell + vec2(x, y);
        vec2 m = id + 0.5 + 0.8 * (vec2(hash(id.x * 1.7 + id.y * 9.1 + phase), hash(id.x * 4.3 + id.y * 2.3 + phase)) - 0.5);
        float l = length(at - m);
        if (l < l1) { l2 = l1; id2 = id1; m2 = m1; l1 = l; id1 = id; m1 = m; }
        else if (l < l2) { l2 = l; id2 = id; m2 = m; }
    }
    vec4 b1 = dab(m1 * step1 / vec2(wide, 1.0), id1, wide, big), b2 = dab(m2 * step1 / vec2(wide, 1.0), id2, wide, big);
    float own = 0.5 + 0.5 * smoothstep(0.0, 0.10, l2 - l1);
    float there = mix(step(0.001, b2.a), step(0.001, b1.a), own);
    vec4 b = mix(b2, b1, own) / max(there, 0.01);
    o = there > 0.01 ? vec4(b.rgb, there * (1.0 - 0.75 * min(b.a, 1.0))) : vec4(0.23, 0.13, 0.115, 0.0);
}
