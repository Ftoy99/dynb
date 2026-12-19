layout(location = 0) in vec4 a; // middle, half size, heading
layout(location = 1) in vec4 b; // kind, two numbers of its own, strength
uniform vec2 size;
out vec2 q;
out vec2 p;
flat out vec4 f;
flat out float px;
void main() {
    q = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
    p = a.xy + mat2(cos(a.w), sin(a.w), -sin(a.w), cos(a.w)) * q * a.z;
    f = b;
    px = 1.5 / (size.y * a.z);
    gl_Position = vec4(p * vec2(size.y / size.x, 1.0) * 2.0 - 1.0, 0.0, 1.0);
}
