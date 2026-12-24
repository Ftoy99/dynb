// underpainting of what the battle left in the water: 2 x 3 cells of 640 x 400; a cell is
// 1.6 x 1 units with the waterline at 0.72. A few flat tones, light from the right
out vec4 o;
const vec3 CHAR = vec3(0.19, 0.115, 0.115), WET = vec3(0.21, 0.11, 0.13), WOOD = vec3(0.42, 0.23, 0.16), LIT = vec3(0.70, 0.42, 0.24), RIM = vec3(1.0, 0.70, 0.36);
vec4 c = vec4(0);
void put(vec3 k, float d) { c = mix(c, vec4(k, 1.0), 1.0 - smoothstep(-0.003, 0.003, d)); }
float seg(vec2 p, vec2 a, vec2 b) { vec2 q = p - a, d = b - a; return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0)); }
// a beam: dark below, a warm rim on its upper right side, burnt towards b
void beam(vec2 p, vec2 a, vec2 b, float r, float burnt) {
    vec2 d = b - a;
    float u = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0);
    float n = N(p * 0.7).g - 0.5;
    r *= 1.0 - smoothstep(0.90, 1.0, u + n * 0.3) * burnt;
    vec3 k = mix(WOOD, CHAR, smoothstep(0.45, 0.85, u + n) * burnt);
    put(k * 0.6, seg(p, a, b) - r);
    put(k, seg(p + vec2(-0.2, 0.25) * r, a, b) - r * 0.72);
    put(mix(RIM, k * 1.8, burnt * smoothstep(0.5, 0.9, u)), seg(p + vec2(-0.55, 0.6) * r, a, b) - r * 0.20);
}
void shield(vec2 p, vec2 m, vec2 r, vec3 dye) {
    float d = length((p - m) / r) - 1.0, side = (p.x - m.x) / r.x - (p.y - m.y) / r.y;
    put(WET, (length((p - m - vec2(-0.02, 0.05)) / r) - 1.0) * r.y);
    put(side > 0.2 ? RIM : WOOD, d * r.y);
    put(side > 0.5 ? dye * 1.25 + 0.06 : side > -0.6 ? dye : dye * 0.55, (d + 0.17) * r.y);
    put(CHAR, max(length((p - m) / r - vec2(-0.62, 0.25)) - 0.20 - N(p * 2.0).g * 0.3, d) * r.y); // burnt side
    put(RIM, (length((p - m) / r) - 0.20) * r.y);
}
void main() {
    vec2 at = gl_FragCoord.xy / vec2(640.0, 400.0);
    int id = int(floor(at.x)) + 2 * int(floor(at.y));
    vec2 p = vec2(fract(at.x) * 1.6, fract(at.y));
    float n = N(p * 0.8 + float(id) * 0.21).g - 0.5;
    if (id == 0) { // a bow, torn off and burnt at the break
        float sheer = 0.55 - 0.32 * pow(clamp((0.66 - p.x) / 0.42, 0.0, 1.0), 2.0) + 0.06 * p.x;
        for (float i = 0.0; i < 5.0; i++) { // ribs, bare where the planks are gone
            float x = 0.80 + i * 0.125, h = 0.44 + i * 0.045 - 0.06 * hash(i + 3.0);
            beam(p, vec2(x - 0.05, 0.80), vec2(x + 0.02, h + 0.14), 0.022, 0.6);
            beam(p, vec2(x + 0.02, h + 0.14), vec2(x + 0.085, h - 0.05), 0.019, 1.0);
        }
        beam(p, vec2(0.60, 0.66), vec2(1.34, 0.70), 0.026, 1.0);
        float row = floor((p.y - sheer) / 0.062);
        float tear = 0.86 + 0.26 * (hash(row + 5.0) - 0.4) + n * 0.12;
        float stem = 0.20 + (p.y - 0.25) * 0.26;
        float d = max(max(sheer - p.y, stem - p.x), p.x - tear);
        float k = fract((p.y - sheer) / 0.062);
        vec3 w = row < 1.0 ? LIT : row < 3.0 ? WOOD : WET;
        w = hash(row * 3.0 + floor(p.x * 3.1 + hash(row) * 2.0)) > 0.66 ? w * 1.22 : w;
        w = mix(w, w * 0.45, smoothstep(0.80, 0.92, k));
        w = mix(w, CHAR, smoothstep(0.62, 0.80, p.x + n * 0.5 + 0.05 * hash(row)));
        put(w, d);
        put(vec3(0.62, 0.14, 0.12), max(abs(p.y - sheer - 0.135 - n * 0.02) - 0.016, max(d, p.x - 0.66))); // painted stripe
        put(mix(RIM, CHAR, smoothstep(0.55, 0.75, p.x + n * 0.4)), max(abs(p.y - sheer) - 0.013, max(stem - p.x, p.x - tear)));
        beam(p, vec2(0.33, 0.74), vec2(0.205, 0.27), 0.040, 0.0);
        beam(p, vec2(0.205, 0.27), vec2(0.27, 0.09), 0.032, 0.9);
        for (float i = 0.0; i < 3.0; i++) put(RIM * 0.85, max(abs(p.y - 0.34 - i * 0.10 + (p.x - 0.25) * 0.3) - 0.009, seg(p, vec2(0.33, 0.74), vec2(0.205, 0.27)) - 0.044));
        float em = N(p * 1.9 + 0.3).g;
        if (d < 0.0 && d > -0.016 && p.x > tear - 0.03 && em > 0.50) c.rgb = vec3(0.78, 0.38, 0.17);
    } else if (id == 1) { // a mast, snapped, with what is left of its sail
        float top = 0.60 - 0.09 * sin((p.x - 0.35) * 4.2) + n * 0.10;
        float edge = 1.18 + n * 0.5;
        float d = max(max(top - p.y, 0.40 + n * 0.3 - p.x), p.x - edge);
        float fold = sin(p.x * 21.0 + p.y * 9.0 + n * 7.0);
        vec3 s = fold > 0.35 ? vec3(0.93, 0.80, 0.62) : fold > -0.4 ? vec3(0.72, 0.57, 0.50) : vec3(0.42, 0.32, 0.40);
        if (abs(p.x - 0.72 - n * 0.1) < 0.075) s *= vec3(0.95, 0.35, 0.28);
        s = mix(s, CHAR, 1.0 - smoothstep(0.015, 0.07, -d + n * 0.08));
        put(s, max(d, -(length((p - vec2(0.98, 0.64)) * vec2(1.0, 1.4)) - 0.045 - n * 0.05)));
        beam(p, vec2(0.10, 0.70), vec2(1.46, 0.61), 0.024, 1.0);
        beam(p, vec2(0.52, 0.72), vec2(0.40, 0.45), 0.014, 0.8);
    } else if (id == 2) { // planks
        beam(p, vec2(0.22, 0.70), vec2(1.10, 0.62), 0.045, 0.9);
        beam(p, vec2(0.55, 0.72), vec2(1.38, 0.71), 0.040, 0.6);
        beam(p, vec2(0.45, 0.74), vec2(0.74, 0.42), 0.034, 1.0);
    } else if (id == 3) {
        shield(p, vec2(0.80, 0.62), vec2(0.42, 0.20), vec3(0.76, 0.17, 0.13));
    } else if (id == 4) {
        shield(p, vec2(0.80, 0.62), vec2(0.40, 0.18), vec3(0.10, 0.42, 0.48));
    } else { // half an oar
        beam(p, vec2(0.62, 0.70), vec2(1.42, 0.58), 0.022, 1.0);
        put(WOOD, (length((p - vec2(0.45, 0.72)) * vec2(1.0, 3.2) + vec2(0.0, (p.x - 0.45) * 0.45)) - 0.23) / 3.2);
        put(LIT, (length((p - vec2(0.47, 0.705)) * vec2(1.0, 3.2) + vec2(0.0, (p.x - 0.45) * 0.45)) - 0.17) / 3.2);
    }
    // the sea takes what lies below the line, a little foam where it breaks
    float line = 0.72 + 0.014 * sin(p.x * 17.0 + float(id)) + n * 0.03;
    if (p.y > line) c = vec4(0);
    else if (p.y > line - 0.024 * smoothstep(-0.10, 0.25, N(vec2(p.x * 1.4, float(id) * 0.3)).g - 0.42) && c.a > 0.5) c = vec4(0.72, 0.85, 0.80, 1.0);
    o = c;
}
