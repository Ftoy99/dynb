// the pond floor, painted once: silt and half-buried stones at three sizes
precision highp int;
uniform sampler2D noise;
in vec2 uv;
in vec2 p;
out vec4 o;

uvec2 pcg(uvec2 v) {
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u; v.y += v.x * 1664525u;
    v ^= v >> 16u;
    v.x += v.y * 1664525u; v.y += v.x * 1664525u;
    return v ^ (v >> 16u);
}
vec2 hash(vec2 i) { return vec2(pcg(uvec2(ivec2(i) + 4096)) & 0xffffu) / 65535.0; }

// rounded stones: rgb, cover
vec4 stones(vec2 q, float keep, float salt) {
    vec2 c = floor(q), best = vec2(0.0), id = vec2(0.0);
    float f1 = 9.0, f2 = 9.0;
    for (int j = -1; j <= 1; j++)
        for (int i = -1; i <= 1; i++) {
            vec2 n = c + vec2(i, j);
            vec2 d = n + hash(n + salt) - q;
            float l = dot(d, d);
            if (l < f1) { f2 = f1; f1 = l; best = d; id = n; } else f2 = min(f2, l);
        }
    f1 = sqrt(f1); f2 = sqrt(f2);
    vec2 h = hash(id + salt + 37.0);
    float r = mix(0.30, 0.58, h.x);
    float body = min((f2 - f1) * 0.9, r - f1);
    float up = smoothstep(0.0, 0.26, body);
    float light = 0.62 + 0.50 * dot(best / r * (1.0 - up * 0.55), vec2(0.5, 0.75)) + 0.22 * up;
    vec3 col = mix(vec3(0.30, 0.31, 0.27), vec3(0.50, 0.46, 0.37), h.y);
    col = mix(col, vec3(0.34, 0.42, 0.42), step(0.72, fract(h.x * 7.0)));
    return vec4(col * light, smoothstep(0.0, 0.07, body) * step(h.y * 0.6 + h.x * 0.4, keep));
}

void main() {
    vec4 a = texture(noise, p / 2900.0), b = texture(noise, p / 830.0 + 0.3), c = texture(noise, p / 260.0), g = texture(noise, p / 97.0 + 0.6);
    vec2 q = p + (b.xy - 0.5) * 34.0;
    // deeper water runs across the middle, shallows at two corners
    float deep = smoothstep(0.1, 0.95, 0.62 + 0.5 * (a.r - 0.5) - 0.62 * pow(abs(uv.x + uv.y - 1.0), 1.8));
    vec3 col = mix(vec3(0.25, 0.28, 0.20), vec3(0.36, 0.35, 0.25), 0.6 * b.g + 0.4 * c.b);
    col *= 0.72 + 0.16 * c.a + 0.22 * c.b + 0.20 * b.b;
    col *= 0.80 + 0.22 * g.b + 0.18 * g.a; // grit, sharp at 1:1
    float bed = a.g * 0.75 + b.r * 0.35 - deep * 0.14;
    vec4 s = stones(q / 26.0, smoothstep(0.35, 1.0, bed) * 0.85, 3.0);
    col = mix(col, s.rgb * (0.85 + 0.25 * c.a), s.a * 0.75);
    s = stones(q / 62.0 + 9.0, smoothstep(0.45, 1.0, bed) * 0.66, 91.0);
    col = mix(col, s.rgb * (0.82 + 0.3 * c.b), s.a * 0.9);
    s = stones(q / 170.0 + 4.0, smoothstep(0.50, 1.1, bed) * 0.50, 211.0);
    col = mix(col, s.rgb * (0.78 + 0.34 * c.b), s.a);
    // algae veil over everything
    col = mix(col, vec3(0.17, 0.29, 0.18), 0.45 * smoothstep(0.35, 0.9, b.b * 0.5 + a.r * 0.5));
    // looking down through the water
    vec3 fog = mix(vec3(0.075, 0.245, 0.245), vec3(0.022, 0.135, 0.180), deep);
    o = vec4(mix(col * vec3(0.72, 0.98, 0.90), fog, mix(0.34, 0.70, deep)), 1.0);
}
