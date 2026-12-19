uniform vec2 view;
layout(location = 0) in vec4 a; // x, y, length, heading
layout(location = 1) in vec4 b; // kind, tail phase, shadow, -
out vec2 q; // nose 0 .. tail 1, across
flat out vec4 f;
void main() {
    vec2 k = vec2(gl_VertexID & 1, gl_VertexID >> 1), d = vec2(cos(a.w), sin(a.w));
    q = vec2(mix(-0.08, 1.08, k.x), mix(-0.34, 0.34, k.y));
    f = vec4(b.xyz, a.z);
    vec2 p = (a.xy + (d * (0.45 - q.x) + vec2(-d.y, d.x) * q.y) * a.z) / view;
    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
