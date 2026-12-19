uniform vec2 view;
layout(location = 0) in vec4 a; // x, y, radius, strength
layout(location = 1) in vec4 b; // velocity
out vec2 d;
flat out vec4 k; // radius, strength, speed
flat out vec2 along;
void main() {
    d = (vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0) * (a.z * 2.6 + 20.0);
    float v = length(b.xy);
    k = vec4(a.z, a.w, v, 0.0);
    along = b.xy / max(v, 0.1);
    vec2 q = (a.xy + d) / view;
    gl_Position = vec4(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
}
