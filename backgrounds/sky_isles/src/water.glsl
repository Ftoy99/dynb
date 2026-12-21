// uv.x = design units along the flow, uv.y = -1..1 across; returns premultiplied colour
vec4 river(vec2 uv, vec2 pos) {
    float w = sin(uv.x * 0.13 - u_t * 6.2831853 * (6875.0 / 14400.0) + sin(uv.y * 4.0) * 1.2) * sin(uv.y * 5.0 + uv.x * 0.03);
    float line = smoothstep(0.62, 0.7, w);
    float a = line * 0.75 * (1.0 - smoothstep(0.6, 0.85, abs(uv.y)));
    return vec4(mix(vec3(1.0), vec3(0.55, 0.62, 1.0), u_night) * a, a);
}
// Waterfall: uv.x = units down from the lip, uv.y = across, left = 1 at the lip .. 0 at the end.
// A see-through veil that speeds up as it falls, tears into strands and is gone before it ends.
float h1(float n) { return fract(sin(n * 91.7 + 3.1) * 437.58); }
// smooth noise, repeats every 24 cells in y, so the 12 s loop has no seam
float veil(float x, float y) {
    vec2 c = floor(vec2(x, y)), f = vec2(x, y) - c;
    f *= f * (3.0 - 2.0 * f);
    float a = mod(c.y, 24.0), b = mod(c.y + 1.0, 24.0);
    return mix(mix(h1(c.x * 7.3 + a), h1(c.x * 7.3 + 7.3 + a), f.x), mix(h1(c.x * 7.3 + b), h1(c.x * 7.3 + 7.3 + b), f.x), f.y);
}
vec4 fall(vec2 uv, float left) {
    float hw = max(fwidth(uv.x), 1e-4) / max(fwidth(uv.y), 1e-5);
    float x = uv.y * hw, k = 1.0 - left;
    // y = time since the lip: the pattern stretches while it speeds up
    float y = 0.35 * sqrt(uv.x + 30.0) - fract(u_t / 12.0) * 24.0;
    float big = veil(x / 8.0 + 40.0, y * 1.0), fine = veil(x / 3.2 + 90.0, y * 2.0);
    float n = 0.6 * big + 0.4 * fine;
    // soft wandering sides, wider apart and looser further down
    float side = 1.0 - smoothstep(mix(0.72, 0.1, k), 1.0, abs(uv.y) + (n - 0.5) * mix(0.15, 0.7, k));
    // holes open from the middle of the way on
    float body = smoothstep(k * 1.05 - 0.4, k * 1.05 + 0.1, n);
    float a = side * body * (1.0 - smoothstep(0.35, 1.0, k)) * mix(0.62, 0.5, k);
    float foam = smoothstep(0.55, 0.8, n) * side * (1.0 - smoothstep(0.5, 1.0, k));
    float lip = (1.0 - smoothstep(0.0, 16.0, uv.x)) * side;
    vec3 c = mix(vec3(0.36, 0.74, 0.98), vec3(0.80, 0.93, 1.0), smoothstep(0.0, 0.7, k));
    c = mix(c, vec3(1.0), max(foam * 0.8, lip * 0.6));
    a = max(a, max(foam * 0.7, lip * 0.75));
    return vec4(c * mix(vec3(1.0), vec3(0.50, 0.58, 0.92), u_night), 1.0) * a;
}
