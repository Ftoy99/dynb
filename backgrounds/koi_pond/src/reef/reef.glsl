// Runtime lookup, two reads. Paste (concat!) in front of the shader that draws the pond bed.
uniform sampler2D reef_tex;
uniform vec2 reef_view;  // pond units
uniform vec3 reef_phase; // three clocks, already wrapped to 0..tau
// uv: y up, p: pond units, y down. Colour of the bed with the reef on it, still unlit by caustics.
vec3 reef(vec2 uv, vec2 p) {
    float a = texture(reef_tex, uv).a;
    vec2 w = vec2(sin(reef_phase.x + p.x * 0.021 + p.y * 0.034) + 0.45 * sin(reef_phase.y - p.x * 0.083 + p.y * 0.061),
                  0.7 * sin(reef_phase.z + p.x * 0.047 - p.y * 0.029));
    return texture(reef_tex, uv + vec2(w.x, -w.y) * a * 7.0 / reef_view).rgb;
}
// light the corals give off at night (0..1): pinks, oranges and violets stand out from the green bed
vec3 reef_glow(vec3 c, float night) {
    return c * smoothstep(0.02, 0.22, max(c.r, c.b * 0.9) - c.g) * night;
}
