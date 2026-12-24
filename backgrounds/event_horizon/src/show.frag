uniform sampler2D hitTex;
uniform sampler2D lensTex;
uniform sampler2D noise;
uniform sampler2D raysTex, skyTex, riverTex; // half size
uniform sampler2D planetTex;
uniform vec2 size;
uniform float t;
uniform float roll;
out vec4 frag;

const float FLOW = 48.0; // one flow phase, divides WRAP

vec4 tex(vec2 uv, vec2 dx, vec2 dy) { return textureGrad(noise, uv, dx, dy); }

// streaks of the disk at (log r, phi), flowing: two phases half a period apart, cross-faded
vec4 disk(float lr, float phi, vec2 dpx, vec2 dpy) {
    float r = exp(lr);
    float omega = 2.6 * pow(r, -1.5);
    float base = TAU * t * 320.0 / WRAP; // rigid turn, 45 s
    // coordinates: along the orbit (whole tiles per turn) and across it
    vec2 gx = vec2(dpx.y / TAU, dpx.x * 1.3);
    vec2 gy = vec2(dpy.y / TAU, dpy.x * 1.3);
    vec4 sum = vec4(0.0);
    float w2 = 0.0;
    for (int i = 0; i < 2; i++) {
        float c = t / FLOW + 0.5 * float(i);
        float f = fract(c);
        float cyc = mod(floor(c), WRAP / FLOW);
        float w = 1.0 - abs(2.0 * f - 1.0);
        float a = phi + base + omega * (f - 0.5) * FLOW;
        vec2 uv = vec2(a / TAU, lr * 1.3) + fract(vec2(0.618, 0.414) * cyc + 0.37 * float(i));
        // twist into long spiral arcs and warp a little so they are not perfect circles
        float warp = textureLod(noise, uv * vec2(1.0, 0.25), 3.0).a - 0.5;
        uv.y += warp * 0.018;
        vec4 s = tex(uv, gx, gy);
        s.g = tex(uv * vec2(1.0, 3.3) + 0.21, gx * vec2(1.0, 3.3), gy * vec2(1.0, 3.3)).g;
        sum += (s - 0.5) * w;
        w2 += w * w;
    }
    return sum / sqrt(w2) + 0.5;
}

// billowing dust, level with the disk, drifting sideways: x density, y fine detail
vec2 billow(vec2 u) {
    float flow = t * 80.0 / WRAP; // tiles
    vec2 nu = vec2(u.x * 0.45 - flow, u.y * 2.6);
    float l = log2(512.0 / unit(size)); // mip level of one tile per screen height
    vec2 w = vec2(textureLod(noise, nu * 0.8, 3.0).a, textureLod(noise, nu * 0.8 + 0.37, 3.0).g) - 0.5;
    float big = textureLod(noise, nu * vec2(1.0, 0.9) + w * 0.14, 1.0).b;
    float mid = textureLod(noise, nu * vec2(1.6, 2.0) - vec2(flow, 0.0) + w * 0.2, l + 2.0).r;
    float small = textureLod(noise, nu * vec2(3.0, 4.5) - vec2(flow * 3.0, 0.0) + w * 0.3, l + 3.2).g;
    return vec2(big * 0.68 + mid * 0.27 + small * 0.05, mid * 0.75 + small * 0.25);
}

