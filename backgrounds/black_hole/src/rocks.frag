uniform sampler2D rockTex; // 16 tumble steps x 10 rocks, lit from +x, premultiplied
in vec2 vFrame;
in vec2 vLight;
in vec4 vKind;
uniform vec2 size;
out vec4 frag; // premultiplied; alpha 0 = pure light

void main() {
    vec2 p = gl_PointCoord * 2.0 - 1.0;
    p.y = -p.y;
    float heat = vKind.x;
    vec3 glow = heatColour(heat);
    if (vKind.y > 0.5) {
        float g = exp(-dot(p, p) * 4.0);
        frag = vec4(glow * g * (0.10 + 0.40 * heat) * vKind.z, 0.0);
        return;
    }
    if (vKind.w > 0.5 && length((gl_FragCoord.xy - size * CENTRE) / unit(size) - PLANET) < PR * 1.12) discard;
    // turn the sprite so its lit side faces the hole
    vec2 r = mat2(vLight.x, -vLight.y, vLight.y, vLight.x) * p * 0.5;
    if (max(abs(r.x), abs(r.y)) > 0.49) discard;
    vec2 uv = vec2(r.x + 0.5, 0.5 - r.y);
    float f = floor(vFrame.x), m = smoothstep(0.3, 0.7, fract(vFrame.x));
    vec4 a = texture(rockTex, (vec2(f, vFrame.y) + uv) / vec2(16.0, 10.0));
    vec4 b = texture(rockTex, (vec2(mod(f + 1.0, 16.0), vFrame.y) + uv) / vec2(16.0, 10.0));
    vec4 s = mix(a, b, m) * vKind.z;
    frag = s; // loose stone is cold: no fire on it, no glowing faces
}
