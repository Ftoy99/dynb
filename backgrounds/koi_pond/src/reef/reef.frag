// the still reef, baked once: every coral is made of pieces painted from low to high.
// colour passes write rgb (premultiplied), the sway pass writes only alpha.
precision highp int;
uniform float pixel; // size of a texture pixel in units
in vec2 q;
flat in vec4 fb, fc, fd;
flat in vec3 ax;
out vec4 o;

uvec2 pcg(uvec2 v) {
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u; v.y += v.x * 1664525u;
    v ^= v >> 16u;
    v.x += v.y * 1664525u; v.y += v.x * 1664525u;
    return v ^ (v >> 16u);
}
vec2 hash(vec2 i) { return vec2(pcg(uvec2(ivec2(floor(i)) + 8192)) & 0xffffu) / 65535.0; }
float vnoise(vec2 p) {
    vec2 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i).x, hash(i + vec2(1, 0)).x, f.x), mix(hash(i + vec2(0, 1)).x, hash(i + vec2(1, 1)).x, f.x), f.y);
}
float fbm(vec2 p) { return vnoise(p) * 0.5 + vnoise(p * 2.1 + 7.3) * 0.28 + vnoise(p * 4.3 + 3.1) * 0.15 + vnoise(p * 8.9) * 0.07; }
// distance to the edge between cells
float net(vec2 p) {
    vec2 c = floor(p);
    float a = 9.0, b = 9.0;
    for (int j = -1; j <= 1; j++)
        for (int i = -1; i <= 1; i++) {
            vec2 n = c + vec2(i, j), d = n + 0.15 + 0.7 * hash(n) - p;
            float l = length(d);
            if (l < a) { b = a; a = l; } else b = min(b, l);
        }
    return b - a;
}

