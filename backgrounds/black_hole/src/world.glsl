// shared by the show, soft, river and rocks shaders. Lengths in screen heights
// from the middle of the hole.
const float TAU = 6.28318530718;
const float WRAP = 14400.0; // the scene clock restarts here: every period divides it
// pixels per unit of the picture: the screen height, less on narrow screens so the planet stays in
float unit(vec2 size) { return min(size.y, size.x / 1.6); }
const vec2 CENTRE = vec2(0.40, 0.49);
const float SHADOW = 2.6 / 14.6;
const float EVENT = 300.0;  // one big piece falls every EVENT seconds
const float IMPACT = 60.0;  // and lands at this second of the event
const vec2 PLANET = vec2(0.645, 0.232);
const float PR = 0.148;
const vec2 WOUND = vec2(0.565, 0.200);
// the wreckage leaves the planet, swings over the hole and joins the disk's own turn:
// s 0..1 is the fall, 1..1.6 rides round behind the top arch
const vec2 P0 = vec2(0.560, 0.215);
const vec2 P1 = vec2(0.270, 0.420);
const vec2 SPOT = vec2(0.020, 0.318);
vec2 path(float s) {
    if (s <= 1.0) return mix(mix(P0, P1, s), mix(P1, SPOT, s), s);
    float a = atan(SPOT.y, SPOT.x) + (s - 1.0) * 2.0;
    return vec2(cos(a), sin(a)) * (length(SPOT) - (s - 1.0) * 0.05);
}
vec2 pathDir(float s) { return normalize(path(s + 0.01) - path(s - 0.01)); }
float width(float s) { return mix(0.085, 0.014, pow(clamp(s, 0.0, 1.0), 0.6)); }
vec3 heatColour(float h) {
    vec3 c = mix(vec3(0.20, 0.025, 0.012), vec3(1.10, 0.36, 0.05), smoothstep(0.05, 0.55, h));
    return mix(c, vec3(1.25, 1.10, 0.90), smoothstep(0.65, 1.0, h));
}
float event_time(float t) { return mod(t + 225.0, EVENT); }
