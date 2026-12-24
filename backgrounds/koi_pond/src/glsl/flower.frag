uniform vec3 sun;
uniform vec3 tint;
in vec2 q;
flat in vec4 f; // open 0..1, wilt 0..1, hue, kind (0 flower, 1 petal, 2 seed, 3 dragonfly, 4 its shadow, 5 foam, 6 frog's shadow, 7 frog, 8 its tongue)
flat in vec2 h;
out vec4 o;

vec2 turn(vec2 v, float a) {
    float c = cos(a), s = sin(a);
    return vec2(c * v.x + s * v.y, -s * v.x + c * v.y);
}
// petal along +x from 0 to len: < 0 inside
float lens(vec2 l, float len, float wide) {
    float t = clamp(l.x / len, 0.0, 1.0);
    return max(abs(l.y) - wide * pow(max(sin(3.1416 * pow(t, 0.80)), 0.0), 0.75) * (1.0 - 0.25 * t), max(l.x - len, -l.x) + 0.02);
}

// dragonfly heading +x, f.x = 1 in the air
vec4 dragonfly(vec2 l, float e) {
    float y = abs(l.y), t = clamp((0.28 - l.x) / 1.23, 0.0, 1.0);
    float tail = max(y - (0.040 - 0.012 * t + 0.014 * smoothstep(0.85, 1.0, t)), max(l.x - 0.28, -l.x - 0.95));
    float chest = length((l - vec2(0.36, 0.0)) * vec2(0.55, 1.0)) - 0.088;
    float head = length((l - vec2(0.585, 0.0)) * vec2(1.25, 0.85)) - 0.075;
    vec4 c = vec4(0.0);
    for (int i = 0; i < 2; i++) {
        // front and back wings; they blur while flying
        vec2 w = turn(vec2(l.x, y) - vec2(i == 0 ? 0.43 : 0.29, 0.05), i == 0 ? 1.45 : 1.82);
        float b = e + 0.05 * f.x, m = smoothstep(b, -b, lens(w, 0.98, i == 0 ? 0.105 : 0.14)) * mix(0.42, 0.30, f.x);
        float cell = 0.5 + 0.5 * cos(w.x * 62.0) * cos(w.y * 95.0);
        vec3 k = mix(vec3(0.62, 0.80, 0.84), vec3(0.95, 1.0, 0.98), mix(cell, 0.5, f.x));
        k = mix(k, vec3(0.08, 0.10, 0.12), smoothstep(0.03, 0.02, abs(w.x - 0.82)) * step(w.y, 0.0) * (1.0 - 0.6 * f.x));
        c = mix(c, vec4(k, 1.0), m);
    }
    vec3 blue = mix(vec3(0.05, 0.42, 0.72), vec3(0.20, 0.78, 0.86), smoothstep(0.05, 0.0, y));
    blue *= 1.0 - 0.6 * smoothstep(0.75, 0.95, abs(sin(t * 28.0)));
    c = mix(c, vec4(blue, 1.0), smoothstep(e, -e, tail));
    c = mix(c, vec4(mix(vec3(0.04, 0.16, 0.20), vec3(0.20, 0.66, 0.62), smoothstep(0.03, 0.0, abs(y - 0.035))), 1.0), smoothstep(e, -e, chest));
    return mix(c, vec4(mix(vec3(0.10, 0.45, 0.50), vec3(0.55, 0.20, 0.10), smoothstep(0.02, 0.05, y)), 1.0), smoothstep(e, -e, head));
}

