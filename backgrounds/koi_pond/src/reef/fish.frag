// a reef fish as long as a koi's fin
uniform float pixel;
in vec2 q;
flat in vec4 f;
out vec4 o;
void main() {
    float x = q.x, y = q.y - sin(f.y - x * 4.6) * 0.085 * x * x, aa = pixel / f.w + f.z * 0.05;
    float body = 0.150 * pow(max(sin(3.1416 * pow(clamp(x / 0.80, 0.0, 1.0), 0.66)), 0.0), 0.72);
    float tail = mix(0.02, 0.13, smoothstep(0.74, 1.0, x)) * step(0.70, x) * smoothstep(1.02, 0.97, x + abs(y) * -0.5);
    float fin = 0.10 * exp(-pow((x - 0.34) / 0.055, 2.0));
    float b = smoothstep(aa, -aa, abs(y) - body) * smoothstep(-aa, aa, x);
    float w = max(smoothstep(aa, -aa, abs(y) - tail) * step(0.6, x), smoothstep(aa, -aa, abs(y) - body - fin) * step(0.1, x)) * 0.72;
    float m = max(b, w);
    if (f.z > 0.0) { o = vec4(0.0, 0.016, 0.024, 1.0) * m * 0.42; return; }
    vec3 c = vec3(0.93, 0.46, 0.17), t = c; // 0: orange with pale bands
    if (f.x < 0.5) {
        float band = max(smoothstep(0.05, 0.03, abs(x - 0.25)), smoothstep(0.05, 0.03, abs(x - 0.54)));
        c = mix(c, vec3(0.86, 0.90, 0.88), band);
    } else if (f.x < 1.5) { c = vec3(0.16, 0.50, 0.80); t = vec3(0.88, 0.74, 0.28); }
    else if (f.x < 2.5) { c = vec3(0.90, 0.76, 0.28); t = c; }
    else { c = mix(vec3(0.56, 0.32, 0.72), vec3(0.92, 0.62, 0.34), smoothstep(0.35, 0.6, x)); t = vec3(0.92, 0.66, 0.36); }
    c = mix(t * 0.85, c, b);
    float r = clamp(y / max(body, 0.02), -1.0, 1.0);
    c *= 0.62 + 0.42 * sqrt(1.0 - r * r * 0.9) + 0.10 * smoothstep(0.35, 0.0, abs(r));
    c = mix(c, vec3(0.02), smoothstep(0.026 + aa, 0.018, length(vec2(x - 0.12, abs(y) - body * 0.72))));
    o = vec4(mix(c * vec3(0.86, 0.98, 0.95), vec3(0.045, 0.185, 0.205), 0.14), 1.0) * m;
}
