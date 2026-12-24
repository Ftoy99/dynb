uniform sampler2D brush; // r = paint tone, g = bristles alone, a = cover
uniform float wet; // 1: flat wet dabs that melt into each other; 0: thick raised paint
in vec2 uv;
in vec4 c;
out vec4 o;
void main() {
    vec4 b = texture(brush, uv);
    float across = fract(uv.y * 4.0) * 2.0 - 1.0;
    float melt = smoothstep(0.0, 0.30, uv.x) * (1.0 - smoothstep(0.45, 1.0, uv.x)) * (1.0 - across * across);
    float a = b.a * c.a * mix(1.0, melt, wet);
    vec3 thick = c.rgb * (0.79 + 0.42 * b.r) + vec3(0.03, 0.026, 0.018) * smoothstep(0.62, 0.92, b.r);
    vec3 k = mix(thick, c.rgb * (0.91 + 0.18 * b.g), wet);
    o = vec4(min(k, 1.0) * a, a);
}