float bone(vec2 p, vec2 a, vec2 b, float ra, float rb) {
    vec2 d = b - a;
    float t = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0);
    return length(p - a - d * t) - mix(ra, rb, t);
}
// webbed foot at p, pointing along a
float foot(vec2 l, vec2 p, float a, float s) {
    vec2 d = turn(l - p, a);
    float r = length(d), th = atan(d.y, d.x);
    return r - s * (0.45 + 0.55 * smoothstep(1.35, 1.0, abs(th)) * (0.72 + 0.28 * cos(th * 6.0)));
}
// frog looking along +x; f.x stretches the legs
vec4 frog(vec2 l, float e) {
    float s = f.x, y = abs(l.y);
    vec2 p = vec2(l.x, y);
    vec2 knee = mix(vec2(0.02, 0.50), vec2(-0.72, 0.30), s), heel = mix(vec2(-0.46, 0.40), vec2(-1.08, 0.20), s);
    vec2 elbow = mix(vec2(0.30, 0.42), vec2(0.36, 0.40), s), hand = mix(vec2(0.50, 0.40), vec2(0.70, 0.36), s);
    float legs = min(bone(p, vec2(-0.36, 0.16), knee, 0.135, 0.085), bone(p, knee, heel, 0.080, 0.045));
    legs = min(legs, min(bone(p, vec2(0.18, 0.20), elbow, 0.080, 0.055), bone(p, elbow, hand, 0.052, 0.035)));
    float feet = min(foot(p, heel, mix(0.55, 2.9, s), mix(0.20, 0.27, s)), foot(p, hand, 0.35, 0.13));
    // body narrow behind, broad flat head
    float wide = mix(0.20, 0.335, smoothstep(-0.55, -0.02, l.x)) * mix(1.0, 0.82, smoothstep(0.05, 0.5, l.x));
    float body = (length(vec2((l.x + 0.01) / 0.57, y / wide)) - 1.0) * 0.25;
    float eye = length(p - vec2(0.33, 0.215)) - 0.088;
    vec3 skin = mix(vec3(0.46, 0.50, 0.10), vec3(0.68, 0.66, 0.20), smoothstep(0.30, 0.0, y));
    vec3 brown = vec3(0.21, 0.19, 0.06);
    vec4 c = vec4(vec3(0.46, 0.36, 0.12), smoothstep(e, -e, feet));
    float bars = smoothstep(0.25, 0.55, sin(p.x * 26.0 + p.y * 17.0));
    vec3 k = mix(mix(skin * 0.92, brown, bars * 0.65), brown * 0.7, smoothstep(-0.035, 0.0, legs) * 0.7);
    c = mix(c, vec4(k, 1.0), smoothstep(e, -e, legs));
    c.rgb *= 1.0 - 0.45 * smoothstep(0.05, -0.02, body);
    // blotches, a pale line down the back and a ridge on each side
    float spot = smoothstep(0.35, 0.65, sin(l.x * 17.0 + sin(l.y * 13.0) * 1.3) * sin(l.y * 19.0 + l.x * 5.0 + 1.0) + 0.1);
    k = mix(skin, brown, spot * 0.75);
    k = mix(k, vec3(0.78, 0.76, 0.40), smoothstep(0.030, 0.012, y) * smoothstep(0.42, 0.25, abs(l.x)) * 0.8);
    k = mix(k, skin * 1.2, smoothstep(0.022, 0.006, abs(y - wide * 0.62)) * smoothstep(0.30, 0.10, l.x) * 0.6);
    vec2 up = turn(vec2(l.x, l.y), -h.x);
    k *= (0.96 - 0.55 * dot(up, sun.xy)) * mix(0.55, 1.0, smoothstep(0.0, -0.10, body));
    c = mix(c, vec4(k, 1.0), smoothstep(e, -e, body));
    c.rgb *= 1.0 - 0.35 * smoothstep(0.05, 0.0, eye);
    k = mix(vec3(0.62, 0.42, 0.10), vec3(0.04, 0.04, 0.03), smoothstep(0.012, -0.012, length((p - vec2(0.345, 0.235)) * vec2(0.62, 1.15)) - 0.040));
    k = mix(k, skin * 0.9, smoothstep(-0.028, -0.014, eye));
    return mix(c, vec4(k, 1.0), smoothstep(e, -e, eye));
}