// colour (premultiplied) and cover of one disk crossing
vec4 crossing(float lr, float phi, vec2 u, float below, vec3 dust, vec2 cl) {
    if (lr < -5.0) return vec4(0.0);
    float c = cos(phi), s = sin(phi);
    // derivatives of (log r, phi), safe across +-pi
    vec2 dpx = vec2(dFdx(lr), c * dFdx(s) - s * dFdx(c));
    vec2 dpy = vec2(dFdy(lr), c * dFdy(s) - s * dFdy(c));
    dpx = clamp(dpx, -0.05, 0.05);
    dpy = clamp(dpy, -0.05, 0.05);
    float r = exp(lr);
    float near = smoothstep(0.05, 0.55, s); // the side in front of the hole
    float inner = smoothstep(2.6, mix(4.0, 6.0, near), r + near * (cl.x - 0.5) * 3.5); // ragged where it is dust
    // nothing to show: inside the disk's inner edge, or past where its wispiest edge can reach
    if (inner <= 0.0 || r - 7.0 >= max(mix(28.0, 12.0, below), 22.0)) return vec4(0.0);
    vec4 n = disk(lr, phi, dpx, dpy);
    float cloud = n.b;
    float rag = r + (cloud - 0.5) * 9.0 + (n.a - 0.5) * 5.0; // wispy outer edge
    float outer = mix(1.0 - smoothstep(mix(9.0, 5.0, below), mix(28.0, 12.0, below), rag), 1.0 - smoothstep(7.0, 22.0, rag), near);
    float body = inner * outer;
    // near side: not streaks but the dust itself
    float thick = body * smoothstep(0.05, 0.65, cl.x + 0.30 * (1.0 - smoothstep(3.0, 12.0, r)));
    if (near >= 1.0 || body <= 0.0) return vec4(dust * thick, thick);
    float fine = n.g;
    float streak = smoothstep(0.2, 0.85, n.r * 0.6 + fine * 0.4);

    vec3 col = mix(vec3(1.00, 1.08, 1.06), vec3(0.30, 0.90, 0.92), smoothstep(3.1, 4.8, r));
    col = mix(col, vec3(0.05, 0.42, 0.62), smoothstep(4.6, 7.5, r));
    col = mix(col, vec3(0.06, 0.20, 0.62), smoothstep(7.5, 12.0, r));
    col = mix(col, vec3(0.08, 0.11, 0.38), smoothstep(12.0, 22.0, r));
    // the underside, seen below: paler and greener
    vec3 sea = mix(vec3(0.72, 0.98, 0.92), vec3(0.12, 0.48, 0.55), smoothstep(3.4, 7.0, r));
    sea = mix(sea, vec3(0.07, 0.16, 0.40), smoothstep(7.0, 13.0, r));
    col = mix(col, sea * mix(1.0, 0.8, smoothstep(0.0, 0.6, -c)), below * 0.85);
    // a thin thread of ember gold on the side turning away
    float gold = smoothstep(0.15, 0.9, c) * exp(-pow((r - 6.6 - (cloud - 0.5) * 3.0) / 1.1, 2.0));
    col = mix(col, vec3(1.25, 0.66, 0.20), gold * 0.9);

    float bright = 1.7 * exp(-(r - 3.0) * 0.6) + 0.80 * exp(-(r - 3.0) * 0.055);
    // glowing gas between the threads, clumped along the orbit
    float gas = 0.62 + 0.9 * smoothstep(0.25, 0.8, cloud);
    bright *= gas * (0.55 + 0.95 * streak * streak) + 0.9 * smoothstep(0.64, 0.92, fine) * gas;
    bright *= 1.0 - 0.3 * c; // the side turning towards us (left)
    bright *= mix(1.0, (0.04 + 1.1 * smoothstep(0.25, 0.8, n.a)) * (0.8 + 0.3 * c), below * 0.9); // gassy, faint underside
    bright *= 1.0 + 2.0 * gold * streak;
    // bright knots running round, each swelling and fading
    for (int k = r < 7.5 ? 0 : 4; k < 4; k++) { // none reaches further out
        float f = float(k);
        float kr = 3.5 + 0.9 * f;
        float turns = k == 0 ? 900.0 : k == 1 ? 640.0 : k == 2 ? 480.0 : 360.0;
        float da = mod(phi + TAU * t * turns / WRAP + f * 1.9, TAU) - 3.14159;
        float tail = da > 0.0 ? 0.9 : 0.18; // comet shaped
        float life = 0.5 - 0.5 * cos(TAU * t * (300.0 - 40.0 * f) / WRAP + f * 2.2);
        float dr = (r - kr) / (0.16 + 0.05 * f);
        bright += 2.2 * life * exp(-da * da / (tail * tail) - dr * dr) * (0.4 + streak);
    }
    // light echo of the fallen star, running outwards
    float since = event_time(t) - IMPACT;
    if (since > 0.0 && since < 22.0) {
        float e = (r - 3.0 - since * 1.25) / (0.5 + since * 0.05);
        // never on the near side around the hole: that would light it up and draw its rim
        float front = smoothstep(-0.1, 0.3, sin(phi)) * (1.0 - smoothstep(SHADOW * 1.3, SHADOW * 2.6, length(u)));
        bright += (1.0 - front) * 2.4 * exp(-e * e) * (1.0 - since / 22.0) * smoothstep(0.0, 1.5, since);
    }
    float cover = body * clamp(0.75 + 0.35 * streak, 0.0, 1.0);
    cover *= 1.0 - 0.55 * below * smoothstep(3.5, 9.0, r);

    vec3 rgb = mix(col * bright, dust, near);
    cover = mix(cover, thick, near);
    return vec4(rgb * cover, cover);
}

