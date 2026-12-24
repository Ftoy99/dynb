uniform sampler2D noise;
uniform vec3 sun;
uniform vec3 tint;
uniform vec4 life; // night, snow, autumn, spring
in vec2 q;
flat in vec4 f; // seed, old 0..1, sunk 0..1, grown 0..1
flat in vec2 h;
out vec4 o;

vec2 turn(vec2 v) {
    float c = cos(h.x), s = sin(h.x);
    return vec2(c * v.x + s * v.y, -s * v.x + c * v.y);
}
// distance inside the leaf edge (a disc with a slit and soft lobes)
float inside(vec2 l) {
    float r = length(l), th = atan(l.y, l.x);
    float edge = 0.955 + 0.016 * sin(th * 3.0 + f.x * 40.0) + 0.012 * sin(th * 5.0 + f.x * 91.0) + 0.006 * sin(th * 13.0 + f.x * 17.0);
    edge -= 0.13 * exp(-pow(th / 0.20, 2.0));
    float slit = l.x > 0.0 ? abs(l.y) - 0.012 - 0.15 * l.x * l.x : r - 0.012;
    return min(edge - r, slit);
}

void main() {
    vec2 l = turn(q);
    float px = h.y, d = inside(l);
    float m = smoothstep(-px, px, d);
    float sh = smoothstep(-0.13, 0.10, inside(turn(q + sun.xy * 0.13))) * 0.50;

    float r = length(l), th = atan(l.y, l.x);
    // read before the way out below: the mip level comes from the neighbour pixels
    vec4 n = texture(noise, l * 0.21 + f.x * 7.0), n2 = texture(noise, l * 0.75 + f.x * 3.0);
    // over half of the quad is off the leaf: only its shadow, or nothing, is there
    if (m == 0.0) {
        o = vec4(0.0, 0.0, 0.0, sh * (1.0 - smoothstep(0.0, 0.15, f.z))) * (1.0 - smoothstep(0.35, 1.0, f.z)) * smoothstep(0.0, 0.03, f.w);
        return;
    }
    vec3 col = mix(vec3(0.115, 0.265, 0.135), vec3(0.285, 0.420, 0.190), n.r * 0.6 + n2.g * 0.4);
    col = mix(col, vec3(0.15, 0.32, 0.22), fract(f.x * 13.0) * 0.7);
    // ribs fan out from the stem and fork on the way
    float k = fract((abs(th) + 0.035 * (n2.r - 0.5) * r) * 3.02);
    float fork = abs(abs(k - 0.5) - smoothstep(0.42, 0.95, r) * 0.25);
    float vein = smoothstep(0.011 * (1.35 - r) + px * 1.7, 0.0, fork / 3.02 * r) * smoothstep(0.02, 0.12, r) * smoothstep(1.0, 0.75, r);
    float quilt = sin(k * 6.2832) * smoothstep(0.1, 0.4, r) * smoothstep(1.0, 0.7, r);
    vec2 rad = q / max(r, 1e-3), across = vec2(-rad.y, rad.x) * sign(th);
    vec3 nrm = normalize(vec3(-rad * (0.10 + 0.42 * smoothstep(0.80, 0.97, r)) + across * quilt * 0.13 + (n2.xy - 0.5) * 0.16, 1.0));

    // autumn turns them one after the other
    col = mix(col, mix(vec3(0.42, 0.13, 0.07), vec3(0.50, 0.32, 0.09), fract(f.x * 29.0)) * (0.7 + 0.6 * n2.g), smoothstep(0.0, 1.0, life.z * 2.0 - fract(f.x * 7.0) - 0.4 * (1.0 - r)) * 0.8);
    // bronze when new, yellow then brown when old
    col = mix(col, vec3(0.36, 0.20, 0.13), (1.0 - smoothstep(0.25, 0.8, f.w)) * 0.65);
    float wear = r * 0.55 + n2.r * 0.30 + n.g * 0.25, age = f.y;
    float yel = smoothstep(1.28 - 1.15 * age, 1.48 - 1.15 * age, wear);
    col = mix(col, vec3(0.50, 0.44, 0.17), yel * 0.75);
    col = mix(col, vec3(0.25, 0.17, 0.09), smoothstep(1.62 - 1.05 * age, 1.74 - 1.05 * age, wear + n2.b * 0.12) * 0.85);
    col = mix(col, col * 1.35 + 0.03, vein * 0.50);
    col = mix(col, vec3(0.42, 0.22, 0.13), smoothstep(0.045, 0.0, d) * 0.45);
    col *= 1.0 + 0.25 * smoothstep(0.16, 0.0, r);

    // snow settles from a few spots, thickest in the middle
    float white = smoothstep(0.0, 0.22, life.y * 1.5 - 0.35 - 0.6 * n2.g - 0.25 * r) * (1.0 - smoothstep(0.0, 0.1, f.z));
    col = mix(col, vec3(0.74, 0.80, 0.86) * (0.86 + 0.25 * n2.r), white * smoothstep(0.02, 0.10, d));
    col *= 0.34 + 0.92 * max(dot(nrm, sun), 0.0);
    // matt on purpose: no gloss and no wave slope here, or the leaves flash as they rock
    col += vec3(0.60, 0.72, 0.66) * (0.02 + 0.04 * n.g) * (1.0 - yel * 0.6);

    // a few beads of water
    vec2 g = l * 4.6 + 20.0, cell = floor(g);
    float hs = fract(sin(dot(cell, vec2(12.99, 78.23)) + f.x * 50.0) * 4375.5);
    if (hs > 0.90 && r < 0.8) {
        float br = 0.10 + 1.6 * (hs - 0.90), e = px * 4.6 / br;
        vec2 bd = (fract(g) - 0.5) / br, ls = turn(sun.xy);
        float bm = smoothstep(1.0 + e, 1.0 - e, length(bd));
        col = mix(col, col * (0.72 + 0.5 * smoothstep(-0.6, 0.9, dot(bd, -ls))) + 0.02, bm);
    }
    col *= tint;
    col = mix(col, vec3(0.050, 0.175, 0.170), smoothstep(0.0, 0.7, f.z) * 0.75);
    sh *= 1.0 - smoothstep(0.0, 0.15, f.z);
    o = vec4(col * m, m + (1.0 - m) * sh) * (1.0 - smoothstep(0.35, 1.0, f.z)) * smoothstep(0.0, 0.03, f.w);
}