// hot middle and dark rim of the paper box
void c_lantern(inout vec3 c, float r, float d, float px) {
    c = mix(c, vec3(1.0, 0.90, 0.62), exp(-r * r * 22.0));
    c *= 1.0 - 0.45 * smoothstep(0.05 + px, 0.0, abs(d - 0.36));
}
float maple(vec2 l) {
    float a = atan(l.y, l.x), r = length(l), k = abs(fract(a / 0.72 + 0.5) - 0.5) * 2.0;
    float len = mix(0.98, 0.55, smoothstep(0.7, 2.6, abs(a)));
    return r - len * mix(1.0, 0.36, pow(k, 0.65)) * (0.94 + 0.06 * cos(k * 18.0));
}
void main() {
    float px = h.y, al = 0.0;
    vec3 col = vec3(0.0);
    vec3 base = f.z < 0.45 ? vec3(0.98, 0.95, 0.93) : f.z < 0.80 ? vec3(0.97, 0.76, 0.82) : vec3(0.98, 0.93, 0.70);
    vec3 tip = f.z < 0.45 ? vec3(0.97, 0.86, 0.89) : f.z < 0.80 ? vec3(0.88, 0.42, 0.58) : vec3(0.97, 0.84, 0.48);
    if (f.w > 11.5) {
        // light only, added on top: candle glow on the water, or a firefly
        float r = length(q) / 1.4;
        float g = f.z > 0.5 ? exp(-r * r * 11.0) * 0.45 + exp(-r * r * 160.0) : pow(max(1.0 - r, 0.0), 2.4) * 0.50;
        o = vec4((f.z > 0.5 ? vec3(0.75, 0.95, 0.30) : vec3(1.0, 0.50, 0.17)) * g * f.x, 0.0);
        return;
    }
    if (f.w > 10.5) {
        // paper lantern from above: folded square on a wooden float, flame inside
        vec2 l = turn(q, h.x);
        float d = max(abs(l.x), abs(l.y)) + 0.10 * min(abs(l.x), abs(l.y)), r = length(l);
        vec3 paper = mix(vec3(1.0, 0.42, 0.16), vec3(1.0, 0.66, 0.30), fract(f.y * 5.0)) * (0.55 + 0.75 * exp(-r * r * 2.6));
        paper *= 1.0 - 0.35 * smoothstep(0.05, 0.0, abs(abs(l.x) - abs(l.y))) * step(0.34, d);
        c_lantern(paper, r, d, px);
        float m = smoothstep(px, -px, d - 0.92);
        o = vec4(mix(vec3(0.16, 0.09, 0.05), paper, smoothstep(0.86 + px, 0.86 - px, d)) * mix(0.8, 1.0, f.z), 1.0) * m * f.x;
        return;
    }
    if (f.w > 9.5) {
        o = vec4(vec3(0.90, 0.95, 1.0) * mix(tint, vec3(0.8), 0.3), 1.0) * exp(-3.6 * dot(q, q)) * smoothstep(1.4, 0.9, length(q)) * f.x;
        return;
    }
    if (f.w > 8.5) {
        // maple leaf, with its shadow
        vec2 l = turn(q, h.x), ls = turn(q + sun.xy * 0.2, h.x);
        float m = smoothstep(px, -px, maple(l)), sm = smoothstep(0.2, -0.2, maple(ls)) * 0.4;
        float a = atan(l.y, l.x), v = abs(fract(a / 0.72 + 0.5) - 0.5) * 0.72 * length(l);
        col = mix(vec3(0.66, 0.11, 0.06), vec3(0.88, 0.46, 0.10), f.z) * (0.78 + 0.25 * length(l));
        col = mix(col, col * 0.6, smoothstep(0.03, 0.0, v) * 0.7);
        o = vec4(col * tint * m, m + (1.0 - m) * sm) * f.x;
        return;
    }
    if (f.w > 7.5) {
        vec2 l = turn(q, h.x);
        float d = min(max(abs(l.y) - f.z * 0.7, abs(l.x) - 1.0), length(l - vec2(1.0, 0.0)) - f.z * 1.7), m = smoothstep(px, -px, d);
        o = vec4(mix(vec3(0.62, 0.22, 0.24), vec3(0.80, 0.42, 0.40), smoothstep(0.0, -f.z, d)) * tint * m, m);
        return;
    }
    if (f.w > 5.5) {
        bool dark = f.w < 6.5;
        vec4 c = frog(turn(q, h.x), px + (dark ? 0.05 + 0.07 * f.z : 0.0));
        float a = 1.0 - f.y;
        if (dark) o = vec4(0.0, 0.01, 0.008, 1.0) * c.a * a * (0.50 - 0.15 * f.z);
        else o = vec4(mix(c.rgb, vec3(0.05, 0.18, 0.17), min(f.y * 1.6, 0.8)) * tint, 1.0) * c.a * a;
        return;
    }
    if (f.w > 4.5) {
        // foam: a ring that opens and breaks up, with drops flying out
        float t = min(f.x, 1.0), r = length(q), th = atan(q.y, q.x) + 3.1416, go = sqrt(t);
        float rag = sin(th * 5.0 + h.x) + sin(th * 9.0 - h.x * 3.0) * 0.7 + sin(th * 17.0 + h.x * 5.0) * 0.5;
        float m = 0.75 * smoothstep(0.16, 0.0, abs(r - 0.62 * go - 0.03 * rag)) * smoothstep(-1.2, 1.2, rag + 0.6 - 1.8 * t);
        for (int i = 0; i < 2; i++) {
            float n = i == 0 ? 17.0 : 11.0, id = floor(th / 6.2832 * n);
            float s = fract(sin(id * 12.9 + h.x * 7.0 + float(i) * 4.1) * 437.5);
            float a = (id + 0.3 + 0.4 * s) / n * 6.2832;
            float far = (i == 0 ? 1.05 : 0.72) * go * (0.65 + 0.4 * s), big = (0.016 + 0.040 * s * s) * (1.0 - 0.6 * t);
            m = max(m, smoothstep(big + px, big - px, length((r * vec2(cos(th - a), sin(th - a)) - vec2(far, 0.0)) * vec2(0.45 + 0.55 * t, 1.0))));
        }
        o = vec4(vec3(0.72, 0.88, 0.86) * tint, 1.0) * m * 0.75 * smoothstep(0.0, 0.10, t) * (1.0 - t) * (1.0 - t * 0.4);
        return;
    }
    if (f.w > 2.5) {
        bool dark = f.w > 3.5;
        vec4 c = dragonfly(turn(q, h.x), px + (dark ? 0.04 + 0.06 * f.x : 0.0));
        o = dark ? vec4(0.0, 0.01, 0.015, 1.0) * c.a * 0.38 : vec4(c.rgb * tint, c.a);
        return;
    }
    if (f.w > 0.5) {
        // loose petal or seed, with its own small shadow
        vec2 l = turn(q, h.x), ls = turn(q + sun.xy * 0.22, h.x);
        bool seed = f.w > 1.5;
        float d = seed ? length(l * vec2(0.9, 1.5)) - 0.85 : lens(l + vec2(0.95, 0.0), 1.9, 0.52);
        float sd = seed ? length(ls * vec2(0.9, 1.5)) - 0.85 : lens(ls + vec2(0.95, 0.0), 1.9, 0.52);
        col = seed ? mix(vec3(0.46, 0.33, 0.17), vec3(0.74, 0.60, 0.36), smoothstep(0.3, -0.6, l.y + 0.3 * l.x))
                   : mix(base, tip, l.x * 0.4 + 0.4) * (0.80 + 0.25 * smoothstep(-0.5, 0.5, l.y)) * (1.0 - 0.10 * smoothstep(0.06, 0.0, abs(l.y)));
        col = mix(col, vec3(0.50, 0.36, 0.20), f.y * 0.6);
        al = smoothstep(px, -px, d);
        o = vec4(col * tint * 0.95 * al, al + (1.0 - al) * smoothstep(0.25, -0.25, sd) * 0.40) * f.x;
        return;
    }
    float open = f.x, wilt = f.y, r = length(q), th = atan(q.y, q.x);
    float shade = smoothstep(1.15, 0.45, length(q + sun.xy * 0.28) / mix(0.42, 1.0, open)) * 0.50;
    // no petal or stamen reaches further out: only the shadow is there
    if (r > 1.1 + 2.0 * px) {
        o = vec4(0.0, 0.0, 0.0, shade);
        return;
    }
    for (int k = 0; k < 5; k++) {
        float fk = float(k), n = k < 2 ? 9.0 : k < 4 ? 8.0 : 6.0, st = 6.2832 / n;
        // inner rings stand up: short from above; a bud is all rings closed
        float len = mix(0.40 - 0.03 * fk, 1.0 - 0.165 * fk, smoothstep(0.12 * fk, 0.55 + 0.11 * fk, open));
        float wide = mix(0.17, 0.205 - 0.016 * fk, open) * (1.0 - 0.35 * wilt);
        float ph = h.x + fk * 2.39996, id = floor((th - ph) / st);
        for (int j = 0; j < 2; j++) {
            // the two petals this point can touch
            float i = id + float(j);
            float jit = fract(sin(mod(i, n) * 7.3 + fk * 3.1 + f.z * 80.0) * 91.7) - 0.5;
            float ca = ph + i * st + jit * 0.14;
            vec2 l = turn(q, ca), dir = vec2(cos(ca), sin(ca));
            float ln = len * (1.0 + jit * 0.12) * (1.0 - 0.12 * wilt * (1.0 + jit));
            float d = lens(l, ln, wide), t = clamp(l.x / ln, 0.0, 1.0), v = l.y / wide;
            float m = smoothstep(px, -px, d);
            // soft shadow on the petals below
            col *= 1.0 - 0.17 * smoothstep(0.10, -0.02, d) * (1.0 - m);
            vec3 c = mix(base, tip, smoothstep(0.25, 1.0, t) * 0.75);
            c = mix(c, vec3(0.93, 0.86, 0.50), smoothstep(0.35, 0.0, t) * 0.4);
            // cupped petal: lit on the side facing the light
            float cup = dot(vec2(-dir.y, dir.x), sun.xy) * -v;
            c *= 0.92 - dot(dir, sun.xy) * mix(0.10, 0.26, fk / 4.0) + 0.16 * cup + 0.05 * cos(v * 16.0) * t;
            c *= 0.80 + 0.20 * smoothstep(0.1, 0.6, t);
            col = mix(col, c, m);
            al = max(al, m);
        }
    }
    // stamens
    float fr = 0.19 + 0.035 * cos(th * 17.0) + 0.02 * cos(th * 29.0 + 1.0);
    vec3 gold = mix(vec3(0.80, 0.50, 0.10), vec3(1.0, 0.82, 0.30), 0.5 + 0.5 * cos(th * 17.0) * smoothstep(0.03, 0.12, r));
    gold *= 0.85 + 0.6 * dot(q, sun.xy) + 0.15 * smoothstep(0.09, 0.0, r);
    col = mix(col, gold, smoothstep(fr + 0.02, fr - 0.02 - px, r) * smoothstep(0.45, 0.9, open) * (1.0 - wilt * 0.5));
    // a closed bud shows green sepals
    vec3 sepal = mix(vec3(0.24, 0.38, 0.17), vec3(0.45, 0.30, 0.24), 0.5 + 0.5 * cos(th * 4.0));
    col = mix(col, sepal, (1.0 - smoothstep(0.05, 0.35, open)) * 0.55);
    col = mix(col, vec3(0.52, 0.40, 0.24), wilt * 0.55);
    o = vec4(col * tint * al, al + (1.0 - al) * shade);
}
