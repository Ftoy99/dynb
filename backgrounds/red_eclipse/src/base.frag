// Underpainting: the light around the sun, seen between the strokes.
uniform vec2 size;
uniform vec3 sun; // x, y (in screen heights, y down), radius
out vec4 o;
void main() {
    vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / size.y;
    float d = length((p - sun.xy) * vec2(0.8, 1.0));
    vec3 c = mix(vec3(0.70, 0.07, 0.15), vec3(0.34, 0.025, 0.09), smoothstep(0.15, 0.6, d));
    c = mix(c, vec3(0.14, 0.015, 0.06), smoothstep(0.55, 1.25, d));
    o = vec4(c, 1.0);
}