float hash(vec2 p) {
    p = fract(p * vec2(0.3183099, 0.3678794)) + 0.1;
    p *= 17.0;
    return fract(p.x * p.y * (p.x + p.y));
}

// faint stars on a grid that repeats after 64 cells and drifts whole repeats per WRAP
vec3 stars(vec2 p, float px) {
    vec3 sum = vec3(0.0);
    for (int k = 0; k < 2; k++) {
        float cell = k == 0 ? 0.055 : 0.021;
        vec2 g = p / cell + vec2(t * 64.0 * (k == 0 ? 3.0 : 4.0) / WRAP, 0.0);
        vec2 id = mod(floor(g), 64.0) + 7.0 * float(k);
        float h = hash(id);
        if (h < 0.74) continue;
        vec2 at = 0.2 + 0.6 * vec2(hash(id + 19.0), hash(id + 47.0));
        float d = length(fract(g) - at) * cell / px;
        float m = (h - 0.74) / 0.26;
        m *= m;
        float rad = k == 0 ? 0.7 + 1.5 * m * m : 0.6;
        if (d > 4.0 * rad) continue;
        float tw = 0.85 + 0.15 * sin(t * TAU * floor(600.0 + 2000.0 * h) / WRAP + h * 40.0);
        sum += mix(vec3(0.65, 0.75, 1.0), vec3(1.0, 0.88, 0.8), hash(id + 3.0))
             * exp(-d * d / (rad * rad)) * (k == 0 ? 0.18 + 0.9 * m * m : 0.10 + 0.18 * m) * tw;
    }
    return sum;
}

// one layer of the rendered planet (0 body, 1 and 2 lifting plates), premultiplied
vec4 layer(float i, vec2 d) {
    if (abs(d.x) >= 0.5 || abs(d.y) >= 0.5) return vec4(0.0);
    return textureLod(planetTex, vec2((i + 0.5 + d.x) / 3.0, 0.5 - d.y), log2(640.0 / (PR * 3.0 * unit(size))) * 0.5);
}

vec2 turn(vec2 v, float a) { return mat2(cos(a), sin(a), -sin(a), cos(a)) * v; }

