// baked once: the glow of the whole sky around the pole. x = angle, y = distance.
// rgb = sqrt(light), a = how crowded the stars are
uniform vec2 size;
out vec4 o;
void main() {
    vec2 uv = gl_FragCoord.xy / size;
    float th = uv.x * TAU, r = mix(NEAR, FAR, uv.y);
    vec2 p = r * vec2(cos(th), sin(th)) + 20.0;
    vec3 c = vec3(0.018, 0.006, 0.032) * smoothstep(0.45, 0.8, fbm(p * 1.6 + 4.0));
    // milky way: five arms, so one is always in view; warped, with dust lanes, warmer in places
    float n = (th + 0.9 * log(r)) / TAU * 5.0;
    float u = r * 1.35 + 7.0 * mod(floor(n), 5.0);
    float v = (fract(n) - 0.5) * TAU / 5.0 * r * 0.743 + 0.16 * (fbm(p * 2.3 + 9.0) - 0.5);
    float core = smoothstep(0.25, 0.75, fbm(p * 0.9 + 60.0)) * 0.6 + 0.4, wide = 0.155 + 0.06 * core;
    float band = exp(-v * v / (wide * wide));
    float dust = smoothstep(0.40, 0.66, fbm(vec2(u * 2.4, v * 7.5) + 31.0)) * exp(-pow((v - 0.012) / (wide * 0.62), 2.0));
    float cloud = band * (0.35 + 1.25 * smoothstep(0.25, 0.8, fbm(p * 6.0 + 2.0))) * (1.0 - 0.80 * dust);
    c += cloud * mix(vec3(0.045, 0.080, 0.180), vec3(0.230, 0.175, 0.215), core * band);
    c += vec3(0.16, 0.035, 0.13) * band * core * pow(fbm(p * 8.0 + 50.0), 3.0);
    o = vec4(sqrt(c), cloud * 0.5) + (hash3(gl_FragCoord.xy).x - 0.5) / 255.0;
}
