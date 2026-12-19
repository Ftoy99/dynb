// One state of the marble at time t: noise bent by noise (twice), coloured by where the
// bent point lands on a pastel map, with folds (soft ramp, sharp edge) and thin veins.
uniform vec2 size;
uniform float t;
out vec4 o;

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
const mat2 R = mat2(0.8, 0.6, -0.6, 0.8);
float fbm(vec2 p) {
    float v = 0.0, a = 0.55;
    for (int i = 0; i < 4; i++) { v += a * noise(p); p = R * p * 2.03 + 17.1; a *= 0.42; }
    return v;
}
vec3 sum; float wsum;
void dab(vec2 p, vec2 c, vec3 col) {
    vec2 d = p - c;
    float w = exp(-dot(d, d) * 11.0);
    sum += col * w; wsum += w;
}
vec3 pastel(vec2 p) {
    sum = vec3(0.0); wsum = 1e-5;
    dab(p, vec2(0.05, 0.60), vec3(0.22, 0.68, 0.80));
    dab(p, vec2(0.30, 0.95), vec3(0.33, 0.62, 0.84));
    dab(p, vec2(0.00, 1.00), vec3(0.62, 0.46, 0.78));
    dab(p, vec2(0.38, 0.62), vec3(0.58, 0.88, 0.88));
    dab(p, vec2(0.72, 0.95), vec3(0.55, 0.87, 0.80));
    dab(p, vec2(0.68, 0.66), vec3(0.95, 0.91, 0.70));
    dab(p, vec2(1.02, 0.72), vec3(0.98, 0.86, 0.62));
    dab(p, vec2(0.98, 0.42), vec3(0.98, 0.71, 0.50));
    dab(p, vec2(0.42, 0.32), vec3(0.94, 0.55, 0.60));
    dab(p, vec2(0.66, 0.22), vec3(0.97, 0.73, 0.80));
    dab(p, vec2(0.08, 0.22), vec3(0.72, 0.68, 0.84));
    dab(p, vec2(0.36, 0.00), vec3(0.58, 0.52, 0.86));
    dab(p, vec2(0.95, 0.05), vec3(0.83, 0.58, 0.80));
    return sum / wsum;
}
void main() {
    vec2 uv = gl_FragCoord.xy / size;
    vec2 p = uv * vec2(size.x / size.y, 1.0) * 1.5;
    float k = t * 0.011;
    vec2 q = vec2(fbm(p + vec2(k, 0.3 * k)), fbm(p + vec2(5.2, 1.3 - k)));
    vec2 r = vec2(fbm(p + 3.2 * q + vec2(1.7 - k, 9.2)), fbm(p + 3.2 * q + vec2(8.3, 2.8 + 0.8 * k)));
    float f = fbm(p * 0.7 + 3.0 * r);

    vec3 col = pastel(uv + (r - 0.5) * 1.05 + (q - 0.5) * 0.3);
    // folds: two layers of overlapping glassy sheets (bright crest, soft fade behind)
    for (int i = 0; i < 2; i++) {
        float s = i == 0 ? f * 8.0 + r.x * 3.0 : r.y * 7.0 - f * 5.0 + q.x * 4.0;
        float x = fract(s), e = fwidth(s);
        float sheet = 1.0 - mix(1.0, x, smoothstep(0.0, e * 1.5 + 0.015, x));
        float on = (i == 0 ? 1.0 : 0.7) * smoothstep(0.15, 0.6, hash(vec2(floor(s), 3.0 + float(i))));
        col = mix(col, pastel(uv.yx + (q - 0.5) * 1.2 + 0.3 * float(i)), 0.25 * on * sheet);
        col = mix(col, vec3(1.0, 0.99, 0.97), on * (0.16 * sheet + 0.40 * pow(sheet, 7.0)));
        col *= 1.0 - 0.10 * on * (1.0 - sheet) * smoothstep(0.6, 1.0, x);
    }
    // marbling: fine parallel lines that follow the flow, in bands
    float l = (f + 0.6 * r.y) * 46.0, le = fwidth(l);
    float band = smoothstep(0.46, 0.60, fbm(p * 1.3 + 2.0 * q + 4.0)) * (1.0 - smoothstep(0.35, 1.2, le));
    float w = 0.5 + 0.5 * sin(l + 2.0 * sin(l * 0.37));
    col = mix(col, pastel(uv + (r - 0.5) * 1.05 + 0.22), 0.45 * band * w);
    col *= 1.0 + band * (0.10 * w - 0.06);
    // coloured veins, thin core with a soft bleed
    float g = r.y * 7.0 + q.x * 4.0, v = abs(fract(g) - 0.5), ge = fwidth(g);
    float on = smoothstep(0.44, 0.60, q.x + 0.25 * (r.x - 0.5));
    vec3 ink = mix(vec3(0.84, 0.50, 0.38), vec3(0.42, 0.44, 0.80), smoothstep(0.40, 0.62, q.y + 0.5 * (0.5 - uv.x)));
    col = mix(col, ink, on * (0.26 * (1.0 - smoothstep(0.0, 0.018 + ge, v)) + 0.20 * (1.0 - smoothstep(0.0, 0.13, v))));
    // lift and saturate: pastel, not grey
    float y = dot(col, vec3(0.3, 0.59, 0.11));
    col = clamp(y + (col - y) * 1.35, 0.0, 1.0);
    col = 1.0 - pow(1.0 - col, vec3(1.22));
    // dither: no banding in 8 bits
    o = vec4(col + (hash(gl_FragCoord.xy) - 0.5) / 255.0, 1.0);
}