vec4 planet(vec2 q) {
    vec2 d = (q - PLANET) / (PR * 3.0); // the picture's canvas
    if (dot(d, d) > 0.36) return vec4(0.0);
    float tau = event_time(t);
    vec2 away = normalize(-PLANET);
    float slow = sin(t * TAU * 60.0 / WRAP);
    d = turn(d, 0.025 * slow);
    vec4 col = layer(0.0, d);
    // the plates drift out and back, the near ones and the far ones on their own beat
    float breathe = 0.5 - 0.5 * cos(TAU * tau / EVENT);
    vec4 p1 = layer(1.0, turn(d - away * 0.014 * breathe, 0.03 * sin(t * TAU * 200.0 / WRAP)));
    col = col * (1.0 - p1.a) + p1;
    float go = 0.5 - 0.5 * cos(TAU * (tau - 120.0) / EVENT); // out and home again: stone never fades
    vec4 p2 = layer(2.0, turn(d - away * 0.08 * go, -0.09 * go));
    col = col * (1.0 - p2.a) + p2;
    // whatever is molten breathes; the stone is all colder than grey, so any warmth is melt
    float warm = smoothstep(-0.03, 0.05, col.r - col.b);
    // the heart is white-hot: its heat is read off a blurred copy, so it runs softly into the orange
    vec2 at = vec2((0.5 + d.x) / 3.0, 0.5 - d.y);
    vec4 soft = textureLod(planetTex, at, 3.0), wide = textureLod(planetTex, at, 5.0);
    float grain = textureLod(noise, d * 4.0 + t * 24.0 / WRAP, 1.0).g - 0.5;
    float hot = mix(col.g, soft.g, 0.7) + 0.35 * grain;
    vec3 fire = mix(vec3(1.5, 0.55, 0.06), vec3(2.3, 1.35, 0.28), smoothstep(0.40, 0.65, hot));
    fire = mix(fire, vec3(3.0, 2.3, 1.05), smoothstep(0.65, 0.95, hot));
    col.rgb = mix(col.rgb, fire * col.a, warm * smoothstep(0.30, 0.60, hot) * smoothstep(0.08, 0.30, soft.r - soft.b)); // not the thin veins
    float pulse = sin(t * TAU * 2400.0 / WRAP + textureLod(noise, d * 1.3, 2.0).r * 16.0);
    col.rgb *= 1.0 + warm * (0.18 + 0.22 * pulse);
    col.rgb += vec3(0.16, 0.07, 0.012) * smoothstep(0.05, 0.5, wide.r - wide.b); // its glow
    // day side towards the hole, falling into night on the far side; fire is its own light
    float day = smoothstep(-0.75, 0.55, dot(d * 3.0, normalize(vec2(-0.85, 0.35))));
    col.rgb *= mix(vec3(1.0), mix(vec3(0.16, 0.22, 0.34), vec3(0.82, 1.02, 1.12), day), 1.0 - warm);
    // torn thin air on the side lit by the hole
    vec2 e = (q - PLANET) / PR;
    float rr = length(e);
    float lit = smoothstep(-0.3, 0.9, dot(e / max(rr, 1e-4), normalize(vec2(-0.85, 0.45))));
    float torn = textureLod(noise, e * 0.2 + t * 48.0 / WRAP, 2.0).g;
    col.rgb += vec3(0.16, 0.55, 0.70) * exp(-abs(rr - 1.06) / 0.07) * lit * (0.2 + torn) * 0.6 * (1.0 - col.a * 0.7);
    return col;
}

