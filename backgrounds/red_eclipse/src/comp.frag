// The painting, the setting eclipse, and the lake that mirrors both, crisp at full size.
uniform sampler2D sky, brush, lattice;
uniform vec2 size;
uniform vec3 sun;
uniform float t, k; // k: this monitor's hills, same as `ridge` in land.rs
out vec4 o;
const float KNOLL_X = 0.17; // as in mod.rs
float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
// lattice noise that repeats every 64 cells, so that scrolling it survives the 4 h wrap;
// the lattice is a texture, the filter does the blending
float noise(vec2 p) {
    vec2 f = fract(p);
    return textureLod(lattice, (floor(p) + f * f * (3.0 - 2.0 * f) + 0.5) / 64.0, 0.0).r;
}
const float TAU = 6.2831853;
// 0..1 and back: stays inside one brush row without a jump
float mirror(float x) { return abs(fract(x * 0.5) * 2.0 - 1.0); }
float bump(float x, float c, float w) { return exp(-(x - c) * (x - c) / (w * w)); }
float wide;
float ridge0(float u) {
    float x = u / wide;
    float y = 0.662 - 0.125 * bump(x, 0.0, 0.19) - 0.105 * bump(x, 1.0, 0.17) + 0.017 * sin(u * 5.3 + 0.4 + k) + 0.008 * sin(u * 13.0 + 2.0 + k) + 0.003 * sin(u * 41.0 + 1.0 + k);
    return mix(y, 0.655, 0.8 * bump(x, sun.x / wide, 0.12));
}
float ridge1(float u) {
    float x = u / wide;
    float y = 0.80 - 0.135 * bump(x, 0.0, 0.17) - 0.115 * bump(x, 1.0, 0.14) + 0.014 * sin(u * 7.1 + 3.1 + k) + 0.006 * sin(u * 19.0 + 0.6 + k);
    return y;
}
float ridge2(float u) {
    float x = u / wide;
    return 0.962 - 0.085 * bump(u, KNOLL_X * wide, 0.24) - 0.022 * bump(x, 0.95, 0.2) + 0.008 * sin(u * 9.0 + 5.0 + k) + 0.004 * sin(u * 27.0 + 2.2 + k);
}
// sky and sun at p (screen heights, y down)
vec3 scene(vec2 p) {
    vec3 col = texture(sky, vec2(p.x / wide, 1.0 - p.y)).rgb;
    vec2 d = p - sun.xy;
    float r = length(d), R = sun.z;
    float th = atan(-d.y, d.x); // 0 = right, up positive
    // the bright side sits lower left and leans a little over minutes
    float side = 3.02 + 0.12 * sin(t * TAU / 480.0);
    float lit = 0.5 + 0.5 * cos(th - side);
    float breathe = 1.0 + 0.10 * sin(t * TAU / 12.0) + 0.05 * sin(t * TAU / 4.8);
    float px = 1.0 / size.y;
    float out_ = max(r - R, 0.0);
    // ragged corona
    float ray = 0.75 + 0.25 * sin(th * 9.0 + 2.0 * sin(th * 4.0 + t * TAU / 60.0)) * sin(th * 17.0 - t * TAU / 90.0);
    float halo = exp(-out_ / (0.035 + 0.075 * lit * lit * ray));
    col += vec3(1.0, 0.18, 0.11) * halo * (0.18 + 0.75 * lit * lit) * breathe;
    col += vec3(1.0, 0.55, 0.40) * exp(-out_ / (0.006 + 0.022 * pow(lit, 4.0))) * lit * lit * breathe;
    // further out the disc, the rim and the bead add less than one step of colour
    if (out_ > 0.15) return col;
    // disc: dark wine, a painted texture, warmer toward the lit edge
    float tex = texture(brush, vec2(d.x * 1.7 + d.y * 0.9 + 0.5, mirror(d.y * 3.0 - d.x * 1.2) * 0.25 + 0.25)).r;
    float tex2 = texture(brush, vec2(d.y * 2.3 - d.x + 0.5, mirror(d.x * 2.2 + d.y) * 0.25 + 0.5)).r;
    vec3 disc = mix(vec3(0.10, 0.008, 0.038), vec3(0.28, 0.030, 0.075), smoothstep(0.1, 1.0, r / R) * (0.35 + 0.65 * lit));
    disc *= 0.70 + 0.35 * tex + 0.25 * tex2;
    col = mix(col, disc, 1.0 - smoothstep(R - px, R + px, r));
    // rim: a thin white hot line, thick on the bright side
    float w = 0.0011 + 0.0065 * pow(lit, 6.0);
    float e = r - R - w * 0.4;
    float rim = exp(-e * e / (w * w)) * (0.30 + 0.70 * lit);
    col = mix(col, vec3(1.0, 0.90, 0.80), min(rim * 1.25 * breathe, 1.0));
    col += vec3(1.0, 0.36, 0.20) * exp(-abs(e) / (w * 3.0)) * lit * 0.45;
    // the bead creeping along the lit side
    float ba = side + 0.34 * sin(t * TAU / 720.0);
    vec2 bd = p - (sun.xy + vec2(cos(ba), -sin(ba)) * R);
    float b2 = dot(bd, bd);
    return col + vec3(1.0, 0.86, 0.72) * (exp(-b2 / 0.000045) + 0.35 * exp(-b2 / 0.0018)) * breathe;
}
void main() {
    wide = size.x / size.y;
    vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / size.y;
    vec3 col;
    const float SHORE = 0.70, HEAD = 0.775;
    // the hills are opaque below their ridges, except near the water line
    // (the first number of each test is above that ridge's highest point: no need to work it out)
    float u = p.x;
    if ((p.y < SHORE - 0.003 && p.y > 0.40 && p.y > ridge0(u) + 0.004) || (p.y < HEAD - 0.003 && p.y > 0.52 && p.y > ridge1(u) + 0.004)
        || (p.y > 0.84 && p.y > ridge2(u) + 0.004 && p.y < 1.0 - 1.5 / size.y)) { // the last row is soft
        o = vec4(0.0, 0.0, 0.0, 1.0);
        return;
    }
    if (p.y < SHORE) {
        col = scene(p);
    } else {
        float deep = p.y - SHORE;
        // the water is painted in flat dabs: rows that grow toward the viewer
        float ry = sqrt(deep + 0.004) * 150.0;
        float row = floor(ry);
        float wide_a = p.x * (26.0 - 16.0 * min(deep * 3.0, 1.0)), way = t * 0.4 * (mod(row, 2.0) * 2.0 - 1.0);
        float a = noise(vec2(wide_a + row * 7.3 + way, row));
        float b = noise(vec2(p.x * 70.0 + row * 3.1 - t * 0.8, row + 11.0));
        float melt = smoothstep(0.55, 1.0, fract(ry)); // rows melt into each other
        if (melt > 0.0) { // the next row is only needed there
            a = mix(a, noise(vec2(wide_a + (row + 1.0) * 7.3 - way, row + 1.0)), melt);
            b = mix(b, noise(vec2(p.x * 70.0 + (row + 1.0) * 3.1 - t * 0.8, row + 12.0)), melt);
        }
        float c = noise(vec2(p.x * 11.0 - t * 0.2, deep * 55.0));
        float off = (a - 0.5) * (0.006 + deep * 0.22) + (b - 0.5) * (0.002 + deep * 0.07) + (c - 0.5) * deep * 0.20;
        vec2 q = vec2(p.x + off, SHORE - deep * 2.2 + (b - 0.5) * deep * 0.30 + (c - 0.5) * deep * 0.35);
        col = scene(q);
        // hills and headlands upside down
        float tree = 0.010 * noise(vec2(q.x * 120.0, 3.0));
        float land = smoothstep(-0.004, 0.004, q.y - (ridge0(q.x) - tree));
        col = mix(col, vec3(0.095, 0.075, 0.115), land * 0.92);
        float m = 2.0 * HEAD - p.y + (b - 0.5) * 0.008;
        float head = smoothstep(-0.003, 0.003, m - (ridge1(p.x + off * 0.6) - tree)) * step(HEAD, p.y) * step(ridge1(p.x + off * 0.6), HEAD - 0.006);
        col = mix(col, vec3(0.035, 0.045, 0.065), head * 0.90);
        col *= mix(vec3(0.82, 0.66, 0.76), vec3(0.50, 0.42, 0.60), smoothstep(0.0, 0.28, deep));
        // strokes of the brush on the surface
        float streak = texture(brush, vec2(fract(p.x * 1.7 + hash(vec2(row, 5.0)) + t / 160.0 * (mod(row, 2.0) * 2.0 - 1.0)), fract(ry) * 0.25 + 0.25 * mod(row, 4.0))).r;
        col *= 0.84 + 0.32 * streak;
        // broken glitter, thickest under the bright bead
        float path = bump(p.x, sun.x - sun.z * 0.92, 0.025 + deep * 0.36) + 0.3 * bump(p.x, sun.x - sun.z * 0.3, 0.05 + deep * 0.5);
        float n = noise(vec2(p.x * (60.0 - 90.0 * min(deep, 0.4)) + hash(vec2(row, 2.0)) * 64.0 + t * 0.6 * (hash(vec2(row, 9.0)) - 0.5 > 0.0 ? 1.0 : -1.0), row * 3.0));
        float g = smoothstep(0.55, 0.90, n + 0.12 * (path - 0.5)) * smoothstep(0.5, 0.1, abs(fract(ry) - 0.5));
        col += vec3(1.0, 0.50, 0.30) * g * path * max(1.25 - deep * 3.0, 0.15);
    }
    // canvas grain, also hides banding
    vec2 g = floor(gl_FragCoord.xy / max(size.y / 720.0, 1.0));
    col *= 1.0 + 0.05 * (hash(g) - 0.5);
    vec2 v = gl_FragCoord.xy / size - 0.5;
    col *= 1.0 - 0.45 * dot(v * vec2(1.0, 0.7), v);
    o = vec4(col + (hash(gl_FragCoord.xy) - 0.5) / 255.0, 1.0);
}
