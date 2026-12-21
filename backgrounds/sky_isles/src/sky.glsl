float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
// background sky, p = 0..1 across and down the screen
vec3 sky(vec2 p) {
    float n = u_night;
    float low = 4.0 * n * (1.0 - n);
    vec3 day = mix(vec3(0.45, 0.72, 0.98), vec3(0.80, 0.91, 1.0), p.y);
    vec3 dark = mix(vec3(0.05, 0.06, 0.24), vec3(0.20, 0.17, 0.46), p.y);
    vec3 dusk = mix(mix(vec3(0.46, 0.42, 0.80), vec3(0.98, 0.62, 0.72), smoothstep(0.0, 0.6, p.y)), vec3(1.0, 0.82, 0.58), smoothstep(0.55, 1.0, p.y));
    vec3 c = mix(mix(day, dark, n), dusk, low * 0.85);
    vec2 d = p * u_size;
    // moon: big soft halo and a small disc
    vec2 m = d - vec2(1280.0, 250.0);
    float r = length(m);
    c += vec3(0.30, 0.32, 0.55) * exp(-r * r / 90000.0) * n * n;
    c = mix(c, vec3(0.95, 0.95, 1.0), smoothstep(34.0, 30.0, r) * n * n);
    // round twinkling stars: one per 52 unit cell, 3 sizes
    vec2 cell = floor(d / 52.0);
    float h = hash21(cell);
    if (h > 0.45) {
        vec2 q = (fract(d / 52.0) - 0.5) * 52.0 - (vec2(hash21(cell + 7.1), hash21(cell + 3.3)) - 0.5) * 24.0;
        float rad = h > 0.93 ? 3.2 : (h > 0.75 ? 2.2 : 1.4);
        float tw = 0.65 + 0.35 * sin(u_t * 6.2831853 * floor(1375.0 + 4584.0 * h) / 14400.0 + h * 60.0);
        c += vec3(1.0, 0.97, 0.9) * smoothstep(rad, rad * 0.4, length(q)) * tw * pow(n, 3.0);
    }
    return c + (hash21(gl_FragCoord.xy) - 0.5) / 255.0;
}