// the gas torn off it: a continuous river, streaked along its flow, rgb premultiplied
vec4 river(vec2 q) {
    if (q.x < -0.36 || q.x > 0.75 || q.y < 0.04 || q.y > 0.56) return vec4(0.0);
    vec2 at = textureLod(riverTex, gl_FragCoord.xy * 0.5 / vec2(textureSize(riverTex, 0)), 0.0).rg;
    float s = at.x, x = at.y;
    if (abs(x) > 2.6) return vec4(0.0);
    float flow = t * 1200.0 / WRAP;
    float n1 = textureLod(noise, vec2(s * 0.9 - flow, x * 0.16 + 0.3), 1.0).r;
    float n2 = textureLod(noise, vec2(s * 2.1 - flow * 2.0, x * 0.45 + n1 * 0.25), 1.0).g;
    float n3 = textureLod(noise, vec2(s * 4.0 - flow * 4.0, x * 1.1 + n1 * 0.4), 1.0).b;
    float body = exp(-pow(x + (n1 - 0.5) * 2.2, 2.0));
    float threads = smoothstep(0.35, 0.80, n2 * 0.6 + n3 * 0.4);
    float ends = smoothstep(0.0, 0.08, s) * (1.0 - smoothstep(1.15, 1.6, s));
    float dens = body * (0.25 + 1.2 * threads) * ends;
    float heat = clamp(s * 0.95 + (n2 - 0.5) * 0.45 - abs(x) * 0.08, 0.0, 1.0);
    // near the planet: dark smoke with glowing seams; further in it is all light
    float glow = mix(smoothstep(0.45, 0.85, n3) * 1.3 + 0.25, 1.0, smoothstep(0.2, 0.7, s));
    return vec4(heatColour(heat) * dens * glow * (0.55 + 0.5 * heat), clamp(dens * 0.75 * (1.0 - heat), 0.0, 0.85));
}

// the event: white-gold ring, a hot spot, and for a few seconds a jet from the pole
vec3 aftermath(vec2 q, vec2 u, float b, float d) {
    float tau = event_time(t);
    float since = tau - IMPACT;
    // where the wreckage lands there is always a hot spot
    vec2 s = q - SPOT;
    if ((since < 0.0 || since > 30.0) && dot(s, s) > 0.12) return vec3(0.0);
    float spot = exp(-dot(s, s) / 0.0006);
    float flare = step(0.0, since) * exp(-max(since, 0.0) / 5.0) * smoothstep(0.0, 0.7, since);
    vec3 sum = (vec3(1.5, 0.95, 0.45) * spot + vec3(0.5, 0.28, 0.10) * exp(-length(s) / 0.05)) * (0.75 + 0.2 * sin(t * TAU * 3600.0 / WRAP));
    sum += vec3(1.3, 1.05, 0.65) * flare * (2.0 * exp(-dot(s, s) / 0.004) + 0.4 * exp(-length(s) / 0.14));
    sum += vec3(1.2, 0.95, 0.55) * flare * (1.1 * exp(-d / 0.035) + 0.15 * exp(-d / 0.2)) * smoothstep(SHADOW, SHADOW * 1.02, b);
    float jet = smoothstep(1.0, 3.0, since) * (1.0 - smoothstep(9.0, 15.0, since));
    if (jet > 0.0) {
        float h = abs(u.y) - SHADOW * 0.99;
        if (h > 0.0) {
            float reach = smoothstep(0.0, 0.1, since * 0.5 - h);
            float knots = textureLod(noise, vec2(u.x * 3.0, abs(u.y) * 1.2 - t * 1200.0 / WRAP), 1.0).g;
            float w = 0.004 + 0.018 * h;
            float beam = exp(-u.x * u.x / (w * w)) + 0.30 * exp(-abs(u.x) / (w * 4.0));
            sum += vec3(0.55, 0.85, 1.25) * beam * reach * jet * (0.3 + 1.4 * knots)
                 * exp(-h * (u.y > 0.0 ? 1.3 : 4.0)) * smoothstep(0.0, 0.02, h) * (u.y > 0.0 ? 1.4 : 0.22);
        }
    }
    return sum;
}

