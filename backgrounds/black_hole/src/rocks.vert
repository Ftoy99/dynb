uniform float t;
uniform vec2 size;
out vec2 vFrame; // tumble step, which rock
out vec2 vLight; // towards the hole
out vec4 vKind;  // heat, dust (1) or rock (0), alpha, still behind the planet (1)

float h1(float n) { return fract(sin(n * 12.9898) * 43758.5453); }

void main() {
    int i = gl_VertexID;
    float f = float(i);
    float a = h1(f + 0.1), b = h1(f + 17.3), c = h1(f + 41.7), d = h1(f + 73.9);
    bool chunk = i < 90, big = i == DUST + 90;
    bool dust = !chunk && !big;
    float period = i % 3 == 0 ? 48.0 : i % 3 == 1 ? 60.0 : 72.0;
    if (dust) period = i % 2 == 0 ? 24.0 : 36.0;
    float life = fract(a + t / period);
    float s = life * (0.45 + 0.55 * life) * 1.45; // falls faster and faster
    vec2 dir = pathDir(s), nrm = vec2(-dir.y, dir.x);
    float off = (b - 0.5) * 2.0;
    float spread = chunk ? 0.3 + 0.7 * smoothstep(0.0, 0.3, s) : 1.0; // stones leave in a bunch
    vec2 q = path(s) + nrm * off * abs(off) * width(s) * 1.6 * spread + dir * (c - 0.5) * 0.04;
    float px = unit(size) / 1440.0;
    // continents, rocks, gravel: smaller the further they get
    float big_one = d * d * d;
    float dia = dust ? mix(2.0, 8.0, d * d * d) : mix(16.0, 120.0, big_one) * (1.0 - 0.62 * min(s, 1.2));
    // stone is never see-through: it comes out from behind the planet instead of fading in
    float alpha = (dust ? smoothstep(0.0, 0.08, life) : 1.0) * (1.0 - smoothstep(1.05, 1.45, s));
    float heat = clamp(s * 1.0 - 0.1 + (c - 0.5) * 0.25, 0.0, 1.0);
    if (i < 6) { // a few big dark ones close to us, barely moving
        q = PLANET + vec2(-0.40 + 0.100 * f, -0.095 - 0.022 * f + 0.05 * sin(f * 2.3))
          + 0.012 * vec2(sin(t * TAU * (60.0 + f * 7.0) / WRAP + f), cos(t * TAU * (80.0 + f * 5.0) / WRAP + f * 2.0));
        dia = f == 1.0 ? 170.0 : f == 4.0 ? 110.0 : 34.0 + 40.0 * d;
        alpha = 1.0;
        s = 1.0; // never behind
    }
    if (big) { // the event: a slab breaks off and falls all the way
        float tau = event_time(t);
        float go = clamp((tau - 8.0) / (IMPACT - 8.0), 0.0, 1.0);
        s = go * go * (0.6 + 0.4 * go);
        q = path(s);
        dia = 190.0 * (1.0 - 0.6 * s);
        alpha = step(8.0, tau) * (1.0 - smoothstep(IMPACT - 1.5, IMPACT, tau)); // gone into the flare
    }
    // tumble: a step on the rock sheet (16 per turn, 10 rocks)
    float turns = floor(60.0 + 420.0 * c) * (big || i < 6 ? 0.35 : 1.0);
    vFrame = vec2(fract(t * floor(turns) / WRAP + a) * 16.0, float(i % 10));
    vLight = normalize(-q);
    vKind = vec4(heat, dust ? 1.0 : 0.0, alpha, !dust && s < 0.4 ? 1.0 : 0.0);
    vec2 pos = (q * unit(size) + size * CENTRE) / size * 2.0 - 1.0;
    gl_Position = vec4(pos, 0.0, 1.0);
    gl_PointSize = dia * px;
}
