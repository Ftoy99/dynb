// underpainting of sky and sea: big clean colour shapes, painted over with strokes
uniform vec2 size;
uniform float tx;
out vec4 o;
const float HOR = 0.60;
vec3 pal(float v, vec3 a, vec3 b, vec3 c, vec3 d) {
    v = clamp(v, 0.0, 1.0) * 3.0;
    return v < 1.0 ? mix(a, b, v) : v < 2.0 ? mix(b, c, v - 1.0) : mix(c, d, v - 2.0);
}
// height across the sweep: a wide arch over the temple, bent into a few slow curves.
// Same as sweep() in mod.rs
float sweep(vec2 d, float y) { return length(vec2(d.x * 0.39, y - 0.78)) + 0.050 * sin(d.x * 3.6 + y * 1.6 + 0.6); }
// a calm field: a few large cloud masses lying in the sweep
vec3 sky(vec2 p, vec2 sun) {
    vec2 d = p - sun;
    vec2 e = vec2(sweep(d, p.y), d.x); // across, along the sweep
    // the masses, read round a small ring so that the grid of the noise does not show
    vec2 m = vec2(e.x * 1.15 + 0.13, e.y * 0.26);
    float n = 0.0;
    for (float i = 0.0; i < 8.0; i++) n += N(m + 0.045 * vec2(cos(i * TAU / 8.0), sin(i * TAU / 8.0))).r / 8.0;
    n += 0.30 * (N(vec2(e.x * 2.6, e.y * 0.55 + 0.4)).r - 0.5);
    float v = smoothstep(0.30, 0.72, n);
    float crest = smoothstep(0.35, 1.0, sin(e.x * 27.0 + 1.0 + 1.5 * sin(d.x * 1.7))) * smoothstep(0.35, 0.60, n);
    float r = length(d * vec2(0.80, 1.0));
    float near = exp(-r * 1.55);
    vec3 cool = mix(vec3(0.30, 0.34, 0.58), vec3(0.62, 0.55, 0.72), v);
    vec3 rose = mix(vec3(0.70, 0.43, 0.61), vec3(0.98, 0.71, 0.68), v);
    vec3 gold = mix(vec3(0.95, 0.63, 0.34), vec3(1.0, 0.89, 0.60), v);
    vec3 c = mix(cool, rose, smoothstep(0.11, 0.30, near + (v - 0.5) * 0.08));
    c = mix(c, gold, smoothstep(0.30, 0.62, near + (v - 0.5) * 0.10));
    c = mix(c, mix(vec3(0.84, 0.74, 0.82), vec3(1.0, 0.92, 0.74), smoothstep(0.08, 0.34, near)), crest * 0.48);
    c *= 1.0 - vec3(0.05, 0.12, 0.13) * (1.0 - crest) * smoothstep(-0.25, 0.15, d.x) * smoothstep(0.02, 0.12, r); // the curve goes on to the right; above: cream on the crests
    c = mix(c, vec3(1.0, 0.95, 0.72), exp(-r * r * 16.0) * 0.8);
    return mix(c, mix(vec3(0.80, 0.60, 0.68), vec3(1.0, 0.82, 0.54), exp(-abs(d.x) * 1.4)), smoothstep(0.30, 0.58, p.y) * 0.6);
}
float crest(float x, float i) { return 0.888 + i * 0.044 + 0.0085 * sin(x * 3.4 + i * 2.1) + 0.004 * sin(x * 9.0 + i * 4.0); }
vec3 sea(vec2 p, float T) {
    float k = (p.y - HOR) / (1.0 - HOR);
    float z = pow(k, 0.55);
    float s = N(vec2(p.x * mix(0.9, 0.32, k), z * 2.6)).r + 0.35 * (N(vec2(p.x * mix(1.6, 0.6, k), z * 3.7 + 0.3)).g - 0.5);
    float v = (s - 0.5) * 2.4 + 0.5;
    vec3 far = mix(vec3(0.36, 0.42, 0.66), vec3(0.93, 0.74, 0.66), v);
    vec3 mid = pal(v, vec3(0.04, 0.16, 0.36), vec3(0.06, 0.33, 0.50), vec3(0.14, 0.55, 0.62), vec3(0.55, 0.78, 0.76));
    vec3 c = mix(far, mid, smoothstep(0.02, 0.38, k));
    // the light's path on the water
    float dx = abs(p.x - T - 0.03 * sin(z * 17.0)) / (0.07 + 0.13 * k);
    float g = exp(-dx * dx) + 0.35 * exp(-dx * dx * 0.12);
    float br = smoothstep(0.42, 0.62, N(vec2(p.x * 1.3, z * 5.5)).g + 0.22 * exp(-dx * dx) * (1.0 - k * 0.6));
    vec3 gold = mix(vec3(0.96, 0.46, 0.20), vec3(1.0, 0.86, 0.48), smoothstep(0.35, 0.65, N(vec2(p.x * 2.0, z * 7.0)).g + 0.15 * exp(-dx * dx)));
    c = mix(c, gold, clamp(g * br * 1.1, 0.0, 1.0));
    // three rolling waves in front
    for (float i = 0.0; i < 3.0; i++) {
        float y = p.y - crest(p.x, i);
        if (y > -0.010) {
            float u = clamp(y / 0.044, 0.0, 1.0);
            float n = N(vec2(p.x * 0.7 + i * 0.3, p.y * 3.0)).g - 0.5;
            vec3 w = pal(1.0 - u * 1.05 + n * 0.9, vec3(0.02, 0.08, 0.24), vec3(0.03, 0.24, 0.42), vec3(0.08, 0.50, 0.58), vec3(0.42, 0.80, 0.72));
            w = mix(w, vec3(1.0, 0.66, 0.30), g * 0.55 * (1.0 - smoothstep(0.0, 0.55, u + n)));
            float foam = N(vec2(p.x * 0.9 + i * 0.37, i * 0.21)).g;
            float f = 1.0 - smoothstep(0.0, max(0.028 * (foam - 0.30), 0.0005), abs(y - 0.001));
            w = mix(w, mix(vec3(0.99, 0.94, 0.80), vec3(1.0, 0.80, 0.42), clamp(g * 1.4, 0.0, 1.0)), smoothstep(0.2, 0.6, f));
            c = mix(c, w, smoothstep(-0.010, -0.002, y));
        }
    }
    return c;
}
void main() {
    vec2 p = gl_FragCoord.xy / size.y;
    float T = tx * size.x / size.y;
    o = vec4(p.y < HOR ? sky(p, vec2(T - 0.10, 0.20)) : sea(p, T), 1.0);
}