void main() {
    ivec2 ip = ivec2(gl_FragCoord.xy);
    vec4 hit = texelFetch(hitTex, ip, 0);
    vec2 off = textureLod(lensTex, gl_FragCoord.xy * 0.5 / vec2(textureSize(lensTex, 0)), 0.0).rg;
    float px = 1.0 / unit(size);
    vec2 q = (gl_FragCoord.xy - size * CENTRE) * px;
    float cr = cos(roll), sr = sin(roll);
    vec2 u = mat2(cr, -sr, sr, cr) * q; // level with the disk
    float b = length(q);
    float ang = atan(u.y, u.x);
    float below = smoothstep(0.0, -0.11, u.y);

    vec3 col = vec3(0.004, 0.006, 0.014);
    vec2 half_uv = gl_FragCoord.xy * 0.5 / vec2(textureSize(raysTex, 0));
    if (off.x < 50.0) col += (stars(q + off, px) + textureLod(skyTex, half_uv, 0.0).rgb) * smoothstep(SHADOW, SHADOW * 1.15, b);

    // light around the hole
    float breathe = 1.0 + 0.11 * sin(t * TAU * 1100.0 / WRAP) + 0.03 * sin(t * TAU * 2900.0 / WRAP);
    float lean = u.x / max(b, 1e-4); // -1 approaching, +1 receding
    float side = 1.0 - 0.55 * lean;
    float d = max(b - SHADOW, 0.0);
    float dh = d / (1.0 - 0.4 * lean); // the halo is blown wider on the approaching side
    float outside = smoothstep(-1.2 * px, 1.2 * px, b - SHADOW * 1.005);
    float ray = textureLod(raysTex, half_uv, 0.0).r;
    vec3 halo = vec3(1.20, 1.28, 1.25) * 2.2 * exp(-dh / 0.014)
              + vec3(0.55, 1.05, 1.05) * 0.85 * exp(-dh / 0.052)
              + vec3(0.05, 0.42, 0.62) * 0.36 * exp(-dh / 0.14)
              + vec3(0.04, 0.10, 0.34) * 0.15 * exp(-d / 0.40) * (0.6 + 1.4 * ray);
    halo = mix(halo, halo * vec3(0.85, 1.05, 0.95), below * smoothstep(0.02, 0.12, d));
    // uneven: hot patches creeping round the rim
    float patchy = textureLod(noise, vec2(ang / TAU - t * 96.0 / WRAP, 0.71 + d * 2.0), 3.0).b;
    halo *= mix(0.7 + 0.6 * patchy, (0.6 + 0.8 * patchy) * (0.30 + 0.45 * exp(-d / 0.04)), below) * breathe * side;
    vec3 rim = halo; // the glow right at the shadow's edge
    halo *= outside;

    // the dust: a cloud body lit by the hole (only worked out where some can show)
    float ax = abs(u.x);
    float mid = -0.092 - 0.010 * u.x * u.x;
    float wid = 0.048 + 0.062 * smoothstep(0.1, 0.8, ax);
    bool dusty = abs(u.y - mid) < wid * 3.0 + 0.02
              || (hit.x > -5.0 && sin(hit.y) > 0.05) || (hit.z > -5.0 && sin(hit.w) > 0.05);
    vec2 cl = vec2(0.5);
    vec3 dust = vec3(0.0);
    if (dusty) {
        cl = billow(u);
        vec2 toward = -u / max(length(u), 1e-4) * vec2(0.5, 1.0);
        float lip = clamp((cl.x - billow(u + toward * 0.022).x) * 4.0, 0.0, 1.0); // edges facing the light
        float lit = exp(-max(length(u * vec2(0.6, 1.0)) - SHADOW * 0.6, 0.0) / 0.19);
        dust = mix(vec3(0.010, 0.022, 0.045), vec3(0.040, 0.085, 0.15), smoothstep(0.25, 0.85, cl.x));
        dust += lit * (vec3(0.04, 0.13, 0.19) * (0.4 + smoothstep(0.3, 0.75, cl.x)) + vec3(0.22, 0.52, 0.62) * lip);
        dust *= 1.0 - 0.55 * smoothstep(0.45, 0.70, textureLod(noise, vec2(u.x * 0.3 - t * 80.0 / WRAP, u.y * 7.0 + cl.x * 0.5), 1.0).r) * cl.x; // dark lanes
        dust *= 1.0 - 0.6 * smoothstep(0.35, 1.1, abs(u.x));
        // embers in the dust where it turns away
        float ember = smoothstep(0.05, 0.4, u.x) * (1.0 - smoothstep(0.6, 1.2, u.x));
        dust += vec3(0.55, 0.27, 0.06) * ember * (lip * 0.9 + smoothstep(0.55, 0.8, cl.y) * 0.25);
    }

    vec4 a = crossing(hit.x, hit.y, u, below, dust, cl);
    vec4 c2 = crossing(hit.z, hit.w, u, below, dust, cl);
    col = col * (1.0 - c2.a) + c2.rgb;
    col += halo;
    col = col * (1.0 - a.a) + a.rgb;
    // near the rim the glow lies over the far side of the disk, whichever image holds it: it is in the
    // second image above the hole's underside and in the first below, and the switch showed as a thorn
    col += halo * a.a * (1.0 - smoothstep(0.0, 0.5, sin(hit.y))) * (1.0 - smoothstep(0.05, 0.10, d));
    col += halo * 0.25 * (1.0 - a.a * smoothstep(0.05, 0.5, sin(hit.y)));

    // the cloud bank in front, running to both edges and across the foot of the hole
    mid += (cl.y - 0.5) * 0.03;
    float e = (u.y - mid) / wid;
    float env = exp(-e * e * e * e * 0.6 - e * e * 0.4);
    float core = exp(-e * e * 1.6) * (1.0 - smoothstep(0.2, 0.5, ax));
    float dens = max(smoothstep(0.18, 0.68, cl.x + 0.34 * env - 0.16) * smoothstep(0.02, 0.6, env), smoothstep(0.1, 0.6, core));
    dens *= 1.0 - smoothstep(0.75, 1.35, ax);
    vec3 cc = dust * (0.75 + 0.5 * smoothstep(-1.0, 1.0, e)); // lit from above, shaded below
    col = mix(col, cc, dens * 0.985);
    // the glare spills over whatever is in front, with no edge where the shadow is behind it
    float veil = max(dens, a.a * smoothstep(0.05, 0.5, sin(hit.y)));
    col += vec3(0.30, 0.58, 0.64) * 0.22 * exp(-abs(b - SHADOW) / 0.065) * veil * side;

    // a smooth edge: the traced images are one sample a pixel and step there, the glow does not
    float disc = 1.0 - smoothstep(SHADOW - 1.5 * px, SHADOW + 1.5 * px, b);
    float clear = 1.0 - max(dens, a.a * smoothstep(0.05, 0.5, sin(hit.y)));
    float band = smoothstep(SHADOW - 4.0 * px, SHADOW - 1.5 * px, b) * (1.0 - smoothstep(SHADOW + 3.5 * px, SHADOW + 8.0 * px, b));
    col = mix(col, rim * 1.25, band * clear * clear);
    col *= 1.0 - disc * clear;
    vec4 gas = river(q);
    col = col * (1.0 - gas.a * (1.0 - disc)) + gas.rgb * (1.0 - disc);
    // the burst lights nothing that hangs in front of the hole, only the sky and the disk behind
    float veiled = max(dens, a.a * smoothstep(0.05, 0.5, sin(hit.y))) * (1.0 - smoothstep(SHADOW * 1.3, SHADOW * 2.6, b));
    col += aftermath(q, u, b, d) * (1.0 - disc) * (1.0 - veiled);
    // the planet's own fire lights the dust and the outer arch near it
    col += vec3(0.11, 0.035, 0.006) * exp(-length(q - WOUND) / 0.10) * (1.0 - disc);

    // photon ring
    float ring = (b - SHADOW * 1.012) / (1.5 * px);
    col += vec3(0.80, 0.95, 1.0) * breathe * side * exp(-ring * ring) * 0.75 * (1.0 - a.a) * (1.0 - dens);
    vec4 w = planet(q);
    col = col * (1.0 - w.a) + w.rgb;
    col = 1.0 - exp(-col * 1.25);
    // dither against banding
    float n = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    frag = vec4(col + (n - 0.5) / 255.0, 1.0);
}
