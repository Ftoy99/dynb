layout(location = 0) in vec4 pu; // x, y (screen heights), u, v
layout(location = 1) in vec4 col;
layout(location = 2) in vec4 mv; // drift x, y per second, life or start, phase
uniform float t, wide, span; // span > 0: cloud bars sliding; span < 0: the whale
uniform vec4 whale;          // centre x, y, length (negative: faces left), gathered 0..1
out vec2 uv;
out vec4 c;
void main() {
    vec2 p = pu.xy;
    float a = 1.0;
    if (span > 0.0) {
        p.x += mod(mv.z + mv.x * t, span) - 0.8;
    } else if (span < 0.0) {
        // strokes fly in from the sky around, settle into the shape, and leave again
        float g = smoothstep(mv.z * 0.45, mv.z * 0.45 + 0.55, whale.w);
        p.y += 0.030 * sin(t * 0.785398 + p.x * 4.5) * (0.55 - p.x); // slow swim, 8 s
        p = whale.xy + p * vec2(whale.z, abs(whale.z)) + mv.xy * (1.0 - g) * (1.0 - g);
        a = g;
    } else {
        // live, drift along the flow, fade out, start over
        float age = fract(t / mv.z + mv.w);
        p += mv.xy * (age - 0.5) * mv.z;
        a = smoothstep(0.0, 0.16, age) * (1.0 - smoothstep(0.80, 1.0, age));
    }
    uv = pu.zw;
    c = vec4(col.rgb, col.a * a);
    gl_Position = vec4(p.x / wide * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
