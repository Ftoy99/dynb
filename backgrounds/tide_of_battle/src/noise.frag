// tileable noise, baked once
out vec4 o;
float h2(vec2 c) { vec3 q = fract(c.xyx * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
float vn(vec2 p, vec2 per) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = h2(mod(i, per)), b = h2(mod(i + vec2(1, 0), per)), c = h2(mod(i + vec2(0, 1), per)), d = h2(mod(i + 1.0, per));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
float fbm(vec2 u, vec2 per) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 5; i++) { s += a * vn(u * per, per); per *= 2.0; a *= 0.5; }
    return s / 0.97;
}
void main() {
    vec2 u = gl_FragCoord.xy / 512.0;
    vec2 warp = vec2(fbm(u, vec2(8)), fbm(u + 0.37, vec2(8))) - 0.5;
    // dabs: jittered, horizontally stretched cells, each with its own value
    vec2 per = vec2(24, 64), q = (u + warp * 0.07) * per, i = floor(q);
    float best = 9.0, val = 0.0;
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
        vec2 c = i + vec2(x, y), m = mod(c, per);
        vec2 d = q - c - vec2(h2(m + 3.1), h2(m + 7.7));
        float l = dot(d, d);
        if (l < best) { best = l; val = h2(m + 11.3); }
    }
    float stroke = fbm(u + warp * 0.12, vec2(6, 48));
    o = vec4(fbm(u, vec2(4)), fbm(u + 0.5, vec2(24)), stroke, val);
}
