uniform sampler2D brush; // r = paint tone, a = coverage
uniform float soft;      // 1: cloud bars, wet paint with feathered edges
in vec2 uv;
in vec4 c;
out vec4 o;
void main() {
    vec4 b = texture(brush, uv);
    float a = b.a * c.a;
    if (soft > 0.0) {
        float across = fract(uv.y * 4.0) * 2.0 - 1.0;
        float ends = smoothstep(0.0, 0.4, uv.x) * (1.0 - smoothstep(0.55, 1.0, uv.x));
        a = c.a * ends * max(1.0 - across * across, 0.0) * (0.55 + 0.9 * b.r);
    }
    o = vec4(c.rgb * (0.72 + 0.56 * b.r) * a, a);
}
