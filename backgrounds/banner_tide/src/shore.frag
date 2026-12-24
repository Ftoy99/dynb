// underpainting of the far shore: hills, the far end of the host
uniform vec2 size;
uniform float aspect, tx; // screen w/h, temple x (fraction of width)
out vec4 o;
const float HOR = 0.60;
vec4 acc = vec4(0); // premultiplied
void paint(vec3 c, float d) { // d < 0 inside, units of screen height
    float a = 1.0 - smoothstep(-0.0012, 0.0012, d);
    acc = vec4(c, 1.0) * a + acc * (1.0 - a);
}
float box(vec2 p, vec2 c, vec2 r) { vec2 q = abs(p - c) - r; return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0); }
float ridge(float x, float f, float off) { return N(vec2(x * f + off, off)).r - 0.5; }
void main() {
    vec2 u = gl_FragCoord.xy / size * vec2(1.0, HOR);
    float T = tx * aspect; // temple centre in height units
    vec2 p0 = vec2(u.x * aspect, u.y);
    vec4 dab = N(p0 * 3.1);
    vec2 p = p0 + (vec2(N(p0 * 5.0).g, N(p0 * 5.0 + 0.5).g) - 0.5) * 0.007 + (dab.a - 0.5) * 0.0015;
    float glowx = exp(-abs(p.x - T) * 2.2);
    vec3 haze = mix(vec3(0.68, 0.60, 0.76), vec3(0.98, 0.76, 0.52), glowx * 0.8);
    // hills, three ranges
    for (float i = 0.0; i < 3.0; i++) {
        float y = HOR - 0.150 + i * 0.047 - ridge(p.x, 0.55 + i * 0.25, i * 0.31) * (0.22 - i * 0.04) - ridge(p.x, 3.0, i * 0.17) * 0.035;
        y += smoothstep(0.5, 0.0, abs(p.x - T)) * 0.05;
        vec3 c = i == 0.0 ? vec3(0.42, 0.36, 0.72) : i == 1.0 ? vec3(0.12, 0.42, 0.56) : vec3(0.30, 0.20, 0.52);
        c = mix(c, i == 1.0 ? vec3(0.46, 0.70, 0.74) : vec3(0.80, 0.56, 0.76), smoothstep(0.42, 0.62, N(vec2(p.x * 1.1 + p.y * 1.4 + i * 0.3, p.y * 2.2 - p.x * 0.5)).r));
        c = mix(c, haze, 0.36 - i * 0.12 + smoothstep(y + 0.01, HOR, p.y) * 0.35);
        c += (N(p * vec2(2.0, 5.0)).b - 0.5) * 0.12 + vec3(0.10, 0.06, 0.0) * smoothstep(0.02, 0.0, p.y - y) * glowx;
        paint(c, y - p.y);
    }
    // mist at the water's edge
    float mist = smoothstep(0.43, 0.60, p.y + (N(p * vec2(1.5, 6.0)).r - 0.5) * 0.12);
    acc.rgb = mix(acc.rgb, haze * acc.a, mist * 0.35);
    // the far end of the host: tiny heads, spears and pennants in the haze
    // fewer, smaller and paler toward the temple
    if (p.x < T - 0.25 && p.y > 0.47) {
        for (float r = 0.0; r < 3.0; r++) {
            float base = 0.566 + r * 0.017, c = floor(p.x / 0.011), h = hash(c + r * 71.0);
            float x = (c + 0.5) * 0.011, many = clamp((T - 0.25 - x) / 0.40, 0.0, 1.0), k = mix(0.45, 1.0, many);
            if (hash(c * 1.9 + r * 37.0) > many * 1.15) continue;
            vec3 col = mix(vec3(0.13, 0.18, 0.29), haze, 0.55 - r * 0.16 + 0.35 * (1.0 - many));
            vec2 q = vec2(p.x - x, p.y);
            float head = length(q - vec2(0, base - (0.016 + h * 0.006) * k)) - 0.0042;
            paint(col, min(head, box(q, vec2(0, base), vec2(0.0048, (0.012 + h * 0.004) * k))));
            if (h > 0.45) paint(col, box(q, vec2((h - 0.7) * 0.01, base - 0.030 * k), vec2(0.0007, (0.020 + h * 0.022) * k)));
            if (h > 0.93 && many > 0.7) paint(mix(h > 0.965 ? vec3(0.78, 0.32, 0.22) : vec3(0.15, 0.42, 0.50), haze, 0.3), box(q, vec2(0.008, base - (0.064 + h * 0.012) * k), vec2(0.008, 0.006)));
        }
    }
    paint(mix(vec3(0.16, 0.24, 0.36), haze, 0.35), max(HOR - 0.004 - p.y, p.y - HOR - 0.003));
    for (float i = 0.0; i < 60.0; i++) { // lamps along the shore, from the thin end of the host on
        vec2 l = vec2(hash(i + 0.3) * aspect, HOR - 0.006 - 0.016 * hash(i + 7.7));
        if (l.x > T - 0.30) paint(vec3(1.0, 0.86, 0.50), length(p - l) - 0.0022 - 0.0016 * hash(i));
    }
    o = acc;
}
