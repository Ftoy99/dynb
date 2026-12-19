// satellite, shooting star, comet, birds
in vec2 q;
in vec2 p;
flat in vec4 f; // kind, two numbers of its own, strength
flat in float px;
out vec4 o;
// goose from below, heading +x: f.y = wing beat -1..1
float goose(vec2 l) {
    float y = abs(l.y), reach = 0.82 + 0.16 * f.y, t = y / reach;
    float mid = 0.16 * sin(min(t, 1.0) * 2.6) - 0.30 * t * t;
    float wing = max(abs(l.x - mid) - 0.17 * (1.0 - 0.75 * t * t), y - reach);
    float body = length(l * vec2(0.30, 1.0)) - 0.085;
    float neck = max(abs(l.y) - 0.035, abs(l.x - 0.42) - 0.30);
    return smoothstep(px, -px, min(wing, min(body, neck)));
}
void main() {
    vec3 c;
    if (f.x < 0.5) c = vec3(0.95, 0.93, 0.85) * exp(-dot(q, q) * 5.0) * smoothstep(1.0, 0.8, length(q));
    else if (f.x < 1.5) {
        // shooting star flying along +x: a small head at 0.9, a long thin trail f.y wide
        float u = (0.9 - q.x) / 1.8, w = max(px * 0.8, f.y * (1.0 - 0.7 * clamp(u, 0.0, 1.0)));
        float t = exp(-q.y * q.y / (w * w)) * pow(clamp(1.0 - u, 0.0, 1.0), 2.2) * smoothstep(-0.02, 0.015, u);
        vec2 d = q - vec2(0.9, 0.0);
        c = mix(vec3(1.0, 0.97, 0.90), vec3(0.45, 0.75, 1.0), clamp(u * 2.0, 0.0, 1.0)) * (t * 0.85 + exp(-dot(d, d) / (w * w * 3.0)));
    } else if (f.x < 2.5) {
        // comet: head at 0.8, a wide pale dust tail that bends, a thin blue one
        vec2 d = vec2(0.8, 0.0) - q;
        float u = d.x / 1.7, on = smoothstep(0.0, 0.03, u) * pow(clamp(1.0 - u, 0.0, 1.0), 1.6);
        float w = 0.02 + 0.13 * u, v = d.y - 0.16 * u * u, n = 0.012 + 0.03 * u, g = (d.y + 0.07 * u) / n, r = length(d);
        vec3 dust = vec3(0.62, 0.56, 0.46) * exp(-v * v / (w * w)) * on * 0.42 * (0.75 + 0.25 * noise(vec2(v / w * 4.0 + 9.0, u * 2.0 + 3.0)));
        vec3 gas = vec3(0.16, 0.42, 0.75) * exp(-g * g) * on * 0.40;
        c = dust + gas + vec3(0.75, 0.95, 0.95) * (exp(-r * r / 0.0007) + 0.25 * exp(-r / 0.045)) * smoothstep(0.2, 0.1, r);
    } else {
        // birds: dark against the sky, f.z = night
        o = vec4(vec3(0.012, 0.016, 0.028) * f.z, 1.0) * goose(q) * f.w;
        return;
    }
    o = vec4(c * f.w * (1.0 - 0.80 * cover(p)), 0.0);
}
