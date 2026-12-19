// water lifted at a pad's edge, and the two faint arms it trails
in vec2 d;
flat in vec4 k;
flat in vec2 along;
out vec4 o;
void main() {
    float r = length(d), run = min(k.z / 26.0, 1.4) * k.y;
    vec2 n = d / max(r, 1.0);
    float rim = exp(-max(r - k.x, 0.0) / 9.0) * 0.16 * k.y;
    float s = -dot(d, along) / k.x;
    vec2 side = vec2(-along.y, along.x);
    float c = dot(d, side), off = abs(c) - k.x * (0.92 + 0.20 * s);
    float wide = 9.0 + 9.0 * max(s, 0.0);
    float arm = cos(off * 2.2 / wide) * exp(-off * off / (wide * wide)) * smoothstep(-0.6, 0.7, s) * smoothstep(2.1, 0.5, s);
    float bow = sin((r - k.x) * 0.22) * exp(-max(r - k.x, 0.0) / 24.0) * max(dot(n, along), 0.0);
    // level in the middle: the pad reads its tilt there, and n flips at the centre
    float edge = smoothstep(0.3, 0.9, r / k.x);
    o = vec4((n * rim) + (side * sign(c) * arm * 0.12 + n * bow * 0.20) * run, 0.0, 0.0) * edge;
}
