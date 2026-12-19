uniform vec2 view;
layout(location = 0) in vec4 ring; // x, y, age, strength
out vec2 d;
flat out vec3 k; // front radius, packet width, height
void main() {
    float front = ring.z * 78.0, wide = 20.0 + ring.z * 15.0;
    d = (vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0) * (front + wide * 2.4);
    float fade = exp(-ring.z * 0.25) * smoothstep(0.0, 0.12, ring.z);
    k = vec3(front, wide, ring.w * fade / sqrt(1.0 + front / 60.0));
    vec2 q = (ring.xy + d) / view;
    gl_Position = vec4(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
}
