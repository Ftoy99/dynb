layout(location = 0) in vec4 v; // x, y, size, phase
uniform float t, s;
out float alpha;
out float warm;
void main() {
    // drift up slowly, bend with the marble; wrap just outside the screen
    vec2 p = fract(v.xy + vec2(0.0006, 0.0011) * t * (0.5 + v.z * 0.2)) * 1.06 - 0.03;
    p -= warp(p, t);
    float tw = 0.5 + 0.5 * sin(t * (0.5 + v.w * 1.6) + v.w * 40.0);
    alpha = 0.45 + 0.55 * tw;
    warm = step(0.6, fract(v.w * 7.0));
    gl_PointSize = max(v.z * s * (0.9 + 0.2 * tw), 1.5) + 1.0;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
