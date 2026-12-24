// Run once per resize: trace a light ray per pixel through Schwarzschild space (rs = 1)
// and keep where it crosses the disk plane (y = 0), and where it leaves to.
uniform vec2 size;
uniform float roll;
uniform float elev;
layout(location = 0) out vec4 hits; // log r, phi of the first two disk crossings (-9 = none)
layout(location = 1) out vec2 lens; // star field offset in screen heights (99 = swallowed)

const float D = 40.0;
const vec2 CENTRE = vec2(0.40, 0.49);
const float UNIT = 14.6; // rs per screen height

// follow the ray through screen point p (in rs): up to two disk crossings and the way out
vec4 trace(vec2 p, out vec3 way, out bool out_) {
    vec3 fwd = vec3(0.0, -sin(elev), -cos(elev));
    vec3 up = vec3(0.0, cos(elev), -sin(elev));
    vec3 x = -fwd * D;
    vec3 v = normalize(fwd * D + vec3(p.x, 0.0, 0.0) + up * p.y);
    vec3 L = cross(x, v);
    float h2 = dot(L, L);
    vec4 hits = vec4(-9.0, 0.0, -9.0, 0.0);
    int n = 0;
    out_ = false;
    for (int i = 0; i < 500; i++) {
        float r = length(x);
        if (r < 1.0) return hits;
        if (r > D + 4.0 && dot(x, v) > 0.0) break;
        float dt = clamp(0.045 * (r - 0.8), 0.015, 2.5);
        vec3 xm = x + v * dt * 0.5;
        float m2 = dot(xm, xm);
        v -= 1.5 * h2 * xm / (m2 * m2 * sqrt(m2)) * dt;
        vec3 xn = xm + v * dt * 0.5;
        if (n < 2 && x.y * xn.y < 0.0) {
            vec3 c = mix(x, xn, x.y / (x.y - xn.y));
            float cr2 = length(c.xz);
            if (cr2 > 2.5 && cr2 < 40.0) {
                vec2 h = vec2(log(cr2), atan(c.z, c.x));
                if (n == 0) hits.xy = h; else hits.zw = h;
                n++;
            }
        }
        x = xn;
    }
    way = normalize(v);
    out_ = true;
    return hits;
}

bool near_side(vec2 h) { return h.x > -5.0 && sin(h.y) > 0.15; }

void main() {
    vec2 q = (gl_FragCoord.xy - size * CENTRE) / min(size.y, size.x / 1.6);
    float cr = cos(roll), sr = sin(roll);
    vec2 u = mat2(cr, -sr, sr, cr) * q; // level with the disk
    vec2 p = u * UNIT;

    vec3 way;
    bool left;
    hits = trace(p, way, left);
    lens = vec2(99.0);

    // artistic licence: the image of the underside is drawn twice as tall as physics has it
    float b = length(p);
    float low = smoothstep(0.1, -0.75, u.y / max(length(u), 1e-4));
    if (low > 0.0 && b > 2.6) {
        vec3 w2;
        bool l2;
        vec4 far = trace(p * (2.6 + (b - 2.6) * mix(1.0, 0.86, low)) / b, w2, l2);
        vec2 f = near_side(far.xy) ? far.zw : far.xy;
        if (near_side(f)) f = vec2(-9.0, 0.0);
        vec2 n = near_side(hits.xy) ? hits.xy : near_side(hits.zw) ? hits.zw : vec2(-9.0, 0.0);
        hits = n.x > -5.0 ? vec4(n, f) : vec4(f, -9.0, 0.0);
    }

    if (!left) return;
    vec3 fwd = vec3(0.0, -sin(elev), -cos(elev));
    vec3 up = vec3(0.0, cos(elev), -sin(elev));
    float fz = dot(way, fwd);
    if (fz < 0.25) { lens = vec2(3.0, 1.7); return; }
    vec2 s = vec2(way.x, dot(way, up)) / fz * D / UNIT;
    lens = mat2(cr, sr, -sr, cr) * s - q;
}
