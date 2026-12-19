// the winter picture: ice, cracks, frost and snow; redrawn only while it changes
uniform vec4 life; // night, snow, autumn, spring
uniform vec2 view;
uniform vec3 sun;
uniform float pixel;
in vec2 p;
out vec4 o;

// slow round shapes, -1..1
float soft(vec2 a) {
    vec2 b = a + 55.0 * sin(a.yx / 170.0 + vec2(1.3, 4.0));
    return (sin(b.x / 97.0 + b.y / 210.0 + 0.7) + sin(b.y / 83.0 - b.x / 260.0 + 2.1) + 0.6 * sin((b.x + b.y) / 61.0 + 4.0) + 0.35 * sin((b.x - b.y) / 43.0)) / 2.95;
}
// how far behind the ice's rim, < 0 is open water
float frozen(vec2 a) {
    vec4 e = exp(-vec4(a, view - a) / 90.0);
    float rim = -90.0 * log(e.x + e.y + e.z + e.w);
    return life.y * (310.0 + 130.0 * soft(a)) + 16.0 * soft(a * 2.9 + 400.0) - rim - 90.0 * (1.0 - min(life.y * 5.0, 1.0));
}
float lying(vec2 a, float ice) {
    return smoothstep(86.0, 114.0, ice + 62.0 * soft(a * 1.7 + 900.0));
}
// x = fine cracks, y = frost ferns growing from the same seeds
vec2 crystals(vec2 a) {
    vec2 b = a / 250.0 + 0.10 * sin(a.yx / 47.0), id = floor(b), near = vec2(0.0), next = vec2(0.0);
    float d1 = 9.0, d2 = 9.0, turn = 0.0;
    for (int i = 0; i < 9; i++) {
        vec2 c = vec2(i % 3 - 1, i / 3 - 1), h = fract(sin(vec2(dot(id + c, vec2(127.1, 311.7)), dot(id + c, vec2(269.5, 183.3)))) * 4375.85);
        vec2 l = id + c + 0.15 + 0.7 * h - b;
        float d = dot(l, l);
        if (d < d1) { d2 = d1; next = near; d1 = d; near = l; turn = h.x * 6.28; }
        else if (d < d2) { d2 = d; next = l; }
    }
    float edge = dot(0.5 * (near + next), normalize(next - near)) * 250.0;
    float r = length(near) * 250.0, th = abs(mod(atan(near.y, near.x) + turn, 1.0472) - 0.5236);
    vec2 s = r * vec2(cos(th), sin(th));
    float barb = 0.5 + 0.5 * cos((s.x - s.y * 0.6) * 0.48);
    float fern = exp(-s.y * 0.75) + barb * barb * exp(-s.y * 0.085) * 0.55;
    return vec2(smoothstep(max(1.9, pixel * 2.0), 0.2, edge), fern * smoothstep(120.0, 15.0, r));
}

// depth behind the rim, snow cover, light on it (snow: how lit, bare ice: shadow of the snow), cracks and frost
void main() {
    vec2 k = crystals(p), up = p + sun.xy * 34.0;
    float ice = frozen(p), patchy = 0.5 + 0.5 * soft(p * 1.3 + 250.0);
    float lie = lying(p, ice), shade = lying(up, frozen(up));
    // drifts: brighter where they face the light, blue in the hollows
    float face = (soft(p * 1.4) - soft(p * 1.4 + sun.xy * 60.0)) * 0.5 + (lie - shade) * 0.16;
    float marks = k.x * (0.10 + 0.26 * patchy) + k.y * (0.20 + 0.16 * smoothstep(95.0, 5.0, ice));
    o = vec4(ice, lie, mix(shade, clamp(0.55 + face * 1.6, 0.0, 1.0), lie), marks);
}
