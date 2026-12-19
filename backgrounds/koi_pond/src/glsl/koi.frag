uniform vec3 tint;
uniform sampler2D noise;
uniform vec3 sun;
in vec2 q;
in vec2 dir;
flat in vec4 f0;
flat in vec4 f1;
flat in float px;
out vec4 o;

// fan-shaped fin (cover, rays): root, angle away from the tail, length, half spread
vec2 fan(vec2 root, float ang, float len, float spread) {
    vec2 d = vec2(q.x, abs(q.y)) - root;
    float r = length(d), a = atan(d.y, d.x) - ang;
    float end = len * (1.0 - 0.30 * a * a / (spread * spread) - 0.16 * a / spread);
    float m = smoothstep(px, -px, r - end) * smoothstep(spread + px / (r + 0.01), spread - 0.12, abs(a));
    float ray = 0.86 + 0.14 * cos(a * 62.0 / (1.0 + spread));
    return vec2(m * mix(1.0, 0.5, r / len), mix(1.0, ray, smoothstep(0.15, 0.5, r / len)));
}

void main() {
    float u = q.x, y = q.y, ay = abs(y);
    int kind = int(f0.x + 0.5);
    vec2 sd = f0.yz;
    // outline of the body
    float b = 0.108 * pow(max(sin(3.1416 * pow(clamp(u / 0.84, 0.0, 1.0), 0.60)), 0.0), 0.72);
    b = max(b, 0.021 * smoothstep(0.4, 0.6, u));
    float body = smoothstep(px, -px, ay - b) * smoothstep(0.83, 0.79, u) * smoothstep(0.0, px, u);
    float yy = clamp(y / max(b, 1e-3), -1.0, 1.0);

    // colour pattern
    vec4 n = texture(noise, vec2(u * 0.40, y * 0.62) + sd);
    vec4 n2 = texture(noise, vec2(u * 0.46, y * 0.70) + sd.yx * 1.7 + 0.31);
    float e = 0.030 + px * 0.6, grain = (n.b - 0.5) * 0.05;
    float red = smoothstep(-e, e, n.r + grain - 0.50);
    float ink = smoothstep(-e, e, n2.g + grain - 0.80);
    float ends = smoothstep(0.045, 0.065, u + grain * 0.3) * smoothstep(0.755, 0.73, u + grain);
    const vec3 WHITE = vec3(0.95, 0.92, 0.86), RED = vec3(0.87, 0.23, 0.07), INK = vec3(0.075, 0.075, 0.09);
    vec3 col = mix(WHITE, RED, red * ends), fin = vec3(0.93, 0.92, 0.88);
    float net = 0.10, shine = 0.25, crown = 1.0 - abs(yy);
    if (kind == 1) col = mix(col, INK, ink * smoothstep(0.2, 0.26, u));
    else if (kind == 2) {
        col = mix(INK, RED, smoothstep(-e, e, n.r + grain - 0.52));
        col = mix(col, WHITE, smoothstep(-e, e, n2.r + grain - 0.66));
        fin = mix(INK, WHITE, 0.45);
    } else if (kind == 3) { col = mix(vec3(0.93, 0.64, 0.17), vec3(0.98, 0.78, 0.36), crown); fin = vec3(0.95, 0.78, 0.45); net = 0.20; shine = 0.5; }
    else if (kind == 4) { col = vec3(0.86, 0.89, 0.90); net = 0.16; shine = 0.55; }
    else if (kind == 5) {
        col = mix(vec3(0.30, 0.42, 0.54), vec3(0.66, 0.74, 0.78), smoothstep(0.24, 0.15, u));
        col = mix(col, vec3(0.80, 0.33, 0.14), smoothstep(0.62, 0.85, abs(yy) + (n.r - 0.5) * 0.3) * smoothstep(0.10, 0.2, u));
        net = -0.30;
    } else if (kind == 6) col = mix(WHITE, RED, smoothstep(0.047, 0.043 - px, length(vec2((u - 0.125) * 0.85, y)) + grain * 0.12));
    else if (kind == 7) { col = mix(vec3(0.50, 0.33, 0.15), vec3(0.64, 0.45, 0.22), crown); fin = vec3(0.60, 0.42, 0.22); net = 0.22; }
    else if (kind == 8) { col = mix(vec3(0.90, 0.36, 0.08), vec3(0.96, 0.50, 0.14), crown); fin = vec3(0.96, 0.55, 0.25); net = 0.14; }

    // scales: staggered rows, gone on the head and when too small to see
    vec2 g = vec2(u * 44.0, asin(yy) * 4.6 * sqrt(b / 0.108));
    g.y += 0.5 * mod(floor(g.x), 2.0);
    vec2 cell = vec2(fract(g.x), fract(g.y) - 0.5);
    float scale = smoothstep(0.25, 1.0, length(vec2(cell.x * 0.85, cell.y * 1.5)));
    scale *= smoothstep(0.010, 0.0045, px) * smoothstep(0.21, 0.27, u) * smoothstep(0.78, 0.7, u);
    col *= 1.0 - net * scale;

    // round body under the sun
    vec2 side = vec2(-dir.y, dir.x);
    vec3 nrm = normalize(vec3(side * yy * (0.70 + 0.55 * yy * yy) - dir * smoothstep(0.16, 0.0, u) * -0.8, 1.0 - 0.45 * yy * yy));
    nrm.xy += (n.b - 0.5) * 0.10;
    float lit = max(dot(nrm, sun), 0.0);
    col *= (0.40 + 0.72 * lit) * (1.0 - 0.28 * smoothstep(0.72, 1.0, abs(yy)));
    float gloss = pow(max(dot(normalize(nrm), normalize(sun + vec3(0.0, 0.0, 1.0))), 0.0), 26.0);
    col += gloss * shine * (0.75 + 0.5 * scale);
    // head: gill covers, nostrils, eyes
    float gill = abs(length(vec2(u - 0.085, y * 0.92)) - 0.118);
    col *= 1.0 - 0.22 * smoothstep(0.008 + px, 0.0, gill) * smoothstep(0.15, 0.19, u) * smoothstep(0.02, 0.05, ay);
    col *= 1.0 - 0.35 * smoothstep(0.005 + px, 0.002, length(vec2(u - 0.035, ay - 0.020)));
    float eye = length(vec2((u - 0.078) * 0.85, ay - b * 0.86));
    col = mix(col, vec3(0.03, 0.035, 0.04), smoothstep(0.0125 + px, 0.0095, eye));
    // folded back fin along the spine
    float ridge = abs(y - 0.012 * sin(f1.w) * smoothstep(0.32, 0.62, u));
    ridge = smoothstep(0.0075 + px, 0.002, ridge) * smoothstep(0.31, 0.36, u) * smoothstep(0.66, 0.60, u);
    col = mix(col, fin * (0.62 + 0.3 * lit), ridge * 0.55);

    // fins, see-through
    float open = y > 0.0 ? f1.z : f1.y;
    vec2 pec = fan(vec2(0.225, 0.070), open, 0.155, 0.50);
    vec2 pel = fan(vec2(0.490, 0.066), 0.28 + 0.25 * open, 0.085, 0.42);
    float t = clamp((u - 0.765) / 0.235, 0.0, 1.0);
    float half_w = mix(0.018, 0.088, pow(t, 0.85));
    float ty = (y + 0.02 * t * t * sin(f1.w)) / half_w;
    float tail = smoothstep(1.0 + px / half_w, 1.0 - px / half_w, abs(ty)) * smoothstep(0.0, 0.04, t);
    tail *= smoothstep(px * 4.0 + 0.03, 0.0, t - (0.66 + 0.33 * pow(abs(ty), 1.3)));
    float rays = mix(1.0, 0.74 + 0.26 * cos(ty * 21.0), smoothstep(0.05, 0.4, t));
    float fa = max(max(pec.x * 0.80, pel.x * 0.7), tail * mix(0.95, 0.50, t));
    vec3 fc = fin * (t > 0.0 ? rays : pec.x > pel.x ? pec.y : pel.y) * (0.62 + 0.28 * sun.z);
    // the back's colour runs into the tail root
    fc = mix(fc, col, smoothstep(0.30, 0.0, t) * step(0.001, t));

    float al = body + fa * (1.0 - body);
    col = (col * body + fc * fa * (1.0 - body)) / max(al, 1e-3);
    // water above it
    float z = max(f1.x, 0.0);
    col = mix(col, vec3(0.040, 0.185, 0.195), min(0.06 + 0.62 * z, 1.0)) * vec3(1.0 - 0.10 * z, 1.0, 1.0);
    o = vec4(col * tint, 1.0) * al * (1.0 - 0.18 * z) * smoothstep(1.5, 1.0, z);
}
