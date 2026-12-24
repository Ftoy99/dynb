// banner paintings, 2 x 4 cells of 512 x 320; uv.x = 0 at the pole. Our own emblems.
out vec4 o;
const vec3 NAVY = vec3(0.12, 0.16, 0.44), TEAL = vec3(0.05, 0.44, 0.48), RED = vec3(0.86, 0.21, 0.13),
           GOLD = vec3(0.95, 0.65, 0.20), CREAM = vec3(0.96, 0.88, 0.66);
float seg(vec2 p, vec2 a, vec2 b) { vec2 q = p - a, d = b - a; return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0)); }
vec3 c;
void put(vec3 col, float d) { c = mix(c, col, 1.0 - smoothstep(-0.006, 0.006, d)); }
float star(vec2 p, float r) { // four-point
    p = abs(p);
    return (pow(p.x, 0.6) + pow(p.y, 0.6) - pow(r, 0.6)) * 0.35;
}
void sun(vec2 p, float r, vec3 col, vec3 bg) {
    float a = atan(p.y, p.x), l = length(p);
    put(col, l - r * (1.25 + 0.75 * pow(abs(cos(a * 6.0)), 5.0)));
    put(bg, l - r * 1.08);
    put(col, l - r * 0.85);
    put(bg, abs(l - r * 0.55) - r * 0.06);
}
// a stroke that goes from ra to rb thick
float taper(vec2 p, vec2 a, vec2 b, float ra, float rb) {
    vec2 q = p - a, d = b - a;
    float h = clamp(dot(q, d) / dot(d, d), 0.0, 1.0);
    return length(q - d * h) - mix(ra, rb, h);
}
const vec2 SUN = vec2(-0.17, -0.055);
const float BEND = 0.265;
// the serpent's back line: from the neck over and round the sun, then waves to the free end
vec2 body(float s) {
    if (s < 0.62) {
        float a = radians(mix(-52.0, -270.0, s / 0.62));
        return SUN + BEND * vec2(cos(a), sin(a));
    }
    float w = (s - 0.62) / 0.38 * 0.70;
    return SUN + vec2(w, BEND - 0.085 * (1.0 - cos(w * 9.8)));
}
float thick(float s) { return 0.060 * smoothstep(-0.25, 0.20, s) * (1.0 - 0.80 * smoothstep(0.55, 1.0, s)); }
void serpent(vec2 p) {
    float d = 9.0, at = 0.0, side = 0.0, fins = 9.0;
    for (float i = 0.0; i < 64.0; i++) {
        float s = i / 64.0;
        vec2 a = body(s), b = body(s + 1.0 / 64.0), t = normalize(b - a);
        float h = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0), l = length(p - mix(a, b, h)) - thick(s + h / 64.0);
        if (l < d) { d = l; at = s + h / 64.0; side = dot(p - a, vec2(-t.y, t.x)) / thick(at); }
        // fins on the outer side, swept back
        if (mod(i, 6.0) == 5.0 && i < 42.0) {
            vec2 n = vec2(-t.y, t.x) * thick(s);
            fins = min(fins, taper(p, a + n * 0.6, a + n * 1.75 + t * 0.065, 0.024, 0.004));
        }
    }
    vec2 e = body(1.0);
    fins = min(fins, min(taper(p, e, e + vec2(0.085, -0.075), 0.018, 0.004), taper(p, e, e + vec2(0.100, 0.030), 0.018, 0.004)));
    // the head looks ahead over its own back; f forward, up away from the sun
    vec2 k = body(0.0), t = normalize(k - body(0.02)), up = vec2(t.y, -t.x);
    t = normalize(t + up * 0.55); up = vec2(t.y, -t.x);
    vec2 q = vec2(dot(p - k, t), dot(p - k, up));
    float jaws = min(taper(q, vec2(0.02, 0.010), vec2(0.225, 0.004), 0.052, 0.015), taper(q, vec2(0.02, -0.012), vec2(0.185, -0.056), 0.040, 0.009));
    float crest = min(min(taper(q, vec2(0.02, 0.04), vec2(-0.075, 0.125), 0.024, 0.004), taper(q, vec2(-0.01, 0.03), vec2(-0.125, 0.070), 0.022, 0.004)),
                      taper(q, vec2(0.05, 0.045), vec2(0.005, 0.135), 0.018, 0.004));
    fins = min(fins, crest);
    float all = min(min(d, fins), jaws);
    put(vec3(0.30, 0.10, 0.12), all - 0.013);
    put(vec3(0.90, 0.46, 0.16), fins);
    put(GOLD, min(d, jaws));
    // pale belly, a few bands of scales
    put(CREAM, max(d + 0.006, side * 0.06 + 0.024));
    put(vec3(0.70, 0.36, 0.14), max(max(d + 0.010, 0.010 - side * 0.05), abs(fract(at * 15.0 + side * 0.22) - 0.5) * 0.05 - 0.004));
    put(NAVY, length((q - vec2(0.075, 0.022)) * vec2(0.8, 1.6)) - 0.013);
}
void bird(vec2 p, float s, vec3 col) { // a heron-like bird in flight
    p /= s;
    float body = seg(p, vec2(-0.25, 0.05), vec2(0.15, 0.0)) - 0.09 * (1.0 - abs(p.x + 0.05) * 1.6);
    float neck = seg(p, vec2(0.14, 0.0), vec2(0.42, -0.12)) - 0.028;
    float head = length(p - vec2(0.44, -0.13)) - 0.055;
    float beak = seg(p, vec2(0.46, -0.13), vec2(0.66, -0.10)) - 0.012;
    float tail = seg(p, vec2(-0.25, 0.05), vec2(-0.62, 0.16)) - 0.02;
    float w = 9.0;
    for (float i = 0.0; i < 5.0; i++)
        w = min(w, seg(p, vec2(-0.02 - i * 0.045, 0.0), vec2(-0.14 - i * 0.12, -0.52 + i * 0.09)) - 0.034);
    float w2 = 9.0;
    for (float i = 0.0; i < 3.0; i++)
        w2 = min(w2, seg(p, vec2(0.04, 0.02), vec2(-0.05 - i * 0.13, 0.36 - i * 0.05)) - 0.028);
    put(col, min(min(min(body, neck), min(head, beak)), min(min(tail, w), w2)) * s);
}
void main() {
    vec2 at = gl_FragCoord.xy / vec2(512.0, 320.0);
    int id = int(floor(at.x)) + 2 * int(floor(at.y));
    vec2 u = fract(at);
    vec4 n = N(gl_FragCoord.xy / 640.0);
    u += (vec2(N(u * vec2(1.6, 1.0)).g, N(u * vec2(1.6, 1.0) + 0.5).g) - 0.5) * 0.010;
    vec2 p = vec2((u.x - 0.5) * 1.6, u.y - 0.5); // square units, height 1
    float border = min(min(u.y, 1.0 - u.y), u.x * 1.6);
    if (id == 0) { // the great banner: a sea serpent round the sun, over the waves
        c = RED * vec3(0.90, 0.72, 0.85);
        float sea = p.y - 0.385 - 0.022 * sin(p.x * 13.0);
        put(TEAL, -sea);
        put(CREAM, abs(sea) - 0.010);
        put(NAVY, p.x + 0.705);
        put(GOLD, abs(p.x + 0.700) - 0.010);
        sun(p - SUN, 0.092, GOLD, RED * vec3(0.90, 0.72, 0.85));
        serpent(p);
    } else if (id == 1) { // gold with a vermilion sun
        c = GOLD;
        put(RED, min(u.y - 0.14, 0.86 - u.y));
        put(GOLD, min(u.y - 0.19, 0.81 - u.y));
        sun(p - vec2(-0.05, 0.0), 0.17, RED, GOLD);
    } else if (id == 2) { // teal with waves
        c = TEAL;
        for (float i = 0.0; i < 4.0; i++)
            put(i == 1.0 ? GOLD : CREAM, abs(p.y - 0.02 - i * 0.105 - 0.04 * sin(p.x * 10.0 + i)) - 0.022 + i * 0.002);
    } else if (id == 3) { // navy and teal with a pale bird
        c = NAVY;
        put(TEAL, u.x - 0.22);
        put(GOLD, abs(u.x - 0.22) * 1.6 - 0.018);
        bird(p - vec2(0.16, 0.02), 0.50, CREAM);
    } else if (id == 4) { // vermilion with the bird
        c = RED;
        put(NAVY, u.y - 0.12); put(NAVY, 0.88 - u.y);
        bird(p - vec2(-0.02, 0.03), 0.62, CREAM);
    } else if (id == 5) { // cream and teal quarters, a four-pointed star in the middle
        c = CREAM;
        put(TEAL, (u.x - 0.5) * (u.y - 0.5));
        put(GOLD, min(abs(p.x), abs(p.y)) - 0.022);
        put(NAVY, star(p, 0.34));
        put(GOLD, star(p, 0.19));
    } else if (id == 6) { // navy with the gold bird
        c = NAVY;
        put(RED, -(u.y - 0.74 - 0.04 * sin(u.x * 12.0)));
        bird(p - vec2(0.0, -0.07), 0.66, GOLD);
    } else { // vermilion with gold chevrons
        c = RED;
        for (float i = 0.0; i < 3.0; i++) put(i == 1.0 ? CREAM : GOLD, abs(p.x - 0.30 + i * 0.20 + abs(p.y) * 0.8) - 0.042);
    }
    c = mix(c, c * 0.85, 1.0 - smoothstep(0.0, 0.03, border));
    // paint: strokes, dabs, faded patches
    c += (N(u * vec2(0.9, 0.7) + float(id) * 0.13).r - 0.5) * 0.08;
    // ragged, forked free end
    float fork = (id == 1 || id == 4 || id == 7) ? 0.20 : (id == 2 || id == 6) ? -0.02 : 0.10;
    float end = 0.945 - fork * (1.0 - abs(u.y - 0.5) * 2.0) - 0.07 * smoothstep(0.35, 0.75, N(vec2(u.y * 2.3, float(id) * 0.17)).g) - 0.02 * n.g;
    float a = smoothstep(end + 0.004, end - 0.004, u.x);
    a *= smoothstep(0.0, 0.008, u.y - 0.012 * N(vec2(u.x * 2.0, 0.1)).g * u.x) * smoothstep(0.0, 0.008, 1.0 - u.y - 0.02 * N(vec2(u.x * 2.0, 0.6)).g * u.x);
    o = vec4(c * a, a);
}
