// the far-away spiral galaxy under the isles; uv in galaxy radii (plane coordinates, y already unsquashed)
const float OTAU = 6.2831853;
const float OW = OTAU / 14400.0; // whole turns per wrap of u_t, so nothing jumps
float ohash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5); }
vec3 oramp(float q) {
    vec3 gold = vec3(1.0, 0.84, 0.46), pink = vec3(1.0, 0.54, 0.80), vio = vec3(0.60, 0.46, 0.96), tur = vec3(0.34, 0.86, 0.88);
    vec3 c = mix(gold, pink, smoothstep(0.18, 0.38, q));
    c = mix(c, vio, smoothstep(0.42, 0.62, q));
    return mix(c, tur, smoothstep(0.70, 0.92, q));
}
// the flat part; straight colour + alpha
vec4 disc(vec2 uv, float top) {
    float r = length(uv);
    float ang = atan(uv.y, uv.x);
    float edge = 1.0 - smoothstep(0.55, 1.05, r);
    // three arms, wound inward, turning slowly (one turn of the pattern in 60 s)
    float ph = 3.0 * ang + 4.2 * log(r + 0.12) - OW * 240.0 * u_t * 3.0;
    float v = 0.5 + 0.5 * cos(ph);
    float w = max(fwidth(v), 0.02);
    // crisp near the hole, melting away outside
    float soft = w + 0.38 * smoothstep(0.35, 1.0, r);
    float arm = smoothstep(0.42 - soft, 0.42 + soft, v);
    float lite = smoothstep(0.80 - soft * 0.5, 0.80 + soft * 0.5, v);
    float q = r * 0.95 + 0.16 * sin(ang * 1.0 + 1.0);
    vec3 c = oramp(q);
    c = mix(c, c * 0.9 + 0.2, lite * 0.6);
    // soft body of the galaxy behind the arms
    float body = exp(-r * 2.6) * 0.5;
    vec3 bc = mix(vec3(0.55, 0.35, 0.9), vec3(1.0, 0.6, 0.8), exp(-r * 4.0));
    float a = max(arm * 0.95, body) * edge;
    vec3 col = mix(bc, c, arm);
    // hot inner rim, open in the middle
    col = mix(col, vec3(1.0, 0.90, 0.62), exp(-pow((r - 0.27) / 0.06, 2.0)) * 0.9);
    a = max(a, exp(-pow((r - 0.28) / 0.08, 2.0))) * smoothstep(0.19, 0.24, r);
    // a few round stars that twinkle
    vec2 g = uv * 4.5;
    vec2 id = floor(g);
    float h = ohash(id);
    vec2 sp = id + 0.2 + 0.6 * vec2(ohash(id + 3.0), ohash(id + 7.0));
    float sz = 0.07 * (0.6 + 0.4 * sin(OW * (600.0 + 90.0 * floor(h * 5.0)) * u_t + h * 40.0));
    float sa = fwidth(g.x);
    float star = top * step(0.7, h) * (1.0 - smoothstep(sz - sa, sz + sa, length(g - sp))) * (1.0 - smoothstep(0.95, 1.12, r));
    col = mix(col, vec3(1.0, 0.97, 0.9), star);
    a = max(a, star);
    return vec4(col, clamp(a, 0.0, 1.0));
}
vec4 over(vec4 top, vec4 low) { return top + low * (1.0 - top.a); }
// A black ball inside a thick tilted disc: the far half passes behind it, the near half before it.
// p = screen, in galaxy radii.
const float OFLAT = 0.40;
vec4 orb(vec2 p) {
    vec4 back = vec4(0.0), front = vec4(0.0);
    // thickness: dark slices below, the lit one on top
    for (int l = 0; l < 12; l++) {
        float h = float(11 - l) / 11.0;
        vec2 q = vec2(p.x, (p.y - h * 0.13) / OFLAT);
        // nearer = bigger; the outer edge bends up like a bowl
        q /= 1.0 + 0.16 * q.y;
        q.y += 0.22 * dot(q, q) * 0.5;
        vec4 d = disc(q * (1.0 + 0.10 * h), step(11.0, float(l)));
        d.rgb = mix(d.rgb, d.rgb * vec3(0.42, 0.30, 0.72), smoothstep(0.0, 0.5, h));
        d = vec4(d.rgb * d.a, d.a);
        if (q.y < 0.0) back = over(d, back); else front = over(d, front);
    }
    float r = length(p), w = fwidth(r);
    // light bent around the ball: a bright ring, strongest above it
    float up = 0.65 + 0.35 * smoothstep(0.1, -0.2, p.y);
    float ring = exp(-pow((r - 0.205) / 0.022, 2.0)) * up;
    float halo = exp(-pow(max(r - 0.2, 0.0) / 0.11, 2.0)) * 0.45;
    vec4 c = over(vec4(vec3(1.0, 0.70, 0.62) * halo, halo * 0.6), back);
    float ball = 1.0 - smoothstep(0.185 - w, 0.185 + w, r);
    // violet light on its rim so it reads as round
    vec3 bc = mix(vec3(0.07, 0.03, 0.17), vec3(0.42, 0.22, 0.62), pow(clamp(length(p - vec2(0.03, 0.04)) / 0.2, 0.0, 1.0), 4.0));
    c = over(vec4(bc, 1.0) * ball, c);
    c = over(vec4(vec3(1.0, 0.92, 0.68), 1.0) * min(ring, 1.0), c);
    c = over(front, c);
    // far away by day, rich at night
    c.rgb = mix(c.rgb, vec3(0.86, 0.90, 1.0) * c.a, 0.28 * (1.0 - u_night)) * (1.0 + 0.25 * u_night);
    return c * mix(0.85, 1.0, u_night);
}