void main() {
    float kind = fb.z, seed = fb.w, R = fb.x, up = fc.w;
    vec3 A = fc.rgb, B = fd.rgb, col = A, n = vec3(0.0, 0.0, 1.0);
    vec2 v = q / R;
    float s = length(v), th = atan(v.y, v.x), px = pixel / R, cover = 1.0, shine = 0.10, ao = 1.0;
    vec3 L = normalize(vec3(-0.50, -0.60, 0.74));
    L = vec3(dot(L.xy, ax.xy), dot(L.xy, vec2(-ax.y, ax.x)), L.z);

    if (kind < 0.5) { // shadow
        float t = clamp(q.x / ax.z, 0.0, 1.0);
        float m = smoothstep(fd.x, -fd.x, length(q - vec2(t * ax.z, 0.0)) - mix(fb.x, fb.y, t));
        o = vec4(0.0, 0.016, 0.024, 1.0) * m * up;
        return;
    }
    if (kind > 8.5) { // how far the current moves it
        float m = kind < 9.5 ? smoothstep(1.25, 0.78, s) * mix(0.35, 1.0, smoothstep(0.0, 0.7, s))
                             : smoothstep(0.1, 0.85, s) * smoothstep(1.28, 1.02, s) * smoothstep(1.6, 1.0, abs(th));
        o = vec4(0.0, 0.0, 0.0, m * up);
        return;
    }
    if (kind < 2.5) { // round branch: knobbly coral or smooth tentacle
        float t = clamp(q.x / ax.z, 0.0, 1.0), r = mix(fb.x, fb.y, t);
        float a0 = floor(fd.w) / 64.0, along = mix(a0, fract(fd.w) * 1.01, t);
        vec2 d = vec2(q.x - t * ax.z, q.y) / r;
        if (kind < 1.5) d *= 1.0 + 0.13 * (vnoise(q / (r * 0.42) + seed * 91.0) - 0.4);
        float e = length(d);
        cover = smoothstep(1.0 + pixel * 0.7 / r, 1.0 - pixel * 0.7 / r, e);
        n = vec3(d, sqrt(max(1.0 - e * e, 0.02)));
        col = mix(A, B, smoothstep(0.62, 1.0, along) * 0.85);
        if (kind < 1.5) { // little cups in staggered rows
            vec2 w = vec2(q.x / max(r * 0.52, 2.6), asin(clamp(d.y, -1.0, 1.0)) * r / max(r * 0.52, 2.6));
            w.y += 0.5 * mod(floor(w.x), 2.0) + seed * 5.0;
            vec2 f = fract(w) - 0.5;
            float cup = smoothstep(0.42, 0.12, length(f));
            col = mix(col * 0.86, mix(col, B, 0.25) * 1.12, cup);
            n.xy += f * cup * 1.1;
        } else {
            col *= 0.86 + 0.2 * smoothstep(0.5, 0.0, abs(fract(q.x / 5.0) - 0.5));
            shine = 0.22;
        }
        ao = mix(0.50, 1.0, smoothstep(0.0, 0.55, along)) * mix(0.62, 1.0, smoothstep(1.0, 0.6, e));
    } else if (kind < 3.5) { // brain coral: a dome with winding grooves
        s *= 1.0 + 0.08 * sin(th * 3.0 + seed * 40.0) + 0.05 * sin(th * 5.0 + seed * 70.0);
        cover = smoothstep(1.0 + px * 0.7, 1.0 - px * 0.7, s);
        float z = sqrt(max(1.0 - s * s, 0.0)), k = R / 2.7, g = 0.0;
        vec2 w = v * (1.0 + 0.40 * s * s), dg = vec2(0.0);
        for (int i = 0; i < 11; i++) {
            vec2 h = hash(vec2(float(i), seed * 997.0));
            float a = (float(i) + h.x) * 0.571, K = k * (0.85 + 0.3 * h.y), ph = h.y * 43.0 + dot(w, vec2(cos(a), sin(a))) * K;
            g += cos(ph);
            dg -= vec2(cos(a), sin(a)) * sin(ph);
        }
        g *= 0.42; dg *= 0.42;
        float gr = exp(-g * g * 4.0);
        n = normalize(vec3(v * 0.95 + dg * g * gr * 1.5, z * 0.8 + 0.35));
        col = mix(A * (0.88 + 0.25 * fbm(v * 5.0 + seed * 50.0)), B * 0.75, gr * 0.75);
        ao = mix(0.45, 1.0, smoothstep(0.0, 0.5, z));
    } else if (kind < 4.5) { // tube sponge, looking into the tube
        s *= 1.0 + 0.05 * sin(th * 2.0 + seed * 30.0) + 0.025 * sin(th * 7.0 + seed * 11.0);
        cover = smoothstep(1.0 + px * 0.7, 1.0 - px * 0.7, s);
        vec2 u = v / max(s, 1e-3);
        float ring = clamp((s - 0.70) / 0.30, -1.0, 1.0);
        n = vec3(u * ring, sqrt(1.0 - ring * ring * 0.96));
        float pore = vnoise(q / 2.4 + seed * 70.0);
        col = mix(A, B, 0.55 * smoothstep(0.9, 0.62, s)) * (0.76 + 0.36 * pore);
        n.xy += (pore - 0.5) * 0.5;
        ao = mix(0.55, 1.0, smoothstep(1.0, 0.82, s));
        float hole = smoothstep(0.50, 0.38, s);
        col = mix(col, A * (0.10 + 0.34 * smoothstep(0.15, 0.6, s) * (0.5 - 0.5 * dot(u, normalize(L.xy)))), hole);
        n = mix(n, vec3(0.0, 0.0, 1.0), hole);
    } else if (kind < 5.5) { // ruffled plate
        float lobe = 0.90 + 0.07 * sin(th * 5.0 + seed * 40.0) + 0.04 * sin(th * 9.0 + seed * 90.0) + 0.02 * sin(th * 17.0 + seed * 20.0);
        s /= lobe;
        cover = smoothstep(1.0 + px * 0.7, 1.0 - px * 0.7, s);
        float f = fbm(v * 4.0 + seed * 60.0), rib = sin(th * floor(R * 0.55)), ring = sin(s * R / 5.0 + f * 5.0);
        vec2 u = v / max(s, 1e-3);
        n = normalize(vec3(-u * 0.42 * s + u * ring * 0.20 + vec2(-u.y, u.x) * rib * 0.26 * smoothstep(0.2, 0.5, s), 1.0));
        col = mix(A * (0.66 + 0.5 * f), B, smoothstep(0.80, 0.97, s) * 0.9) * (0.92 + 0.10 * ring);
        ao = mix(0.6, 1.0, smoothstep(0.0, 0.6, s));
    } else if (kind < 6.5) { // old rock with crusts growing on it
        vec2 e = vec2(0.02, 0.0), w = v * 2.6 + seed * 50.0;
        s *= 0.82 + 0.42 * fbm(vec2(cos(th), sin(th)) * 1.5 + seed * 80.0);
        cover = smoothstep(1.0, 0.90, s);
        float f = fbm(w);
        vec2 g = vec2(fbm(w + e.xy) - f, fbm(w + e.yx) - f) / e.x;
        n = normalize(vec3(v * 0.75 - g * 0.55, 0.75));
        col = mix(vec3(0.34, 0.33, 0.29), vec3(0.50, 0.46, 0.38), fbm(w * 4.0)) * (0.5 + 0.75 * f);
        col = mix(col, A * (0.7 + 0.5 * vnoise(q / 2.2)), smoothstep(0.50, 0.58, fbm(w * 1.3 + 20.0)) * 0.8);
        col = mix(col, B * (0.7 + 0.5 * vnoise(q / 1.8)), smoothstep(0.56, 0.62, fbm(w * 1.7 + 41.0)) * 0.8);
        ao = smoothstep(1.15, 0.45, s) * 0.5 + 0.5;
        shine = 0.0;
    } else if (kind < 7.5) { // button polyp
        float k = floor(14.0 + seed * 8.0), f = 0.5 + 0.5 * cos(th * k);
        cover = smoothstep(1.0 + px, 1.0 - px, s / (0.86 + 0.14 * f));
        n = normalize(vec3(v * (s - 0.45) * 1.6 + vec2(-v.y, v.x) * sin(th * k) * 0.35, 0.9));
        col = mix(B, A, smoothstep(0.30, 0.52, s)) * (0.74 + 0.34 * f * smoothstep(0.3, 0.8, s));
        col *= 1.0 - 0.55 * smoothstep(0.15, 0.05, s);
    } else { // lace of a sea fan, growing from the middle of the box along +x
        float edge = 0.86 + 0.12 * vnoise(vec2(th * 5.0, seed * 60.0)) + 0.05 * vnoise(vec2(th * 17.0, seed * 30.0));
        float in_ = smoothstep(edge, edge - 0.03, s) * smoothstep(1.12, 1.05, abs(th) + 0.16 * vnoise(vec2(s * 9.0, seed * 77.0)));
        vec2 w = vec2(s * R, th * R * 0.62) / 5.0;
        w += 0.5 * vec2(vnoise(w * 0.7), vnoise(w * 0.7 + 9.0));
        float m = net(w * vec2(0.72, 1.0) + seed * 40.0);
        float line = smoothstep(0.20 + pixel * 0.10, 0.06, m);
        float fold = sin(th * 8.0 + s * 2.5 + seed * 20.0);
        n = normalize(vec3(0.15, fold * 0.45, 1.0));
        col = mix(A, B, smoothstep(0.35, 1.0, s)) * (0.80 + 0.25 * line);
        cover = in_ * mix(0.22, 0.94, line);
        ao = mix(0.6, 1.0, smoothstep(0.0, 0.5, s));
    }
    n = normalize(n);
    float lit = max(dot(n, L), 0.0);
    col *= ao * (vec3(0.25, 0.31, 0.34) + vec3(0.98, 0.93, 0.84) * lit);
    col += shine * pow(max(dot(n, normalize(L + vec3(0.0, 0.0, 1.0))), 0.0), 26.0);
    // looking down through the pond: the higher, the clearer
    col = mix(col * vec3(0.84, 0.97, 0.95), vec3(0.045, 0.185, 0.205), mix(0.40, 0.10, up));
    o = vec4(col, 1.0) * cover;
}
