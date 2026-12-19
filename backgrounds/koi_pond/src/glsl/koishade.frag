// soft shadow on the floor, softer the higher the koi swims
in vec2 q;
flat in vec4 f1;
out vec4 o;
void main() {
    float up = max(1.0 - f1.x, 0.0), soft = 0.035 + 0.07 * up;
    float b = 0.10 * pow(max(sin(3.1416 * pow(clamp(q.x / 0.86, 0.0, 1.0), 0.62)), 0.0), 0.7);
    float tail = 0.05 * smoothstep(0.74, 0.95, q.x);
    float fin = 0.07 * exp(-pow((q.x - 0.32) / 0.07, 2.0));
    float m = smoothstep(soft, -soft, abs(q.y) - max(b, tail) - fin);
    m *= smoothstep(0.0, soft * 1.2, q.x) * smoothstep(1.0, 0.92, q.x);
    o = vec4(0.0, 0.02, 0.03, 1.0) * m * mix(0.55, 0.34, up) * smoothstep(1.3, 0.9, f1.x);
}
